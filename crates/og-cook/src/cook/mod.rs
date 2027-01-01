//! The cook: `assets/` → `cooked/`, incremental by hash.
//!
//! [`cook_project`] evaluates checked `content/**/*.ts` declarations to `OGAV\x01`
//! binary author IR and imports raw media from `assets/` (`.glb`/`.gltf` models,
//! `.png`/`.jpg` textures, `.wav`/`.mp3`/`.ogg`/`.flac` sounds, `.ttf`/`.otf` fonts),
//! computes every output's cook stamp (FNV-1a of the
//! cooker version, the options that kind of output depends on and its own
//! inputs) and cooks only the outputs whose stamp the manifest
//! (`cooked/bundle.ogb`) does not already hold with an intact file. Outputs
//! are written only when their bytes change; outputs of removed or failed
//! sources are deleted. The same inputs give byte-identical `cooked/`.
//!
//! `pipeline/` holds the cook's own stages, `formats/` the importers of
//! asset file formats and `systems/` the cooks of the world systems;
//! `conform/` is the art contract both share. Each directory's modules are
//! used back here, so a module is named `cook::<module>` wherever it lives.

mod pinned;
mod pipeline;
pub use pipeline::author::project_assets;
pub use pipeline::delivery::PackReport;
pub use pipeline::{assets, cache, graph, preview, stats, ts_refs};
use pipeline::{
    execute, imports, index, kinds, options, output, plan, provided, report, scan, stage,
};
mod systems;
pub use systems::effect::Prepared;
pub use systems::rig2d::export_rig2d;
pub use systems::shader_check::{check_wgsl, material_shader};
pub use systems::{animated, look, probes, strings_extract, tilemap, vfx2d};
use systems::{
    animgraph, behaviour, district, effect, effect_texture, environment, field, flipbook, fracture,
    fracture_cache, hlod, lightmap, navmesh, rig2d, shader_check, story, story_functions, strings,
    surface, table, terrain, ui_part, vfx,
};
mod formats;
pub use formats::model::{asset, issues as model_issues, mesh_ops, wear};
#[cfg(feature = "basis")]
pub use formats::texture::encode_ktx2;
/// A source image decoded to RGBA8.
pub use formats::texture::{
    Image as DecodedImage, decode as decode_image, orientation as image_orientation, svg,
};
pub use formats::{
    anim, audio, cube_source, icons, ktx2_source, model_text, prefab, texture_array, timeline,
    video, vox,
};
use formats::{font, font_pack, model, scene, sfx, texture};
pub use og_author::cache::atomic_write;
pub use og_author::{
    file_types, generator, schemas::engine_schemas, source_content, source_index, source_metadata,
    source_path, source_project, source_records, source_schemas, source_server, source_transaction,
    source_types,
};
pub mod conform;
pub mod conform_core;
pub mod flow;
pub mod materials;
pub use conform::{ConformAction, ConformEntry};
pub mod ui_packs;

use execute::run;
pub use graph::CodeGraph;
pub use options::{CookOptions, FontSettings, MeshOptions, TextureOptions};
use options::{
    anim_settings, conform_off, font_settings, mesh_for, mesh_texture, model_stream_textures,
    own_conform_off, texture_cutout, texture_kind, texture_stream,
};
pub use report::{AssetReport, COOK_TIMES, CookTimes, KindTotals, OutputReport, Report, StageTime};
use report::{CONFORM_LOG, ConformLog, conform_log_bytes, conform_note, read_conform_log};
use scan::{Scan, ext, output_group, plan_groups, scan};

use crate::format::{self, Area, BlobKind, COOKER};
use crate::runtime::{MANIFEST, Manifest, ManifestAsset, ManifestOutput};
use kinds::{ActionKey, Exec, Job, KindDef};
use og_core::Schema;
use og_core::hash::{StableHasher, hash_bytes};

pub use og_author::integrity;
use output::*;
use plan::*;
use stage::*;
use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::Instant;

/// A cook failure, written for the person reading it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CookError(pub String);

/// The asset id of the texture made of project.ts `publish.loading.image`.
pub const LOADING_IMAGE: &str = "base/loading-image";

impl fmt::Display for CookError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for CookError {}

/// A source's kind: the declaration its system's module makes
/// (`pipeline/kinds.rs`).
type Kind = &'static KindDef;

pub(crate) struct Source {
    rel: String,
    path: PathBuf,
    kind: Kind,
    bytes: Vec<u8>,
    settings: imports::Settings,
    hash: u64,
    gltf: Option<model::GltfSource>,
    error: Option<String>,
    /// A sound file's QOA encoding, made once by the first of its outputs to cook
    /// (a sound cooked in chunks has one output per chunk).
    encoded: std::sync::OnceLock<Result<std::sync::Arc<audio::Encoded>, String>>,
    /// A streamed texture's whole chain (its blob and the cook's notes),
    /// by glTF image (0 for a texture file) and the `#mips` output's
    /// stamp: encoded once by the first of its two outputs to cook.
    whole: Mutex<BTreeMap<(usize, u64), std::sync::Arc<WholeTexture>>>,
    /// A model's cook (its blob, notes and LOD surfaces), made once by
    /// the first of its outputs that needs it.
    model: std::sync::OnceLock<Result<model::ModelOutput, CookError>>,
    /// One media snapshot and plan, from content discovery through execution.
    video: Option<video::Prepared>,
    /// Native tracks and captured captions, shared by planning and execution.
    timeline: Option<timeline::Prepared>,
    /// Compiled ICU messages and resolved locale font chain.
    strings: Option<og_i18n::StringTable>,
    /// Native table rows, packed once after project references are resolved.
    table: Option<og_core::table::Table>,
    /// One native dialogue or quest, shared by planning and diagnostics.
    story: Option<og_story::asset::Asset>,
    /// Checked membership, cmaps and captured dictionary inputs.
    font_pack: Option<font_pack::Prepared>,
    /// Checked lattices shared with terrain and particle consumers for this cook.
    fields: std::sync::Arc<field::Fields>,
    /// Native FX fields shared by checked declarations and external importers.
    fx: Option<effect::Prepared>,
    /// Checked terrain surfaces shared by their writer, navigation and scatter.
    terrains: std::sync::Arc<terrain::Terrains>,
    /// Captured static geometry for the typed navigation bake.
    navmesh: Option<navmesh::Prepared>,
    /// Native bake bindings and captured irradiance pages.
    lightmap: Option<lightmap::Prepared>,
    /// Checked atlas grid, bound to the actual texture output.
    tileset: Option<og_tilemap::Tileset>,
    /// Checked map cells and metadata, bound to actual tileset outputs.
    tilemap: Option<og_tilemap::TilemapAsset>,
    /// Checked animation graph and canonical model bindings.
    animgraph: Option<og_anim::GraphSource>,
    /// Prepared native frames and clips, shared by sheet producers and cook.
    flipbook: Option<og_anim::FlipbookSheet>,
    /// Native 2D rig and captured layered-art inputs.
    rig2d: Option<rig2d::Prepared>,
    /// One checked scene tree shared by all author consumers.
    scene: Option<std::sync::Arc<scene::Document>>,
    /// Checked model fields and captured geometry/image inputs, retained for budget rebuilding.
    authored_model: Option<std::sync::Arc<model_text::Prepared>>,
    /// The image the art contract conformed it to (`conform/`): a
    /// texture's own, a flipbook's texture's; read instead of the file,
    /// which is never written. `None`: as on disk.
    conformed: Option<std::sync::Arc<Vec<u8>>>,
    /// A model with a `fracture` block: its fracture asset
    /// (`fracture.rs`), cooked as `<model>#fracture`.
    fracture: Option<og_physics_data::fracture::FractureAsset>,
}

impl Source {
    /// A source the cook made (a district's model, a scatter's roads): at
    /// `<root>/assets/<rel>`, with no file of its own to re-read.
    pub(crate) fn made(root: &Path, rel: String, kind: Kind, bytes: Vec<u8>) -> Source {
        Source {
            path: root.join("assets").join(&rel),
            rel,
            kind,
            bytes,
            settings: Default::default(),
            hash: 0,
            gltf: None,
            error: None,
            encoded: Default::default(),
            whole: Default::default(),
            model: Default::default(),
            video: None,
            timeline: None,
            strings: None,
            table: None,
            story: None,
            font_pack: None,
            fields: Default::default(),
            fx: None,
            terrains: Default::default(),
            navmesh: None,
            lightmap: None,
            tileset: None,
            tilemap: None,
            animgraph: None,
            flipbook: None,
            rig2d: None,
            scene: None,
            authored_model: None,
            conformed: None,
            fracture: None,
        }
    }

    /// Decode one already schema-checked TS declaration for its domain job.
    /// This reads canonical author IR, never an intermediate author text format.
    fn input<T: serde::de::DeserializeOwned>(&self) -> Result<T, String> {
        generator::value::decode_file_bytes(&self.bytes)
    }

    fn encoded(&self, per_chunk: Option<u32>) -> Result<std::sync::Arc<audio::Encoded>, CookError> {
        self.encoded
            .get_or_init(|| {
                let settings = audio::SoundSettings::from_input(self.settings.sound())?;
                let pcm = if self.path.extension().is_some_and(|ext| ext == "ts") {
                    audio::into_pcm(self.input::<audio::PcmInput>()?)
                } else {
                    audio::decode(&self.path.to_string_lossy(), &self.bytes)
                };
                pcm.and_then(|pcm| match settings.codec {
                    audio::Codec::Opus => audio::encode_opus_chunked(
                        &pcm,
                        settings.opus_bitrate(pcm.channels),
                        per_chunk,
                    ),
                    _ => audio::encode(&pcm, per_chunk),
                })
                .map(std::sync::Arc::new)
            })
            .clone()
            .map_err(CookError)
    }
}

type WholeTexture = std::sync::OnceLock<Result<(Vec<u8>, Vec<String>), CookError>>;

impl Source {
    /// A sound file's shape ([`audio::shape`]): a compressed one is decoded for it.
    pub(crate) fn sound_shape(&self) -> Result<(u32, u32, u64), String> {
        let read = || audio::shape(&self.path.to_string_lossy(), &self.bytes);
        self.settings.sound_shape.get_or_init(read).clone()
    }

    /// The whole chain of a streamed texture, cooked by `cook` once per
    /// image and stamp however many outputs ask (the tail and `#mips`).
    fn whole_texture(
        &self,
        image: usize,
        stamp: u64,
        cook: impl FnOnce() -> Result<(Vec<u8>, Vec<String>), CookError>,
    ) -> Result<(Vec<u8>, Vec<String>), CookError> {
        let cell = self
            .whole
            .lock()
            .expect("no poisoning")
            .entry((image, stamp))
            .or_default()
            .clone();
        cell.get_or_init(cook).clone()
    }
}

/// How a texture output stands to its source's mip chain.
#[derive(Clone, Debug)]
enum Split {
    /// The whole chain in one output, as ever; with the report's line on
    /// why a texture that asks to stream does not.
    Whole(Option<String>),
    /// A streamed texture's `<id>`: its mip tail, cut from the whole chain
    /// cooked under its `#mips` output's stamp (this one).
    Tail(u64),
    /// A streamed texture's `<id>#mips`: the whole chain.
    Mips,
}

struct Planned<'a> {
    source: usize,
    id: String,
    file: String,
    ty: &'static str,
    stamp: u64,
    work: Option<Box<dyn Job + 'a>>,
}

fn output_file(id: &str) -> String {
    match id.split_once('#') {
        Some((base, sub)) => format!("{base}.{sub}.ogb"),
        None => format!("{id}.ogb"),
    }
}

/// The node rows' layout, in the stamp of every blob that has them (a model,
/// its proxy, its `#anim`). Its field layout is covered by the blob type hash.
const NODE_ROWS: &[u8] = b"nodes";

/// An output's cook stamp: the source identities of the `areas` whose code wrote
/// it ([`format::identities`]), then its inputs.
fn stamp(areas: &[Area], parts: &[&[u8]]) -> u64 {
    let mut h = StableHasher::new();
    h.write_u64(format::identities(areas));
    for p in parts {
        h.write_u64(p.len() as u64);
        h.write(p);
    }
    h.finish()
}

/// A bundle-relative path with its `.` and `..` segments resolved
/// (`garden/cells/../textures/a.png` is `garden/textures/a.png`): how a
/// model's relative file names the asset it is (s59). A `..` past the
/// assets root is kept.
fn normalise_rel(path: &str) -> String {
    let mut out: Vec<&str> = Vec::new();
    for seg in path.split('/') {
        match seg {
            "" | "." => {}
            ".." if out.last().is_some_and(|l| *l != "..") => {
                out.pop();
            }
            s => out.push(s),
        }
    }
    out.join("/")
}

/// A source's owning root. Reserved styles and font-pack prefixes anchor their
/// shipped roots; project content IDs are relative to their module root.
pub(crate) fn assets_root(s: &Source) -> PathBuf {
    let mut root = s.path.clone();
    let file = s.settings.source().unwrap_or_else(|| {
        s.rel
            .strip_prefix("@styles/")
            .or_else(|| {
                s.rel
                    .strip_prefix("@fonts/")
                    .and_then(|s| s.split_once('/').map(|(_, file)| file))
            })
            .unwrap_or(&s.rel)
    });
    for _ in file.split('/') {
        root.pop();
    }
    root
}

/// Why a texture that asks to stream its levels above the mip tail
/// (`texture { stream true }`, `model { stream_textures true }`) is cooked
/// whole after all, or `None` when it is split into its tail and `#mips`:
/// a texture in a streaming group (the group's pack holds its whole chain),
/// one with no mips (pixel art), or one whose source's header says it is no
/// larger than the tail.
fn not_split(bytes: &[u8], k: u32, group: Option<&String>) -> Option<String> {
    if let Some(g) = group {
        return Some(format!(
            "not streamed by level: it is in streaming group \"{g}\", whose pack holds its whole chain"
        ));
    }
    if k == format::kind::PIXEL {
        return Some("not streamed by level: pixel art has no mips".into());
    }
    texture::longest_side(bytes)
        .filter(|&n| n <= crate::runtime::MIP_TAIL)
        .map(|n| {
            format!(
                "not streamed by level: its longest side, {n}, is within the mip tail ({})",
                crate::runtime::MIP_TAIL
            )
        })
}

/// Cooks `<root>/assets` into `<root>/cooked`. Per-asset failures are in the
/// report ([`Report::ok`]); an `Err` means the cook could not run at all.
pub fn cook_project(root: &Path, options: &CookOptions) -> Result<Report, CookError> {
    let cache = cache::default_path();
    cook_project_with_texture_cache(root, options, cache.as_deref())
}

/// Cook with an explicit shared texture cache directory, or `None` to disable it.
/// This does not read cache environment variables; useful for isolated callers/tests.
pub fn cook_project_with_texture_cache(
    root: &Path,
    options: &CookOptions,
    texture_cache: Option<&Path>,
) -> Result<Report, CookError> {
    cook_locked(root, options, texture_cache, None)
}

struct ProjectScan<'a> {
    engine: &'a Path,
    prepare: &'a dyn Fn() -> Result<CodeGraph, String>,
}

/// For CLI cooks whose code graph and author types are derived entirely
/// from the project and engine package. Bundles supply their graph directly.
pub fn cook_project_scanned(
    root: &Path,
    options: &CookOptions,
    engine: &Path,
    prepare: impl Fn() -> Result<CodeGraph, String>,
) -> Result<Report, CookError> {
    cook_locked(
        root,
        options,
        cache::default_path().as_deref(),
        Some(ProjectScan {
            engine,
            prepare: &prepare,
        }),
    )
}

fn cook_locked(
    root: &Path,
    options: &CookOptions,
    texture_cache: Option<&Path>,
    scan: Option<ProjectScan<'_>>,
) -> Result<Report, CookError> {
    let lock_dir = root.join(".og/cook");
    std::fs::create_dir_all(&lock_dir)
        .map_err(|e| CookError(format!("{}: {e}", lock_dir.display())))?;
    let lock_path = lock_dir.join("cook.lock");
    let cook_lock = std::fs::OpenOptions::new()
        .create(true)
        .truncate(false)
        .read(true)
        .write(true)
        .open(&lock_path)
        .map_err(|e| CookError(format!("{}: {e}", lock_path.display())))?;
    cook_lock
        .lock()
        .map_err(|e| CookError(format!("{}: {e}", lock_path.display())))?;
    let _cook_lock = cook_lock;

    let started = Instant::now();
    let mut laps = Laps::new(started, options.progress);
    let cook_index = index::Index::open_with_engine(root, options, scan.as_ref().map(|s| s.engine));
    let unchanged = cook_index.unchanged();
    laps.lap("index");
    if let Some(mut report) = unchanged {
        report.elapsed_ms = started.elapsed().as_secs_f64() * 1000.0;
        report.stages = laps.stages;
        return Ok(report);
    }
    let mut scanned;
    let options = if let Some(scan) = scan {
        let code = (scan.prepare)().map_err(CookError)?;
        cook_index.note_external(&code.files);
        scanned = options.clone();
        scanned.mesh.raycast = code.raycast;
        scanned.code = code;
        laps.lap("prepare");
        &scanned
    } else {
        options
    };
    // Code alone changed: the assets are as cooked, and only what reads
    // code is done again.
    if let Some((mut report, before_code)) = cook_index.only_code_changed()
        && cook_code(root, &before_code, &options.code)?
    {
        laps.lap("code");
        cook_index.save(&report, before_code);
        laps.lap("save");
        report.elapsed_ms = started.elapsed().as_secs_f64() * 1000.0;
        report.stages = laps.stages;
        return Ok(report);
    }
    let look_report = root.join(look::REPORT);
    if options.roots.is_none() && look_report.exists() {
        std::fs::remove_file(&look_report)
            .map_err(|e| CookError(format!("{}: {e}", look_report.display())))?;
    }
    let Authored {
        project,
        mut sources,
        mut ignored,
        mut early_errors,
        consumed,
        scan_warnings,
        imported,
        content,
        rigs,
        threads,
        form,
    } = authored(root, options, &cook_index, texture_cache, &mut laps)?;
    // Projected scatter needs both resolved mesh operands and the checked
    // TS field snapshot, just like the terrain writer and navmesh baker.
    scene::expand(root, &mut sources, &content, form);
    materials::loading_image(root, &project.source.input, &mut sources)?;
    for s in sources.iter_mut().filter(|s| s.kind == &scene::SCENE) {
        s.hash = stage::source_hash(s);
    }
    let assets_dir = &project.assets_dir;
    let cooked_dir = &project.cooked_dir;
    let texture_encoder = texture::encoder_name(&options.texture);
    navmesh::bind(&mut sources, &content)?;
    if options.entry_only {
        stage::reachable_sources(&mut sources, &content, &project.source, &options.code)?;
    }
    let font_text = ui_packs::fonts(&mut sources, &project.source, &options.code)?;
    if options.entry_only {
        stage::reachable_sources(&mut sources, &content, &project.source, &options.code)?;
    }
    let delivery =
        pipeline::delivery::Delivery::new(&project.source, &content, options.pack.as_deref())?;
    laps.lap("author");
    let Resolved {
        mut known,
        prefab_texts,
    } = resolve(assets_dir, &mut sources, &mut ignored, consumed);
    known.extend(content.outputs.values().map(|output| output.asset.clone()));
    laps.lap("resolve");
    let Contracted {
        contract,
        conformed,
        options,
    } = contract(
        &project,
        &content,
        &mut sources,
        &known,
        options,
        texture_cache,
        &mut early_errors,
    )?;
    laps.lap("contract");
    let options = &options;
    let sources = sources;
    let Grouped {
        groups,
        group_of,
        pack_faces,
        ui_later,
    } = group(
        &sources,
        &known,
        &mut early_errors,
        threads,
        &delivery,
        &content,
        &options.code,
    );
    laps.lap("group");
    let schemas: BTreeMap<String, Schema> = options
        .schemas
        .iter()
        .map(|s| (s.name.clone(), s.clone()))
        .collect();
    let mut schema_hash = StableHasher::new();
    for s in schemas.values() {
        schema_hash.write_str(&s.to_json());
    }
    let schema_hash = schema_hash.finish().to_le_bytes();
    let manifest_path = if delivery.split() {
        root.join(pipeline::delivery::BUILD_MANIFEST)
    } else {
        cooked_dir.join(MANIFEST)
    };
    let old = std::fs::read(manifest_path)
        .ok()
        .and_then(|b| Manifest::from_bytes(&b).ok())
        .unwrap_or_default();
    let old_outputs: BTreeMap<&str, &ManifestOutput> =
        old.outputs().map(|o| (o.id.as_str(), o)).collect();
    let mesh_desc = options.mesh.describe();
    let font_desc = options.font.describe();
    let tex_desc = format!(
        "{} encoder {}",
        options.texture.describe(),
        texture_encoder.as_deref().unwrap_or("none")
    );
    let project_key = project_key(&cook_index, &sources, texture_cache);
    let cx = Cx {
        index: &cook_index,
        root,
        assets_dir,
        cooked_dir,
        delivery: &delivery,
        options,
        sources: &sources,
        rigs: &rigs,
        known: &known,
        prefab_texts: &prefab_texts,
        group_of: &group_of,
        pack_faces: &pack_faces,
        ui_later: &ui_later,
        old_outputs: &old_outputs,
        schemas: &schemas,
        budgets: &project.budgets,
        tex_desc: &tex_desc,
        mesh_desc: &mesh_desc,
        font_desc: &font_desc,
        font_text: &font_text,
        budget_desc: &project.budget_desc,
        schema_hash,
        story_functions_stamp: &project.story_functions_stamp,
        profile: project.profile,
        provided: &project.provided,
        texture_cache,
        project_key: project_key.as_deref(),
    };
    let (plan, PlanState { early_errors, .. }) = plan(&cx, early_errors, threads);
    laps.lap("plan");
    let plan: Vec<_> = plan
        .into_iter()
        .filter_map(|p| match delivery.contains(&p.id, &sources[p.source].rel) {
            Ok(true) => Some(Ok(p)),
            Ok(false) => None,
            Err(e) => Some(Err(e)),
        })
        .collect::<Result<_, _>>()?;
    let results = execute(
        &cx,
        &plan,
        threads,
        texture_cache,
        project_key.as_deref(),
        started,
    );
    laps.lap("execute");
    // What only a cook could name (a model's LOD surfaces), in a round of
    // its own.
    let derived = derive(&cx, &plan, threads);
    let derived_results = execute(
        &cx,
        &derived,
        threads,
        texture_cache,
        project_key.as_deref(),
        started,
    );
    let (plan, results) = with_derived(plan, results, derived, derived_results);
    laps.lap("derived");
    let Assembled {
        mut reports,
        new_outputs,
        log,
    } = assemble(
        &cx,
        &plan,
        results,
        early_errors,
        &imported.reused_fractures,
    )?;
    laps.lap("assemble");
    // A failed preview must leave the previous manifest and its payloads
    // available to the running world. Report the source before publishing.
    if options.roots.is_some()
        && let Some((source, reason)) = reports
            .iter()
            .find_map(|r| r.error.as_ref().map(|e| (&r.source, e)))
    {
        return Err(CookError(format!("{source}: {reason}")));
    }
    let mut written = write(&cx, new_outputs, &mut reports, &old)?;
    laps.lap("write");
    let mut warnings = pack(&cx, &old, &groups, &mut written, &mut reports)?;
    laps.lap("pack");
    let (removed, before_code) = finish(&cx, &old, written, &mut reports, &log, threads)?;
    laps.lap("finish");
    warnings.extend(diagnose_models(&cx, &mut reports, threads));
    let (conformed, mut warnings) = diagnose(
        &cx,
        &plan,
        &mut reports,
        &log,
        contract.as_ref(),
        conformed,
        warnings,
    );
    warnings.extend(scan_warnings);
    reports.sort_by(|a, b| a.source.cmp(&b.source));
    laps.lap("diagnose");
    let delivery_report = delivery.emit(root, options.publish)?;
    laps.lap("delivery");
    let mut report = Report {
        pack: options.pack.clone(),
        delivery: delivery_report,
        conform: conformed,
        warnings,
        root: root.display().to_string(),
        cooker: COOKER.to_string(),
        texture_encoder: texture_encoder.unwrap_or_else(|e| format!("none ({e})")),
        assets: reports,
        ignored,
        removed,
        elapsed_ms: started.elapsed().as_secs_f64() * 1000.0,
        stages: Vec::new(),
    };
    if report.ok() && options.roots.is_none() {
        look::write_report(root, &project.source, &content, &sources, &|id| {
            known.contains(id)
        })?;
    }
    if options.roots.is_none() {
        cook_index.save(&report, before_code);
        if let Some(path) = texture_cache {
            let _ = cache::Store::new(path.to_owned()).gc_if_due(cache::max_bytes());
        }
    } else if report.ok() {
        cook_index.save_preview();
    }
    laps.lap("save");
    report.stages = laps.stages;
    Ok(report)
}

/// Prepares the project's look alone and writes its report
/// ([`look::REPORT`]), for a reader of it that needs nothing cooked.
pub fn prepare_look(root: &Path) -> Result<(), CookError> {
    use source_schemas::procedural::LookBase;
    let project = Project::read(root)?;
    let roots = match &project.source.input.look {
        None => return Ok(()),
        Some(LookBase::Preset(_)) => Vec::new(),
        Some(LookBase::Asset(look)) => vec![look.id.clone()],
    };
    let options = CookOptions {
        roots: Some(roots),
        ..CookOptions::default()
    };
    let cook_index = index::Index::open(root, &options);
    let mut laps = Laps::new(Instant::now(), false);
    let made = authored(root, &options, &cook_index, None, &mut laps)?;
    if let Some(e) = made.sources.iter().find_map(|s| s.error.as_ref()) {
        return Err(CookError(e.to_string()));
    }
    look::write_report(root, &project.source, &made.content, &made.sources, &|id| {
        made.sources.iter().any(|s| s.rel == id)
            || made.content.outputs.values().any(|o| o.asset == id)
    })
}

/// The cook's sources through authoring: the project read (only
/// `options.roots`' closure when given), its sources scanned and imported
/// and its content evaluated: what the cook plans from, and what a
/// generation preview reads.
struct Authored {
    project: Project,
    sources: Vec<Source>,
    ignored: Vec<String>,
    early_errors: Vec<EarlyError>,
    consumed: BTreeSet<String>,
    scan_warnings: Vec<String>,
    imported: stage::Imported,
    content: source_content::Graph,
    rigs: anim::Rigs,
    threads: usize,
    form: og_core::form::Form,
}

fn authored(
    root: &Path,
    options: &CookOptions,
    cook_index: &index::Index,
    texture_cache: Option<&Path>,
    laps: &mut Laps,
) -> Result<Authored, CookError> {
    let mut project = Project::read(root)?;
    let mut source_index: Option<source_index::Index> = None;
    if options.ui_only {
        let mut index = source_index::Index::open(root, &project.source)
            .map_err(|e| CookError(e.to_string()))?;
        let roots: Vec<String> = index
            .entries
            .values()
            .filter(|e| {
                matches!(
                    e.kind.as_str(),
                    "texture"
                        | "atlas"
                        | "sprite"
                        | "font"
                        | "font-extension"
                        | "icons"
                        | "strings"
                        | "theme"
                        | "pack"
                        | "layout"
                        | "program"
                        | "material"
                        | "ui-material"
                        | "sfx"
                        | "particles"
                )
            })
            .map(|e| e.id.clone())
            .collect();
        let selected =
            source_content::Content::selection(root, &project.source, &roots, options.progress)
                .map_err(|e| CookError(e.to_string()))?;
        index.retain_selected(&selected);
        project.source.selection = Some(selected);
        source_index = Some(index);
        project.boot = None;
        project.flow = None;
        project.source.input.look = None;
    }
    if let Some(roots) = &options.roots {
        let selected =
            source_content::Content::selection(root, &project.source, roots, options.progress)
                .map_err(|e| CookError(e.to_string()))?;
        if let Some(index) = source_index.as_mut() {
            index.retain_selected(&selected);
        }
        project.source.selection = Some(selected);
        project.boot = None;
        project.flow = None;
        // Preview assets are not conformed to the game's look or dressed in
        // its UI pack. An explicit preview look is an ordinary selected
        // declaration for the stage.
        project.source.input.look = None;
    }
    let source_index = match source_index {
        Some(index) => index,
        None => source_index::Index::open(root, &project.source)
            .map_err(|e| CookError(e.to_string()))?,
    };
    laps.lap("project");
    let threads = if options.threads == 0 {
        std::thread::available_parallelism().map_or(4, |n| n.get())
    } else {
        options.threads
    };
    let Scanned {
        mut sources,
        ignored,
        early_errors,
        mut consumed,
        warnings: scan_warnings,
        prepared,
        form,
    } = scan_sources(&project, &source_index, cook_index, &options.code)?;
    // Tool entries can import UI without a game entry. Their built-ins
    // come from the code graph, outside the selected content declarations.
    if options.roots.is_some()
        && let Some(selected) = &mut project.source.selection
    {
        selected.extend(
            sources
                .iter()
                .filter(|s| s.rel.starts_with('@'))
                .map(|s| s.rel.clone()),
        );
    }
    laps.lap("scan");
    let (prepared, rigs, model_bindings) = pipeline::author::prepare(
        root,
        &project.source,
        &source_index,
        &mut sources,
        prepared,
        &form,
    )?;
    let mut imported = import(
        &mut sources,
        &mut consumed,
        texture_cache,
        threads,
        options.progress,
        &rigs,
        &model_bindings,
    );
    laps.lap("import");
    let before_author = sources.len();
    let content = pipeline::author::sources(
        root,
        &project.source,
        &source_index,
        &project.story_functions,
        &mut sources,
        &mut consumed,
        &project.provided,
        prepared,
        &form,
    )?;
    // Districts expanded after TS terrain discovery can add model sources.
    // Import only those new sources; never re-import the captured originals.
    let added = import(
        &mut sources[before_author..],
        &mut consumed,
        texture_cache,
        threads,
        options.progress,
        &rigs,
        &model_bindings,
    );
    cook_index.note_external(&imported.dependencies);
    cook_index.note_external(&added.dependencies);
    imported.reused_fractures.extend(added.reused_fractures);
    Ok(Authored {
        project,
        sources,
        ignored,
        early_errors,
        consumed,
        scan_warnings,
        imported,
        content,
        rigs,
        threads,
        form,
    })
}

/// `f` of every item, on up to `threads` threads; the answers in the
/// items' order. For the cook's work that is one file's alone (reading it,
/// hashing it, parsing it), which a project has thousands of.
fn each<T: Sync, R: Send>(items: &[T], threads: usize, f: impl Fn(&T) -> R + Sync) -> Vec<R> {
    let threads = threads.min(items.len());
    if threads < 2 {
        return items.iter().map(f).collect();
    }
    let done: Vec<Mutex<Option<R>>> = items.iter().map(|_| Mutex::new(None)).collect();
    let next = std::sync::atomic::AtomicUsize::new(0);
    std::thread::scope(|scope| {
        for _ in 0..threads {
            scope.spawn(|| {
                loop {
                    let i = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                    let Some(item) = items.get(i) else { break };
                    *done[i].lock().expect("no poisoning") = Some(f(item));
                }
            });
        }
    });
    done.into_iter()
        .map(|r| r.into_inner().expect("no poisoning").expect("every item"))
        .collect()
}

/// Times the cook's stages, each from the end of the one before.
struct Laps {
    last: Instant,
    stages: Vec<StageTime>,
    /// `CookOptions::progress`: a slow stage says so on stderr.
    progress: bool,
}

impl Laps {
    fn new(started: Instant, progress: bool) -> Laps {
        Laps {
            last: started,
            stages: Vec::new(),
            progress,
        }
    }

    fn lap(&mut self, name: &str) {
        let now = Instant::now();
        let took = now.duration_since(self.last);
        if self.progress && took >= output::SLOW {
            eprintln!("og cook: {name} took {:.1} s", took.as_secs_f64());
        }
        self.stages.push(StageTime {
            name: name.to_string(),
            ms: took.as_secs_f64() * 1000.0,
        });
        self.last = now;
    }
}

type OutputBytes = std::sync::Arc<[u8]>;

/// A planned output's manifest entry, its new bytes (None: up to date) and report line.
type NewOutput = (ManifestOutput, Option<OutputBytes>, OutputReport);

#[cfg(test)]
mod cook_persistence_tests {
    use super::*;

    #[test]
    fn concurrent_cooks_serialize_via_lockfile_without_tmp_residue() {
        let unique = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        let root =
            std::env::temp_dir().join(format!("og-cook-lock-test-{}-{unique}", std::process::id()));
        std::fs::create_dir_all(root.join("src")).expect("create src");
        std::fs::create_dir_all(root.join("assets")).expect("create assets");
        std::fs::write(root.join("og-project.json"), r#"{"engine":"0.1.1"}"#)
            .expect("write og-project.json");
        std::fs::write(
            root.join("project.ts"),
            r#"import { defineProject } from "@origingame/engine/author";
export default defineProject({ name: "Lock test", id: "lock-test", entry: "src/main.ts" });
"#,
        )
        .expect("write project.ts");
        std::fs::write(root.join("src/main.ts"), "export {};\n").expect("write src/main.ts");

        // Run four concurrent cooks against the same project directory; the
        // `.og/cook/cook.lock` exclusive advisory lock must serialize them so
        // `cooked/bundle.ogb` is valid and zero `.tmp` staging files remain.
        let handles: Vec<_> = (0..4)
            .map(|_| {
                let dir = root.clone();
                std::thread::spawn(move || {
                    cook_project_with_texture_cache(&dir, &CookOptions::default(), None)
                })
            })
            .collect();

        for h in handles {
            let report = h.join().expect("cook thread panicked").expect("cook ok");
            assert!(report.ok(), "unexpected cook errors: {:?}", report.errors());
        }

        assert!(
            root.join(".og/cook/cook.lock").exists(),
            "cook.lock must exist after cooking"
        );
        let manifest_bytes =
            std::fs::read(root.join("cooked/bundle.ogb")).expect("read cooked/bundle.ogb");
        let manifest = Manifest::from_bytes(&manifest_bytes).expect("valid bundle.ogb");
        assert_eq!(manifest.assets.len(), 0);

        for entry in std::fs::read_dir(root.join("cooked")).expect("read_dir cooked") {
            let name = entry.expect("dir entry").file_name();
            let name = name.to_string_lossy();
            assert!(
                !name.ends_with(".tmp"),
                "stale temporary file left in cooked/: {name}"
            );
        }

        let _ = std::fs::remove_dir_all(&root);
    }
}
