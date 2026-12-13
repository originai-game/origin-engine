//! Typed `Action` implementations for `model::*` commands (`inspect.model`,
//! `preview.model`, and in Phase B3.4 the remaining `process.*` / `bake.textures`).

use crate::action::{Action, ActionOutput, PositionalArg, ProjectCtx, Scope};
use crate::output_error::OgCliError;
use og_core::reflect::source::schemars::{self, JsonSchema};
use serde::Deserialize;
use serde_json::Value;

fn resolve_str(ctx: &ProjectCtx, raw: &str) -> String {
    ctx.resolve_caller_path(raw).to_string_lossy().into_owned()
}

fn push_flag(argv: &mut Vec<String>, flag: &str, enabled: bool) {
    if enabled {
        argv.push(flag.to_owned());
    }
}

fn push_opt<T: ToString>(argv: &mut Vec<String>, flag: &str, val: Option<T>) {
    if let Some(v) = val {
        argv.push(flag.to_owned());
        argv.push(v.to_string());
    }
}

#[derive(Clone, Debug, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct InspectModelReq {
    /// Model program (checked `.ts` or kernel JSON) or mesh (`.glb`, `.gltf`).
    pub input: String,
    /// Re-import an exported .glb and compare file digests, geometry, bounds (metres, +Y up), materials, UVs and part names. For views use `og preview model export.glb --views front,left,top --out views/`.
    #[serde(default)]
    pub round_trip: Option<String>,
    /// Measure posed skeleton/morph state.
    #[serde(default)]
    pub posed: bool,
    /// Report principal axes.
    #[serde(default)]
    pub axes: bool,
    /// Reference view images to compare (`<view>=<path>` or `<path>`).
    #[serde(default)]
    pub compare: Vec<String>,
    /// Single view name to compare.
    #[serde(default)]
    pub view: Option<String>,
    /// Check mesh self-intersections.
    #[serde(default)]
    pub intersections: bool,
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
    /// Include UV statistics.
    #[serde(default)]
    pub uvs: bool,
}

pub struct InspectModelAction;

impl Action for InspectModelAction {
    type Req = InspectModelReq;
    type Resp = Value;

    const NAME: &'static str = "inspect.model";
    const CLI_PATH: &'static str = "inspect model";
    const SUMMARY: &'static str = "Measure a model and compare views or an exported GLB";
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
        let mut argv = vec![resolve_str(ctx, &req.input)];
        push_flag(&mut argv, "--posed", req.posed);
        push_flag(&mut argv, "--axes", req.axes);
        let has_compare = !req.compare.is_empty();
        if req.round_trip.is_some() && (has_compare || req.posed) {
            return Err(OgCliError::new(
                "CLI_INVALID_ARGS",
                "--round-trip compares rest geometry; use --compare or --posed separately",
            ));
        }
        push_resolved(&mut argv, ctx, "--round-trip", req.round_trip.as_deref());
        for c in &req.compare {
            let resolved = if let Some((k, p)) = c.split_once('=') {
                format!("{k}={}", resolve_str(ctx, p))
            } else {
                resolve_str(ctx, c)
            };
            argv.push("--image".to_owned());
            argv.push(resolved);
        }
        push_opt(&mut argv, "--view", req.view.as_deref());
        push_flag(&mut argv, "--intersections", req.intersections);
        push_opt(&mut argv, "--unit-mm", req.unit_mm);
        push_opt(&mut argv, "--up", req.up.as_deref());
        push_opt(&mut argv, "--front", req.front.as_deref());
        push_flag(&mut argv, "--z-up", req.z_up);
        push_flag(&mut argv, "--uvs", req.uvs);
        super::run_typed(
            ctx,
            &argv,
            &["/views"],
            if has_compare {
                super::compare::run
            } else {
                super::measure::run
            },
        )
    }
}

#[derive(Clone, Debug, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PreviewModelReq {
    /// Model program or mesh file.
    pub input: String,
    /// Output PNG path, or a directory for named views.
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
    /// Include UV statistics.
    #[serde(default)]
    pub uvs: bool,
}

pub struct PreviewModelAction;

impl Action for PreviewModelAction {
    type Req = PreviewModelReq;
    type Resp = Value;

    const NAME: &'static str = "preview.model";
    const CLI_PATH: &'static str = "preview model";
    const SUMMARY: &'static str = "Render model turntables, views or UV layouts";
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
        let mut argv = vec![resolve_str(ctx, &req.input)];
        push_opt(&mut argv, "--out", Some(resolve_str(ctx, &req.out)));
        push_opt(&mut argv, "--views", req.views.as_deref());
        push_opt(&mut argv, "--width", req.width);
        push_opt(&mut argv, "--height", req.height);
        push_opt(&mut argv, "--columns", req.columns);
        push_opt(&mut argv, "--elevation", req.elevation);
        push_opt(&mut argv, "--azimuth", req.azimuth);
        push_flag(&mut argv, "--no-edges", req.no_edges);
        push_flag(&mut argv, "--no-ground", req.no_ground);
        push_opt(&mut argv, "--fov", req.fov);
        push_flag(&mut argv, "--unlit", req.unlit);
        push_flag(&mut argv, "--each", req.each);
        push_flag(&mut argv, "--uv", req.uv);
        push_opt(&mut argv, "--uv-size", req.uv_size);
        push_opt(&mut argv, "--clip", req.clip.as_deref());
        push_opt(&mut argv, "--morph", req.morph.as_deref());
        push_opt(&mut argv, "--time", req.time);
        push_opt(&mut argv, "--frames", req.frames);
        push_opt(
            &mut argv,
            "--env",
            req.env.as_deref().map(|e| resolve_str(ctx, e)),
        );
        push_flag(&mut argv, "--axes", req.axes);
        push_opt(&mut argv, "--unit-mm", req.unit_mm);
        push_opt(&mut argv, "--up", req.up.as_deref());
        push_opt(&mut argv, "--front", req.front.as_deref());
        push_flag(&mut argv, "--z-up", req.z_up);
        push_flag(&mut argv, "--uvs", req.uvs);
        super::run_typed(ctx, &argv, &["/images"], super::preview::run)
    }
}

fn push_resolved(argv: &mut Vec<String>, ctx: &ProjectCtx, flag: &str, path: Option<&str>) {
    if let Some(p) = path {
        argv.push(flag.to_owned());
        argv.push(resolve_str(ctx, p));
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
        let mut argv = vec![resolve_str(ctx, &req.input)];
        push_resolved(&mut argv, ctx, "--out", req.out.as_deref());
        push_opt(&mut argv, "--budget", req.budget);
        push_opt(&mut argv, "--ratio", req.ratio);
        push_opt(&mut argv, "--merge-charts", req.merge_charts);
        push_flag(&mut argv, "--cross-color-borders", req.cross_color_borders);
        push_flag(&mut argv, "--intersections", req.intersections);
        push_flag(&mut argv, "--unwrap", req.unwrap);
        push_opt(&mut argv, "--max-texture", req.max_texture);
        push_flag(&mut argv, "--ktx2", req.ktx2);
        push_flag(&mut argv, "--etc1s", req.etc1s);
        push_flag(&mut argv, "--webp", req.webp);
        push_opt(&mut argv, "--ktx2-rdo", req.ktx2_rdo);
        push_opt(&mut argv, "--bake", req.bake);
        push_opt(&mut argv, "--bake-distance", req.bake_distance);
        push_opt(&mut argv, "--unit-mm", req.unit_mm);
        push_opt(&mut argv, "--up", req.up.as_deref());
        push_opt(&mut argv, "--front", req.front.as_deref());
        push_flag(&mut argv, "--z-up", req.z_up);
        push_flag(&mut argv, "--holes-through", req.holes_through);
        push_opt(&mut argv, "--weld", req.weld);
        push_flag(&mut argv, "--weld-all", req.weld_all);
        push_opt(&mut argv, "--floaters", req.floaters);
        push_opt(&mut argv, "--floater-size", req.floater_size);
        push_flag(&mut argv, "--non-manifold", req.non_manifold);
        push_opt(&mut argv, "--holes", req.holes);
        push_opt(&mut argv, "--thicken", req.thicken);
        push_flag(&mut argv, "--fuse", req.fuse);
        push_opt(&mut argv, "--min-edge", req.min_edge);
        push_opt(&mut argv, "--angle", req.angle);
        push_opt(&mut argv, "--resolution", req.resolution);
        push_opt(&mut argv, "--padding", req.padding);
        push_flag(&mut argv, "--shared", req.shared);
        push_flag(&mut argv, "--conformal", req.conformal);
        push_flag(&mut argv, "--seams", req.seams);
        push_opt(&mut argv, "--turn", req.turn);
        push_opt(&mut argv, "--size", req.size.as_deref());
        push_opt(&mut argv, "--pivot", req.pivot.as_deref());
        push_opt(&mut argv, "--longest", req.longest.as_deref());
        push_opt(&mut argv, "--height", req.height.as_deref());
        push_opt(&mut argv, "--width", req.width.as_deref());
        push_opt(&mut argv, "--depth", req.depth.as_deref());
        push_opt(&mut argv, "--scale", req.scale);
        super::run_typed(ctx, &argv, &[], super::process::run)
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
        let mut argv = vec![resolve_str(ctx, &req.input)];
        push_resolved(&mut argv, ctx, "--out", req.out.as_deref());
        push_flag(&mut argv, "--intersections", req.intersections);
        push_opt(&mut argv, "--unit-mm", req.unit_mm);
        push_opt(&mut argv, "--up", req.up.as_deref());
        push_opt(&mut argv, "--front", req.front.as_deref());
        push_flag(&mut argv, "--z-up", req.z_up);
        push_flag(&mut argv, "--holes-through", req.holes_through);
        push_opt(&mut argv, "--weld", req.weld);
        push_flag(&mut argv, "--weld-all", req.weld_all);
        push_opt(&mut argv, "--floaters", req.floaters);
        push_opt(&mut argv, "--floater-size", req.floater_size);
        push_flag(&mut argv, "--non-manifold", req.non_manifold);
        push_opt(&mut argv, "--holes", req.holes);
        push_opt(&mut argv, "--thicken", req.thicken);
        push_flag(&mut argv, "--fuse", req.fuse);
        push_opt(&mut argv, "--min-edge", req.min_edge);
        super::run_typed(ctx, &argv, &[], super::repair::run)
    }
}

#[derive(Clone, Debug, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ProcessDecimateReq {
    pub input: String,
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
    #[serde(default)]
    pub lods: Option<u32>,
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
    const SUMMARY: &'static str = "Decimate model geometry and generate LODs";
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
        let mut argv = vec![resolve_str(ctx, &req.input)];
        push_resolved(&mut argv, ctx, "--out", req.out.as_deref());
        push_opt(&mut argv, "--ratio", req.ratio);
        push_opt(&mut argv, "--target", req.target);
        push_opt(&mut argv, "--max-error", req.max_error);
        push_flag(&mut argv, "--lock-border", req.lock_border);
        push_opt(&mut argv, "--merge-charts", req.merge_charts);
        push_flag(&mut argv, "--cross-color-borders", req.cross_color_borders);
        push_opt(&mut argv, "--lods", req.lods);
        push_opt(&mut argv, "--lod-ratios", req.lod_ratios.as_deref());
        push_opt(&mut argv, "--backend", req.backend.as_deref());
        push_opt(&mut argv, "--unit-mm", req.unit_mm);
        push_opt(&mut argv, "--up", req.up.as_deref());
        push_opt(&mut argv, "--front", req.front.as_deref());
        push_flag(&mut argv, "--z-up", req.z_up);
        super::run_typed(ctx, &argv, &[], super::decimate::run)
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
        let mut argv = vec![resolve_str(ctx, &req.input)];
        push_resolved(&mut argv, ctx, "--out", req.out.as_deref());
        push_opt(&mut argv, "--angle", req.angle);
        push_opt(&mut argv, "--resolution", req.resolution);
        push_opt(&mut argv, "--padding", req.padding);
        push_flag(&mut argv, "--shared", req.shared);
        push_flag(&mut argv, "--conformal", req.conformal);
        push_flag(&mut argv, "--seams", req.seams);
        push_opt(&mut argv, "--backend", req.backend.as_deref());
        push_opt(&mut argv, "--unit-mm", req.unit_mm);
        push_opt(&mut argv, "--up", req.up.as_deref());
        push_opt(&mut argv, "--front", req.front.as_deref());
        push_flag(&mut argv, "--z-up", req.z_up);
        super::run_typed(ctx, &argv, &[], super::unwrap::run)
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
        let mut argv = vec![resolve_str(ctx, &req.input)];
        push_resolved(&mut argv, ctx, "--out", req.out.as_deref());
        push_opt(&mut argv, "--turn", req.turn);
        push_opt(&mut argv, "--size", req.size.as_deref());
        push_opt(&mut argv, "--pivot", req.pivot.as_deref());
        push_opt(&mut argv, "--longest", req.longest.as_deref());
        push_opt(&mut argv, "--height", req.height.as_deref());
        push_opt(&mut argv, "--width", req.width.as_deref());
        push_opt(&mut argv, "--depth", req.depth.as_deref());
        push_opt(&mut argv, "--scale", req.scale);
        push_opt(&mut argv, "--unit-mm", req.unit_mm);
        push_opt(&mut argv, "--up", req.up.as_deref());
        push_opt(&mut argv, "--front", req.front.as_deref());
        push_flag(&mut argv, "--z-up", req.z_up);
        super::run_typed(ctx, &argv, &[], super::place::run)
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
        let mut argv = vec![resolve_str(ctx, &req.input)];
        push_resolved(&mut argv, ctx, "--out", req.out.as_deref());
        push_opt(&mut argv, "--hulls", req.hulls);
        push_opt(&mut argv, "--concavity", req.concavity);
        push_opt(&mut argv, "--max-vertices", req.max_vertices);
        push_flag(&mut argv, "--no-merge", req.no_merge);
        push_opt(&mut argv, "--unit-mm", req.unit_mm);
        push_opt(&mut argv, "--up", req.up.as_deref());
        push_opt(&mut argv, "--front", req.front.as_deref());
        push_flag(&mut argv, "--z-up", req.z_up);
        super::run_typed(ctx, &argv, &[], super::collide::run)
    }
}

#[derive(Clone, Debug, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ProcessRigReq {
    pub input: String,
    #[serde(default)]
    pub out: Option<String>,
    #[serde(default)]
    pub skeleton: Option<String>,
    #[serde(default)]
    pub check_clip: bool,
    #[serde(default)]
    pub unit_mm: Option<f64>,
    #[serde(default)]
    pub up: Option<String>,
    #[serde(default)]
    pub front: Option<String>,
    #[serde(default)]
    pub z_up: bool,
}

pub struct ProcessRigAction;

impl Action for ProcessRigAction {
    type Req = ProcessRigReq;
    type Resp = Value;

    const NAME: &'static str = "process.rig";
    const CLI_PATH: &'static str = "process rig";
    const SUMMARY: &'static str = "Bind or verify a model skeleton rig";
    const SCOPE: Scope = Scope::Author;
    const POSITIONALS: &'static [PositionalArg] = &[PositionalArg {
        field: "input",
        required: true,
        variadic: false,
    }];

    fn run(&self, ctx: &ProjectCtx, req: ProcessRigReq) -> Result<ActionOutput<Value>, OgCliError> {
        let mut argv = vec![resolve_str(ctx, &req.input)];
        push_resolved(&mut argv, ctx, "--out", req.out.as_deref());
        push_resolved(&mut argv, ctx, "--skeleton", req.skeleton.as_deref());
        push_flag(&mut argv, "--check-clip", req.check_clip);
        push_opt(&mut argv, "--unit-mm", req.unit_mm);
        push_opt(&mut argv, "--up", req.up.as_deref());
        push_opt(&mut argv, "--front", req.front.as_deref());
        push_flag(&mut argv, "--z-up", req.z_up);
        super::run_typed(ctx, &argv, &[], super::rig::run)
    }
}

#[derive(Clone, Debug, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ProcessProgramReq {
    pub input: String,
    #[serde(default)]
    pub uvs: bool,
}

pub struct ProcessProgramAction;

impl Action for ProcessProgramAction {
    type Req = ProcessProgramReq;
    type Resp = Value;

    const NAME: &'static str = "process.program";
    const CLI_PATH: &'static str = "process program";
    const SUMMARY: &'static str = "Evaluate a procedural model program";
    const SCOPE: Scope = Scope::Author;
    const POSITIONALS: &'static [PositionalArg] = &[PositionalArg {
        field: "input",
        required: true,
        variadic: false,
    }];

    fn run(
        &self,
        ctx: &ProjectCtx,
        req: ProcessProgramReq,
    ) -> Result<ActionOutput<Value>, OgCliError> {
        let mut argv = vec![resolve_str(ctx, &req.input)];
        push_flag(&mut argv, "--uvs", req.uvs);
        super::run_typed(ctx, &argv, &[], super::build::run)
    }
}

#[derive(Clone, Debug, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct BakeTexturesReq {
    pub input: String,
    /// Projected concept views (`<view>=<path>` or `<path>`).
    #[serde(default)]
    pub project: Vec<String>,
    /// Source model file for texture transfer.
    #[serde(default)]
    pub from: Option<String>,
    /// Output texture size in pixels.
    #[serde(default)]
    pub size: Option<u32>,
    /// Projection render view size in pixels.
    #[serde(default)]
    pub view_size: Option<u32>,
    /// Output image or GLB path.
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
        let mut argv = vec![resolve_str(ctx, &req.input)];
        for p in &req.project {
            let resolved = if let Some((k, path)) = p.split_once('=') {
                format!("{k}={}", resolve_str(ctx, path))
            } else {
                resolve_str(ctx, p)
            };
            argv.push("--project".to_owned());
            argv.push(resolved);
        }
        push_resolved(&mut argv, ctx, "--from", req.from.as_deref());
        push_opt(&mut argv, "--size", req.size);
        push_opt(&mut argv, "--view-size", req.view_size);
        push_resolved(&mut argv, ctx, "--out", req.out.as_deref());
        super::run_typed(ctx, &argv, &[], super::bake::run)
    }
}
