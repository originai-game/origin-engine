//! Cook-only metadata and reference graph. Never part of a shipped bundle.
use super::{CookError, Source, audio, each};
use crate::cook::source_schemas::world::import::Provenance;
use crate::runtime::{Bundle, Manifest, ManifestOutput, asset_id};
use og_blob::{Blob, BlobWriter, Expect};
use og_core::bytes::{ByteReader, ByteWriter};
use og_core::hash::hash_bytes;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

mod refs;

pub const SIDECAR: &str = ".og/cook/assets.ogb";
pub const PUBLISH_MANIFEST: &str = ".og/cook/publish-manifest.ogb";

const ASSETS_TYPE_HASH: u64 = 0x5061_7373_6574_7333; // "Passets3"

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
    /// The licence and origin its import declares.
    pub provenance: Option<Provenance>,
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
    /// What the default UI may draw or play and no code names: it ships,
    /// and the web reads it after its boot.
    pub later: BTreeSet<String>,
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
            let later = read_set(&mut r)?;
            let n_assets = r.count(35)?;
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
                let provenance = if r.bool()? {
                    Some(Provenance {
                        licence: r.string()?,
                        source: r.string()?,
                    })
                } else {
                    None
                };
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
                    provenance,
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
                later,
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
        write_set(&mut w, &self.later);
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
            w.bool(a.provenance.is_some());
            if let Some(p) = &a.provenance {
                w.str(&p.licence);
                w.str(&p.source);
            }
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
            og_author::cache::atomic_write(&path, &bytes)
                .map_err(|e| CookError(format!("{}: {e}", path.display())))?;
        }
        Ok(())
    }

    pub fn reachable(&self) -> BTreeSet<String> {
        let rows: BTreeMap<_, _> = self.assets.iter().map(|a| (a.id.as_str(), a)).collect();
        let mut seen = BTreeSet::new();
        let mut todo: Vec<_> = self.roots.union(&self.later).cloned().collect();
        while let Some(id) = todo.pop() {
            if seen.insert(id.clone())
                && let Some(a) = rows.get(id.as_str())
            {
                todo.extend(a.refs.iter().cloned());
            }
        }
        seen
    }

    /// The files the web reads after its boot ([`crate::runtime::after_boot`])
    /// that boot all the same, because something names them: an explicit
    /// load must be synchronous on both hosts. Pack-index edges describe
    /// i18n's optional coverage, not an explicit load; leave those faces
    /// lazy unless another path reaches them. Computed paths and escaped
    /// loaders already contribute conservative roots.
    pub(crate) fn preloads(&self) -> Vec<String> {
        let mut graph = self.clone();
        graph.later.clear();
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
                a.group.is_none() && crate::runtime::after_boot(&a.file) && explicit.contains(&a.id)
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
    /// asset graph so manifest readers can traverse primary and derived
    /// sub-asset edges (`#impostor*`, `#proxy`, `#semantics`) with zero blob decoding.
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

    pub fn write_publish_plan(&self, root: &Path, manifest: &Manifest) -> Result<(), CookError> {
        let (plan, kept) = self.publish_manifest(manifest);
        let kept_bytes = kept.to_bytes();
        let kept_path = root.join(PUBLISH_MANIFEST);
        if std::fs::read(&kept_path).ok().as_deref() != Some(kept_bytes.as_slice()) {
            og_author::cache::atomic_write(&kept_path, &kept_bytes)
                .map_err(|e| CookError(format!("{}: {e}", kept_path.display())))?;
        }
        let dir = root.join(".og");
        let path = dir.join("publish-assets.json");
        let bytes = serde_json::to_vec(&plan).map_err(|e| CookError(e.to_string()))?;
        if std::fs::read(&path).ok().as_deref() != Some(bytes.as_slice()) {
            og_author::cache::atomic_write(&path, &bytes)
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
    if target_id.ends_with("#anim") {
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
    let old_refs: BTreeMap<(&str, &str), &BTreeSet<String>> = old
        .assets
        .iter()
        .map(|a| ((a.id.as_str(), a.hash.as_str()), &a.refs))
        .collect();
    let bundle = Bundle::open(&root.join("cooked")).map_err(|e| CookError(e.to_string()))?;
    let mut by_rel: BTreeMap<&str, &Source> = BTreeMap::new();
    for s in sources {
        by_rel.entry(s.rel.as_str()).or_insert(s);
    }
    let outputs: Vec<_> = manifest.outputs().collect();
    let retained = each(&outputs, threads, |output| {
        let hash_hex = format!("{:016x}", output.hash);
        if let Some(&prev) = old_refs.get(&(output.id.as_str(), hash_hex.as_str()))
            && prev.iter().all(|r| bundle.output(r).is_ok())
        {
            return Ok(prev.clone());
        }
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
                provenance: by_rel
                    .get(source.source.as_str())
                    .and_then(|s| s.settings.provenance().cloned()),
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
        let source_index = crate::cook::source_index::Index::open(root, &project)
            .map_err(|e| CookError(e.to_string()))?;
        let bindings = super::author::bindings(root, &project, &source_index, sources)?;
        for value in &mut values {
            if let Some(output) = bindings.get(value) {
                *value = output.asset.clone();
            }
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
    // The faces the code's classes draw text in boot; the others only
    // stand behind them.
    let faces = code.faces();
    let roles = ["sans", "display", "mono", "rounded", "title", "serif"];
    index.roots.extend(
        roles
            .into_iter()
            .filter(|role| *role == "sans" || code.names("font-", role))
            .filter_map(og_ui::pack::role_face)
            .filter(|face| faces.contains(face))
            .map(str::to_owned),
    );
    index.later.extend(faces.into_iter().map(str::to_owned));
    let image = Some(crate::cook::LOADING_IMAGE.to_owned());
    index
        .roots
        .extend(image.filter(|id| known.contains_key(id)));
    if code.tsx {
        let pack = og_ui::pack::Layer::default_pack();
        let unnamed = pack.unnamed_assets();
        for id in pack.assets() {
            if known.contains_key(id) {
                let drawn = code.icons && pack.icon_set.as_deref() == Some(id);
                let set = if unnamed.contains(&id) && !drawn {
                    &mut index.later
                } else {
                    &mut index.roots
                };
                set.insert(id.to_owned());
            }
        }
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
                    // libraryClip names a clip inside an animation blob, not
                    // a separate cooked output. Preserve real sub-assets.
                    let id = asset_id(&literal.value);
                    if let Some((model, _)) = id.split_once('#')
                        && !known.contains_key(id)
                    {
                        let animation = crate::runtime::anim_id(model);
                        if known.contains_key(&animation) {
                            refs.insert(animation);
                        }
                    }
                }
                for path in &parsed.paths {
                    let made = index.assets.iter().filter(|a| a.id.starts_with(path));
                    refs.extend(made.map(|a| a.id.clone()));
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
                        reason: "computed asset path".into(),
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
