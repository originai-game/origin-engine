//! Cooked bundles, loads and scene spawning (IDL `load`, `World.instantiate`).
//!
//! The runtime reads cooked output through the host (`Hooks::read_asset`):
//! the native host reads files under the project, the web host answers from
//! the files it fetched before the engine started (and fetches a later
//! bundle's on request, which completes at a tick boundary). Textures are
//! decoded natively by og-bundle's transcoder on the engine's texture
//! workers, on the web by the host's Basis transcoder (`Hooks::texture`).
//!
//! Handles are `index + 2^32` (generation 1), like materials, so 0 is never
//! a live handle and a stale number cannot alias a later asset.

use crate::engine::{Engine, before_structural, hooks};
use crate::host::codec::Layout;
use og_bundle::runtime::{Bundle, CookedSound, SceneDesc};
use og_core::IdMap;
use og_core::reflect::{FieldType, Schema};
use og_ecs::Entity;
use serde_json::{Map, Value, json};
use std::collections::{BTreeMap, BTreeSet, HashMap};

mod bindings;
mod bundles;
mod closure;
#[cfg(test)]
pub(crate) mod free_tests;
pub(crate) mod models;
pub(crate) mod numbers;
mod recovery;
mod release;
mod slots;
mod sound;
mod spawn;
mod textures;

pub(crate) use bindings::apply as bind_fields;
pub(crate) use bundles::eager_progress;
pub(crate) use closure::{
    Closure, Prepared, groups as closure_groups, load as load_closure,
    prepared as closure_prepared, presented, ready as closure_ready,
};
pub(crate) use models::*;
pub(crate) use recovery::release_uploaded_textures;
pub(crate) use release::release_bundle;
// The terrain frees itself with its bundle by the same search.
pub(crate) use release::resolve_releases;
pub(crate) use release::{Naming, naming, refuse_named};
pub(crate) use slots::Slots;
pub(crate) use sound::*;
pub(crate) use spawn::*;
pub use textures::prepare_textures;
pub(crate) use textures::*;

/// What a host answers for a read or a decode.
pub enum Fetch<T> {
    Ready(T),
    /// Not there yet; the host is fetching it. Ask again at a tick boundary.
    Pending,
    Failed(String),
}

/// The manifest every bundle starts with.
pub use og_bundle::runtime::MANIFEST;

#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Status {
    Pending,
    Ready,
    Failed(String),
}

pub(crate) enum Payload {
    Bundle {
        bundle: Box<Bundle>,
        dir: String,
    },
    Scene(Box<LoadedScene>),
    /// A cooked scene whose ungrouped blob is being fetched by the host.
    ScenePending,
    /// An og.load.data file put in place.
    Data(Box<crate::world::data::Loaded>),
    /// An og.load.data file on its way (`Assets::data` has its job).
    DataWaiting,
    /// An og.load.pack waiting for its version's manifest (`Assets::data`
    /// has its job); then a runtime bundle open whose manifest is pinned.
    PackWaiting,
    /// A sub-scene whose blob is in a cell group's pack, not yet
    /// landed: its handle exists (a cell names it), its scene once the
    /// pack's bytes are in ([`crate::world::stream::resolve_scenes`]).
    SceneWaiting {
        group: String,
    },
    Gltf {
        scenes: u32,
        surfaces: crate::bind::particles::SurfaceCache,
        geometries: Vec<u64>,
        materials: Vec<u64>,
        /// Each of `materials`' glTF name, empty for one without (og.load.gltfInfo's
        /// `materialNames`).
        material_names: Vec<String>,
        /// `KHR_materials_variants`' names (og.Model.variant indexes them).
        variants: Vec<String>,
        /// `KHR_lights_punctual`: what each instance spawns ([`spawn_lights`]).
        lights: Vec<ModelLight>,
        /// The cook's shape facts (og.load.gltfInfo's `shape`).
        shape: Option<Box<og_bundle::format::ShapeRow>>,
    },
    /// An uncooked load not yet in place (crate::world::uncooked).
    Uncooked,
    /// An uncooked environment in place: its index in the render state's
    /// environment maps (its EnvironmentMap handle's).
    Environment {
        map: usize,
        width: u32,
        height: u32,
        size: u32,
    },
    /// An uncooked image in place: its index in the render state's textures.
    Image {
        texture: usize,
        width: u32,
        height: u32,
    },
    None,
}

pub(crate) struct Entry {
    pub path: String,
    /// The cooked bundle this load resolved to (none for uncooked loads).
    pub bundle: Option<usize>,
    pub status: Status,
    pub payload: Payload,
}

/// A decoded scene keeps its source for every dependency it places.
#[derive(Clone)]
pub(crate) struct LoadedScene {
    pub bundle: usize,
    pub desc: SceneDesc,
    /// What its presentation depends on, read as it decoded.
    pub closure: Closure,
}

impl std::ops::Deref for LoadedScene {
    type Target = SceneDesc;
    fn deref(&self) -> &SceneDesc {
        &self.desc
    }
}

pub(crate) struct LoadedFont {
    pub id: String,
    pub bundle: Option<usize>,
    pub info: crate::host::wire::FontInfo,
    /// The font file's bytes: what TSX text is laid out and rastered
    /// from (`crate::present::faces`).
    pub bytes: Option<std::sync::Arc<Vec<u8>>>,
    /// An icon set's names (glyph U+E000 + i is icon i); empty for a text font.
    pub icons: Vec<String>,
    /// An icon set's face (one field a glyph, at the atlas's pixels per
    /// em); none for a text font.
    pub face: Option<std::sync::Arc<og_ui::icons::IconFace>>,
}

/// Everything an engine loaded.
#[derive(Default)]
pub(crate) struct Assets {
    /// The project directory (native) or URL base (web); empty: none.
    pub root: String,
    pub entries: Vec<Entry>,
    /// Bundle closes requested while systems hold the world.
    pub pending_releases: BTreeSet<usize>,
    /// The game's own bundle (`cooked`).
    pub default_bundle: Option<usize>,
    pub by_path: BTreeMap<String, usize>,
    pub fonts: Vec<LoadedFont>,
    pub sounds: Vec<CookedSound>,
    /// Each sound's handle in the engine's audio bank, by `sounds` index:
    /// what og.load.sound answers and AudioSource.sound names.
    pub sound_handles: Vec<u64>,
    /// Source bundle index for cooked sounds (keyed by `sounds` index).
    pub sound_bundles: BTreeMap<usize, usize>,
    /// Source bundle indices for feel assets (keyed by minted handle).
    pub flipbook_bundles: BTreeMap<u64, usize>,
    pub tilemap_bundles: BTreeMap<u64, usize>,
    pub rig2d_bundles: BTreeMap<u64, usize>,
    pub warnings: Vec<String>,
    /// The game bundle's streaming groups.
    pub stream: crate::world::stream::Streams,
    /// og.load.textureArray's answers, by asset id.
    pub texture_arrays: BTreeMap<String, crate::host::wire::TextureArrayInfo>,
    /// Per glTF asset index, the GltfDesc shadow flags of its last
    /// og.load.gltf ([`Assets::model_shadows`]).
    pub model_shadows: IdMap<usize, ModelShadows>,
    /// Uncooked loads (og.load.imageData) and the journal of host-timed
    /// loads (og.load.completions), runtime bundle opens included.
    pub uncooked: crate::world::uncooked::Uncooked,
    /// Runtime bundle opens not finished yet: entry and request number.
    pub opening: BTreeMap<usize, u32>,
    /// The integrity each og.load.pack bundle's manifest is read against,
    /// by entry: the one its catalog version lists.
    pub pinned: BTreeMap<usize, String>,
    /// Pinned delivery dependencies. An open dependent keeps its bundles alive.
    pub required: BTreeMap<usize, Vec<usize>>,
    /// The files read and let go of ([`Assets::take_blob_from`],
    /// [`Assets::texture_from`]), by path, with the content hash of each: a
    /// bundle whose manifest is read again does not wait for them again.
    /// Forgotten when their bundle is released.
    pub(crate) taken: std::cell::RefCell<BTreeMap<String, u64>>,
    /// Those textures without their KTX2 bytes, by bundle and id, with the
    /// content hash each was read under.
    pub(crate) textures_read:
        std::cell::RefCell<BTreeMap<(usize, String), (u64, og_bundle::runtime::CookedTexture)>>,
    /// The content base og.load.data reads catalogs from: a directory
    /// (native) or an https URL (web); empty: none.
    pub content: String,
    /// The host names the content base later (og_engine_set_content: a
    /// page that waits for its Player's hello); data loads wait until then.
    pub content_later: bool,
    /// og.load.data's loads and the manifests they read.
    pub data: crate::world::data::Data,
    /// Boot Basis textures already dispatched by `prepare_textures`:
    /// `(bundle_index, formats, entries)`.
    pub(crate) prepared_boot: Option<(usize, Option<og_render::TextureFormats>, Vec<BootTexture>)>,
    /// What each asset the game made at run time names ([`Assets::made`]),
    /// by handle and then the IDL column it is a handle of (`Geometry`,
    /// `Path`): columns share a value space. Kept once the asset is freed:
    /// a restart check names a fresh start's handles by it.
    pub made: BTreeMap<u64, Vec<(&'static str, String)>>,
}

/// One ungrouped Basis texture cached during web cold-start `prepare_textures`
/// polling.
pub(crate) struct BootTexture {
    pub id: String,
    pub format_name: &'static str,
    pub pending: bool,
}

/// GltfDesc's `castShadow` and `receiveShadow`: what world.instantiate of
/// the glTF and a scene's `model` line give the og.Model they spawn.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct ModelShadows {
    pub cast: bool,
    pub receive: bool,
}

impl ModelShadows {
    /// A model loaded without a desc casts and receives.
    pub const ON: ModelShadows = ModelShadows {
        cast: true,
        receive: true,
    };

    /// The og.Model fields they set.
    pub fn model_fields(self, asset: u64) -> Value {
        json!({ "asset": asset as f64, "castShadow": self.cast, "receiveShadow": self.receive })
    }
}

/// One `og.load.textureArray` (by load index, the handle's): its renderer
/// array while resident.
pub(crate) struct LoadedArray {
    pub id: String,
    pub bundle: Option<usize>,
    /// `None` while its streaming group is not resident: released when the
    /// group unloaded, added again once it is resident (`resolve_arrays`).
    pub handle: Option<og_render::TextureArrayHandle>,
    pub layers: u32,
    /// Each layer's width and height in texels.
    pub size: (u32, u32),
}

pub(crate) fn handle(index: usize) -> u64 {
    index as u64 + (1u64 << 32)
}

pub(crate) fn index_of(handle: f64) -> Option<usize> {
    let bits = handle as u64;
    (handle >= 0.0 && handle.fract() == 0.0 && bits >> 32 == 1)
        .then_some((bits & 0xffff_ffff) as usize)
}

/// Bundle paths use '/' below the project root. Windows rejects that
/// separator on a verbatim drive or UNC path returned by canonicalize().
/// Hosts that create an engine directly may pass either form.
pub(crate) fn project_root(root: &str) -> String {
    if cfg!(windows)
        && let Some(path) = root.strip_prefix(r"\\?\")
    {
        if let Some(unc) = path.strip_prefix(r"UNC\") {
            return format!("//{}", unc.replace('\\', "/"));
        }
        if matches!(
            path.as_bytes(),
            [b'A'..=b'Z' | b'a'..=b'z', b':', b'\\', ..]
        ) {
            return path.replace('\\', "/");
        }
    }
    root.to_owned()
}

pub(crate) fn join(root: &str, path: &str) -> String {
    if path.contains('\0') || path.contains('\\') {
        return String::new();
    }
    if path.starts_with("http://") || path.starts_with("https://") {
        return path.to_string();
    }
    if root.is_empty() {
        if path.split('/').any(|seg| seg == "..") {
            return String::new();
        }
        return path.to_string();
    }
    // Confine strictly beneath `root`: reject absolute paths, URI schemes,
    // Windows drive prefixes (`C:...`), and any `..` traversal segments.
    let has_drive =
        path.as_bytes().get(1) == Some(&b':') && path.as_bytes()[0].is_ascii_alphabetic();
    if path.starts_with('/') || path.contains("://") || has_drive {
        return String::new();
    }
    let mut clean = Vec::new();
    for seg in path.split('/') {
        if seg.is_empty() || seg == "." {
            continue;
        }
        if seg == ".." {
            return String::new();
        }
        clean.push(seg);
    }
    let base = root.trim_end_matches('/');
    if clean.is_empty() {
        base.to_string()
    } else {
        format!("{base}/{}", clean.join("/"))
    }
}

fn read(path: &str) -> Fetch<Vec<u8>> {
    match hooks() {
        Some(h) => h.read_asset(path),
        None => Fetch::Failed("no host is installed to read assets".into()),
    }
}

fn take(path: &str) -> Fetch<Vec<u8>> {
    match hooks() {
        Some(h) => h.take_asset(path),
        None => Fetch::Failed("no host is installed to read assets".into()),
    }
}

/// A content file read against `integrity`, failing with og.load.data's
/// reasons (`integrity`, `not_found`, `failed`).
fn read_pinned(path: &str, integrity: &str) -> Fetch<Vec<u8>> {
    use crate::world::data::{checked, failure};
    let Some(h) = hooks() else {
        return Fetch::Failed("unavailable: no host reads files".into());
    };
    match h.read_content(path, integrity) {
        Fetch::Pending => Fetch::Pending,
        Fetch::Failed(e) if e.contains("integrity") => {
            Fetch::Failed(format!("integrity: {path}: {e}"))
        }
        Fetch::Failed(e) => Fetch::Failed(failure(path, &e)),
        Fetch::Ready(bytes) => match checked(&bytes, integrity) {
            Ok(()) => Fetch::Ready(bytes),
            Err(e) => Fetch::Failed(format!("integrity: {path}: {e}")),
        },
    }
}

impl Assets {
    /// Names `handle`, a `column` handle made at run time, by the call that
    /// made it and a hash of what it was given (`og.path.create #…`): a
    /// restart check compares the handle by it, so one made again reads the
    /// same.
    pub fn made(&mut self, column: &'static str, handle: u64, call: &str, given: &[&[u8]]) {
        self.made_as(column, handle, Self::made_name(call, given));
    }

    /// The name [`Assets::made`] gives.
    pub fn made_name(call: &str, given: &[&[u8]]) -> String {
        let mut h = og_core::hash::StableHasher::new();
        for part in given {
            h.write_u64(part.len() as u64);
            h.write(part);
        }
        format!("{call} #{:016x}", h.finish())
    }

    /// Names `handle` `name` ([`Assets::made_name`]).
    pub fn made_as(&mut self, column: &'static str, handle: u64, name: String) {
        let names = self.made.entry(handle).or_default();
        names.retain(|(c, _)| *c != column);
        names.push((column, name));
    }

    /// The shadow flags the models instantiated from glTF asset `index`
    /// take: its last og.load.gltf's, on when it never had a desc.
    pub fn model_shadows(&self, index: usize) -> ModelShadows {
        self.model_shadows
            .get(&index)
            .copied()
            .unwrap_or(ModelShadows::ON)
    }

    fn push(&mut self, path: &str, status: Status, payload: Payload) -> usize {
        self.entries.push(Entry {
            path: path.to_string(),
            bundle: None,
            status,
            payload,
        });
        self.entries.len() - 1
    }

    /// Opens (or retries) bundle entry `i`; a pack's (`pinned`) manifest
    /// is read against its catalog's integrity, its failures coded as
    /// og.load.data's.
    fn poll_bundle(&mut self, i: usize) {
        bundles::poll(self, i);
    }

    /// The entry of bundle directory `path` when it is open or opening:
    /// opening it again answers that entry.
    pub(crate) fn opened(&self, path: &str) -> Option<usize> {
        let dir = join(&self.root, path);
        self.entries.iter().position(|e| {
            matches!(&e.payload, Payload::Bundle { dir: opened, .. } if opened == &dir)
                || (e.path == path && e.status == Status::Pending)
        })
    }

    /// Opens a bundle directory (relative to the root).
    pub fn open_bundle(&mut self, path: &str) -> usize {
        if let Some(i) = self.opened(path) {
            return i;
        }
        let i = self.push(path, Status::Pending, Payload::None);
        self.poll_bundle(i);
        i
    }

    /// og.load.bundle at world tick `tick`: a bundle opened at run time,
    /// whose completion is host input. It completes at the call when the
    /// host has its manifest, else at a later tick boundary, and either
    /// tick is journaled (og.load.completions), so a replay completes it at
    /// the same tick: at the call when the recorded tick is the call's, held
    /// back to its recorded tick otherwise. Opening one that is open or
    /// opening answers its entry and is no new open.
    pub fn open_runtime_bundle(&mut self, path: &str, tick: u64) -> usize {
        if let Some(i) = self.opened(path) {
            return i;
        }
        let i = self.push(path, Status::Pending, Payload::None);
        let request = self.uncooked.next_bundle;
        self.uncooked.next_bundle += 1;
        self.opening.insert(i, request);
        self.settle_open(i, tick);
        i
    }

    /// Reads runtime open `i` unless a replay holds it back; journals it
    /// once it is ready or failed. One released while it was opening
    /// (og.load.release) never finished, and is not journaled.
    pub(crate) fn settle_open(&mut self, i: usize, tick: u64) {
        use crate::world::uncooked::{Completion, Due, Kind};
        let request = self.opening[&i];
        if self.entries[i].status != Status::Pending {
            self.opening.remove(&i);
            return;
        }
        match self.uncooked.due(Kind::Bundle, request) {
            Due::Never => return,
            Due::At(at, ..) if at > tick => return,
            Due::Free | Due::At(_, true, _) => self.poll_bundle(i),
            Due::At(_, false, _) => {
                let path = &self.entries[i].path;
                self.entries[i].status =
                    Status::Failed(format!("{path}: failed in the recorded run"));
            }
        }
        let ok = match self.entries[i].status {
            Status::Pending => return,
            Status::Ready => true,
            Status::Failed(_) => false,
        };
        self.opening.remove(&i);
        let integrity = match ok {
            true => self.pinned.get(&i).cloned().unwrap_or_default(),
            false => String::new(),
        };
        self.uncooked.journal.push(Completion {
            kind: Kind::Bundle,
            request,
            tick,
            ok,
            integrity,
        });
    }

    /// Retries pending bundles; called at every tick boundary, the world at
    /// tick `tick`.
    pub fn poll(&mut self, tick: u64) {
        for i in 0..self.entries.len() {
            if self.opening.contains_key(&i) {
                self.settle_open(i, tick);
            } else if self.entries[i].status == Status::Pending
                && matches!(
                    self.entries[i].payload,
                    Payload::None | Payload::Bundle { .. }
                )
            {
                self.poll_bundle(i);
            } else if matches!(self.entries[i].payload, Payload::ScenePending) {
                let entry = &self.entries[i];
                let decoded = decode_scene(
                    self,
                    &entry.path,
                    entry.bundle.expect("cooked scene's bundle"),
                );
                match decoded {
                    Ok(Some(scene)) => {
                        self.entries[i].payload = Payload::Scene(Box::new(scene));
                        self.entries[i].status = Status::Ready;
                    }
                    Ok(None) => {}
                    Err(e) => {
                        self.entries[i].payload = Payload::None;
                        self.entries[i].status = Status::Failed(e);
                    }
                }
            }
        }
    }

    /// Global asset identities never depend on requester or bundle open order.
    pub(crate) fn source(&self, id: &str, _owner: Option<usize>) -> Result<usize, String> {
        let mut found = None;
        let mut open = 0;
        for (i, entry) in self.entries.iter().enumerate() {
            if entry.status != Status::Pending
                && let Payload::Bundle { bundle, .. } = &entry.payload
            {
                open += 1;
                if bundle.output(id).is_ok() {
                    if let Some(previous) = found {
                        return Err(format!(
                            "{id}: duplicate global asset identity in bundles {previous} and {i}"
                        ));
                    }
                    found = Some(i);
                }
            }
        }
        if let Some(i) = found {
            return Ok(i);
        }
        if open == 0 {
            let why = self
                .default_bundle
                .and_then(|i| match &self.entries[i].status {
                    Status::Failed(e) => Some(e.clone()),
                    Status::Pending => Some("the bundle is still loading".into()),
                    Status::Ready => None,
                })
                .unwrap_or_else(|| "no cooked bundle is open".into());
            return Err(format!("{id}: {why}"));
        }
        Err(format!(
            "{}: not in the cooked bundle; declare it in content/**/*.ts and reference its canonical content ID; og dev, run, build and test prepare it automatically",
            og_bundle::runtime::asset_id(id)
        ))
    }

    /// Whether a cooked bundle is open and none holds `id`: an asset the
    /// cook left out, not one still on its way.
    pub(crate) fn lacks(&self, id: &str) -> bool {
        let open: Vec<&Bundle> = self
            .entries
            .iter()
            .filter_map(|e| match &e.payload {
                Payload::Bundle { bundle, .. } => Some(&**bundle),
                _ => None,
            })
            .collect();
        !open.is_empty() && open.iter().all(|b| b.output(id).is_err())
    }

    pub(crate) fn bundle_from(
        &self,
        id: &str,
        owner: Option<usize>,
    ) -> Result<(&Bundle, &str), String> {
        let i = self.source(id, owner)?;
        let Payload::Bundle { bundle, dir } = &self.entries[i].payload else {
            unreachable!()
        };
        Ok((bundle, dir))
    }

    /// A direct load has no requester: boot first, then open order.
    pub(crate) fn bundle_for(&self, id: &str) -> Result<(&Bundle, &str), String> {
        self.bundle_from(id, None)
    }

    /// The bytes of a cooked output, 16-aligned.
    pub(crate) fn blob(&self, id: &str) -> Result<(og_blob_bytes::Aligned, &Bundle), String> {
        self.blob_from(id, None)
    }

    pub(crate) fn blob_from(
        &self,
        id: &str,
        owner: Option<usize>,
    ) -> Result<(og_blob_bytes::Aligned, &Bundle), String> {
        self.fetch_blob_from(id, owner)?
            .ok_or_else(|| format!("{id} is still being fetched; load it once its bundle is ready"))
    }

    /// [`Assets::blob_from`] for an output nothing reads again while its
    /// bundle is open: the host need not hold its file any longer.
    pub(crate) fn take_blob_from(
        &self,
        id: &str,
        owner: usize,
    ) -> Result<(og_blob_bytes::Aligned, &Bundle), String> {
        let (bundle, dir) = self.bundle_from(id, Some(owner))?;
        let out = bundle.output(id).map_err(|e| e.to_string())?;
        let blob = self
            .fetch_blob_with(id, Some(owner), take)?
            .ok_or_else(|| {
                format!("{id} is still being fetched; load it once its bundle is ready")
            })?;
        if out.group.is_none() {
            self.taken
                .borrow_mut()
                .insert(format!("{dir}/{}", out.file), out.hash);
        }
        Ok(blob)
    }

    /// Whether the file of output `out` in `dir` was read by
    /// [`Assets::take_blob_from`] or [`Assets::texture_from`], and let go of.
    fn was_taken(&self, dir: &str, out: &og_bundle::runtime::ManifestOutput) -> bool {
        self.taken.borrow().get(&format!("{dir}/{}", out.file)) == Some(&out.hash)
    }

    /// A pending fetch is not a rejected blob: asynchronous scene loads
    /// keep their handle and retry only the pending read at a tick boundary.
    fn fetch_blob_from(
        &self,
        id: &str,
        owner: Option<usize>,
    ) -> Result<Option<(og_blob_bytes::Aligned, &Bundle)>, String> {
        self.fetch_blob_with(id, owner, read)
    }

    fn fetch_blob_with(
        &self,
        id: &str,
        owner: Option<usize>,
        read: fn(&str) -> Fetch<Vec<u8>>,
    ) -> Result<Option<(og_blob_bytes::Aligned, &Bundle)>, String> {
        let (bundle, dir) = self.bundle_from(id, owner)?;
        let out = bundle.output(id).map_err(|e| e.to_string())?;
        if let Some(group) = &out.group {
            // A streamed output is read from its group's pack, once resident.
            return Ok(Some((aligned(self.stream.file(group, &out.file)?), bundle)));
        }
        let path = format!("{dir}/{}", out.file);
        let start = crate::author::trace::start();
        match read(&path) {
            Fetch::Ready(bytes) => {
                crate::author::trace::load(id, start, bytes.len());
                Ok(Some((og_blob_bytes::Aligned::new(&bytes), bundle)))
            }
            Fetch::Pending => Ok(None),
            Fetch::Failed(e) => Err(format!("{path}: {e}")),
        }
    }

    /// Whether a cooked output's file is still being fetched (the web
    /// reads some on demand: a font pack's faces). Asking starts the fetch.
    pub(crate) fn pending(&self, id: &str) -> bool {
        let Ok((bundle, dir)) = self.bundle_for(id) else {
            return false;
        };
        match bundle.output(id) {
            Ok(out) if out.group.is_none() => {
                matches!(read(&format!("{dir}/{}", out.file)), Fetch::Pending)
            }
            _ => false,
        }
    }

    /// The streaming group of a cooked output (`None`: loaded at boot).
    pub(crate) fn group_of(&self, id: &str) -> Option<String> {
        self.group_from(id, None)
    }

    pub(crate) fn group_from(&self, id: &str, owner: Option<usize>) -> Option<String> {
        let (bundle, _) = self.bundle_from(id, owner).ok()?;
        bundle.output(id).ok()?.group.clone()
    }
}

/// Bytes copied 16-aligned, for blob views.
pub(crate) fn aligned(bytes: &[u8]) -> og_blob_bytes::Aligned {
    og_blob_bytes::Aligned::new(bytes)
}

/// 16-aligned bytes for blob views.
pub(crate) mod og_blob_bytes {
    pub struct Aligned {
        words: Vec<u128>,
        len: usize,
    }
    impl Aligned {
        /// `bytes`, copied once into 16-aligned words.
        pub fn new(bytes: &[u8]) -> Aligned {
            let mut words = vec![0u128; bytes.len().div_ceil(16)];
            og_core::bytemuck::cast_slice_mut::<u128, u8>(&mut words)[..bytes.len()]
                .copy_from_slice(bytes);
            Aligned {
                words,
                len: bytes.len(),
            }
        }
        pub fn bytes(&self) -> &[u8] {
            &og_core::bytemuck::cast_slice::<u128, u8>(&self.words)[..self.len]
        }
    }
}

// ── loads ───────────────────────────────────────────────────────────────────

/// After a hot reload (`og dev` cooks before it rebuilds the bundle): every
/// open bundle's manifest is read again (whatever is loaded: timelines
/// refresh against it too), and each glTF whose cooked outputs
/// changed (the model or its `#` textures, by hash) loads again into its own
/// asset index, so Model components keep their handle and draw the edit. A
/// terrain whose file changed takes its layers (`bind::terrain::refresh`).
/// The old version's meshes and materials stay in the render scene, unused.
/// A manifest the host cannot read at once (a web fetch in flight) keeps its
/// bundle as it was. Answers the ids loaded again, and why any failed.
pub(crate) fn refresh(eng: &Engine) -> (Vec<String>, Vec<String>) {
    fn outputs(assets: &Assets, id: &str, owner: usize) -> Vec<u64> {
        let Ok((bundle, _)) = assets.bundle_from(id, Some(owner)) else {
            return Vec::new();
        };
        bundle
            .manifest()
            .outputs()
            .filter(|o| {
                o.id == id
                    || o.id
                        .strip_prefix(id)
                        .is_some_and(|rest| rest.starts_with('#'))
            })
            .map(|o| o.hash)
            .collect()
    }
    let models: Vec<(usize, usize, String, Vec<u64>)> = {
        let assets = eng.assets.borrow();
        assets
            .by_path
            .iter()
            .filter_map(|(key, &i)| {
                if !key.starts_with("gltf:") || !eng.render.borrow().models.contains_key(&handle(i))
                {
                    return None;
                }
                let entry = &assets.entries[i];
                let owner = entry.bundle?;
                Some((
                    i,
                    owner,
                    entry.path.clone(),
                    outputs(&assets, &entry.path, owner),
                ))
            })
            .collect()
    };
    let scenes: Vec<_> = {
        let assets = eng.assets.borrow();
        assets
            .entries
            .iter()
            .enumerate()
            .filter_map(|(i, entry)| {
                let Payload::Scene(scene) = &entry.payload else {
                    return None;
                };
                Some((
                    i,
                    scene.bundle,
                    scene.id.clone(),
                    outputs(&assets, &scene.id, scene.bundle),
                ))
            })
            .collect()
    };
    // The textures models share (assets the models name, not their own
    // `#` outputs): decoded again in place when theirs changed, so every
    // model naming one draws the edit.
    let shared: Vec<(og_render::TextureHandle, usize, String, Vec<u64>)> = {
        let (rs, assets) = (eng.render.borrow(), eng.assets.borrow());
        rs.shared
            .iter()
            .flat_map(|(&owner, shared)| shared.textures().map(move |(id, h)| (owner, id, h)))
            .map(|(owner, id, h)| (h, owner, id.to_string(), outputs(&assets, id, owner)))
            .collect()
    };
    let terrains: Vec<(usize, usize, String, Vec<u64>)> = {
        let (rs, assets) = (eng.render.borrow(), eng.assets.borrow());
        let cooked = rs.terrain.loaded.iter();
        cooked
            .filter_map(|(i, t)| {
                let id = t.cooked.as_ref()?.id.clone();
                let owner = t.bundle.or(assets.default_bundle)?;
                let was = outputs(&assets, &id, owner);
                Some((i, owner, id, was))
            })
            .collect()
    };
    // Every manifest is read again, models or not: timelines and the
    // other assets read again after this compare against it.
    {
        let mut assets = eng.assets.borrow_mut();
        if let Err(error) = bundles::reload(&mut assets) {
            return (Vec::new(), vec![error]);
        }
    }
    let (mut loaded, mut failed) = (Vec::new(), Vec::new());
    for (index, owner, id, before) in scenes {
        if outputs(&eng.assets.borrow(), &id, owner) == before {
            continue;
        }
        let decoded = decode_scene(&eng.assets.borrow(), &id, owner);
        match decoded {
            Ok(Some(scene)) => {
                let previous = match &eng.assets.borrow().entries[index].payload {
                    Payload::Scene(previous) => previous.clone(),
                    _ => unreachable!("loaded scene"),
                };
                match spawn::refresh_scene(eng, &previous, &scene) {
                    Ok(()) => {
                        eng.assets.borrow_mut().entries[index].payload =
                            Payload::Scene(Box::new(scene));
                        loaded.push(id);
                    }
                    Err(e) => failed.push(format!("{id}: {e}")),
                }
            }
            Ok(None) => failed.push(format!("{id}: updated scene bytes are not available yet")),
            Err(e) => failed.push(format!("{id}: {e}")),
        }
    }
    for (h, owner, id, before) in shared {
        if outputs(&eng.assets.borrow(), &id, owner) == before {
            continue;
        }
        let decoded = decode_from(eng, &id, Some(owner));
        let mut rs = eng.render.borrow_mut();
        match decoded {
            Fetch::Ready((source, ..)) => {
                crate::world::stream::replace_texture(&mut rs.scene, h, source)
            }
            Fetch::Pending => {
                rs.scene.set_texture(h, crate::world::stream::placeholder());
                rs.decoded.pending.push((h, id.clone()));
            }
            Fetch::Failed(e) => failed.push(format!("{id}: {e}")),
        }
        drop(rs);
        crate::world::stream::mips::reset(eng, h);
    }
    for (index, owner, id, before) in models {
        let now = outputs(&eng.assets.borrow(), &id, owner);
        if now.is_empty() || now == before {
            continue;
        }
        let shared = !eng
            .render
            .borrow()
            .hlod
            .proxies
            .contains_key(&handle(index));
        match add_gltf(eng, &id, owner, Some(index), shared) {
            Ok(_) => loaded.push(id),
            Err(e) => failed.push(format!("{id}: {e}")),
        }
    }
    for (index, owner, id, before) in terrains {
        let now = outputs(&eng.assets.borrow(), &id, owner);
        if now.is_empty() || now == before {
            continue;
        }
        match crate::bind::terrain::refresh(eng, index) {
            Ok(()) => loaded.push(id),
            Err(e) => failed.push(format!("{id}: {e}")),
        }
    }
    (loaded, failed)
}

/// `og.load.scene`: decoded and kept; `instantiate` spawns it.
pub(crate) fn load_scene(eng: &Engine, path: &str) -> Result<usize, String> {
    load_scene_from(eng, path, None)
}

pub(crate) fn load_scene_from(
    eng: &Engine,
    path: &str,
    owner: Option<usize>,
) -> Result<usize, String> {
    let id = og_bundle::runtime::asset_id(path).to_string();
    let bundle = eng.assets.borrow().source(&id, owner)?;
    let key = format!("scene:{bundle}:{id}");
    if let Some(&i) = eng.assets.borrow().by_path.get(&key) {
        return Ok(i);
    }
    let group = eng.assets.borrow().group_from(&id, Some(bundle));
    // A cell group's sub-scene: its handle now, its scene once its pack
    // has landed (at once when it has).
    if let Some(group) = group {
        let mut assets = eng.assets.borrow_mut();
        let index = assets.push(
            &id,
            Status::Pending,
            Payload::SceneWaiting {
                group: group.clone(),
            },
        );
        assets.entries[index].bundle = Some(bundle);
        assets.by_path.insert(key, index);
        assets.stream.add_scene(&group, index);
        drop(assets);
        crate::world::stream::resolve_scenes(eng, Some(&group));
        return Ok(index);
    }
    let scene = decode_scene(&eng.assets.borrow(), &id, bundle);
    let mut assets = eng.assets.borrow_mut();
    let (status, payload) = match scene {
        Ok(Some(scene)) => (Status::Ready, Payload::Scene(Box::new(scene))),
        Ok(None) => (Status::Pending, Payload::ScenePending),
        Err(e) => (Status::Failed(e), Payload::None),
    };
    let index = assets.push(&id, status, payload);
    assets.entries[index].bundle = Some(bundle);
    assets.by_path.insert(key, index);
    Ok(index)
}

/// A cooked scene's blob decoded (from its group's pack when it streams).
pub(crate) fn decode_scene(
    assets: &Assets,
    id: &str,
    owner: usize,
) -> Result<Option<LoadedScene>, String> {
    let Some((bytes, bundle)) = assets.fetch_blob_from(id, Some(owner))? else {
        return Ok(None);
    };
    let desc = bundle.scene(id, bytes.bytes()).map_err(|e| e.to_string())?;
    Ok(Some(LoadedScene {
        bundle: owner,
        closure: Closure::of(&desc),
        desc,
    }))
}

pub(crate) fn load_font(eng: &Engine, path: &str) -> Result<usize, String> {
    let id = og_bundle::runtime::asset_id(path).to_string();
    let index = {
        let assets = eng.assets.borrow();
        if let Some(i) = assets.fonts.iter().position(|f| f.id == id) {
            return Ok(i);
        }
        assets.fonts.len()
    };
    let (font, owner) = {
        let assets = eng.assets.borrow();
        let owner = assets.source(&id, None).ok();
        let (bytes, bundle) = assets.blob(&id)?;
        let font = bundle.font(&id, bytes.bytes()).map_err(|e| e.to_string())?;
        (font, owner)
    };
    let m = &font.meta;
    let (family, weight, axes) = font
        .file
        .as_deref()
        .and_then(|b| skrifa::FontRef::new(b).ok())
        .map(|f| face_info(&f))
        .unwrap_or_else(|| (String::new(), 400.0, Vec::new()));
    let info = crate::host::wire::FontInfo {
        family,
        weight,
        axes,
        ascender: m.ascender,
        descender: m.descender,
        line_height: m.ascender - m.descender + m.line_gap,
        icons: font.names.len() as u32,
    };
    let bytes = font.file.clone().map(std::sync::Arc::new);
    // The font file's bytes: what TSX text is laid out and rastered from
    // (`crate::present::faces`), which registers it the first time it lays
    // something out with it.
    let face = icon_face(&font, index);
    let mut assets = eng.assets.borrow_mut();
    assets.fonts.push(LoadedFont {
        id,
        bundle: owner,
        info,
        bytes,
        icons: font.names.clone(),
        face,
    });
    Ok(index)
}

/// A face's family (its typographic family, else its family name), its
/// default weight and its variation axes' tags, as og.load.fontInfo
/// reports them.
fn face_info(f: &skrifa::FontRef) -> (String, f32, Vec<String>) {
    use skrifa::{MetadataProvider, string::StringId};
    let name = |id: StringId| {
        f.localized_strings(id)
            .english_or_first()
            .map(|s| s.to_string())
    };
    let family = name(StringId::TYPOGRAPHIC_FAMILY_NAME)
        .or_else(|| name(StringId::FAMILY_NAME))
        .unwrap_or_default();
    let axes = f.axes().iter().map(|a| a.tag().to_string()).collect();
    (family, f.attributes().weight.value(), axes)
}

/// An icon set's face for the shared glyph atlas (`crate::present::faces`
/// rasterises text; an icon set is its own face, one field a glyph):
/// every glyph's cooked field, resampled from the set's own
/// pixels-per-em to the atlas's ([`og_render::glyphs::FIELD_EM_PX`]).
/// Bilinearly, and its pixel values unchanged: the field's encoding (a
/// distance of `range` across the pixel's span) reads the same at any
/// scale, so only its size and its range in atlas pixels move.
///
/// `index` (the font's index in the engine's assets) names the face in
/// the atlas, past every text face's ids (`og_text::fonts::FaceId`).
fn icon_face(
    font: &og_bundle::runtime::CookedFont,
    index: usize,
) -> Option<std::sync::Arc<og_ui::icons::IconFace>> {
    if font.names.is_empty() {
        return None;
    }
    let page = font.pages.first()?;
    let k = og_render::glyphs::FIELD_EM_PX / font.meta.em_px;
    let cells: Vec<og_ui::icons::Cell> = font
        .glyphs
        .iter()
        .map(|g| {
            let (w, h) = (
                (f32::from(u16::try_from(g.atlas_w).unwrap_or(u16::MAX)) * k).round() as u32,
                (f32::from(u16::try_from(g.atlas_h).unwrap_or(u16::MAX)) * k).round() as u32,
            );
            og_ui::icons::Cell {
                left: (g.plane_left * og_render::glyphs::FIELD_EM_PX).round() as i16,
                top: (g.plane_top * og_render::glyphs::FIELD_EM_PX).round() as i16,
                width: w,
                height: h,
                range: font.meta.px_range * k,
                pixels: resample(
                    &page.rgba,
                    page.width,
                    (g.atlas_x, g.atlas_y, g.atlas_w, g.atlas_h),
                    (w, h),
                )
                .into(),
            }
        })
        .collect();
    Some(std::sync::Arc::new(og_ui::icons::IconFace {
        id: u32::MAX - index as u32,
        cells: cells.into(),
        tones: og_ui::icons::Tones::parse(&font.tones),
    }))
}

/// `src` (an `x y w h` rectangle of RGBA `page`, its `stride` wide, rows
/// from the top) resampled bilinearly to `to` (`w h`). Whole size: a copy.
fn resample(
    page: &[u8],
    stride: u32,
    (x, y, w, h): (u32, u32, u32, u32),
    (tw, th): (u32, u32),
) -> Vec<u8> {
    let at = |px: u32, py: u32| {
        let o = (((y + py) * stride + x + px) * 4) as usize;
        [page[o], page[o + 1], page[o + 2], page[o + 3]]
    };
    let mut out = vec![0u8; (tw * th * 4) as usize];
    if (tw, th) == (w, h) {
        for r in 0..h {
            let o = (r * w * 4) as usize;
            out[o..o + (w * 4) as usize].copy_from_slice(
                &page[(((y + r) * stride + x) * 4) as usize..][..(w * 4) as usize],
            );
        }
        return out;
    }
    // The source place of each target pixel's centre, in source pixels.
    let map = |t: u32, tw: u32, w: u32| (t as f32 + 0.5) * w as f32 / tw as f32 - 0.5;
    for r in 0..th {
        let sy = map(r, th, h).clamp(0.0, (h - 1) as f32);
        let y0 = sy.floor() as u32;
        let y1 = (y0 + 1).min(h - 1);
        let fy = sy - y0 as f32;
        for c in 0..tw {
            let sx = map(c, tw, w).clamp(0.0, (w - 1) as f32);
            let x0 = sx.floor() as u32;
            let x1 = (x0 + 1).min(w - 1);
            let fx = sx - x0 as f32;
            let lerp = |(a, b): ([u8; 4], [u8; 4]), t: f32| {
                [0, 1, 2, 3].map(|k| (a[k] as f32 + (b[k] as f32 - a[k] as f32) * t) as u8)
            };
            let o = ((r * tw + c) * 4) as usize;
            let top = lerp((at(x0, y0), at(x1, y0)), fx);
            let bottom = lerp((at(x0, y1), at(x1, y1)), fx);
            out[o..o + 4].copy_from_slice(&lerp((top, bottom), fy));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::join;

    #[cfg(windows)]
    #[test]
    fn verbatim_project_roots_accept_bundle_separators() {
        use super::project_root;
        assert_eq!(
            join(&project_root(r"\\?\D:\games\青 空"), "cooked/delivery"),
            "D:/games/青 空/cooked/delivery"
        );
        assert_eq!(project_root(r"\\?\UNC\box\share\demo"), "//box/share/demo");
        for root in ["", "https://cdn.example/delivery", r"\\?\Volume{abc}\"] {
            assert_eq!(project_root(root), root);
        }
    }

    #[test]
    fn join_confines_relative_paths_and_rejects_traversal() {
        assert_eq!(
            join("dist/bundle", "models/hero.glb"),
            "dist/bundle/models/hero.glb"
        );
        assert_eq!(join("dist/bundle/", "./a/b/c.bin"), "dist/bundle/a/b/c.bin");
        assert_eq!(join("dist/bundle/", ""), "dist/bundle");
        assert_eq!(join("", "assets/a.bin"), "assets/a.bin");
        assert_eq!(
            join("dist", "https://cdn.example/a.glb"),
            "https://cdn.example/a.glb"
        );

        for bad in [
            "/etc/passwd",
            "../secret.txt",
            "a/b/../c.bin",
            "a/../../secret.txt",
            "file:///etc/passwd",
            r"a\b.bin",
            "C:/Windows/win.ini",
            "a\0b",
            "..",
        ] {
            assert_eq!(
                join("dist/bundle", bad),
                "",
                "expected `{bad}` to be rejected"
            );
        }
    }
}
