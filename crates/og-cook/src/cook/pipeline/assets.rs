//! Cook-only metadata and reference graph. Never part of a shipped bundle.
use super::{CookError, Source, audio, each};
use crate::runtime::{Bundle, Manifest, ManifestOutput, asset_id};
use og_blob::{Blob, BlobWriter, Expect};
use og_core::bytes::{ByteReader, ByteWriter};
use og_core::hash::hash_bytes;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

mod refs;

pub const SIDECAR: &str = ".og/cook/assets.ogb";
pub const PUBLISH_MANIFEST: &str = ".og/cook/publish-manifest.ogb";

const ASSETS_TYPE_HASH: u64 = 0x5061_7373_6574_7331; // "Passets1"

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Asset {
    pub id: String,
    pub source: String,
    pub kind: String,
    pub file: String,
    pub group: Option<String>,
    pub bytes: u64,
    pub hash: String,
    pub perceptual: Option<u64>,
    pub refs: BTreeSet<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ComputedLoad {
    pub source: String,
    pub line: usize,
    pub prefix: String,
    pub reason: String,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Index {
    pub assets: Vec<Asset>,
    pub roots: BTreeSet<String>,
    pub users: BTreeMap<String, BTreeSet<String>>,
    pub computed: Vec<ComputedLoad>,
}

/// Local transport to the web exporter. `input` holds the SHA-384 integrity of
/// the `cooked/bundle.ogb` bytes this plan was built from; `manifest` names the
/// pruned binary manifest file (`.og/cook/publish-manifest.ogb`). Neither this
/// file nor the index is shipped.
#[derive(Debug, Serialize, Deserialize)]
pub struct PublishPlan {
    pub input: String,
    pub manifest: String,
    pub removed_files: BTreeSet<String>,
    pub omitted: Vec<Omitted>,
    pub computed: Vec<ComputedLoad>,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct Omitted {
    pub id: String,
    pub file: String,
    pub bytes: u64,
}

impl Index {
    pub fn read(root: &Path) -> Result<Self, String> {
        let path = root.join(SIDECAR);
        let bytes = std::fs::read(&path).map_err(|e| {
            format!(
                "{}: {e}; retry the command to refresh cooked metadata",
                path.display()
            )
        })?;
        Self::from_bytes(&bytes).map_err(|e| format!("{}: {e}", path.display()))
    }

    pub fn from_bytes(bytes: &[u8]) -> Result<Self, String> {
        let expect = Expect {
            type_hash: ASSETS_TYPE_HASH,
            stamp: None,
        };
        let blob = Blob::open(bytes, SIDECAR, &expect).map_err(|e| e.to_string())?;
        let data = blob.raw("data").map_err(|e| e.to_string())?;
        let mut r = ByteReader::new(data, "cook asset index");
        let mut decode = || -> og_core::Result<Self> {
            let read_set = |r: &mut ByteReader<'_>| -> og_core::Result<BTreeSet<String>> {
                let n = r.count(4)?;
                let mut out = BTreeSet::new();
                for _ in 0..n {
                    out.insert(r.string()?);
                }
                Ok(out)
            };
            let roots = read_set(&mut r)?;
            let n_assets = r.count(34)?;
            let mut assets = Vec::with_capacity(n_assets);
            for _ in 0..n_assets {
                let id = r.string()?;
                let source = r.string()?;
                let kind = r.string()?;
                let file = r.string()?;
                let hash = r.string()?;
                let bytes = r.u64()?;
                let group = if r.bool()? { Some(r.string()?) } else { None };
                let perceptual = if r.bool()? { Some(r.u64()?) } else { None };
                let refs = read_set(&mut r)?;
                assets.push(Asset {
                    id,
                    source,
                    kind,
                    file,
                    group,
                    bytes,
                    hash,
                    perceptual,
                    refs,
                });
            }
            let n_users = r.count(8)?;
            let mut users = BTreeMap::new();
            for _ in 0..n_users {
                let source = r.string()?;
                let refs = read_set(&mut r)?;
                users.insert(source, refs);
            }
            let n_computed = r.count(16)?;
            let mut computed = Vec::with_capacity(n_computed);
            for _ in 0..n_computed {
                computed.push(ComputedLoad {
                    source: r.string()?,
                    line: r.u32()? as usize,
                    prefix: r.string()?,
                    reason: r.string()?,
                });
            }
            r.finish()?;
            Ok(Self {
                assets,
                roots,
                users,
                computed,
            })
        };
        decode().map_err(|e| e.to_string())
    }

    pub fn to_bytes(&self) -> Vec<u8> {
        let mut payload = Vec::new();
        let mut w = ByteWriter::new(&mut payload);
        let write_set = |w: &mut ByteWriter<'_>, set: &BTreeSet<String>| {
            w.length(set.len());
            for s in set {
                w.str(s);
            }
        };
        write_set(&mut w, &self.roots);
        w.length(self.assets.len());
        for a in &self.assets {
            w.str(&a.id);
            w.str(&a.source);
            w.str(&a.kind);
            w.str(&a.file);
            w.str(&a.hash);
            w.u64(a.bytes);
            w.bool(a.group.is_some());
            if let Some(group) = &a.group {
                w.str(group);
            }
            w.bool(a.perceptual.is_some());
            if let Some(p) = a.perceptual {
                w.u64(p);
            }
            write_set(&mut w, &a.refs);
        }
        w.length(self.users.len());
        for (source, refs) in &self.users {
            w.str(source);
            write_set(&mut w, refs);
        }
        w.length(self.computed.len());
        for c in &self.computed {
            w.str(&c.source);
            w.u32(c.line as u32);
            w.str(&c.prefix);
            w.str(&c.reason);
        }
        let stamp = hash_bytes(&payload);
        let mut blob = BlobWriter::new(ASSETS_TYPE_HASH, stamp);
        blob.raw("data", payload, 16);
        blob.finish()
    }

    pub fn write(&self, root: &Path) -> Result<(), CookError> {
        let bytes = self.to_bytes();
        let path = root.join(SIDECAR);
        if std::fs::read(&path).ok().as_deref() != Some(bytes.as_slice()) {
            if let Some(parent) = path.parent() {
                std::fs::create_dir_all(parent)
                    .map_err(|e| CookError(format!("{}: {e}", parent.display())))?;
            }
            std::fs::write(&path, bytes)
                .map_err(|e| CookError(format!("{}: {e}", path.display())))?;
        }
        Ok(())
    }

    pub fn reachable(&self) -> BTreeSet<String> {
        let rows: BTreeMap<_, _> = self.assets.iter().map(|a| (a.id.as_str(), a)).collect();
        let mut seen = BTreeSet::new();
        let mut todo: Vec<_> = self.roots.iter().cloned().collect();
        while let Some(id) = todo.pop() {
            if seen.insert(id.clone())
                && let Some(a) = rows.get(id.as_str())
            {
                todo.extend(a.refs.iter().cloned());
            }
        }
        seen
    }

    /// Explicit font loads must be synchronous on both hosts. Pack-index
    /// edges describe i18n's optional coverage, not an explicit load; leave
    /// those faces lazy unless another path reaches them. Computed paths
    /// and escaped loaders already contribute conservative roots.
    pub(crate) fn font_preloads(&self) -> Vec<String> {
        let mut graph = self.clone();
        for asset in &mut graph.assets {
            if matches!(asset.kind.as_str(), "fontpack" | "uipack") {
                // A style's fonts belong to the active style, not every
                // style reachable from this entry. Explicit font loads
                // remain roots and therefore synchronous.
                asset
                    .refs
                    .retain(|id| !self.assets.iter().any(|a| a.id == *id && a.kind == "font"));
            }
        }
        let explicit = graph.reachable();
        self.assets
            .iter()
            .filter(|a| {
                a.kind == "font"
                    && a.group.is_none()
                    && a.file.ends_with(crate::runtime::FONT_PACK_FACE)
                    && explicit.contains(&a.id)
            })
            .map(|a| a.file.clone())
            .collect()
    }

    pub fn publish_manifest(&self, manifest: &Manifest) -> (PublishPlan, Manifest) {
        let mut graph = self.clone();
        let reachable = loop {
            let reachable = graph.reachable();
            let before = graph.roots.len();
            // Packs remain byte-identical. Retain every member and its
            // dependencies when any member or its declaring scene is needed.
            for group in &manifest.streams {
                if reachable.contains(&group.scene)
                    || group.assets.iter().any(|id| reachable.contains(id))
                {
                    graph.roots.insert(group.scene.clone());
                    graph.roots.extend(group.assets.iter().cloned());
                    graph.roots.extend(
                        self.assets
                            .iter()
                            .filter(|a| a.group.as_ref() == Some(&group.name))
                            .map(|a| a.id.clone()),
                    );
                }
            }
            if graph.roots.len() == before {
                break reachable;
            }
        };
        let mut kept = manifest.clone();
        let mut omitted = Vec::new();
        for asset in &mut kept.assets {
            asset.outputs.retain(|output| {
                if reachable.contains(&output.id) {
                    true
                } else {
                    omitted.push(Omitted {
                        id: output.id.clone(),
                        file: output.file.clone(),
                        bytes: output.bytes,
                    });
                    false
                }
            });
        }
        kept.assets.retain(|asset| !asset.outputs.is_empty());
        kept.streams.retain(|group| {
            reachable.contains(&group.scene) || group.assets.iter().any(|id| reachable.contains(id))
        });
        let files = |m: &Manifest| -> BTreeSet<String> {
            m.outputs()
                .map(|o| o.file.clone())
                .chain(m.streams.iter().map(|g| g.file.clone()))
                .collect()
        };
        let kept_files = files(&kept);
        kept.preload.retain(|file| kept_files.contains(file));
        let removed_files = files(manifest).difference(&files(&kept)).cloned().collect();
        omitted.sort_by(|a, b| a.id.cmp(&b.id));
        let plan = PublishPlan {
            input: super::integrity(&manifest.to_bytes()),
            manifest: PUBLISH_MANIFEST.to_string(),
            removed_files,
            omitted,
            computed: self.computed.clone(),
        };
        (plan, kept)
    }

    pub fn publish_plan(&self, manifest: &Manifest) -> PublishPlan {
        self.publish_manifest(manifest).0
    }

    /// Populates `manifest.refs` (`ManifestRefRow` sorted table) from this
    /// asset graph so `publish_manifest_zero_decode` and `BundleManifestView`
    /// traverse all primary and derived sub-asset edges (`#impostor*`, `#proxy`,
    /// `_geom/*`, `TerrainChunk`, `WorldSemantics`) with zero blob decoding.
    pub fn populate_manifest_refs(&self, manifest: &mut Manifest) {
        let mut id_to_idx: BTreeMap<&str, u32> = BTreeMap::new();
        for (i, o) in manifest.outputs().enumerate() {
            id_to_idx.insert(o.id.as_str(), i as u32);
        }
        let mut rows = Vec::new();
        for asset in &self.assets {
            let Some(&from_idx) = id_to_idx.get(asset.id.as_str()) else {
                continue;
            };
            for target_id in &asset.refs {
                if let Some(&to_idx) = id_to_idx.get(target_id.as_str()) {
                    rows.push(crate::format::ManifestRefRow {
                        from_output: from_idx,
                        to_output: to_idx,
                        kind: classify_ref_kind(target_id),
                        _pad: 0,
                    });
                }
            }
        }
        rows.sort();
        rows.dedup();
        manifest.refs = rows;
    }

    /// Zero-decode publish pruning: reads ONLY `bundle.ogb` via
    /// [`crate::runtime::BundleManifestView`] (0 disk reads of model/texture/terrain
    /// blobs, 0 blob decodes) and retains every reachable output across all
    /// `ref_kind::*` edges including `#impostor*`, `#proxy`, `_geom/*`,
    /// `TerrainChunk`, and `WorldSemantics`.
    pub fn publish_manifest_zero_decode(
        manifest_bytes: &[u8],
        roots: &[&str],
    ) -> Result<(PublishPlan, Manifest), CookError> {
        let view = crate::runtime::BundleManifestView::open(manifest_bytes)
            .map_err(|e| CookError(e.to_string()))?;
        let reachable_idx = view.reachable_outputs_zero_decode(roots);
        let reachable_ids: BTreeSet<String> = reachable_idx
            .iter()
            .filter_map(|&i| view.output_id(i).map(str::to_owned))
            .collect();
        let manifest =
            Manifest::from_bytes(manifest_bytes).map_err(|e| CookError(e.to_string()))?;
        let mut kept = manifest.clone();
        let mut omitted = Vec::new();
        for asset in &mut kept.assets {
            asset.outputs.retain(|output| {
                if reachable_ids.contains(&output.id) {
                    true
                } else {
                    omitted.push(Omitted {
                        id: output.id.clone(),
                        file: output.file.clone(),
                        bytes: output.bytes,
                    });
                    false
                }
            });
        }
        kept.assets.retain(|asset| !asset.outputs.is_empty());
        kept.streams.retain(|group| {
            reachable_ids.contains(&group.scene)
                || group.assets.iter().any(|id| reachable_ids.contains(id))
        });
        // Remap retained `refs` and `stats` indices to the pruned output table.
        let mut old_to_new: BTreeMap<u32, u32> = BTreeMap::new();
        let mut old_ids: BTreeMap<&str, u32> = BTreeMap::new();
        for (i, o) in manifest.outputs().enumerate() {
            old_ids.insert(o.id.as_str(), i as u32);
        }
        for (new_i, o) in kept.outputs().enumerate() {
            if let Some(&old_i) = old_ids.get(o.id.as_str()) {
                old_to_new.insert(old_i, new_i as u32);
            }
        }
        kept.refs = manifest
            .refs
            .iter()
            .filter_map(|r| {
                Some(crate::format::ManifestRefRow {
                    from_output: *old_to_new.get(&r.from_output)?,
                    to_output: *old_to_new.get(&r.to_output)?,
                    kind: r.kind,
                    _pad: 0,
                })
            })
            .collect();
        kept.stats = manifest
            .stats
            .iter()
            .filter_map(|s| {
                let mut row = *s;
                row.output_index = *old_to_new.get(&s.output_index)?;
                Some(row)
            })
            .collect();
        let files = |m: &Manifest| -> BTreeSet<String> {
            m.outputs()
                .map(|o| o.file.clone())
                .chain(m.streams.iter().map(|g| g.file.clone()))
                .collect()
        };
        let kept_files = files(&kept);
        kept.preload.retain(|file| kept_files.contains(file));
        let removed_files = files(&manifest).difference(&kept_files).cloned().collect();
        omitted.sort_by(|a, b| a.id.cmp(&b.id));
        let plan = PublishPlan {
            input: super::integrity(manifest_bytes),
            manifest: PUBLISH_MANIFEST.to_string(),
            removed_files,
            omitted,
            computed: Vec::new(),
        };
        Ok((plan, kept))
    }

    pub fn write_publish_plan(&self, root: &Path, manifest: &Manifest) -> Result<(), CookError> {
        let (plan, kept) = self.publish_manifest(manifest);
        let kept_bytes = kept.to_bytes();
        let kept_path = root.join(PUBLISH_MANIFEST);
        if std::fs::read(&kept_path).ok().as_deref() != Some(kept_bytes.as_slice()) {
            if let Some(parent) = kept_path.parent() {
                std::fs::create_dir_all(parent)
                    .map_err(|e| CookError(format!("{}: {e}", parent.display())))?;
            }
            std::fs::write(&kept_path, &kept_bytes)
                .map_err(|e| CookError(format!("{}: {e}", kept_path.display())))?;
        }
        let dir = root.join(".og");
        std::fs::create_dir_all(&dir).map_err(|e| CookError(e.to_string()))?;
        let path = dir.join("publish-assets.json");
        let bytes = serde_json::to_vec(&plan).map_err(|e| CookError(e.to_string()))?;
        if std::fs::read(&path).ok().as_deref() != Some(bytes.as_slice()) {
            std::fs::write(&path, bytes)
                .map_err(|e| CookError(format!("{}: {e}", path.display())))?;
        }
        Ok(())
    }

    pub fn referenced_by(&self, id: &str) -> BTreeSet<String> {
        self.assets
            .iter()
            .filter(|a| a.refs.contains(id))
            .map(|a| a.id.clone())
            .chain(
                self.users
                    .iter()
                    .filter(|(_, refs)| refs.contains(id))
                    .map(|(file, _)| file.clone()),
            )
            .collect()
    }
}

/// Classifies a target output ID into its `format::ref_kind::*` edge kind.
pub(crate) fn classify_ref_kind(target_id: &str) -> u32 {
    use crate::format::ref_kind;
    if crate::format::is_geometry_chunk(target_id) {
        ref_kind::GEOMETRY_CHUNK
    } else if target_id.ends_with("#anim") {
        ref_kind::ANIMATION
    } else if target_id.ends_with("#fracture") {
        ref_kind::FRACTURE
    } else if target_id.ends_with("#impostor-normal") {
        ref_kind::IMPOSTOR_NORMAL
    } else if target_id.ends_with("#impostor-material") {
        ref_kind::IMPOSTOR_MATERIAL
    } else if target_id.ends_with("#impostor") {
        ref_kind::IMPOSTOR_ALBEDO
    } else if target_id.ends_with("#proxy") {
        ref_kind::STREAM_PROXY
    } else if target_id.ends_with("#semantics") {
        ref_kind::WORLD_SEMANTICS
    } else if target_id.ends_with("#hlod") || target_id.contains("#hlod-") {
        ref_kind::HLOD_PROXY
    } else if target_id.contains("#stream") {
        ref_kind::VIDEO_STREAM
    } else if target_id.contains("#chunk") {
        ref_kind::SOUND_CHUNK
    } else if target_id.ends_with("#tex")
        || target_id.contains("#tex")
        || target_id.ends_with("#mips")
        || target_id.ends_with("#normal")
        || target_id.ends_with("#sway")
        || target_id.ends_with("#poster")
    {
        ref_kind::TEXTURE
    } else if target_id.contains(".c")
        && target_id
            .rsplit_once(".c")
            .is_some_and(|(_, tail)| tail.contains('_'))
    {
        ref_kind::TERRAIN_CHUNK
    } else {
        ref_kind::GENERIC
    }
}

/// Game-owned source files only; no build products, dependency trees or nested projects.
pub fn game_typescript(root: &Path) -> Result<Vec<PathBuf>, String> {
    fn walk(root: &Path, dir: &Path, out: &mut Vec<PathBuf>) -> Result<(), String> {
        for entry in std::fs::read_dir(dir).map_err(|e| format!("{}: {e}", dir.display()))? {
            let entry = entry.map_err(|e| e.to_string())?;
            let name = entry.file_name().to_string_lossy().into_owned();
            if name.starts_with('.')
                || matches!(
                    name.as_str(),
                    "node_modules" | "cooked" | "dist" | "og-out" | "target"
                )
            {
                continue;
            }
            let ty = entry.file_type().map_err(|e| e.to_string())?;
            let path = entry.path();
            if ty.is_dir() {
                if path != root && path.join("og-project.json").exists() {
                    continue;
                }
                walk(root, &path, out)?;
            } else if ty.is_file()
                && !name.ends_with(".d.ts")
                && matches!(
                    path.extension().and_then(|e| e.to_str()),
                    Some("ts" | "tsx" | "js" | "jsx" | "mts" | "mjs")
                )
            {
                out.push(path);
            }
        }
        Ok(())
    }
    let mut files = Vec::new();
    walk(root, root, &mut files)?;
    files.sort();
    Ok(files)
}

fn resolve(
    value: &str,
    source: &str,
    known: &BTreeMap<String, BTreeSet<String>>,
) -> BTreeSet<String> {
    let value = asset_id(value);
    let relative = super::normalise_rel(&format!(
        "{}/{}",
        source.rsplit_once('/').map_or("", |(dir, _)| dir),
        value
    ));
    // Retain both if an asset field's relative/root interpretation is ambiguous.
    known
        .get(value)
        .into_iter()
        .chain(known.get(&relative))
        .flatten()
        .cloned()
        .collect()
}

fn image_hash(image: og_render_data::TextureData) -> Option<u64> {
    let image = image::RgbaImage::from_raw(image.width, image.height, image.rgba)?;
    let gray = image::DynamicImage::ImageRgba8(image).to_luma8();
    let small = image::imageops::resize(&gray, 9, 8, image::imageops::FilterType::Triangle);
    let mut hash = 0;
    for y in 0..8 {
        for x in 0..8 {
            if small.get_pixel(x, y)[0] > small.get_pixel(x + 1, y)[0] {
                hash |= 1 << (y * 8 + x);
            }
        }
    }
    Some(hash)
}

fn sound_hash(samples: &[i16], channels: usize) -> Option<u64> {
    let frames = samples.len() / channels;
    if frames == 0 {
        return None;
    }
    let mut envelope = [0.0; 65];
    for (n, energy) in envelope.iter_mut().enumerate() {
        let start = n * frames / 65;
        let end = ((n + 1) * frames / 65).max(start + 1).min(frames);
        let window = &samples[start * channels..end * channels];
        *energy = window.iter().map(|s| f64::from(*s).powi(2)).sum::<f64>() / window.len() as f64;
    }
    Some(envelope.windows(2).enumerate().fold(0, |hash, (i, pair)| {
        hash | (u64::from(pair[0] > pair[1]) << i)
    }))
}

fn fingerprint(bundle: &Bundle, output: &ManifestOutput, source: Option<&Source>) -> Option<u64> {
    match output.ty.as_str() {
        "og.Texture" => image_hash(
            bundle
                .load_texture(&output.id)
                .ok()?
                .to_texture_data()
                .ok()?,
        ),
        "og.Sound" => {
            let sound = bundle.load_sound(&output.id).ok()?;
            if sound.chunked() {
                let source = source?;
                let pcm = audio::decode(&source.rel, &source.bytes).ok()?;
                sound_hash(&pcm.samples, pcm.channels as usize)
            } else {
                let pcm = sound.decode().ok()?;
                sound_hash(&pcm.samples, pcm.channels)
            }
        }
        _ => None,
    }
}

/// The ids a source or an output is loaded as, by its name.
fn known(manifest: &Manifest) -> BTreeMap<String, BTreeSet<String>> {
    let mut known: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    for source in &manifest.assets {
        for output in &source.outputs {
            known
                .entry(source.source.clone())
                .or_default()
                .insert(output.id.clone());
            known
                .entry(output.id.clone())
                .or_default()
                .insert(output.id.clone());
        }
    }
    known
}

/// The index of cooked payloads and project roots, before its code is
/// read ([`add_code`]).
pub(crate) fn build(
    root: &Path,
    manifest: &Manifest,
    sources: &[Source],
    threads: usize,
) -> Result<Index, CookError> {
    let old = Index::read(root).unwrap_or_default();
    let mut fingerprints: BTreeMap<_, _> = old
        .assets
        .iter()
        .map(|a| (a.hash.clone(), a.perceptual))
        .collect();
    let bundle = Bundle::open(&root.join("cooked")).map_err(|e| CookError(e.to_string()))?;
    let mut by_rel: BTreeMap<&str, &Source> = BTreeMap::new();
    for s in sources {
        by_rel.entry(s.rel.as_str()).or_insert(s);
    }
    let outputs: Vec<_> = manifest.outputs().collect();
    let retained = each(&outputs, threads, |output| {
        refs::retained(&bundle, output).map_err(|e| CookError(e.to_string()))
    });
    let mut retained: BTreeMap<_, _> = outputs
        .iter()
        .zip(retained)
        .map(|(o, refs)| refs.map(|refs| (o.id.as_str(), refs)))
        .collect::<Result<_, _>>()?;
    // The outputs no fingerprint is known for (by their hash), each
    // decoded for its own: every new texture and sound, all at once.
    let mut fresh: BTreeMap<u64, (&ManifestOutput, Option<&Source>)> = BTreeMap::new();
    for source in &manifest.assets {
        let input = by_rel.get(source.source.as_str()).copied();
        for output in &source.outputs {
            if !fingerprints.contains_key(&format!("{:016x}", output.hash)) {
                fresh.entry(output.hash).or_insert((output, input));
            }
        }
    }
    let fresh: Vec<_> = fresh.into_values().collect();
    let made = each(&fresh, threads, |(output, input)| {
        fingerprint(&bundle, output, *input)
    });
    for ((output, _), perceptual) in fresh.iter().zip(made) {
        fingerprints.insert(format!("{:016x}", output.hash), perceptual);
    }
    let mut index = Index::default();
    for source in &manifest.assets {
        if source.kind == "font-pack" {
            // The host registers every font pack of the bundle by kind.
            index
                .roots
                .extend(source.outputs.iter().map(|o| o.id.clone()));
        }
        if source.kind == super::probes::KIND {
            // Probe ids derive from runtime placement rather than source literals.
            index
                .roots
                .extend(source.outputs.iter().map(|o| o.id.clone()));
            index.computed.push(ComputedLoad {
                source: source.source.clone(),
                line: 1,
                prefix: "probes/".into(),
                reason: "runtime reflection-probe lookup".into(),
            });
        }
        for output in &source.outputs {
            let hash = format!("{:016x}", output.hash);
            let perceptual = fingerprints.get(&hash).copied().flatten();
            index.assets.push(Asset {
                id: output.id.clone(),
                source: source.source.clone(),
                kind: output
                    .ty
                    .strip_prefix("og.")
                    .unwrap_or(&output.ty)
                    .to_lowercase(),
                file: output.file.clone(),
                group: output.group.clone(),
                bytes: output.bytes,
                hash,
                perceptual,
                refs: retained.remove(output.id.as_str()).expect("indexed output"),
            });
        }
    }
    {
        let project = crate::cook::source_project::Project::open(root)
            .map_err(|e| CookError(e.to_string()))?;
        let keep = project
            .input
            .publish
            .as_ref()
            .map_or(&[][..], |p| p.keep.as_slice());
        index.roots.extend(
            index
                .assets
                .iter()
                .filter(|a| {
                    keep.iter().any(|p| {
                        super::conform::matches(p, &a.id) || super::conform::matches(p, &a.source)
                    })
                })
                .map(|a| a.id.clone()),
        );
        let mut values: Vec<_> = crate::cook::source_schemas::references::ReferenceSchema::new(
            crate::cook::source_schemas::project::ProjectInput::schema(),
        )
        .map_err(CookError)?
        .collect_ir(&project.data.root())
        .map_err(|e| CookError(e.to_string()))?
        .into_iter()
        .map(|r| r.id)
        .collect();
        let bindings = super::author::bindings(root, &project, sources)?;
        for value in &mut values {
            if let Some(output) = bindings.get(value) {
                *value = output.asset.clone();
            }
        }
        // project.ts's built-in layout is an engine ID, not a ref.
        let ui = project.input.ui.as_ref();
        if let Some(crate::cook::source_schemas::procedural::UiLayout::Builtin(id)) =
            ui.and_then(|ui| ui.layout.as_ref())
        {
            values.push(id.clone());
        }
        let refs: BTreeSet<_> = values.into_iter().collect();
        index.roots.extend(refs.iter().cloned());
        index.users.insert("project.ts".into(), refs);
    }
    index.assets.sort_by(|a, b| a.id.cmp(&b.id));
    Ok(index)
}

/// Adds what the project's code loads to an index built without it: each
/// file's references, the roots they make and its computed loads. The
/// files are the game's code its bundle holds (`files`, the bundler's
/// graph: [`super::graph::CodeGraph::files`]), not every source under the
/// project. Code is the one input read here and nowhere else in the cook,
/// so a change to code alone redoes only this.
pub(crate) fn add_code(
    root: &Path,
    manifest: &Manifest,
    index: &mut Index,
    code: &super::CodeGraph,
) -> Result<(), CookError> {
    let known = known(manifest);
    index.roots.extend(
        code.ids
            .iter()
            .filter(|id| known.contains_key(*id))
            .cloned(),
    );
    // These are implicit references from modules the bundler retained, not
    // every asset in the engine install. The host registers the tables
    // without a game-side load call.
    index.roots.extend(
        code.tables
            .keys()
            .filter(|id| known.contains_key(*id))
            .cloned(),
    );
    if code.tsx {
        index.roots.extend(
            og_ui_next::pack::DEFAULT_FONT_ASSETS
                .iter()
                .map(|f| (*f).to_owned()),
        );
        index.roots.extend(
            og_ui_next::pack::Layer::default_pack()
                .assets()
                .into_iter()
                .filter(|id| known.contains_key(*id))
                .map(str::to_owned),
        );
    }
    let canonical = root.canonicalize().unwrap_or_else(|_| root.to_path_buf());
    for path in &code.files {
        // By its path under the project; a reached module outside it (a
        // shared directory beside the game) by its own.
        let source = path
            .strip_prefix(&canonical)
            .or_else(|_| path.strip_prefix(root))
            .unwrap_or(path)
            .to_string_lossy()
            .replace('\\', "/");
        let text = std::fs::read_to_string(path)
            .map_err(|e| CookError(format!("{}: {e}", path.display())))?;
        let mut refs = BTreeSet::new();
        match super::ts_refs::parse(path, &text) {
            Ok(parsed) => {
                for literal in parsed.literals {
                    refs.extend(resolve(&literal.value, "", &known));
                }
                for computed in parsed.computed {
                    let prefix = asset_id(&computed.prefix).to_string();
                    refs.extend(
                        index
                            .assets
                            .iter()
                            .filter(|a| a.id.starts_with(&prefix))
                            .map(|a| a.id.clone()),
                    );
                    index.computed.push(ComputedLoad {
                        source: source.clone(),
                        line: computed.line,
                        prefix,
                        reason: "computed og.load path".into(),
                    });
                }
            }
            Err(reason) => {
                refs.extend(index.assets.iter().map(|a| a.id.clone()));
                index.computed.push(ComputedLoad {
                    source: source.clone(),
                    line: 1,
                    prefix: String::new(),
                    reason,
                });
            }
        }
        index.roots.extend(refs.iter().cloned());
        index.users.insert(source, refs);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::runtime::{ManifestAsset, ManifestOutput};

    fn out(id: &str, ty: &str, file: &str, bytes: u64) -> ManifestOutput {
        ManifestOutput {
            id: id.to_string(),
            ty: ty.to_string(),
            file: file.to_string(),
            stamp: 42,
            hash: 1234,
            integrity: String::new(),
            bytes,
            group: None,
            flags: 0,
        }
    }

    fn asset_entry(source: &str, kind: &str, outputs: Vec<ManifestOutput>) -> ManifestAsset {
        ManifestAsset {
            source: source.to_string(),
            kind: kind.to_string(),
            source_hash: 99,
            source_bytes: 128,
            modules: Vec::new(),
            dependencies: Vec::new(),
            outputs,
        }
    }

    #[test]
    fn publish_manifest_keeps_impostor_and_proxy_zero_decode() {
        let geom_id = "_geom/0123456789abcdef0123456789abcdef";
        let mut manifest = Manifest {
            cooker: "test".into(),
            assets: vec![
                asset_entry(
                    "content/models/tree.ts",
                    "model",
                    vec![
                        out("base/models/tree", "og.Model", "models/tree.ogb", 1024),
                        out(
                            "base/models/tree#impostor",
                            "og.Texture",
                            "textures/tree.imp.ogb",
                            512,
                        ),
                        out(
                            "base/models/tree#impostor-normal",
                            "og.Texture",
                            "textures/tree.imp.n.ogb",
                            512,
                        ),
                        out(
                            "base/models/tree#impostor-material",
                            "og.Texture",
                            "textures/tree.imp.m.ogb",
                            512,
                        ),
                        out(
                            "base/models/tree#proxy",
                            "og.Model",
                            "models/tree.proxy.ogb",
                            256,
                        ),
                        out(geom_id, "og.GeometryChunk", "geom/012345.ogb", 2048),
                    ],
                ),
                asset_entry(
                    "content/terrain/island.ts",
                    "terrain",
                    vec![
                        out(
                            "base/terrain/island",
                            "og.Terrain",
                            "terrain/island.ogb",
                            4096,
                        ),
                        out(
                            "base/terrain/island#semantics",
                            "og.WorldSemantics",
                            "world/island.semantics.ogb",
                            1024,
                        ),
                    ],
                ),
                asset_entry(
                    "content/models/orphan.ts",
                    "model",
                    vec![out(
                        "base/models/orphan",
                        "og.Model",
                        "models/orphan.ogb",
                        999,
                    )],
                ),
            ],
            ..Manifest::default()
        };

        let mut tree_refs = BTreeSet::new();
        for derived in [
            "base/models/tree#impostor",
            "base/models/tree#impostor-normal",
            "base/models/tree#impostor-material",
            "base/models/tree#proxy",
            geom_id,
        ] {
            tree_refs.insert(derived.to_string());
        }
        let mut terrain_refs = BTreeSet::new();
        terrain_refs.insert("base/terrain/island#semantics".to_string());

        let index = Index {
            assets: vec![
                Asset {
                    id: "base/models/tree".into(),
                    source: "content/models/tree.ts".into(),
                    kind: "model".into(),
                    file: "models/tree.ogb".into(),
                    group: None,
                    bytes: 1024,
                    hash: "1".into(),
                    perceptual: None,
                    refs: tree_refs,
                },
                Asset {
                    id: "base/terrain/island".into(),
                    source: "content/terrain/island.ts".into(),
                    kind: "terrain".into(),
                    file: "terrain/island.ogb".into(),
                    group: None,
                    bytes: 4096,
                    hash: "2".into(),
                    perceptual: None,
                    refs: terrain_refs,
                },
            ],
            ..Index::default()
        };

        index.populate_manifest_refs(&mut manifest);
        assert!(
            !manifest.refs.is_empty(),
            "ManifestRefRow table must be populated from asset graph"
        );

        let manifest_bytes = manifest.to_bytes();
        // Zero files exist on disk; publish_manifest_zero_decode operates strictly
        // on the manifest bytes without decoding any asset blobs.
        let (plan, kept) = Index::publish_manifest_zero_decode(
            &manifest_bytes,
            &["base/models/tree", "base/terrain/island"],
        )
        .expect("zero-decode publish");

        let kept_ids: BTreeSet<&str> = kept.outputs().map(|o| o.id.as_str()).collect();
        for must_keep in [
            "base/models/tree",
            "base/models/tree#impostor",
            "base/models/tree#impostor-normal",
            "base/models/tree#impostor-material",
            "base/models/tree#proxy",
            geom_id,
            "base/terrain/island",
            "base/terrain/island#semantics",
        ] {
            assert!(
                kept_ids.contains(must_keep),
                "zero-decode publish dropped required asset '{must_keep}'"
            );
        }
        assert!(
            !kept_ids.contains("base/models/orphan"),
            "unreachable orphan must be pruned"
        );
        assert_eq!(plan.omitted.len(), 1);
        assert_eq!(plan.omitted[0].id, "base/models/orphan");
    }
}
