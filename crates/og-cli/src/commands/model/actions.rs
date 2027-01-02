//! Typed `Action` implementations for `model::*` commands (`inspect.model`,
//! `preview.model`, and in Phase B3.4 the remaining `process.*` / `bake.textures`).

use crate::action::{Action, ActionOutput, PositionalArg, ProjectCtx, Scope};
use crate::output_error::OgCliError;
use og_core::reflect::source::schemars::{self, JsonSchema};
use serde::Deserialize;
use serde_json::Value;

pub(super) fn resolve_image(ctx: &ProjectCtx, raw: &str) -> String {
    match raw.split_once('=') {
        Some((view, path)) => format!("{view}={}", ctx.resolve_caller_path(path).display()),
        None => ctx.resolve_caller_path(raw).to_string_lossy().into_owned(),
    }
}

#[derive(Clone, Debug, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct InspectModelReq {
    /// Mesh file (`.glb`, `.gltf`, `.fbx`).
    pub input: String,
    /// Re-import an exported GLB and compare digests, geometry, bounds (metres, +Y up), materials, UVs and part names.
    #[serde(default)]
    pub round_trip: Option<String>,
    /// Report axes, support footprint (mm²) and signed centroid margin (mm, positive inside; volume for closed positive-volume parts, area otherwise).
    #[serde(default)]
    pub axes: bool,
    /// Report missing texture bindings on each input part. Repeat for map, normal_map, metalness_map (roughness G, metallic B), ao_map or emissive_map. By default constants are allowed.
    #[serde(default)]
    pub require_map: Vec<String>,
    /// Reference view images to compare (`<view>=<path>` or `<path>`).
    #[serde(default)]
    pub compare: Vec<String>,
    /// Single view name to compare.
    #[serde(default)]
    pub view: Option<String>,
    /// Check mesh self-intersections.
    #[serde(default)]
    pub intersections: bool,
    /// Measure triangle stretch at each imported animation sample (seconds from the first key). Add --intersections for exact contacts within each part.
    #[serde(default)]
    pub clip: Option<String>,
    /// OBJ unit scale in millimetres.
    #[serde(default)]
    pub unit_mm: Option<f64>,
    /// Up axis (`+y`, `+z`, ...).
    #[serde(default)]
    pub up: Option<String>,
    /// Front axis (`+z`, `-z`, ...).
    #[serde(default)]
    pub front: Option<String>,
    /// Treat input mesh as Z-up.
    #[serde(default)]
    pub z_up: bool,
}

pub struct InspectModelAction;

impl Action for InspectModelAction {
    type Req = InspectModelReq;
    type Resp = Value;

    const NAME: &'static str = "inspect.model";
    const CLI_PATH: &'static str = "inspect model";
    const SUMMARY: &'static str = "Report build and source hashes, material variants, texture decode errors, topology (pinched vertices, genus), clip loop seams, MSFT_lod triangles, bidirectional corner-to-surface error against LOD0 in mesh units, and skin probes. Compare views or an exported GLB";
    const SCOPE: Scope = Scope::Author;
    const POSITIONALS: &'static [PositionalArg] = &[PositionalArg {
        field: "input",
        required: true,
        variadic: false,
    }];

    fn run(
        &self,
        ctx: &ProjectCtx,
        req: InspectModelReq,
    ) -> Result<ActionOutput<Value>, OgCliError> {
        super::execute(ctx, &["/views"], || {
            if !req.require_map.is_empty() && !req.compare.is_empty() {
                return Err(super::Failure::Usage(
                    "--require-map cannot be combined with --compare".into(),
                ));
            }
            for kind in &req.require_map {
                if !og_shape_tools::MAP_KINDS.contains(&kind.as_str()) {
                    return Err(super::Failure::Usage(format!(
                        "unknown map {kind:?}; expected {}",
                        og_shape_tools::MAP_KINDS.join(", ")
                    )));
                }
            }
            if req.round_trip.is_some() && !req.compare.is_empty() {
                return Err(super::Failure::Usage(
                    "use --round-trip and --compare separately".into(),
                ));
            }
            if req.compare.is_empty() {
                super::measure::run(ctx, &req)
            } else {
                super::compare::run(ctx, &req)
            }
        })
    }
}

#[derive(Clone, Debug, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PreviewModelReq {
    /// Mesh file (`.glb`, `.gltf`, `.fbx`).
    pub input: String,
    /// Output PNG path.
    pub out: String,
    /// Comma-separated view names or count.
    #[serde(default)]
    pub views: Option<String>,
    /// Output tile/image width in pixels.
    #[serde(default)]
    pub width: Option<u32>,
    /// Output tile/image height in pixels.
    #[serde(default)]
    pub height: Option<u32>,
    /// Contact sheet column count.
    #[serde(default)]
    pub columns: Option<u32>,
    /// Camera elevation in degrees.
    #[serde(default)]
    pub elevation: Option<f64>,
    /// Camera azimuth in degrees.
    #[serde(default)]
    pub azimuth: Option<f64>,
    /// Hide edge wireframe overlay.
    #[serde(default)]
    pub no_edges: bool,
    /// Hide ground plane.
    #[serde(default)]
    pub no_ground: bool,
    /// Vertical field of view in degrees.
    #[serde(default)]
    pub fov: Option<f64>,
    /// Render unlit base color.
    #[serde(default)]
    pub unlit: bool,
    /// Write each view as its own PNG alongside the sheet.
    #[serde(default)]
    pub each: bool,
    /// Render UV layout instead of 3D views.
    #[serde(default)]
    pub uv: bool,
    /// UV layout image size in pixels.
    #[serde(default)]
    pub uv_size: Option<u32>,
    /// Animation clip name to pose.
    #[serde(default)]
    pub clip: Option<String>,
    /// Morph target weights expression.
    #[serde(default)]
    pub morph: Option<String>,
    /// Animation sample time in seconds.
    #[serde(default)]
    pub time: Option<f64>,
    /// Number of animation frames to sample.
    #[serde(default)]
    pub frames: Option<u32>,
    /// Optional environment image/preset path.
    #[serde(default)]
    pub env: Option<String>,
    /// Draw coordinate axes.
    #[serde(default)]
    pub axes: bool,
    /// OBJ unit scale in millimetres.
    #[serde(default)]
    pub unit_mm: Option<f64>,
    /// Up axis.
    #[serde(default)]
    pub up: Option<String>,
    /// Front axis.
    #[serde(default)]
    pub front: Option<String>,
    /// Treat input mesh as Z-up.
    #[serde(default)]
    pub z_up: bool,
}

pub struct PreviewModelAction;

impl Action for PreviewModelAction {
    type Req = PreviewModelReq;
    type Resp = Value;

    const NAME: &'static str = "preview.model";
    const CLI_PATH: &'static str = "preview model";
    const SUMMARY: &'static str = "Render model turntables, views or UV layouts with lighting mode, build, source and PNG hashes";
    const SCOPE: Scope = Scope::Author;
    const POSITIONALS: &'static [PositionalArg] = &[PositionalArg {
        field: "input",
        required: true,
        variadic: false,
    }];

    fn run(
        &self,
        ctx: &ProjectCtx,
        req: PreviewModelReq,
    ) -> Result<ActionOutput<Value>, OgCliError> {
        super::execute(ctx, &["/images"], || super::preview::run(ctx, &req))
    }
}

#[derive(Clone, Debug, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ProcessMeshReq {
    pub input: String,
    #[serde(default)]
    pub out: Option<String>,
    #[serde(default)]
    pub budget: Option<u32>,
    #[serde(default)]
    pub ratio: Option<f64>,
    #[serde(default)]
    pub merge_charts: Option<f64>,
    #[serde(default)]
    pub cross_color_borders: bool,
    #[serde(default)]
    pub intersections: bool,
    #[serde(default)]
    pub unwrap: bool,
    #[serde(default)]
    pub max_texture: Option<u32>,
    #[serde(default)]
    pub ktx2: bool,
    #[serde(default)]
    pub etc1s: bool,
    #[serde(default)]
    pub webp: bool,
    #[serde(default)]
    pub ktx2_rdo: Option<f64>,
    #[serde(default)]
    pub bake: Option<u32>,
    #[serde(default)]
    pub bake_distance: Option<f64>,
    #[serde(default)]
    pub unit_mm: Option<f64>,
    #[serde(default)]
    pub up: Option<String>,
    #[serde(default)]
    pub front: Option<String>,
    #[serde(default)]
    pub z_up: bool,
    #[serde(default)]
    pub holes_through: bool,
    #[serde(default)]
    pub weld: Option<f64>,
    #[serde(default)]
    pub weld_all: bool,
    #[serde(default)]
    pub floaters: Option<f64>,
    #[serde(default)]
    pub floater_size: Option<f64>,
    /// Split sheets touching at a point or sharing a non-manifold edge.
    #[serde(default)]
    pub non_manifold: bool,
    #[serde(default)]
    pub holes: Option<u32>,
    #[serde(default)]
    pub thicken: Option<f64>,
    #[serde(default)]
    pub fuse: bool,
    #[serde(default)]
    pub min_edge: Option<f64>,
    #[serde(default)]
    pub angle: Option<f64>,
    #[serde(default)]
    pub resolution: Option<u32>,
    #[serde(default)]
    pub padding: Option<u32>,
    #[serde(default)]
    pub shared: bool,
    #[serde(default)]
    pub conformal: bool,
    #[serde(default)]
    pub seams: bool,
    #[serde(default)]
    pub turn: Option<f64>,
    #[serde(default)]
    pub size: Option<String>,
    #[serde(default)]
    pub pivot: Option<String>,
    #[serde(default)]
    pub longest: Option<String>,
    #[serde(default)]
    pub height: Option<String>,
    #[serde(default)]
    pub width: Option<String>,
    #[serde(default)]
    pub depth: Option<String>,
    #[serde(default)]
    pub scale: Option<f64>,
}

pub struct ProcessMeshAction;

impl Action for ProcessMeshAction {
    type Req = ProcessMeshReq;
    type Resp = Value;

    const NAME: &'static str = "process.mesh";
    const CLI_PATH: &'static str = "process mesh";
    const SUMMARY: &'static str = "Process deterministic model geometry";
    const SCOPE: Scope = Scope::Author;
    const POSITIONALS: &'static [PositionalArg] = &[PositionalArg {
        field: "input",
        required: true,
        variadic: false,
    }];

    fn run(
        &self,
        ctx: &ProjectCtx,
        req: ProcessMeshReq,
    ) -> Result<ActionOutput<Value>, OgCliError> {
        super::execute(ctx, &[], || super::process::run(ctx, &req))
    }
}

#[derive(Clone, Debug, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ProcessRepairReq {
    pub input: String,
    #[serde(default)]
    pub out: Option<String>,
    #[serde(default)]
    pub intersections: bool,
    #[serde(default)]
    pub unit_mm: Option<f64>,
    #[serde(default)]
    pub up: Option<String>,
    #[serde(default)]
    pub front: Option<String>,
    #[serde(default)]
    pub z_up: bool,
    #[serde(default)]
    pub holes_through: bool,
    #[serde(default)]
    pub weld: Option<f64>,
    #[serde(default)]
    pub weld_all: bool,
    #[serde(default)]
    pub floaters: Option<f64>,
    #[serde(default)]
    pub floater_size: Option<f64>,
    /// Split sheets touching at a point or sharing a non-manifold edge.
    #[serde(default)]
    pub non_manifold: bool,
    #[serde(default)]
    pub holes: Option<u32>,
    #[serde(default)]
    pub thicken: Option<f64>,
    #[serde(default)]
    pub fuse: bool,
    #[serde(default)]
    pub min_edge: Option<f64>,
}

pub struct ProcessRepairAction;

impl Action for ProcessRepairAction {
    type Req = ProcessRepairReq;
    type Resp = Value;

    const NAME: &'static str = "process.repair";
    const CLI_PATH: &'static str = "process repair";
    const SUMMARY: &'static str = "Repair model mesh topology";
    const SCOPE: Scope = Scope::Author;
    const POSITIONALS: &'static [PositionalArg] = &[PositionalArg {
        field: "input",
        required: true,
        variadic: false,
    }];

    fn run(
        &self,
        ctx: &ProjectCtx,
        req: ProcessRepairReq,
    ) -> Result<ActionOutput<Value>, OgCliError> {
        super::execute(ctx, &[], || super::repair::run(ctx, &req))
    }
}

#[derive(Clone, Debug, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ProcessDecimateReq {
    pub input: String,
    /// With LODs, write one scene-preserving MSFT_lod GLB or separate OBJ files.
    #[serde(default)]
    pub out: Option<String>,
    #[serde(default)]
    pub ratio: Option<f64>,
    #[serde(default)]
    pub target: Option<u32>,
    #[serde(default)]
    pub max_error: Option<f64>,
    #[serde(default)]
    pub lock_border: bool,
    #[serde(default)]
    pub merge_charts: Option<f64>,
    #[serde(default)]
    pub cross_color_borders: bool,
    /// Reduced levels after the full mesh. Use --ratio 0.5 --lods 2 or --target N --lods 2.
    #[serde(default)]
    pub lods: Option<u32>,
    /// Falling fractions of LOD0, e.g. 0.5,0.2. A GLB includes LOD0 automatically (optional leading 1).
    #[serde(default)]
    pub lod_ratios: Option<String>,
    #[serde(default)]
    pub backend: Option<String>,
    #[serde(default)]
    pub unit_mm: Option<f64>,
    #[serde(default)]
    pub up: Option<String>,
    #[serde(default)]
    pub front: Option<String>,
    #[serde(default)]
    pub z_up: bool,
}

pub struct ProcessDecimateAction;

impl Action for ProcessDecimateAction {
    type Req = ProcessDecimateReq;
    type Resp = Value;

    const NAME: &'static str = "process.decimate";
    const CLI_PATH: &'static str = "process decimate";
    const SUMMARY: &'static str = "Decimate geometry. For one MSFT_lod GLB: og process decimate source.glb --lod-ratios 0.5,0.2 --out model.glb. Import without lods";
    const SCOPE: Scope = Scope::Author;
    const POSITIONALS: &'static [PositionalArg] = &[PositionalArg {
        field: "input",
        required: true,
        variadic: false,
    }];

    fn run(
        &self,
        ctx: &ProjectCtx,
        req: ProcessDecimateReq,
    ) -> Result<ActionOutput<Value>, OgCliError> {
        super::execute(ctx, &[], || super::decimate::run(ctx, &req))
    }
}

#[derive(Clone, Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct EditModelReq {
    /// Source GLB or glTF.
    pub input: String,
    /// Destination GLB. Applies the edit to every level.
    pub out: String,
}

pub struct SmoothNormalsAction;
impl Action for SmoothNormalsAction {
    type Req = EditModelReq;
    type Resp = Value;
    const NAME: &'static str = "process.smooth-normals";
    const CLI_PATH: &'static str = "process smooth-normals";
    const SUMMARY: &'static str = "Rebuild area-weighted normals across UV seams and regenerate tangent frames. Example: og process smooth-normals source.glb --out smooth.glb";
    const SCOPE: Scope = Scope::Author;
    const POSITIONALS: &'static [PositionalArg] = ProcessDecimateAction::POSITIONALS;
    fn run(&self, ctx: &ProjectCtx, req: EditModelReq) -> Result<ActionOutput<Value>, OgCliError> {
        super::execute(ctx, &[], || {
            super::source::edit(
                &super::source::Local,
                &ctx.resolve_caller_path(&req.input),
                &ctx.resolve_caller_path(&req.out),
                og_cook::cook::asset::Edit::SmoothNormals,
            )
        })
    }
}

#[derive(Clone, Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct GarmentReq {
    pub input: String,
    /// JSON: mesh, primitive, freedom (source vertex index to 0..1, omitted vertices pinned, preview:true for red/blue) and/or bones in parent-first order. Each bone has name, parent joint name, head and tail XYZ in POSITION space, and weights mapping source vertex indices to fractions of the parent's current weight. A fraction below 1 needs a free joint slot.
    pub rig: String,
    pub out: String,
}

pub struct GarmentAction;
impl Action for GarmentAction {
    type Req = GarmentReq;
    type Resp = Value;
    const NAME: &'static str = "process.garment";
    const CLI_PATH: &'static str = "process garment";
    const SUMMARY: &'static str = "Paint og.Garment cloth freedom or bind og.SpringBone chains before LODs. Example: og process garment source.glb --rig cuffs.json --out rigged.glb";
    const SCOPE: Scope = Scope::Author;
    const POSITIONALS: &'static [PositionalArg] = ProcessDecimateAction::POSITIONALS;
    fn run(&self, ctx: &ProjectCtx, req: GarmentReq) -> Result<ActionOutput<Value>, OgCliError> {
        use super::source::{Files, Local};
        super::execute(ctx, &[], || {
            let bytes = Local.read(&ctx.resolve_caller_path(&req.rig))?;
            let rig = serde_json::from_slice(&bytes)
                .map_err(|e| super::Failure::Usage(format!("{}: {e}", req.rig)))?;
            super::source::edit(
                &Local,
                &ctx.resolve_caller_path(&req.input),
                &ctx.resolve_caller_path(&req.out),
                og_cook::cook::asset::Edit::Garment(rig),
            )
        })
    }
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct FaceReq {
    /// One neutral human in a self-contained GLB (+Y up, +Z forward). Require UV0 and an embedded base colour image. No masks, flat or vertex colours alone, or existing facial animation.
    pub input: String,
    /// Edit the numbered front pixels from top left. Mark each lid at the iris centre, excluding lashes and liner, then the lip corners, seal and chin.
    pub landmarks: Option<String>,
    /// Multiply each eye's visible iris fraction (0.5 to 1.2, default 1) without limiting blinks. Try 0.8 if the upper lids cover much of the iris and the fitted eyes look too round.
    pub opening: Option<f64>,
    /// Override the sampled iris colour with six sRGB hex digits, e.g. 293940.
    pub iris: Option<String>,
    /// New GLB. --dry-run only writes .points.png and .points.json next to this path.
    pub out: Option<String>,
}

pub struct FaceAction;
impl Action for FaceAction {
    type Req = FaceReq;
    type Resp = Value;
    const NAME: &'static str = "process.face";
    const CLI_PATH: &'static str = "process face";
    const SUMMARY: &'static str = "Fit expressions and gaze to a textured GLB. Run with --dry-run, then --landmarks actor.points.json --out talking.glb. Compare the source and poses in talking.check.png.";
    const SCOPE: Scope = Scope::Author;
    const POSITIONALS: &'static [PositionalArg] = ProcessDecimateAction::POSITIONALS;
    fn run(&self, ctx: &ProjectCtx, req: FaceReq) -> Result<ActionOutput<Value>, OgCliError> {
        super::execute(ctx, &["/image"], || super::face::run(ctx, req))
    }
}

#[derive(Clone, Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct SkeletonReq {
    /// Source GLB or glTF without a skeleton, standing on its feet and facing +Z, in metres.
    pub input: String,
    /// JSON with what a model import's `skeleton` takes: body, joints, parts, hem, bones. Absent, all is measured.
    pub spec: Option<String>,
    pub out: String,
}

pub struct SkeletonAction;
impl Action for SkeletonAction {
    type Req = SkeletonReq;
    type Resp = Value;
    const NAME: &'static str = "process.skeleton";
    const CLI_PATH: &'static str = "process skeleton";
    const SUMMARY: &'static str = "Give a model without bones a measured skeleton and skin weights, as `skeleton: {}` on its import does. `notes` prints the joints; `skinStretch` the largest edge stretch in each stress pose. The file is for looking at: a game imports the source itself with `skeleton: {}`, for only an import fits the weights to the clips it plays. Example: og process skeleton hero.glb --out rigged.glb";
    const SCOPE: Scope = Scope::Author;
    const POSITIONALS: &'static [PositionalArg] = ProcessDecimateAction::POSITIONALS;
    fn run(&self, ctx: &ProjectCtx, req: SkeletonReq) -> Result<ActionOutput<Value>, OgCliError> {
        use super::source::{Files, Local};
        super::execute(ctx, &[], || {
            let spec = match &req.spec {
                Some(path) => Local.read(&ctx.resolve_caller_path(path))?,
                None => b"{}".to_vec(),
            };
            let spec = serde_json::from_slice(&spec).map_err(|e| {
                super::Failure::Usage(format!("{}: {e}", req.spec.as_deref().unwrap_or("{}")))
            })?;
            let made = super::source::edit(
                &Local,
                &ctx.resolve_caller_path(&req.input),
                &ctx.resolve_caller_path(&req.out),
                og_cook::cook::asset::Edit::Skeleton(&spec),
            )?;
            let mut report: Value = serde_json::from_str(&made).map_err(super::failed)?;
            let given = req.spec.as_deref().map_or("{}".into(), |p| {
                format!("<what {p} holds, its places moved as height and pivot move the model>")
            });
            report["next"] = serde_json::json!([format!(
                "These weights have met no clip, and a walk or run can stretch them more than ten times over. In a game import the source, not this file: file.import({{ kind: 'model', source: '{}', skeleton: {given} }}), with the clips it plays in `animation` (libraries and moves are for a person). The cook then fits the weights to every one of them. To import this file all the same, name its clips there too and set relaxSkin: true; og process relax-skin sees no library's clips.",
                req.input
            )]);
            Ok(report.to_string())
        })
    }
}

#[derive(Clone, Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct WearReq {
    /// The body: a GLB or glTF with its skeleton and skin weights.
    pub input: String,
    /// The clothes, comma-separated GLB or glTF files, each where the body wears it in its rest pose.
    pub clothes: String,
    /// Destination GLB: the body with each garment as a mesh of its own.
    pub out: String,
    /// Leave the skin under the clothes where it is, as `keepBody` on an import does.
    #[serde(default)]
    pub keep_body: bool,
}

pub struct WearAction;
impl Action for WearAction {
    type Req = WearReq;
    type Resp = Value;
    const NAME: &'static str = "process.wear";
    const CLI_PATH: &'static str = "process wear";
    const SUMMARY: &'static str = "Put clothes on a body's skeleton, with or without weights of their own, as `wear` on its import does. `notes` says how much of each lies on the body and which mesh it is; `skinStretch` the largest edge stretch in each stress pose. Example: og process wear hero.glb --clothes coat.glb,trousers.glb --out dressed.glb";
    const SCOPE: Scope = Scope::Author;
    const POSITIONALS: &'static [PositionalArg] = ProcessDecimateAction::POSITIONALS;
    fn run(&self, ctx: &ProjectCtx, req: WearReq) -> Result<ActionOutput<Value>, OgCliError> {
        use super::source::{Files, Local, resolver};
        super::execute(ctx, &[], || {
            let files: Vec<_> = (req.clothes.split(',').map(str::trim))
                .filter(|f| !f.is_empty())
                .map(|f| ctx.resolve_caller_path(f))
                .collect();
            if files.is_empty() {
                return Err(super::Failure::Usage("--clothes names no file".into()));
            }
            let reads: Vec<_> = files.iter().map(|f| resolver(&Local, f)).collect();
            let mut pieces = Vec::new();
            for (file, read) in files.iter().zip(&reads) {
                pieces.push(og_cook::cook::wear::Piece {
                    name: file
                        .file_stem()
                        .map_or_else(String::new, |s| s.to_string_lossy().into_owned()),
                    bytes: Local.read(file)?,
                    read,
                });
            }
            super::source::edit(
                &Local,
                &ctx.resolve_caller_path(&req.input),
                &ctx.resolve_caller_path(&req.out),
                og_cook::cook::asset::Edit::Wear {
                    pieces,
                    keep_body: req.keep_body,
                },
            )
        })
    }
}

pub struct RelaxSkinAction;
impl Action for RelaxSkinAction {
    type Req = EditModelReq;
    type Resp = Value;
    const NAME: &'static str = "process.relax-skin";
    const CLI_PATH: &'static str = "process relax-skin";
    const SUMMARY: &'static str = "Relax skin weights using detected joint regions and report stress poses. Example: og process relax-skin source.glb --out relaxed.glb";
    const SCOPE: Scope = Scope::Author;
    const POSITIONALS: &'static [PositionalArg] = ProcessDecimateAction::POSITIONALS;
    fn run(&self, ctx: &ProjectCtx, req: EditModelReq) -> Result<ActionOutput<Value>, OgCliError> {
        super::execute(ctx, &[], || {
            super::source::edit(
                &super::source::Local,
                &ctx.resolve_caller_path(&req.input),
                &ctx.resolve_caller_path(&req.out),
                og_cook::cook::asset::Edit::RelaxSkin,
            )
        })
    }
}

#[derive(Clone, Debug, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ProcessUnwrapReq {
    pub input: String,
    #[serde(default)]
    pub out: Option<String>,
    #[serde(default)]
    pub angle: Option<f64>,
    #[serde(default)]
    pub resolution: Option<u32>,
    #[serde(default)]
    pub padding: Option<u32>,
    #[serde(default)]
    pub shared: bool,
    #[serde(default)]
    pub conformal: bool,
    #[serde(default)]
    pub seams: bool,
    #[serde(default)]
    pub backend: Option<String>,
    #[serde(default)]
    pub unit_mm: Option<f64>,
    #[serde(default)]
    pub up: Option<String>,
    #[serde(default)]
    pub front: Option<String>,
    #[serde(default)]
    pub z_up: bool,
}

pub struct ProcessUnwrapAction;

impl Action for ProcessUnwrapAction {
    type Req = ProcessUnwrapReq;
    type Resp = Value;

    const NAME: &'static str = "process.unwrap";
    const CLI_PATH: &'static str = "process unwrap";
    const SUMMARY: &'static str = "Unwrap model UV charts";
    const SCOPE: Scope = Scope::Author;
    const POSITIONALS: &'static [PositionalArg] = &[PositionalArg {
        field: "input",
        required: true,
        variadic: false,
    }];

    fn run(
        &self,
        ctx: &ProjectCtx,
        req: ProcessUnwrapReq,
    ) -> Result<ActionOutput<Value>, OgCliError> {
        super::execute(ctx, &[], || super::unwrap::run(ctx, &req))
    }
}

#[derive(Clone, Debug, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ProcessPlaceReq {
    pub input: String,
    #[serde(default)]
    pub out: Option<String>,
    #[serde(default)]
    pub turn: Option<f64>,
    #[serde(default)]
    pub size: Option<String>,
    #[serde(default)]
    pub pivot: Option<String>,
    #[serde(default)]
    pub longest: Option<String>,
    #[serde(default)]
    pub height: Option<String>,
    #[serde(default)]
    pub width: Option<String>,
    #[serde(default)]
    pub depth: Option<String>,
    #[serde(default)]
    pub scale: Option<f64>,
    #[serde(default)]
    pub unit_mm: Option<f64>,
    #[serde(default)]
    pub up: Option<String>,
    #[serde(default)]
    pub front: Option<String>,
    #[serde(default)]
    pub z_up: bool,
}

pub struct ProcessPlaceAction;

impl Action for ProcessPlaceAction {
    type Req = ProcessPlaceReq;
    type Resp = Value;

    const NAME: &'static str = "process.place";
    const CLI_PATH: &'static str = "process place";
    const SUMMARY: &'static str = "Normalize model scale, pivot and orientation";
    const SCOPE: Scope = Scope::Author;
    const POSITIONALS: &'static [PositionalArg] = &[PositionalArg {
        field: "input",
        required: true,
        variadic: false,
    }];

    fn run(
        &self,
        ctx: &ProjectCtx,
        req: ProcessPlaceReq,
    ) -> Result<ActionOutput<Value>, OgCliError> {
        super::execute(ctx, &[], || super::place::run(ctx, &req))
    }
}

#[derive(Clone, Debug, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ProcessCollideReq {
    pub input: String,
    #[serde(default)]
    pub out: Option<String>,
    #[serde(default)]
    pub hulls: Option<u32>,
    #[serde(default)]
    pub concavity: Option<f64>,
    #[serde(default)]
    pub max_vertices: Option<u32>,
    #[serde(default)]
    pub no_merge: bool,
    #[serde(default)]
    pub unit_mm: Option<f64>,
    #[serde(default)]
    pub up: Option<String>,
    #[serde(default)]
    pub front: Option<String>,
    #[serde(default)]
    pub z_up: bool,
}

pub struct ProcessCollideAction;

impl Action for ProcessCollideAction {
    type Req = ProcessCollideReq;
    type Resp = Value;

    const NAME: &'static str = "process.collide";
    const CLI_PATH: &'static str = "process collide";
    const SUMMARY: &'static str = "Generate convex collision hulls for a model";
    const SCOPE: Scope = Scope::Author;
    const POSITIONALS: &'static [PositionalArg] = &[PositionalArg {
        field: "input",
        required: true,
        variadic: false,
    }];

    fn run(
        &self,
        ctx: &ProjectCtx,
        req: ProcessCollideReq,
    ) -> Result<ActionOutput<Value>, OgCliError> {
        super::execute(ctx, &[], || super::collide::run(ctx, &req))
    }
}

#[derive(Clone, Debug, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct BakeTexturesReq {
    /// Mesh file with UVs (`.glb`, `.gltf`, `.fbx`).
    pub input: String,
    /// Projected concept views (`<view>=<path>`).
    #[serde(default)]
    pub project: Vec<String>,
    /// Output texture size in pixels.
    #[serde(default)]
    pub size: Option<u32>,
    /// Projection render view size in pixels.
    #[serde(default)]
    pub view_size: Option<u32>,
    /// Output directory for the textures and GLB.
    #[serde(default)]
    pub out: Option<String>,
}

pub struct BakeTexturesAction;

impl Action for BakeTexturesAction {
    type Req = BakeTexturesReq;
    type Resp = Value;

    const NAME: &'static str = "bake.textures";
    const CLI_PATH: &'static str = "bake textures";
    const SUMMARY: &'static str = "Bake concept views into model UVs";
    const SCOPE: Scope = Scope::Author;
    const POSITIONALS: &'static [PositionalArg] = &[PositionalArg {
        field: "input",
        required: true,
        variadic: false,
    }];

    fn run(
        &self,
        ctx: &ProjectCtx,
        req: BakeTexturesReq,
    ) -> Result<ActionOutput<Value>, OgCliError> {
        super::execute(ctx, &[], || super::bake::run(ctx, &req))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn mode_specific_errors_precede_mesh_io() {
        let ctx = ProjectCtx::from_env(None, false, None, true).unwrap();
        let inspect = serde_json::from_value(json!({
            "input": "missing.glb", "compare": ["front=a.png"], "axes": true
        }))
        .unwrap();
        let err = InspectModelAction.run(&ctx, inspect).unwrap_err();
        assert_eq!(err.code, "CLI_INVALID_ARGS");
        assert_eq!(err.message, "--axes cannot be combined with --compare");

        let preview = serde_json::from_value(json!({
            "input": "missing.glb", "out": "views", "views": "front,right", "height": 0
        }))
        .unwrap();
        let err = PreviewModelAction.run(&ctx, preview).unwrap_err();
        assert_eq!(err.code, "CLI_INVALID_ARGS");
        assert!(
            err.message
                .starts_with("--height does not go with named --views"),
            "{}",
            err.message
        );
    }

    #[test]
    fn collide_no_merge_does_not_consume_the_import_unit() {
        let mut ctx = ProjectCtx::from_env(None, false, None, true).unwrap();
        ctx.caller_cwd.push("mesh-inputs");
        let req = serde_json::from_value(json!({
            "input": "missing.glb", "noMerge": true, "unitMm": 10
        }))
        .unwrap();
        let err = ProcessCollideAction.run(&ctx, req).unwrap_err();
        assert_eq!(err.code, "CLI_MODEL_ERROR");
        assert!(
            err.message
                .starts_with(&ctx.caller_cwd.join("missing.glb").display().to_string())
        );
    }
}
