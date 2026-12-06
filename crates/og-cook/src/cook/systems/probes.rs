//! Baked reflection probes (`og bake probes`, `docs/design.md` §2.6): a
//! probe's capture, read back from the native renderer, written as an
//! environment map blob under the cook cache (`cooked/probes/<key>.ogb`)
//! and recorded in the manifest as an asset of kind `probe` with no source,
//! which the cook keeps while its file is there. The runtime loads it as
//! the environment map of the og.ReflectionProbe whose key it is
//! (`og_runtime`'s `probes.rs`: the probe's position, box and face size),
//! and draws the capture itself when there is none.
//!
//! The key includes the probe's room (what its capture draws, by value),
//! so a changed room is never served an old bake. Beside each blob,
//! `.og/cook/probes/<key>.ogb` records what the bake was taken of: the probe,
//! the commands that reached it, the model assets drawn in its room with
//! their cooked hashes, and the hash of the game's source when its code
//! built part of the room. [`status`] reads them back for `og doctor
//! --project`: a bake whose assets or code changed since is stale (the
//! runtime no longer samples it and draws the capture on first use).

use super::{COOKER, CookError, environment::environment_blob, hash_bytes, stamp};
use crate::format::{Area, BlobKind};
use crate::runtime::{MANIFEST, Manifest, ManifestAsset, ManifestOutput};
use og_blob::{Blob, BlobWriter, Expect};
use og_core::bytes::{ByteReader, ByteWriter};
use std::path::{Path, PathBuf};

const PROBE_RECORD_TYPE_HASH: u64 = 0x5072_6f62_6552_6531; // "ProbeRe1"

/// What a bake was taken of (`.og/cook/probes/<key>.ogb`).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ProbeRecord {
    /// The probe's position and box (world).
    pub position: [f32; 3],
    pub size: [f32; 3],
    /// Its room's content hash (`og_render::ProbeRoom::hash`, hex).
    pub room: String,
    /// The `og bake probes --commands` that reached it.
    pub commands: String,
    /// The model assets drawn in the room, with their cooked output hash.
    pub assets: Vec<(String, u64)>,
    /// The game source's hash, when the game's code built part of the room.
    pub code: Option<u64>,
}

impl ProbeRecord {
    pub fn to_bytes(&self) -> Vec<u8> {
        let mut payload = Vec::new();
        let mut w = ByteWriter::new(&mut payload);
        for c in self.position {
            w.f32(c);
        }
        for c in self.size {
            w.f32(c);
        }
        w.str(&self.room);
        w.str(&self.commands);
        w.length(self.assets.len());
        for (id, hash) in &self.assets {
            w.str(id);
            w.u64(*hash);
        }
        w.bool(self.code.is_some());
        if let Some(c) = self.code {
            w.u64(c);
        }
        let st = hash_bytes(&payload);
        let mut blob = BlobWriter::new(PROBE_RECORD_TYPE_HASH, st);
        blob.raw("data", payload, 16);
        blob.finish()
    }

    pub fn from_bytes(bytes: &[u8]) -> Result<ProbeRecord, String> {
        let expect = Expect {
            type_hash: PROBE_RECORD_TYPE_HASH,
            stamp: None,
        };
        let blob = Blob::open(bytes, "probe record", &expect).map_err(|e| e.to_string())?;
        let data = blob.raw("data").map_err(|e| e.to_string())?;
        let mut r = ByteReader::new(data, "probe record");
        let mut decode = || -> og_core::Result<ProbeRecord> {
            let position = [r.f32()?, r.f32()?, r.f32()?];
            let size = [r.f32()?, r.f32()?, r.f32()?];
            let room = r.string()?;
            let commands = r.string()?;
            let n = r.count(12)?;
            let mut assets = Vec::with_capacity(n);
            for _ in 0..n {
                assets.push((r.string()?, r.u64()?));
            }
            let code = if r.bool()? { Some(r.u64()?) } else { None };
            r.finish()?;
            Ok(ProbeRecord {
                position,
                size,
                room,
                commands,
                assets,
                code,
            })
        };
        decode().map_err(|e| e.to_string())
    }
}

/// The cook-only record of the bake `id` (`probes/<key>`).
pub fn record_path(root: &Path, id: &str) -> PathBuf {
    root.join(".og/cook").join(format!("{id}.ogb"))
}

/// The project's stale probe bakes, as (asset id, why): a bake without a
/// record (from before rooms were part of the key: never sampled), one of
/// whose assets changed or is gone, or whose room the game's code built
/// part of and `code` (the source's hash now) differs.
pub fn status(root: &Path, code: u64) -> Vec<(String, String)> {
    let cooked = root.join("cooked");
    let Ok(bytes) = std::fs::read(cooked.join(MANIFEST)) else {
        return Vec::new();
    };
    let Ok(manifest) = Manifest::from_bytes(&bytes) else {
        return Vec::new();
    };
    let hash_of = |id: &str| manifest.outputs().find(|o| o.id == id).map(|o| o.hash);
    let mut out = Vec::new();
    for a in manifest.assets.iter().filter(|a| a.kind == KIND) {
        let id = a.source.clone();
        let record = std::fs::read(record_path(root, &id))
            .map_err(|e| e.to_string())
            .and_then(|b| ProbeRecord::from_bytes(&b));
        let reason = match record {
            Err(_) => Some(format!(
                "{id} has no record of its room (baked before rooms keyed bakes): no probe samples it"
            )),
            Ok(r) => {
                let at = format!(
                    "the probe at ({}, {}, {})",
                    r.position[0], r.position[1], r.position[2]
                );
                r.assets
                    .iter()
                    .find_map(|(asset, h)| match hash_of(asset) {
                        None => Some(format!("{id} ({at}): {asset} is no longer cooked")),
                        Some(now) if now != *h => {
                            Some(format!("{id} ({at}): {asset} changed since its bake"))
                        }
                        _ => None,
                    })
                    .or_else(|| {
                        r.code.filter(|&c| c != code).map(|_| {
                            format!("{id} ({at}): the game's code, which builds part of its room, changed since its bake")
                        })
                    })
            }
        };
        out.extend(reason.map(|r| (id, r)));
    }
    out
}

/// The manifest kind of a baked probe.
pub const KIND: &str = "probe";

/// Writes the capture of the probe whose asset id is `id`
/// (`probes/<16 hex digits>`): `levels` are its prefiltered levels of
/// face size `size` (`og_render_data::bake::PrefilteredCube`'s layout), made an
/// environment map as given (irradiance projected from level 0). Returns
/// the file written.
pub fn write_probe(
    root: &Path,
    id: &str,
    size: u32,
    levels: &[Vec<f32>],
    record: &ProbeRecord,
) -> Result<PathBuf, CookError> {
    let key = id
        .strip_prefix("probes/")
        .filter(|k| k.len() == 16 && k.bytes().all(|b| b.is_ascii_hexdigit()))
        .ok_or_else(|| CookError(format!("'{id}' is not a probe id (probes/<16 hex digits>)")))?;
    let map = og_render_data::bake::from_prefiltered(
        &og_render_data::bake::PrefilteredCube { size, levels },
        &og_render_data::bake::BakeDesc {
            size,
            ..Default::default()
        },
    )
    .map_err(|e| CookError(format!("{id}: {e}")))?;
    let st = stamp(&[Area::Lighting], &[b"probe", key.as_bytes()]);
    let (blob, _, _) = environment_blob(&map, (size, size), 1.0, 0.0, 0, st, None);
    let cooked = root.join("cooked");
    let file = format!("probes/{key}.ogb");
    let path = cooked.join(&file);
    std::fs::create_dir_all(path.parent().expect("under cooked/"))
        .map_err(|e| CookError(format!("{}: {e}", path.display())))?;
    std::fs::write(&path, &blob).map_err(|e| CookError(format!("{}: {e}", path.display())))?;
    let record_file = record_path(root, id);
    if let Some(parent) = record_file.parent() {
        std::fs::create_dir_all(parent)
            .map_err(|e| CookError(format!("{}: {e}", parent.display())))?;
    }
    std::fs::write(&record_file, record.to_bytes())
        .map_err(|e| CookError(format!("{}: {e}", record_file.display())))?;
    let manifest_path = cooked.join(MANIFEST);
    let mut manifest = match std::fs::read(&manifest_path) {
        Ok(b) => Manifest::from_bytes(&b)
            .map_err(|e| CookError(format!("{}: {e}", manifest_path.display())))?,
        Err(_) => Manifest {
            cooker: COOKER.to_string(),
            profile: if matches!(
                super::super::source_project::Project::open(root)
                    .map_err(|e| CookError(e.to_string()))?
                    .input
                    .create
                    .and_then(|c| c.form),
                Some(super::super::source_schemas::project::Form::TwoD)
            ) {
                crate::look::Profile::TwoD
            } else {
                crate::look::Profile::ThreeD
            },
            ..Default::default()
        },
    };
    manifest.assets.retain(|a| a.source != id);
    manifest.assets.push(ManifestAsset {
        source: id.to_string(),
        kind: KIND.to_string(),
        source_hash: 0,
        source_bytes: 0,
        modules: Vec::new(),
        dependencies: Vec::new(),
        outputs: vec![ManifestOutput {
            id: id.to_string(),
            ty: crate::format::EnvironmentMap::NAME.to_string(),
            file,
            stamp: st,
            hash: hash_bytes(&blob),
            integrity: super::integrity(&blob),
            bytes: blob.len() as u64,
            group: None,
            flags: 0,
        }],
    });
    manifest.assets.sort_by(|a, b| a.source.cmp(&b.source));
    std::fs::write(&manifest_path, manifest.to_bytes())
        .map_err(|e| CookError(format!("{}: {e}", manifest_path.display())))?;
    Ok(path)
}
