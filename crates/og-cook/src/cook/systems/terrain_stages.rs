//! The terrain stage graph's store on disk: each finished stage's layers at
//! `<dir>/<key>.ogb`, stamped with the terrain code's identity, so a cook
//! that edits a late stage (or only a material) reads every earlier stage
//! back instead of running it. A terrain keeps only the stages its last
//! evaluation used ([`DiskStore::prune`]), so edits do not pile up copies.

use og_blob::{BlobWriter, Expect};
use og_core::bytes::{ByteReader, ByteWriter};
use og_worldgen::graph::{Layer, Mesh, Store, Table};
use og_worldgen::{Field, Region};
use std::collections::BTreeSet;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

/// The stage store's directory under the project.
pub(crate) const STAGE_DIR: &str = ".og/cook/terrain-stages";
const TYPE_HASH: u64 = 0x5465_7272_5374_6167; // "TerrStag"

/// Forks share the directory and the set of stages used.
#[derive(Clone)]
pub(crate) struct DiskStore {
    dir: PathBuf,
    stamp: u64,
    used: Arc<Mutex<BTreeSet<u64>>>,
}

impl DiskStore {
    /// A terrain's store: one directory per terrain.
    pub(crate) fn new(dir: PathBuf) -> DiskStore {
        DiskStore {
            dir,
            stamp: crate::format::identities(&[crate::format::Area::Terrain]),
            used: Default::default(),
        }
    }

    fn path(&self, key: u64) -> PathBuf {
        self.dir.join(format!("{key:016x}.ogb"))
    }

    /// Deletes the stages no evaluation since [`DiskStore::new`] used.
    pub(crate) fn prune(&self) {
        let Ok(entries) = std::fs::read_dir(&self.dir) else {
            return;
        };
        let used = self.used.lock().expect("the used stages");
        for e in entries.flatten() {
            let name = e.file_name();
            let kept = name
                .to_str()
                .and_then(|n| n.strip_suffix(".ogb"))
                .and_then(|k| u64::from_str_radix(k, 16).ok())
                .is_some_and(|k| used.contains(&k));
            if !kept {
                // A cache: a file left behind only costs disk.
                let _ = std::fs::remove_file(e.path());
            }
        }
    }
}

impl Store for DiskStore {
    fn get(&mut self, key: u64) -> Option<Vec<Layer>> {
        let bytes = std::fs::read(self.path(key)).ok()?;
        let expect = Expect {
            type_hash: TYPE_HASH,
            stamp: Some(self.stamp),
        };
        let blob = og_blob::Blob::open(&bytes, "terrain stage", &expect).ok()?;
        let layers = read(blob.raw("layers").ok()?).ok()?;
        self.used.lock().expect("the used stages").insert(key);
        Some(layers)
    }

    fn fork(&self) -> Box<dyn Store + Send> {
        Box::new(self.clone())
    }

    fn put(&mut self, key: u64, outputs: &[Layer]) {
        self.used.lock().expect("the used stages").insert(key);
        // No terrain stage places copies; a graph that does runs them each cook.
        if outputs.iter().any(|l| matches!(l, Layer::Instances(_))) {
            return;
        }
        let mut raw = Vec::new();
        write(&mut ByteWriter::new(&mut raw), outputs);
        let mut blob = BlobWriter::new(TYPE_HASH, self.stamp);
        blob.raw("layers", raw, 16);
        let path = self.path(key);
        let tmp = path.with_extension(format!("{}.tmp", std::process::id()));
        // A cache: a failed write only costs the next cook this stage.
        let _ = std::fs::create_dir_all(&self.dir)
            .and_then(|()| std::fs::write(&tmp, blob.finish()))
            .and_then(|()| std::fs::rename(&tmp, &path));
    }
}

fn region(w: &mut ByteWriter, r: Region) {
    w.i64(r.start[0]);
    w.i64(r.start[1]);
    w.u32(r.size[0]);
    w.u32(r.size[1]);
    w.u32(r.halo);
}

fn write(w: &mut ByteWriter, layers: &[Layer]) {
    w.length(layers.len());
    for layer in layers {
        match layer {
            Layer::Number(v) => {
                w.u8(0);
                w.f64(*v);
            }
            Layer::F32(f) => {
                w.u8(1);
                region(w, f.region);
                w.length(f.data.len());
                f.data.iter().for_each(|v| w.f32(*v));
            }
            Layer::U32(f) => {
                w.u8(2);
                region(w, f.region);
                w.length(f.data.len());
                f.data.iter().for_each(|v| w.u32(*v));
            }
            Layer::U8(f) => {
                w.u8(3);
                region(w, f.region);
                w.sized(&f.data);
            }
            Layer::Rgba8(f) => {
                w.u8(4);
                region(w, f.region);
                w.length(f.data.len());
                f.data.iter().for_each(|v| w.bytes(v));
            }
            Layer::Mesh(m) => {
                w.u8(5);
                w.length(m.positions.len());
                m.positions.iter().flatten().for_each(|v| w.f64(*v));
                m.normals.iter().flatten().for_each(|v| w.f32(*v));
                w.length(m.indices.len());
                m.indices.iter().for_each(|v| w.u32(*v));
            }
            Layer::Table(t) => {
                w.u8(6);
                w.length(t.columns.len());
                t.columns.iter().for_each(|c| w.str(c));
                w.length(t.data.len());
                t.data.iter().for_each(|v| w.u32(*v));
            }
            Layer::Instances(_) => unreachable!("put stores no instances"),
        }
    }
}

fn read(bytes: &[u8]) -> og_core::Result<Vec<Layer>> {
    let mut r = ByteReader::new(bytes, "terrain stage");
    let region = |r: &mut ByteReader| -> og_core::Result<Region> {
        Ok(Region {
            start: [r.i64()?, r.i64()?],
            size: [r.u32()?, r.u32()?],
            halo: r.u32()?,
        })
    };
    let count = r.u32()?;
    let mut out = Vec::new();
    for _ in 0..count {
        out.push(match r.u8()? {
            0 => Layer::Number(r.f64()?),
            1 => {
                let region = region(&mut r)?;
                let n = r.u32()?;
                let data = (0..n).map(|_| r.f32()).collect::<og_core::Result<_>>()?;
                Layer::F32(Field { region, data })
            }
            2 => {
                let region = region(&mut r)?;
                let n = r.u32()?;
                let data = (0..n).map(|_| r.u32()).collect::<og_core::Result<_>>()?;
                Layer::U32(Field { region, data })
            }
            3 => {
                let region = region(&mut r)?;
                let data = r.sized()?.to_vec();
                Layer::U8(Field { region, data })
            }
            4 => {
                let region = region(&mut r)?;
                let n = r.u32()?;
                let data = (0..n).map(|_| r.array()).collect::<og_core::Result<_>>()?;
                Layer::Rgba8(Field { region, data })
            }
            5 => {
                let n = r.u32()?;
                let positions = (0..n)
                    .map(|_| Ok([r.f64()?, r.f64()?, r.f64()?]))
                    .collect::<og_core::Result<_>>()?;
                let normals = (0..n)
                    .map(|_| Ok([r.f32()?, r.f32()?, r.f32()?]))
                    .collect::<og_core::Result<_>>()?;
                let k = r.u32()?;
                let indices = (0..k).map(|_| r.u32()).collect::<og_core::Result<_>>()?;
                Layer::Mesh(Mesh {
                    positions,
                    normals,
                    indices,
                })
            }
            6 => {
                let n = r.u32()?;
                let columns = (0..n).map(|_| r.string()).collect::<og_core::Result<_>>()?;
                let k = r.u32()?;
                let data = (0..k).map(|_| r.u32()).collect::<og_core::Result<_>>()?;
                Layer::Table(Table { columns, data })
            }
            t => return Err(r.error(format!("unknown layer tag {t}"))),
        });
    }
    r.finish()?;
    Ok(out)
}
