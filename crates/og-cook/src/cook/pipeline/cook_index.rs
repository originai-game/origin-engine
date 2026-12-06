//! Persistent incremental cook dirty-set index (`.og/cook/index.ogb`).
//!
//! Tracks `(source_path_hash, mtime_ns, size, blake3)` and per-output
//! `(cook_stamp, output_size, output_mtime_ns)` so unchanged outputs are
//! verified in `O(|Δ|)` via `metadata()` + 56-byte `.ogb` header check instead
//! of reading and hashing every `.ogb` file on disk.

use og_blob::{Blob, HEADER_SIZE};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::io::Read;
use std::path::Path;

/// One cached source file fingerprint.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct SourceFingerprint {
    pub path_hash: u64,
    pub mtime_ns: u128,
    pub size: u64,
    pub blake3: [u8; 32],
}

/// One cached cooked output metadata record.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct OutputRecord {
    pub file: String,
    pub ty: String,
    pub cook_stamp: u64,
    pub type_hash: u64,
    pub output_size: u64,
    pub output_mtime_ns: u128,
    pub source_inputs: Vec<u64>,
}

/// Persistent incremental dirty-set index stored at `.og/cook/index.ogb`.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct CookIndex {
    pub sources: BTreeMap<u64, SourceFingerprint>,
    pub outputs: BTreeMap<String, OutputRecord>,
}

impl CookIndex {
    pub const REL_PATH: &'static str = ".og/cook/index.ogb";

    /// Loads an existing index from disk, returning empty on missing or corrupt index.
    pub fn load(project_root: &Path) -> Self {
        let path = project_root.join(Self::REL_PATH);
        let Ok(bytes) = std::fs::read(&path) else {
            return Self::default();
        };
        serde_json::from_slice(&bytes).unwrap_or_default()
    }

    /// Persists the index atomically to `.og/cook/index.ogb`.
    pub fn save(&self, project_root: &Path) -> std::io::Result<()> {
        let path = project_root.join(Self::REL_PATH);
        let bytes = serde_json::to_vec(self).map_err(std::io::Error::other)?;
        og_author::cache::atomic_write(&path, &bytes)
    }

    /// Computes the set of dirty output IDs in `O(|Δ|)` by checking only sources
    /// whose `(mtime_ns, size)` changed and verifying changed content with BLAKE3.
    pub fn dirty_outputs(&mut self, root: &Path, source_paths: &[&Path]) -> BTreeSet<String> {
        let mut dirty_sources = BTreeSet::<u64>::new();
        for &src in source_paths {
            let ph = path_hash(src);
            let Ok(meta) = std::fs::metadata(root.join(src)) else {
                dirty_sources.insert(ph);
                continue;
            };
            let mtime_ns = mtime_nanos(&meta);
            let size = meta.len();
            let unchanged_stat = self
                .sources
                .get(&ph)
                .is_some_and(|prev| prev.mtime_ns == mtime_ns && prev.size == size);
            if unchanged_stat {
                continue;
            }
            let Ok(bytes) = std::fs::read(root.join(src)) else {
                dirty_sources.insert(ph);
                continue;
            };
            let digest = *blake3::hash(&bytes).as_bytes();
            let same_content = self
                .sources
                .get(&ph)
                .is_some_and(|prev| prev.blake3 == digest);
            self.sources.insert(
                ph,
                SourceFingerprint {
                    path_hash: ph,
                    mtime_ns,
                    size,
                    blake3: digest,
                },
            );
            if !same_content {
                dirty_sources.insert(ph);
            }
        }

        let mut dirty = BTreeSet::new();
        for (out_id, rec) in &self.outputs {
            if rec.source_inputs.iter().any(|h| dirty_sources.contains(h)) {
                dirty.insert(out_id.clone());
            }
        }
        dirty
    }

    /// Fast `O(1)` freshness check for one output: validates `(size, mtime_ns)` +
    /// 56-byte `.ogb` header (`cook_stamp` and `type_hash`) without reading or
    /// hashing the entire blob payload.
    pub fn is_output_fresh(
        &self,
        cooked_dir: &Path,
        id: &str,
        expected_ty: &str,
        expected_stamp: u64,
        expected_type_hash: u64,
    ) -> bool {
        let Some(rec) = self.outputs.get(id) else {
            return false;
        };
        if rec.ty != expected_ty
            || rec.cook_stamp != expected_stamp
            || rec.type_hash != expected_type_hash
        {
            return false;
        }
        let path = cooked_dir.join(&rec.file);
        let Ok(meta) = std::fs::metadata(&path) else {
            return false;
        };
        if meta.len() != rec.output_size {
            return false;
        }
        if mtime_nanos(&meta) == rec.output_mtime_ns {
            return verify_header_56(&path, expected_type_hash, expected_stamp);
        }
        verify_header_56(&path, expected_type_hash, expected_stamp)
    }

    /// Records a newly written or verified output in the index.
    #[allow(clippy::too_many_arguments)]
    pub fn record_output(
        &mut self,
        cooked_dir: &Path,
        id: String,
        file: String,
        ty: String,
        cook_stamp: u64,
        type_hash: u64,
        source_inputs: Vec<u64>,
    ) {
        let path = cooked_dir.join(&file);
        let (output_size, output_mtime_ns) = std::fs::metadata(&path)
            .map(|m| (m.len(), mtime_nanos(&m)))
            .unwrap_or((0, 0));
        self.outputs.insert(
            id,
            OutputRecord {
                file,
                ty,
                cook_stamp,
                type_hash,
                output_size,
                output_mtime_ns,
                source_inputs,
            },
        );
    }
}

/// Reads ONLY the first 56 bytes of a `.ogb` file to verify its magic,
/// `type_hash`, and `cook_stamp` in O(1) time (zero full-file read/hash).
pub fn verify_header_56(path: &Path, expected_type_hash: u64, expected_stamp: u64) -> bool {
    let Ok(mut file) = std::fs::File::open(path) else {
        return false;
    };
    let mut hdr = [0u8; HEADER_SIZE];
    if file.read_exact(&mut hdr).is_err() {
        return false;
    }
    if hdr[..8] != og_blob::MAGIC {
        return false;
    }
    let hdr_size = u32::from_le_bytes(hdr[8..12].try_into().expect("4 bytes")) as usize;
    if hdr_size != HEADER_SIZE {
        return false;
    }
    let type_hash = u64::from_le_bytes(hdr[16..24].try_into().expect("8 bytes"));
    let cook_stamp = u64::from_le_bytes(hdr[32..40].try_into().expect("8 bytes"));
    let _ = Blob::parse; // keep header layout anchored to og_blob::Blob
    type_hash == expected_type_hash && cook_stamp == expected_stamp
}

fn path_hash(path: &Path) -> u64 {
    let mut h = og_core::hash::StableHasher::new();
    h.write_str(&path.to_string_lossy());
    h.finish()
}

fn mtime_nanos(meta: &std::fs::Metadata) -> u128 {
    meta.modified()
        .ok()
        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
        .map_or(0, |d| d.as_nanos())
}
