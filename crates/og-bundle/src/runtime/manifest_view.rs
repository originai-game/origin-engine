//! Zero-copy runtime views over `cooked/bundle.ogb` (`BundleManifestView`)
//! and `cooked/stream/<group>.ogb` (`StreamPackView`), eliminating full
//! `BTreeMap<String>` expansion and secondary file copies at startup.

use super::*;
use std::borrow::Cow;
use std::collections::{BTreeMap, BTreeSet};

/// Zero-copy view borrowing directly from an aligned `bundle.ogb` slice.
pub struct BundleManifestView<'a> {
    blob: Blob<'a>,
    meta: format::BundleManifestMeta,
    assets: Cow<'a, [format::ManifestAssetRow]>,
    outputs: Cow<'a, [format::ManifestOutputRow]>,
    refs: Cow<'a, [format::ManifestRefRow]>,
    stats: Cow<'a, [format::ManifestStatRow]>,
    streams: Cow<'a, [format::ManifestStreamRow]>,
    str_refs: Cow<'a, [og_blob::StrRef]>,
}

impl<'a> BundleManifestView<'a> {
    /// Opens a `bundle.ogb` slice in place with zero string allocations.
    pub fn open(bytes: &'a [u8]) -> Result<Self, LoadError> {
        let bad = |r: String| LoadError::Manifest(r);
        let expect = Expect {
            type_hash: format::BundleManifest::type_hash(),
            stamp: None,
        };
        let blob = Blob::open(bytes, MANIFEST, &expect).map_err(|e| bad(e.to_string()))?;
        let metas = blob
            .table::<format::BundleManifestMeta>("meta", format::META_HASH)
            .map_err(|e| bad(e.to_string()))?;
        let meta = *metas
            .first()
            .ok_or_else(|| bad("meta section is empty".into()))?;
        let assets = blob
            .table::<format::ManifestAssetRow>("assets", format::ASSET_HASH)
            .map_err(|e| bad(e.to_string()))?;
        let outputs = blob
            .table::<format::ManifestOutputRow>("outputs", format::OUTPUT_HASH)
            .map_err(|e| bad(e.to_string()))?;
        let refs = blob
            .table::<format::ManifestRefRow>("refs", format::REF_HASH)
            .map_err(|e| bad(e.to_string()))?;
        let stats = blob
            .table::<format::ManifestStatRow>("stats", format::STAT_HASH)
            .map_err(|e| bad(e.to_string()))?;
        let streams = blob
            .table::<format::ManifestStreamRow>("streams", format::STREAM_HASH)
            .map_err(|e| bad(e.to_string()))?;
        let str_refs = blob
            .table::<og_blob::StrRef>("str_refs", format::STR_REF_HASH)
            .map_err(|e| bad(e.to_string()))?;
        Ok(Self {
            blob,
            meta,
            assets,
            outputs,
            refs,
            stats,
            streams,
            str_refs,
        })
    }

    #[inline]
    pub fn meta(&self) -> &format::BundleManifestMeta {
        &self.meta
    }

    #[inline]
    pub fn assets(&self) -> &[format::ManifestAssetRow] {
        self.assets.as_ref()
    }

    #[inline]
    pub fn outputs(&self) -> &[format::ManifestOutputRow] {
        self.outputs.as_ref()
    }

    #[inline]
    pub fn refs(&self) -> &[format::ManifestRefRow] {
        self.refs.as_ref()
    }

    #[inline]
    pub fn stats(&self) -> &[format::ManifestStatRow] {
        self.stats.as_ref()
    }

    #[inline]
    pub fn streams(&self) -> &[format::ManifestStreamRow] {
        self.streams.as_ref()
    }

    #[inline]
    pub fn str_ref(&self, r: og_blob::StrRef) -> Result<&'a str, LoadError> {
        self.blob
            .str_ref(r)
            .map_err(|e| LoadError::Manifest(e.to_string()))
    }

    #[inline]
    pub fn opt_str_ref(&self, r: og_blob::OptStrRef) -> Result<Option<&'a str>, LoadError> {
        self.blob
            .opt_str_ref(r)
            .map_err(|e| LoadError::Manifest(e.to_string()))
    }

    /// Output ID string of row `index` with zero allocation.
    pub fn output_id(&self, index: usize) -> Option<&'a str> {
        let row = self.outputs.get(index)?;
        self.blob.str_ref(row.id).ok()
    }

    /// Output file path string of row `index` with zero allocation.
    pub fn output_file(&self, index: usize) -> Option<&'a str> {
        let row = self.outputs.get(index)?;
        self.blob.str_ref(row.file).ok()
    }

    /// Output type string of row `index` with zero allocation.
    pub fn output_ty(&self, index: usize) -> Option<&'a str> {
        let row = self.outputs.get(index)?;
        self.blob.str_ref(row.ty).ok()
    }

    /// Looks up an output index by canonical ID (strips optional `assets/`).
    pub fn find_output(&self, id: &str) -> Option<(usize, &format::ManifestOutputRow)> {
        let id = asset_id(id);
        let slice = self.outputs.as_ref();
        // Fast path: if outputs are sorted by ID, binary search in O(log N).
        if let Ok(idx) = slice.binary_search_by(|row| {
            let rid = self.blob.str_ref(row.id).unwrap_or("");
            rid.cmp(id)
        }) {
            return Some((idx, &slice[idx]));
        }
        // Fallback when outputs are grouped by source asset order.
        for (idx, row) in slice.iter().enumerate() {
            if self.blob.str_ref(row.id).ok() == Some(id) {
                return Some((idx, row));
            }
        }
        None
    }

    /// Returns the sorted slice of outgoing `ManifestRefRow` edges for `from_output`
    /// in O(log E) time with zero allocations.
    pub fn refs_from(&self, from_output: u32) -> &[format::ManifestRefRow] {
        let refs = self.refs.as_ref();
        let start = refs.partition_point(|r| r.from_output < from_output);
        let end = refs[start..].partition_point(|r| r.from_output == from_output) + start;
        &refs[start..end]
    }

    /// Returns the `ManifestStatRow` for `output_index` in O(log N) time.
    pub fn stat_for(&self, output_index: u32) -> Option<&format::ManifestStatRow> {
        let stats = self.stats.as_ref();
        let idx = stats.partition_point(|s| s.output_index < output_index);
        stats.get(idx).filter(|s| s.output_index == output_index)
    }

    /// Computes the transitive closure of reachable output indices from `root_ids`
    /// purely from `refs` and `streams` with **zero file I/O and zero blob decoding**.
    /// Retains every edge kind (including `#impostor*`, `#proxy`, `_geom/*`,
    /// `og.TerrainChunk`, `og.WorldSemantics`).
    pub fn reachable_outputs_zero_decode(&self, root_ids: &[&str]) -> BTreeSet<usize> {
        let outputs = self.outputs.as_ref();
        let mut id_to_idx: BTreeMap<&'a str, usize> = BTreeMap::new();
        for (i, row) in outputs.iter().enumerate() {
            if let Ok(id) = self.blob.str_ref(row.id) {
                id_to_idx.insert(id, i);
            }
        }

        let mut reachable = BTreeSet::new();
        let mut queue: Vec<usize> = Vec::new();
        let enqueue = |idx: usize, seen: &mut BTreeSet<usize>, q: &mut Vec<usize>| {
            if idx < outputs.len() && seen.insert(idx) {
                q.push(idx);
            }
        };

        for &root in root_ids {
            if let Some(&idx) = id_to_idx.get(asset_id(root)) {
                enqueue(idx, &mut reachable, &mut queue);
            }
        }

        loop {
            while let Some(idx) = queue.pop() {
                for edge in self.refs_from(idx as u32) {
                    enqueue(edge.to_output as usize, &mut reachable, &mut queue);
                }
            }
            let before = reachable.len();
            // Stream group closure: if a group's scene or any member is reachable,
            // retain the scene, all listed assets, and every output assigned to that group.
            for st in self.streams.as_ref() {
                let scene_id = self.blob.str_ref(st.scene).unwrap_or("");
                let group_name = self.blob.str_ref(st.name).unwrap_or("");
                let st_assets = self
                    .blob
                    .slice_of("str_refs", self.str_refs.as_ref(), st.assets)
                    .unwrap_or(&[]);
                let scene_hit = id_to_idx
                    .get(scene_id)
                    .is_some_and(|i| reachable.contains(i));
                let member_hit = st_assets.iter().any(|&r| {
                    self.blob
                        .str_ref(r)
                        .ok()
                        .and_then(|id| id_to_idx.get(id))
                        .is_some_and(|i| reachable.contains(i))
                });
                if scene_hit || member_hit {
                    if let Some(&si) = id_to_idx.get(scene_id) {
                        enqueue(si, &mut reachable, &mut queue);
                    }
                    for &r in st_assets {
                        if let Ok(aid) = self.blob.str_ref(r)
                            && let Some(&ai) = id_to_idx.get(aid)
                        {
                            enqueue(ai, &mut reachable, &mut queue);
                        }
                    }
                    for (oi, o) in outputs.iter().enumerate() {
                        if self.blob.opt_str_ref(o.group).ok().flatten() == Some(group_name) {
                            enqueue(oi, &mut reachable, &mut queue);
                        }
                    }
                }
            }
            if reachable.len() == before {
                break;
            }
        }
        reachable
    }
}

/// Zero-copy view over a streaming group pack (`cooked/stream/<group>.ogb`).
/// Borrows file slices directly out of the pack buffer without cloning.
pub struct StreamPackView<'a> {
    files: Cow<'a, [format::StreamFileRow]>,
    names: &'a [u8],
    data: &'a [u8],
}

impl<'a> StreamPackView<'a> {
    pub fn open(bytes: &'a [u8]) -> Result<Self, LoadError> {
        let expect = Expect {
            type_hash: format::StreamPack::type_hash(),
            stamp: None,
        };
        let blob = Blob::open(bytes, "stream pack", &expect)?;
        let files = blob
            .table::<format::StreamFileRow>("files", format::row_hash::<format::StreamFileRow>())?;
        let names = blob.raw("names")?;
        let data = blob.raw("data")?;
        Ok(Self { files, names, data })
    }

    pub fn len(&self) -> usize {
        self.files.len()
    }

    pub fn is_empty(&self) -> bool {
        self.files.is_empty()
    }

    /// Borrows `(cooked_rel_path, raw_bytes)` for every file in the pack with zero copy.
    pub fn iter(&self) -> impl Iterator<Item = Result<(&'a str, &'a [u8]), LoadError>> + '_ {
        self.files.iter().map(move |f| {
            let name = self
                .names
                .get(f.name_at as usize..(f.name_at + f.name_len) as usize)
                .and_then(|b| std::str::from_utf8(b).ok())
                .ok_or_else(|| LoadError::Invalid {
                    path: "stream pack".into(),
                    reason: "a file's name is out of range".into(),
                })?;
            let bytes = self
                .data
                .get(f.data_at as usize..f.data_at as usize + f.data_len as usize)
                .ok_or_else(|| LoadError::Invalid {
                    path: "stream pack".into(),
                    reason: "a file's bytes are out of range".into(),
                })?;
            Ok((name, bytes))
        })
    }

    /// Looks up one file's borrowed slice by cooked path.
    pub fn get(&self, path: &str) -> Option<&'a [u8]> {
        for f in self.files.iter() {
            let name = self
                .names
                .get(f.name_at as usize..(f.name_at + f.name_len) as usize)
                .and_then(|b| std::str::from_utf8(b).ok());
            if name == Some(path) {
                return self
                    .data
                    .get(f.data_at as usize..f.data_at as usize + f.data_len as usize);
            }
        }
        None
    }
}
