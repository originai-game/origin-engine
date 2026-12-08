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
    /// Model program or mesh file (`.glb`, `.gltf`, `.obj`, `.fbx`).
    pub input: String,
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
    const SUMMARY: &'static str = "Measure a model and compare requested views";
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
