//! The terrain stage graph's store on disk: each finished stage's layers at
//! `<dir>/<key>.ogb`, stamped with the terrain code's identity, so a cook
//! that edits a late stage (or only a material) reads every earlier stage
//! back instead of running it. A terrain keeps only the stages its last
//! evaluation used ([`DiskStore::prune`]), so edits do not pile up copies.
//! The runtime keeps a tiled terrain's slow macro stages
//! ([`DiskStore::slow`]) and each finished tile, packed
//! ([`DiskStore::tile`]), up to a size ([`DiskStore::trim`]).
//!
//! It is a cache: a file missing, cut short, damaged or another build's is a
//! stage to run again, and a write that fails is a file missing.

use og_api::wire;
use og_blob::{BlobWriter, Expect};
use og_core::bytes::{ByteReader, ByteWriter};
use og_core::hash::hash_bytes;
use og_worldgen::graph::{Layer, Mesh, Store, Table};
use og_worldgen::{Field, Region};
use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant, SystemTime};

const TYPE_HASH: u64 = 0x5465_7272_5374_6167; // "TerrStag"
const TILE_HASH: u64 = 0x5465_7272_5469_6c65; // "TerrTile"
/// The most a tile unpacks to.
const MAX_TILE: usize = 1 << 30;

/// Forks share the directory and the set of stages used.
#[derive(Clone)]
pub struct DiskStore {
    dir: PathBuf,
    stamp: u64,
    used: Arc<Mutex<BTreeSet<u64>>>,
    /// The least a stage takes to be kept.
    slow: Duration,
    /// When each stage not found was asked for: it runs until it is put.
    missed: BTreeMap<u64, Instant>,
}

impl DiskStore {
    /// The stages kept in `dir` by the code `stamp` names: a stage another
    /// wrote is run again.
    pub fn new(dir: PathBuf, stamp: u64) -> DiskStore {
        DiskStore {
            dir,
            stamp,
            used: Default::default(),
            slow: Duration::ZERO,
            missed: BTreeMap::new(),
        }
    }

    /// Keeps only the stages that take `least` or longer: the rest run
    /// again sooner than they are worth their space.
    pub fn slow(self, least: Duration) -> DiskStore {
        DiskStore {
            slow: least,
            ..self
        }
    }

    /// Deletes the stages unused the longest until the rest take at most
    /// `most` bytes; how many bytes are left.
    pub fn trim(&self, most: u64) -> u64 {
        let Ok(entries) = std::fs::read_dir(&self.dir) else {
            return 0;
        };
        let mut files: Vec<(SystemTime, PathBuf, u64)> = entries
            .flatten()
            .filter_map(|e| {
                let m = e.metadata().ok().filter(|m| m.is_file())?;
                Some((m.modified().ok()?, e.path(), m.len()))
            })
            .collect();
        files.sort();
        let mut total: u64 = files.iter().map(|f| f.2).sum();
        for (_, path, bytes) in files {
            if total <= most {
                break;
            }
            if std::fs::remove_file(path).is_ok() {
                total -= bytes;
            }
        }
        total
    }

    fn path(&self, key: u64) -> PathBuf {
        self.dir.join(format!("{key:016x}.ogb"))
    }

    /// Deletes the stages no evaluation since [`DiskStore::new`] used.
    pub fn prune(&self) {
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
        let found = self.read(key);
        if found.is_none() {
            // Times work, never read by a tick.
            #[allow(clippy::disallowed_methods)]
            self.missed.insert(key, Instant::now());
        }
        found
    }

    fn fork(&self) -> Box<dyn Store + Send> {
        Box::new(self.clone())
    }

    fn put(&mut self, key: u64, outputs: &[Layer]) {
        self.used.lock().expect("the used stages").insert(key);
        let took = self.missed.remove(&key).map(|t| t.elapsed());
        if took.is_some_and(|t| t < self.slow) {
            return;
        }
        // No terrain stage places copies; a graph that does runs them each cook.
        if outputs.iter().any(|l| matches!(l, Layer::Instances(_))) {
            return;
        }
        let mut raw = Vec::new();
        write(&mut ByteWriter::new(&mut raw), outputs);
        self.keep(key, TYPE_HASH, raw);
    }
}

impl DiskStore {
    fn read(&self, key: u64) -> Option<Vec<Layer>> {
        self.find(key, TYPE_HASH, |raw| read(raw).ok())
    }

    /// The tile kept as `key`.
    pub fn tile(&self, key: u64) -> Option<wire::HeightmapResult> {
        self.find(key, TILE_HASH, unpack)
    }

    /// Keeps tile `t` as `key`.
    pub fn keep_tile(&self, key: u64, t: &wire::HeightmapResult) {
        self.keep(key, TILE_HASH, pack(t));
    }

    /// What `open` makes of the bytes kept as `key`, whole and this build's.
    fn find<T>(&self, key: u64, kind: u64, open: impl Fn(&[u8]) -> Option<T>) -> Option<T> {
        let path = self.path(key);
        let bytes = std::fs::read(&path).ok()?;
        let expect = Expect {
            type_hash: kind,
            stamp: Some(self.stamp),
        };
        let blob = og_blob::Blob::open(&bytes, "terrain stage", &expect).ok()?;
        let raw = blob.raw("layers").ok()?;
        if blob.raw("sum").ok()? != hash_bytes(raw).to_le_bytes() {
            return None;
        }
        let found = open(raw)?;
        self.used.lock().expect("the used stages").insert(key);
        // What [`DiskStore::trim`] reads: used now.
        #[allow(clippy::disallowed_methods)]
        let now = SystemTime::now();
        let _ = std::fs::File::options()
            .append(true)
            .open(&path)
            .and_then(|f| f.set_modified(now));
        Some(found)
    }

    fn keep(&self, key: u64, kind: u64, raw: Vec<u8>) {
        let mut blob = BlobWriter::new(kind, self.stamp);
        blob.raw("sum", hash_bytes(&raw).to_le_bytes(), 8);
        blob.raw("layers", raw, 16);
        let path = self.path(key);
        let tmp = path.with_extension(format!("{}.tmp", std::process::id()));
        // A cache: a failed write only costs the next run this work.
        let written = std::fs::create_dir_all(&self.dir)
            .and_then(|()| std::fs::write(&tmp, blob.finish()))
            .and_then(|()| std::fs::rename(&tmp, &path));
        if written.is_err() {
            let _ = std::fs::remove_file(&tmp);
        }
    }
}

/// A tile's bytes, deflated: its heights as the bits that differ from the
/// sample a row above, the four bytes of each apart (a smooth ground's high
/// bytes are mostly zero), then the rest of it.
fn pack(t: &wire::HeightmapResult) -> Vec<u8> {
    let (n, across) = (t.heights.len(), (t.columns + 2 * t.halo) as usize);
    let rest = wire::encode_value(&wire::HeightmapResult {
        heights: Vec::new(),
        ..t.clone()
    });
    let mut raw = vec![0; n * 4];
    for (i, v) in t.heights.iter().enumerate() {
        let above = i.checked_sub(across).map_or(0, |a| t.heights[a].to_bits());
        for (k, b) in (v.to_bits() ^ above).to_le_bytes().into_iter().enumerate() {
            raw[k * n + i] = b;
        }
    }
    raw.extend(rest);
    let mut out = (n as u64).to_le_bytes().to_vec();
    out.extend(miniz_oxide::deflate::compress_to_vec(&raw, 1));
    out
}

fn unpack(bytes: &[u8]) -> Option<wire::HeightmapResult> {
    let (n, packed) = bytes.split_first_chunk::<8>()?;
    let n = usize::try_from(u64::from_le_bytes(*n)).ok()?;
    let raw = miniz_oxide::inflate::decompress_to_vec_with_limit(packed, MAX_TILE).ok()?;
    let (planes, rest) = raw.split_at_checked(n.checked_mul(4)?)?;
    let mut t: wire::HeightmapResult = wire::decode(Some(rest), "a kept tile").ok()?;
    let across = (t.columns + 2 * t.halo) as usize;
    let mut bits = vec![0u32; n];
    for i in 0..n {
        let above = i.checked_sub(across).map_or(0, |a| bits[a]);
        bits[i] = above ^ u32::from_le_bytes([0, 1, 2, 3].map(|k| planes[k * n + i]));
    }
    t.heights = bits.into_iter().map(f32::from_bits).collect();
    Some(t)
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

#[cfg(test)]
mod tests {
    use super::DiskStore;
    use crate::TerrainTiles;
    use og_api::wire;
    use std::path::{Path, PathBuf};

    fn folder(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("og-stages-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        dir
    }

    fn files(dir: &Path) -> Vec<PathBuf> {
        let mut all: Vec<PathBuf> = std::fs::read_dir(dir)
            .map(|d| d.flatten().map(|e| e.path()).collect())
            .unwrap_or_default();
        all.sort();
        all
    }

    fn world() -> TerrainTiles {
        let desc = wire::TerrainDesc {
            columns: 17,
            rows: 17,
            noise: Some(wire::TerrainNoiseDesc::default()),
            stages: vec![wire::TerrainStage::Erosion(Default::default())],
            detail: Some(wire::TerrainDetailDesc {
                tiles_x: 2,
                tiles_z: 2,
                samples: 33,
                stages: vec![wire::TerrainDetailStage::Thermal(Default::default())],
                ..Default::default()
            }),
            ..Default::default()
        };
        TerrainTiles::new(desc, None, None, 3).unwrap()
    }

    /// A tile, its terrain's macro level read or made again.
    fn tile(store: &mut DiskStore) -> wire::HeightmapResult {
        world().tile_kept([1, 0], store).unwrap()
    }

    #[test]
    fn a_damaged_cache_gives_the_tile_a_missing_one_does() {
        let dir = folder("damage");
        let fresh = world().tile([1, 0]).unwrap();
        let mut store = DiskStore::new(dir.clone(), 7);
        let bits = |t: &wire::HeightmapResult| {
            let h: Vec<u32> = t.heights.iter().map(|v| v.to_bits()).collect();
            let rest = wire::HeightmapResult {
                heights: Vec::new(),
                ..t.clone()
            };
            (h, wire::encode_value(&rest))
        };
        assert_eq!(bits(&tile(&mut store)), bits(&fresh), "cold");
        let whole: Vec<Vec<u8>> = files(&dir)
            .iter()
            .map(|p| std::fs::read(p).unwrap())
            .collect();
        assert!(whole.len() > 2, "the macro stages and the tile are kept");
        assert_eq!(bits(&tile(&mut store)), bits(&fresh), "warm");
        type Harm = fn(&mut Vec<u8>);
        let harms: [(&str, Harm); 4] = [
            ("cut short", |b| b.truncate(b.len() / 2)),
            ("emptied", Vec::clear),
            ("one sample's bit turned", |b| {
                let at = b.len() - 64;
                b[at] ^= 1;
            }),
            ("not a stage", |b| b.fill(0x5a)),
        ];
        for (what, harm) in harms {
            for (path, bytes) in files(&dir).iter().zip(&whole) {
                let mut bytes = bytes.clone();
                harm(&mut bytes);
                std::fs::write(path, bytes).unwrap();
            }
            assert_eq!(bits(&tile(&mut store)), bits(&fresh), "{what}");
            let mended: Vec<Vec<u8>> = files(&dir)
                .iter()
                .map(|p| std::fs::read(p).unwrap())
                .collect();
            assert!(mended == whole, "{what}: written again");
        }
        // Another build's stages are not read, whatever they hold.
        let mut other = DiskStore::new(dir.clone(), 8);
        assert_eq!(bits(&tile(&mut other)), bits(&fresh), "another build");
        assert_ne!(std::fs::read(&files(&dir)[0]).unwrap(), whole[0]);
        // Nowhere to write.
        std::fs::remove_dir_all(&dir).unwrap();
        std::fs::write(&dir, "a file").unwrap();
        assert_eq!(bits(&tile(&mut store)), bits(&fresh), "no directory");
        std::fs::remove_file(&dir).unwrap();
    }

    #[test]
    fn trimming_drops_the_stages_unused_the_longest() {
        let dir = folder("trim");
        let mut store = DiskStore::new(dir.clone(), 7);
        tile(&mut store);
        let all = files(&dir);
        let old = std::time::SystemTime::UNIX_EPOCH + std::time::Duration::from_secs(1000);
        for p in &all[1..] {
            let f = std::fs::File::options().append(true).open(p).unwrap();
            f.set_modified(old).unwrap();
        }
        let kept = std::fs::metadata(&all[0]).unwrap().len();
        assert_eq!(store.trim(kept), kept);
        assert_eq!(files(&dir), all[..1]);
        assert_eq!(store.trim(0), 0);
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
