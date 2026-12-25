//! `og preview vfx <content-id>... [--project DIR] [--out DIR] [--size WxH]
//! [--params '{"power":0.5}'] [--seed 42] [--release SECONDS] [--live PORT]
//! [--hud [--unit PX]] [--layered] [--layers 0,2-4] [--ticks 1,8-14,30]
//! [--stage dusk|day] [--quality low|medium|high] [--no-cost | --cost-only | --together] [--keep] [--json]`: what an effect looks like, how big
//! it is and what it costs, without writing a scene for it.
//!
//! `--hud` plays file.vfx or file.particles on a full-viewport HUD
//! `<Effect>` instead, `--layered` a file.vfx flat, as a 2D game draws it. One run per asset fixes the first paint tick and
//! attributes UI warnings (which don't name the asset). No world metrics.
//!
//! Each checked file.vfx (3D) or file.vfx2d (2D) declaration is played
//! alone at the origin of a dark stage (`vfx_preview/stage.ts`, run inside
//! the project so its cooked assets load as in the game), in four steps:
//!
//! 1. **timing**, from the cooked timeline: its length, whether it
//!    loops, its elements and the time of its `impact`;
//! 2. **bounds**, measured, not declared: the effect is drawn alone over
//!    black from far in front and from far above at [`SAMPLES`] moments,
//!    and the pixels that differ from the empty stage give the box it
//!    reaches (x and y from the front, x and z from above, to about
//!    [`MEASURE_PX`]'s share of the view). Dark silhouettes that disappear
//!    over black are measured again over unlit grey. An effect that reaches the
//!    view's edge is measured again from twice as far. Its core is the
//!    same box without the outermost twenty-fifth of its pixels on each side
//!    (the sparks and stones that fly furthest). The ground there is unlit, so a
//!    light's reach is not part of the box, and the front view is level
//!    with it and sees it edge on. What it does to the whole picture (a
//!    `screen` element) is left out. What the effect draws below its
//!    origin is measured too (from the front alone: its depth is not).
//!    Particles that collide with the scene by depth have no ground to
//!    meet in that view, so they fall a little further than in a game.
//!    An effect with [`CENTRE_SHARE`] or more of itself below its origin
//!    is anchored at its `centre` (a ring about its origin, a shield),
//!    any other on the `ground`, and so is every effect with what lies or
//!    stands on it (a `decal`, a trail with `ground`, `spikes`, `cracks`, a
//!    `contact` that falls).
//!    Debris lands on that ground. From above, what a centred effect draws
//!    below its origin is under the ground, so it is seen from above once
//!    more raised to stand on it, for its x and z. A decal lands on lit surfaces alone, so
//!    an effect with a `decal` that drew nothing on the unlit stage (a bullet
//!    hole, a skid mark) is measured once more from above on a ground lit
//!    from straight overhead: its box is flat, what it left there;
//! 3. **shots**: `--ticks` in time order (`frameTicks`, `frameSeconds`), or
//!    six frames by default, expanding to fit distinct event beats. The
//!    automatic samples cover the time it is shown, or for an effect
//!    that leaves a mark (a `decal`) over the time it drew anything else
//!    on the unlit stage and a quarter more, so the last shows what is left, the
//!    camera placed so the measured core fills the view (an effect that
//!    draws nothing measurable gets the default view) and an effect
//!    anchored at its centre raised to stand whole on the ground, each with the
//!    render dump's draw calls, particles (`particles`: slots, the peak
//!    live count, spawned, null where compute's count had not come back),
//!    each element's frames enabled, active and drawn (`layers`) and the
//!    transparency overflow (`transparency`), tiled row-major into
//!    `<out>/<effect>.png`, and the engine's warnings in that run that
//!    quote the effect's id;
//! 4. **cost**, one short traced run per effect that plays it [`PLAYS`]
//!    times alike: its dearest frame's GPU time over the empty frames before
//!    it in the same run, each frame the median of the plays, so a burst of
//!    two frames counts and one frame's scheduling noise does not. With when
//!    that frame is and the passes that grew in it. Framed as the
//!    shots are, so an effect is timed filling the view. `--no-cost` skips
//!    it; `--cost-only` does nothing else and reads the rest from an
//!    earlier preview in `--out` (a pack's previews take their shots
//!    holding one GPU slot and their timings holding all of them).
//!
//! `--together` plays every effect named at once instead, on a grid
//! [`SPACING`] metres apart (a fight with many effects on screen), in one
//! traced run framed to show the whole grid: the frame's and each render
//! pass's GPU milliseconds over the empty stage, at the run's peak (90th
//! percentile) and typical (median) frame, the same rows for the CPU's
//! time recording them (`cpu`: a pass's draws and dispatches are its CPU
//! time), and three frames of it tiled into
//! `<out>/together.png`, written to `<out>/together.json`. Each effect starts
//! at its origin on the ground, whatever its anchor.
//!
//! `--keys DIR` answers "is it the picture that was designed?": DIR holds one
//! image per beat (`og brief effect`), named after the effect's `event` line it
//! belongs to, with the ticks past it when the beat peaks later
//! (`burst.png`, `burst+6.png`). The sheet is those key frames in time order
//! over the effect's own frames at the same ticks, for the eye to compare:
//! silhouette, size, brightness. Give it the key frames' own scene and camera
//! (`--scene`, `--position`, `--camera`).
//!
//! `--release SECONDS` schedules og.Vfx.stopTick relative to every spawn,
//! leaving the instance alive for its outro, particles and trails. The two
//! rows of the sheet sample before and after release respectively.
//!
//! `--stage day` shows them on a grey ground under an overcast day instead
//! of the dusk: what is lit (smoke, dust, debris, marks) reads there, and
//! what glows reads at dusk. The measuring and the numbers are the same.
//!
//! `--quality low` plays them with
//! that graphics preset applied (og.render.applyQuality), as a player who
//! picked it sees them: every frame, size and millisecond is at it (the
//! default is the stage's own settings, medium's). `--keep` leaves the stage's
//! runs in `.og/vfx-preview/` (the measuring frames among them).
//!
//! `<out>/<effect>.json` (default out: `<project>/og-out/vfx-preview`)
//! holds every number; they are printed as a table, or with `--json` as one
//! array. These are facts: the game author decides what is too big or too slow.

use crate::action::{Action, ActionOutput, PositionalArg, ProjectCtx, Scope};
use crate::output_error::OgCliError;
use crate::project::{self, Project};
use image::RgbaImage;
use og_anim::cooked::BundleAnim;
use og_cook::runtime::Bundle;
use og_cook::vfx::{IMPACT, Vfx, VfxKind, VfxParam, VfxShape};
use og_core::reflect::source::schemars::{self, JsonSchema};
use og_render_data::{EffectShape, FxLook};
use serde::Deserialize;
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::path::{Path, PathBuf};

#[derive(Clone, Debug, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PreviewVfxReq {
    /// One or more VFX content IDs or `content/*.ts` file paths.
    pub effects: Vec<String>,
    /// CLI only: loop one effect on a fixed stage, recook on save and serve `og probe capture --port PORT`. Reconnect after each ready event. --ticks writes individual PNGs per revision under --out. No sheet or timing passes.
    #[serde(default)]
    pub live: Option<u16>,
    /// Spawn-relative 60 Hz ticks in ascending order, e.g. 12 or 1,8-14,30. Up to 60 frames, row-major, each labelled with its time, tick and beat; past the last tick the effect draws in, the error names the limit. 0 is before the first tick has run: a flipbook shows from 1. Defaults to six frames, expanding for more distinct event ticks. Includes each reachable event's first occurrence.
    #[serde(default)]
    pub ticks: Option<String>,
    /// Folder of key frames, one image per beat named after an `event` line of the one effect, plus ticks past it: burst.png, burst+6.png. The sheet puts them over the effect's frames at the same ticks.
    #[serde(default)]
    pub keys: Option<String>,
    /// Isolate zero-based file.vfx element indices from inspect vfx, e.g. 0,2-4. Keeps authored order, seed and when switches.
    #[serde(default)]
    pub layers: Option<String>,
    /// Preview file.vfx or file.particles on a full-screen HUD Effect instead of a world stage. No bounds or GPU cost pass.
    #[serde(default)]
    pub hud: bool,
    /// Show file.vfx as a 2D game draws it (og.Vfx.layered): flat, from the front, over a wall of metre squares. With --project-look, a pixel look shows it at the size the game does, a view of ArtPixels.logicalHeight rows; --size a whole multiple of those rows keeps every pixel square.
    #[serde(default)]
    pub layered: bool,
    /// CSS pixels per effect unit with --hud (positive, default 1). The origin is the viewport centre; box emitters fill the viewport.
    #[serde(default)]
    pub unit: Option<f32>,
    /// Named file.vfx overrides as JSON, e.g. '{"power":0.5}'. Each selected effect must declare these names; other params use authored defaults.
    #[serde(default)]
    pub params: BTreeMap<String, f32>,
    /// With --live, watch a JSON object of named file.vfx parameters instead of --params. World effects replay in place without a cook. Write {} to restore defaults.
    #[serde(default)]
    pub params_file: Option<String>,
    /// Fixed file.vfx or HUD Effect seed, 1..4294967295 (default 1), shared by all passes.
    #[serde(default)]
    #[schemars(range(min = 1))]
    pub seed: Option<u32>,
    /// Release each file.vfx after this many positive seconds (nearest 60 Hz tick, minimum one). Shows sustain outro and fading trails.
    #[serde(default)]
    pub release: Option<f64>,
    /// JSON file: `og inspect move --json` (the effect rides the weapon's node tick by tick, turned as it is, its second socket the blade's tip: what og.vfx.spawn on that bone with trailTarget, beamTarget and particleTarget at the tip shows in game), one dump_render.vfx.sweeps entry (uses its effect-local ticks, rate and sockets; holds the first and last recorded poses outside that window, up to 60,000 preview ticks), or 60 Hz samples [x,y,z,axisX,axisY,axisZ] relative to spawn, which move the effect without turning it. Zero axis faces the camera.
    #[serde(default)]
    pub motion: Option<String>,
    /// Treat the last three values in each --motion sample as the offset to a second socket, retaining its length: trails sweep to it, beams end at it and seeking particles go to it (og.Vfx.trailTarget, beamTarget and particleTarget).
    #[serde(default)]
    pub sockets: bool,
    /// Output directory for JSON records and contact sheets.
    #[serde(default)]
    pub out: Option<String>,
    /// Render size `<width>x<height>` (default `960x540`).
    #[serde(default)]
    pub size: Option<String>,
    /// Preview stage lighting: `"dusk"` or `"day"`.
    #[serde(default)]
    pub stage: Option<String>,
    /// Preview using the project's declared look.
    #[serde(default)]
    pub project_look: bool,
    /// Explicit look content ID.
    #[serde(default)]
    pub look: Option<String>,
    /// Explicit scene content ID.
    #[serde(default)]
    pub scene: Option<String>,
    /// Spawn position `x,y,z`.
    #[serde(default)]
    pub position: Option<String>,
    /// Camera `px,py,pz,tx,ty,tz,fov`.
    #[serde(default)]
    pub camera: Option<String>,
    /// Graphics quality preset: `"low"`, `"medium"`, or `"high"`.
    #[serde(default)]
    pub quality: Option<String>,
    /// Skip GPU cost timing pass.
    #[serde(default)]
    pub no_cost: bool,
    /// Time an earlier preview with the same content, params, seed, release, size, quality and stage context.
    #[serde(default)]
    pub cost_only: bool,
    /// Place all 3D effects together on one grid.
    #[serde(default)]
    pub together: bool,
    /// Keep scratch preview project directory.
    #[serde(default)]
    pub keep: bool,
}

pub struct PreviewVfxAction;

impl Action for PreviewVfxAction {
    type Req = PreviewVfxReq;
    type Resp = Value;

    const NAME: &'static str = "preview.vfx";
    const CLI_PATH: &'static str = "preview vfx";
    const SUMMARY: &'static str =
        "Loop one effect on save (--live PORT) or render sheets, extent and cost";
    const SCOPE: Scope = Scope::Author;
    const POSITIONALS: &'static [PositionalArg] = &[PositionalArg {
        field: "effects",
        required: true,
        variadic: true,
    }];

    fn run(&self, ctx: &ProjectCtx, req: PreviewVfxReq) -> Result<ActionOutput<Value>, OgCliError> {
        let a = args_from_req(ctx, req).map_err(|e| OgCliError::new("CLI_INVALID_ARGS", e))?;
        let (records, human) = go_typed(&a).map_err(|(code, e)| {
            let err_code = if code == 2 {
                "CLI_INVALID_ARGS"
            } else {
                "CLI_PREVIEW_ERROR"
            };
            OgCliError::new(err_code, e)
        })?;
        let mut images = Vec::new();
        for r in &records {
            if let Some(sheet) = r["sheet"].as_str() {
                let p = PathBuf::from(sheet);
                if p.extension().is_some_and(|e| e == "png") && p.is_file() {
                    images.push(p);
                }
            }
        }
        Ok(ActionOutput::new(json!({ "ok": true, "items": records }))
            .with_human(human)
            .with_images(images))
    }
}

fn hud_unit(req: &PreviewVfxReq) -> Result<Option<f32>, String> {
    if !req.hud {
        return if req.unit.is_some() {
            Err("--unit requires --hud".into())
        } else {
            Ok(None)
        };
    }
    for (given, flag) in [
        (req.release.is_some(), "--release"),
        (req.motion.is_some(), "--motion"),
        (req.sockets, "--sockets"),
        (req.stage.is_some(), "--stage"),
        (req.project_look, "--project-look"),
        (req.look.is_some(), "--look"),
        (req.scene.is_some(), "--scene"),
        (req.position.is_some(), "--position"),
        (req.camera.is_some(), "--camera"),
        (req.quality.is_some(), "--quality"),
        (req.together, "--together"),
        (req.layered, "--layered"),
        (req.cost_only, "--cost-only"),
    ] {
        if given {
            return Err(format!("{flag} does not apply to --hud Effect previews"));
        }
    }
    let unit = req.unit.unwrap_or(1.0);
    if !unit.is_finite() || unit <= 0.0 {
        return Err("--unit requires a positive finite number of CSS pixels".into());
    }
    Ok(Some(unit))
}

/// One preview tick of `--motion`: where the effect is, its axis or the
/// offset to its second socket, and how it is turned (x, y, z, w).
type MotionPose = [f32; 10];

fn unturned([x, y, z, ax, ay, az]: [f32; 6]) -> MotionPose {
    [x, y, z, ax, ay, az, 0.0, 0.0, 0.0, 1.0]
}

/// A tick of `og inspect move --json`'s `perTick`.
#[derive(serde::Deserialize)]
struct MoveRow {
    hand: [f32; 3],
    #[serde(rename = "handRotation")]
    hand_rotation: [f32; 4],
    tip: [f32; 3],
}

#[derive(serde::Deserialize)]
#[serde(untagged)]
enum Motion {
    Samples(Vec<[f32; 6]>),
    Sweep {
        motion: Vec<[f32; 6]>,
        ticks: Vec<u64>,
        rate: f64,
        sockets: bool,
    },
    Move {
        #[serde(rename = "perTick")]
        per_tick: Vec<MoveRow>,
    },
}

/// The poses of `--motion` and whether their axis is a second socket. A
/// move's are its weapon node's, turned as that node is, with the blade's
/// tip the second socket: where `og.vfx.spawn` on that bone puts an effect.
fn preview_motion(bytes: &[u8]) -> Result<(Vec<MotionPose>, bool), String> {
    let input: Motion = serde_json::from_slice(bytes).map_err(|e| {
        format!("expected og inspect move --json, a vfx.sweeps entry or 60 Hz [x,y,z,axisX,axisY,axisZ] samples: {e}")
    })?;
    let (poses, sockets): (Vec<MotionPose>, bool) = match input {
        Motion::Samples(v) => (v.into_iter().map(unturned).collect(), false),
        Motion::Move { per_tick } => (
            per_tick
                .iter()
                .map(|r| {
                    let [x, y, z] = r.hand;
                    let [qx, qy, qz, qw] = r.hand_rotation;
                    let [tx, ty, tz] = r.tip;
                    [x, y, z, tx - x, ty - y, tz - z, qx, qy, qz, qw]
                })
                .collect(),
            true,
        ),
        Motion::Sweep {
            motion,
            ticks,
            rate,
            sockets,
        } => {
            if ticks.len() != motion.len() || ticks.windows(2).any(|w| w[0] >= w[1]) || rate <= 0.0
            {
                return Err("need one increasing tick per pose and a positive rate".into());
            }
            if motion.len() < 2 {
                return Err("need at least two finite poses".into());
            }
            let end = (*ticks.last().unwrap() as f64 * TICK / rate).ceil();
            if end > 60_000.0 {
                return Err("sweep exceeds 60000 preview ticks".into());
            }
            let samples = (0..=end as u32)
                .map(|tick| {
                    let at = f64::from(tick) * rate / TICK;
                    let i = ticks
                        .partition_point(|&t| (t as f64) < at)
                        .clamp(1, ticks.len() - 1);
                    let f = ((at - ticks[i - 1] as f64) / (ticks[i] - ticks[i - 1]) as f64)
                        .clamp(0.0, 1.0);
                    unturned(std::array::from_fn(|k| {
                        (f64::from(motion[i - 1][k]) * (1.0 - f) + f64::from(motion[i][k]) * f)
                            as f32
                    }))
                })
                .collect();
            (samples, sockets)
        }
    };
    if poses.len() < 2 || !poses.iter().flatten().all(|v| v.is_finite()) {
        return Err("need at least two finite poses".into());
    }
    Ok((poses, sockets))
}

fn args_from_req(ctx: &ProjectCtx, req: PreviewVfxReq) -> Result<Args, String> {
    if req.params_file.is_some() && (req.live.is_none() || !req.params.is_empty()) {
        return Err("--params-file requires --live and replaces --params".into());
    }
    if let Some(port) = req.live {
        if !ctx.stream_to_stdout || ctx.fields.is_some() {
            return Err("--live requires a standalone CLI process without --fields".into());
        }
        if port == 0 || req.effects.len() != 1 || req.cost_only || req.together {
            return Err(
                "--live PORT requires one effect, port 1..65535 and no --cost-only or --together"
                    .into(),
            );
        }
    }
    let root = ctx
        .require_root()
        .map_err(|e| e.message)?
        .to_string_lossy()
        .into_owned();
    let hud_unit = hud_unit(&req)?;
    let cost = !req.no_cost && !req.hud;
    let (motion, sockets) = if let Some(file) = req.motion {
        let bytes = std::fs::read(ctx.resolve_caller_path(&file))
            .map_err(|e| format!("--motion {file}: {e}"))?;
        preview_motion(&bytes).map_err(|e| format!("--motion {file}: {e}"))?
    } else {
        (Vec::new(), false)
    };
    if req.sockets && motion.is_empty() {
        return Err("--sockets requires --motion".into());
    }
    if req.seed == Some(0) {
        return Err("--seed must be nonzero: 0 generates a different seed per entity".into());
    }
    if req.params.len() > og_cook::vfx::MAX_PARAMS || req.params.values().any(|v| !v.is_finite()) {
        return Err("--params expects up to four finite numbers by parameter name".into());
    }
    let look = req.look.unwrap_or_default();
    if req.effects.is_empty()
        || (req.cost_only && !cost)
        || (req.together && (req.cost_only || !cost))
        || (req.project_look && !look.is_empty())
    {
        return Err("invalid preview vfx option combination".into());
    }
    let size = live::size(req.size.as_deref())?;
    let ticks = req
        .ticks
        .as_deref()
        .map(|s| indices(s, "--ticks", 60))
        .transpose()?;
    let layers = req
        .layers
        .as_deref()
        .map(|s| indices(s, "--layers", og_cook::vfx::MAX_ELEMENTS))
        .transpose()?;
    if req.keys.is_some()
        && (req.effects.len() != 1
            || ticks.is_some()
            || req.live.is_some()
            || req.together
            || req.cost_only)
    {
        return Err("--keys compares one effect's sheet: it takes its ticks from the images' names, so leave out --ticks, --live, --together and --cost-only".into());
    }
    if let Some(frames) = &ticks {
        if req.together {
            return Err("--ticks requires individual previews, omit --together".into());
        }
        let (cols, rows) = grid(frames.len());
        if u64::from(size.0) * u64::from(size.1) > 64 * 1024 * 1024 / u64::from(cols * rows) {
            return Err(
                "--ticks sheet exceeds 64 megapixels; reduce --size or split the range".into(),
            );
        }
    }
    let quality = match req.quality.as_deref() {
        None => String::new(),
        Some(v @ ("low" | "medium" | "high")) => v.to_owned(),
        Some(v) => return Err(format!("--quality {v}: low, medium or high")),
    };
    let stage = match req.stage.as_deref() {
        None => "dusk".to_owned(),
        Some(v @ ("dusk" | "day")) => v.to_owned(),
        Some(v) => return Err(format!("--stage {v}: dusk or day")),
    };
    let position = match req.position.as_deref() {
        Some(v) => coordinates(v)?,
        None => [0.0; 3],
    };
    let camera = match req.camera.as_deref() {
        Some(v) => {
            let cam = coordinates::<7>(v)?;
            if !(0.0 < cam[6] && cam[6] < 180.0) || cam[..3] == cam[3..6] {
                return Err(
                    "--camera needs distinct position/target and fov >0..<180 degrees".into(),
                );
            }
            Some(cam)
        }
        None => None,
    };
    let out = req
        .out
        .as_deref()
        .map(|o| ctx.resolve_caller_path(o).to_string_lossy().into_owned());
    Ok(Args {
        effects: req.effects,
        live: req.live,
        ticks,
        keys: req.keys.map(|dir| ctx.resolve_caller_path(&dir)),
        layers,
        hud_unit,
        params: req.params,
        params_file: req.params_file.map(|file| ctx.resolve_caller_path(&file)),
        seed: req.seed,
        release_ticks: req.release.map(release_ticks).transpose()?,
        motion,
        sockets: sockets || req.sockets,
        project: root,
        out,
        size,
        cost,
        cost_only: req.cost_only,
        quality,
        stage,
        keep: req.keep,
        together: req.together,
        layered: req.layered,
        project_look: req.project_look,
        look,
        scene: req.scene.unwrap_or_default(),
        position,
        camera,
    })
}

use super::live_preview::{self as live, indices};
mod measure;

use measure::bounds;

const STAGE: &str = include_str!("vfx_preview/stage.ts");
const TICK: f64 = 60.0;
/// Minimum seconds a looping effect is shown.
const LOOP_SHOW: f64 = 2.0;
/// A beat is shown this many ticks in, or just before the next: at its own
/// tick nothing of it has grown yet. A flash over by then has a frame of its
/// own ([`Timing::flash`]).
const OPENED: u32 = 5;
/// Where in an effect's shown time its six shots are taken.
const FRACTIONS: [f64; 6] = [0.04, 0.15, 0.3, 0.5, 0.7, 0.9];
/// How much longer than it drew anything but its mark an effect that
/// leaves one is shot, as a multiple.
const MARK_TAIL: f64 = 1.25;
/// Where its bounds are sampled.
const SAMPLES: [f64; 10] = [0.03, 0.1, 0.2, 0.3, 0.4, 0.5, 0.6, 0.7, 0.8, 0.95];
/// Effects per shot or measuring run.
const CHUNK: usize = 6;
/// The least GPU time told apart from the empty stage's own wavering (ms).
const LEAST_MS: f64 = 0.01;

/// The measuring views' side in pixels.
const MEASURE_PX: u32 = 768;
/// Half the measuring view's side at the origin, metres, to start with,
/// and the widest tried.
const MEASURE_HALF: f64 = 6.0;
const MEASURE_HALF_MAX: f64 = 48.0;
/// The share of an effect's pixels left outside its core at each end of
/// each axis: what it throws off furthest does not set the camera.
const CORE_TRIM: f64 = 0.04;
/// An effect with this share of its pixels below its origin, seen from the
/// front, is anchored at its centre, unless it stands on the ground
/// ([`Timing::grounded`]).
const CENTRE_SHARE: f64 = 0.1;
/// A channel differing by more than this from the empty stage (of 255) is
/// the effect's.
const THRESHOLD: i16 = 12;
/// The default view when nothing was measured: the centre it looks at and
/// the radius it frames (a camera 5.4 m away, as the packs' sheets had).
const DEFAULT_CENTRE: [f64; 3] = [0.0, 0.8, 0.0];
const DEFAULT_RADIUS: f64 = 2.07;
/// The smallest radius framed: a spark is not blown up to fill the view.
const MIN_RADIUS: f64 = 0.5;
/// From the framed centre to the camera, and its vertical field of view.
const VIEW_DIR: [f64; 3] = [0.0, 1.4, 5.2];
const VIEW_FOV: f64 = 50.0;
/// The shot camera's direction for a box flatter than [`FLAT_SHARE`] of its
/// longer side: 42 degrees above the ground.
const VIEW_DIR_FLAT: [f64; 3] = [0.0, 3.6, 4.0];
const FLAT_SHARE: f64 = 0.05;
/// And for one this many times as long along +Z, where an effect points, as
/// across: from its side, +Z to the right.
const VIEW_DIR_LONG: [f64; 3] = [-5.0, 1.4, 1.4];
const LONG_SHARE: f64 = 1.6;
/// A 2D game has one side.
const VIEW_DIR_LAYERED: [f64; 3] = [0.0, 0.0, 1.0];
/// The timed run: empty frames from `BASE_FROM` seconds, the effect at
/// `BASE_FROM + GAP`, its first `WARM` ticks (one-off uploads) not counted.
const BASE_FROM: f64 = 0.4;
const GAP: f64 = 0.8;
const WARM: f64 = 5.0;
/// Metres between the effects of `--together`.
const SPACING: f64 = 4.0;

struct Args {
    effects: Vec<String>,
    live: Option<u16>,
    ticks: Option<Vec<u32>>,
    /// Where its key frames are.
    keys: Option<PathBuf>,
    layers: Option<Vec<u32>>,
    hud_unit: Option<f32>,
    params: BTreeMap<String, f32>,
    params_file: Option<PathBuf>,
    seed: Option<u32>,
    release_ticks: Option<u32>,
    motion: Vec<MotionPose>,
    sockets: bool,
    project: String,
    out: Option<String>,
    size: (u32, u32),
    cost: bool,
    cost_only: bool,
    /// The graphics preset the stage applies ("": none).
    quality: String,
    /// The shown stage: "dusk" or "day".
    stage: String,
    keep: bool,
    together: bool,
    layered: bool,
    project_look: bool,
    look: String,
    scene: String,
    position: [f64; 3],
    camera: Option<[f64; 7]>,
}

/// The most key frames one sheet holds.
const MAX_KEYS: usize = 12;

/// The design of one beat of an effect.
#[derive(Clone, Debug, PartialEq)]
struct Key {
    /// From the effect's start to the frame it stands for.
    tick: u32,
    event: String,
    image: PathBuf,
}

/// The key frames in `dir`, in time order. Each is an image named after one of
/// `beats` (tick and event), and how many ticks past it: `burst+6.png`.
fn key_frames(dir: &Path, beats: &[(u32, String)]) -> Result<Vec<Key>, String> {
    let listed = std::fs::read_dir(dir).map_err(|e| format!("--keys {}: {e}", dir.display()))?;
    let mut keys = Vec::new();
    for entry in listed {
        let image = entry
            .map_err(|e| format!("--keys {}: {e}", dir.display()))?
            .path();
        let part = |s: Option<&std::ffi::OsStr>| s.and_then(|s| s.to_str()).map(str::to_owned);
        let (Some(name), Some(kind)) = (part(image.file_stem()), part(image.extension())) else {
            continue;
        };
        if !matches!(kind.to_ascii_lowercase().as_str(), "png" | "jpg" | "jpeg") {
            continue;
        }
        let (event, past) = match name.rsplit_once('+') {
            Some((event, past)) => (event, past.parse::<u32>().ok()),
            None => (name.as_str(), Some(0)),
        };
        let beat = beats.iter().find(|(_, n)| n == event);
        let (Some((tick, _)), Some(past)) = (beat, past) else {
            let names: Vec<&str> = beats.iter().map(|(_, n)| n.as_str()).collect();
            return Err(format!(
                "--keys {}: name it after an event of the effect ({}), with +<ticks> for a frame past it",
                image.display(),
                if names.is_empty() {
                    "it has none: add `events`".to_owned()
                } else {
                    names.join(", ")
                }
            ));
        };
        keys.push(Key {
            tick: tick.saturating_add(past).min(60_000),
            event: event.to_owned(),
            image,
        });
    }
    if keys.is_empty() || keys.len() > MAX_KEYS {
        return Err(format!(
            "--keys {}: 1 to {MAX_KEYS} PNG or JPEG images, not {}",
            dir.display(),
            keys.len()
        ));
    }
    keys.sort_by(|a, b| (a.tick, &a.image).cmp(&(b.tick, &b.image)));
    Ok(keys)
}

/// `image` as large as it goes in `size`, in the middle, black round it.
fn boxed(image: &RgbaImage, size: (u32, u32)) -> RgbaImage {
    let fit = (f64::from(size.0) / f64::from(image.width()))
        .min(f64::from(size.1) / f64::from(image.height()));
    let side = |n: u32, most: u32| ((f64::from(n) * fit).round() as u32).clamp(1, most);
    let (w, h) = (side(image.width(), size.0), side(image.height(), size.1));
    let filter = image::imageops::FilterType::Triangle;
    let small = image::imageops::resize(image, w, h, filter);
    let mut out = RgbaImage::from_pixel(size.0, size.1, image::Rgba([0, 0, 0, 255]));
    let at = (i64::from((size.0 - w) / 2), i64::from((size.1 - h) / 2));
    image::imageops::overlay(&mut out, &small, at.0, at.1);
    out
}

fn grid(n: usize) -> (u32, u32) {
    let cols = (n as f64).sqrt().ceil() as u32;
    (cols, (n as u32).div_ceil(cols))
}

fn release_ticks(seconds: f64) -> Result<u32, String> {
    let ticks = (seconds * TICK).round();
    if !seconds.is_finite() || seconds <= 0.0 || ticks > f64::from(u32::MAX) {
        return Err(
            "--release requires positive finite seconds within the 60 Hz tick range".into(),
        );
    }
    Ok((ticks as u32).max(1))
}

fn coordinates<const N: usize>(text: &str) -> Result<[f64; N], String> {
    text.split(',')
        .map(str::parse::<f64>)
        .collect::<Result<Vec<_>, _>>()
        .ok()
        .filter(|v| v.iter().all(|n| n.is_finite()))
        .and_then(|v| v.try_into().ok())
        .ok_or_else(|| format!("expected {N} comma-separated finite numbers, got '{text}'"))
}

/// One effect asked for.
struct Effect {
    /// Its canonical content id (`base/fx/hit`).
    id: String,
    factory: String,
}

/// When an effect plays, from its cooked timeline.
#[derive(Clone)]
struct Timing {
    duration: f64,
    looping: bool,
    /// Effective release and end of the outro, before particle/trail decay.
    release: Option<(f64, f64)>,
    /// Seconds from its start, when it sends one.
    impact: Option<f64>,
    /// Seconds it is shown and timed.
    show: f64,
    elements: Vec<String>,
    /// Which of its elements only show by the scene's light.
    lit: Vec<usize>,
    /// It has what lies or stands on the ground, so its origin is there
    /// whatever else it draws below.
    grounded: bool,
    layers: Vec<Value>,
    beats: Vec<(u32, String)>,
    /// When each part that is drawn starts and ends, in ticks.
    parts: Vec<(u32, u32)>,
    ticks: Option<Vec<u32>>,
    /// The designs its sheet sets over its frames, one per tick of `ticks`.
    keys: Vec<Key>,
}

/// What an effect was measured to cover: the box everything it drew
/// reached (a spark thrown far counts), and the core, the box without the
/// outer [`CORE_TRIM`] of its pixels on each side, which the shots frame.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Measured {
    reach: Bounds,
    core: Bounds,
    /// The share of its pixels below its origin, seen from the front.
    below: f64,
    /// The share of its shown time after which it drew nothing more on the
    /// unlit stage (the first of [`SAMPLES`] past the last that showed it; 1 for
    /// one that showed to the end, and for a mark alone).
    busy: f64,
    /// [`Timing::grounded`].
    grounded: bool,
}

impl Measured {
    /// Its origin is inside it, not under it.
    fn centred(&self) -> bool {
        !self.grounded && self.below >= CENTRE_SHARE
    }

    /// How far above the origin the shots play it: an effect anchored at
    /// its centre stands whole on the ground.
    fn lift(&self) -> f64 {
        if self.centred() {
            (-self.core.min[1]).max(0.0)
        } else {
            0.0
        }
    }
}

/// A box, metres from the effect's origin.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Bounds {
    min: [f64; 3],
    max: [f64; 3],
    /// It still reached the widest view's edge: the box is at least this.
    clipped: bool,
}

struct Stage<'a> {
    project: &'a Project,
    package: &'a Path,
    scratch: PathBuf,
    runs: std::cell::Cell<u32>,
    /// The graphics preset applied at the start ("": none).
    quality: &'a str,
    /// Leave each run's outputs in the scratch directory.
    keep: bool,
    context: Value,
    variants: BTreeMap<String, Value>,
}

impl Stage<'_> {
    fn done(&self, run: &Path) {
        if !self.keep {
            let _ = std::fs::remove_dir_all(run);
        }
    }
}

impl Stage<'_> {
    /// The stage bundled with `antialias` for effects of `dim`.
    fn bundle(
        &self,
        dim: &str,
        size: (u32, u32),
        antialias: &str,
    ) -> Result<project::NativeBundle, String> {
        let entry = self.scratch.join(format!("main-{antialias}.ts"));
        let template = if self.context["hud"] == true {
            include_str!("vfx_preview/hud.ts")
        } else {
            STAGE
        };
        let text = template
            .replace("__DIM__", dim)
            .replace("__VARIANTS__", &json!(self.variants).to_string())
            .replace("__W__", &size.0.to_string())
            .replace("__H__", &size.1.to_string())
            .replace(
                "__CONTEXT__",
                &if antialias == "off" {
                    // Measure in isolation, but follow the same local path as the shot.
                    json!({"motion": self.context["motion"], "sockets": self.context["sockets"]})
                } else {
                    self.context.clone()
                }
                .to_string(),
            )
            .replace("__QUALITY__", self.quality)
            .replace("__ANTIALIAS__", antialias);
        std::fs::write(&entry, text).map_err(|e| format!("{}: {e}", entry.display()))?;
        project::bundle_native(
            &Project {
                entry,
                ..self.project.clone()
            },
            self.package,
        )
    }

    /// One run of the stage: its commands, then `quit` at `seconds`; the
    /// run's summary and the directory its outputs are in.
    fn run(
        &self,
        bundle: &Path,
        size: (u32, u32),
        mut commands: Vec<String>,
        seconds: f64,
        extra: &[&str],
    ) -> Result<(Value, PathBuf), String> {
        let n = self.runs.get();
        self.runs.set(n + 1);
        let out = self.scratch.join(format!("run-{n:03}"));
        commands.push(format!("{seconds:.3}:quit"));
        let output = project::bun(self.package, "src/node/run.ts")
            .arg("--entry")
            .arg(bundle)
            .arg("--root")
            .arg(&self.project.root)
            .arg("--project")
            .arg(&self.scratch)
            .arg("--size")
            .arg(format!("{}x{}", size.0, size.1))
            .arg("--json")
            .arg("--commands")
            .arg(commands.join(";"))
            .arg("--out")
            .arg(&out)
            .args(extra)
            .output()
            .map_err(|e| format!("{} ({e})", project::NO_BUN))?;
        let stdout = String::from_utf8_lossy(&output.stdout);
        let summary = stdout
            .lines()
            .rev()
            .find(|l| l.starts_with('{'))
            .and_then(|l| serde_json::from_str::<Value>(l).ok());
        let err = String::from_utf8_lossy(&output.stderr);
        // A command that threw leaves the run going: an empty sheet.
        if let Some((_, why)) = err.split_once("preview stage refused: ") {
            return Err(why.lines().next().unwrap_or_default().to_string());
        }
        match summary {
            Some(s) if s["renderer"] == "none" => Err(format!(
                "the VFX stage needs a renderer: {}",
                s["adapterError"].as_str().unwrap_or("OG_RENDERER=none")
            )),
            Some(s) if output.status.success() => Ok((s, out)),
            _ => {
                let tail: Vec<&str> = err.lines().rev().take(12).collect();
                Err(format!(
                    "the stage's run failed ({}):\n{}",
                    output.status,
                    tail.into_iter().rev().collect::<Vec<_>>().join("\n")
                ))
            }
        }
    }
}

/// The canonical content id or checked declaration path an argument names.
fn asset_id(
    root: &Path,
    arg: &str,
    index: &og_cook::cook::source_index::Index,
    hud: bool,
) -> Result<Effect, String> {
    if arg.ends_with(".ogt") {
        return Err(format!(
            "{arg}: legacy .ogt effects are no longer supported; write content/<name>.ts with `import {{ file, ref }} from '@origingame/engine/author'; export default file.vfx({{ duration: 1, elements: [] }});` (use file.particles and file.effect for emitters and materials), then preview its canonical base/<name> ID or .ts path; install `realistic-starter` via `og apply` (`installPack`)"
        ));
    }
    let relative = Path::new(arg)
        .strip_prefix(root)
        .ok()
        .and_then(Path::to_str);
    let entry = index
        .entries
        .get(arg)
        .or_else(|| {
            index
                .entries
                .values()
                .find(|e| e.file == arg || Some(e.file.as_str()) == relative)
        })
        .ok_or_else(|| format!("{arg}: no checked effect declaration in {}", root.display()))?;
    if hud && !matches!(entry.factory.as_str(), "vfx" | "particles") {
        return Err(format!(
            "{arg}: --hud requires file.vfx or file.particles, got file.{}",
            entry.factory
        ));
    }
    if !hud && !matches!(entry.factory.as_str(), "vfx" | "vfx2d") {
        return Err(format!(
            "{arg}: expected file.vfx or file.vfx2d, got {} (preview emitters with --hud or through a vfx)",
            entry.factory
        ));
    }
    Ok(Effect {
        id: entry.id.clone(),
        factory: entry.factory.clone(),
    })
}

fn ordered_params(
    id: &str,
    declared: &[VfxParam],
    overrides: &BTreeMap<String, f32>,
) -> Result<Vec<f32>, String> {
    for name in overrides.keys() {
        if !declared.iter().any(|p| &p.name == name) {
            return Err(format!(
                "{id}: unknown --params name `{name}`; declared: {}",
                declared
                    .iter()
                    .map(|p| p.name.as_str())
                    .collect::<Vec<_>>()
                    .join(", ")
            ));
        }
    }
    Ok(declared
        .iter()
        .map(|p| overrides.get(&p.name).copied().unwrap_or(p.default))
        .collect())
}

impl Timing {
    fn new(duration: f32, looping: bool, impact: Option<f32>, elements: Vec<String>) -> Self {
        let duration = f64::from(duration);
        Self {
            duration,
            looping,
            release: None,
            impact: impact.map(f64::from),
            elements,
            lit: Vec::new(),
            grounded: false,
            layers: Vec::new(),
            beats: Vec::new(),
            parts: Vec::new(),
            ticks: None,
            keys: Vec::new(),
            show: duration.max(if looping { LOOP_SHOW } else { 0.2 }),
        }
    }

    fn released(&mut self, fx: &Vfx, ticks: u32, tail: f64) {
        let at = f64::from(ticks) / TICK;
        let rate = TICK as f32;
        let stop = fx.stops_at(Some(at), rate).unwrap_or(at);
        // A one-shot can already be over when a group is released.
        let release = at.min(stop);
        self.release = Some((release, stop));
        self.show = (stop + tail).max(release + 0.2);
    }

    fn events(&mut self, fx: &Vfx, release: Option<u32>) {
        let rate = TICK as f32;
        let len = fx.length_ticks(rate);
        let first = |time: f32| {
            let tick = ((f64::from(time) * TICK).round() as u64).min(len);
            let tick = if fx.looping { tick % len } else { tick };
            if let Some((begin, end)) = fx.sustain_ticks(rate)
                && tick >= end
            {
                let at = u64::from(release?);
                return (at >= begin).then_some(at + (tick - end));
            }
            release
                .is_none_or(|at| tick < u64::from(at))
                .then_some(tick)
        };
        self.impact = fx
            .events
            .iter()
            .find(|e| e.name == IMPACT)
            .and_then(|e| first(e.time))
            .map(|tick| tick as f64 / TICK);
        self.beats = fx
            .events
            .iter()
            .filter_map(|e| Some((first(e.time)? as u32, e.name.clone())))
            .collect();
        self.beats.sort_by_key(|e| e.0);
    }

    fn event_ticks(&self) -> Vec<Value> {
        self.beats
            .iter()
            .map(|(tick, name)| json!({"tick":tick,"name":name}))
            .collect()
    }

    /// The middle of the briefest part that starts with the beat at `start`
    /// and is gone when the beat is shown.
    fn flash(&self, start: u32, shown: u32) -> Option<u32> {
        self.parts
            .iter()
            .filter(|(from, to)| *from == start && *to <= shown)
            .map(|(from, to)| from + ((to - from) / 2).max(1))
            .min()
            .filter(|at| *at < shown)
    }

    fn sheet_ticks(&self, span: f64) -> Vec<u32> {
        if let Some(ticks) = &self.ticks {
            return ticks.clone();
        }
        let mut free = self
            .samples(FRACTIONS, span)
            .map(|s| (s * TICK).round() as u32)
            .to_vec();
        let mut result = Vec::new();
        for (i, &(start, _)) in self.beats.iter().enumerate() {
            let next = self.beats[i..].iter().find(|b| b.0 > start);
            let beat = start + next.map_or(OPENED, |n| (n.0 - start - 1).min(OPENED));
            for shown in self.flash(start, beat).into_iter().chain([beat]) {
                if result.contains(&shown) {
                    continue;
                }
                // Reserve a different tile for each beat, even on consecutive ticks.
                if let Some((i, _)) = free
                    .iter()
                    .enumerate()
                    .min_by_key(|(_, t)| t.abs_diff(shown))
                {
                    free.remove(i);
                }
                result.push(shown);
            }
        }
        result.extend(free);
        result.sort_unstable();
        result
    }

    /// Include the impact in both measuring views and the contact sheet.
    fn samples<const N: usize>(&self, fractions: [f64; N], span: f64) -> [f64; N] {
        let mut times = fractions.map(|f| (f * span).max(1.0 / TICK));
        if let Some((release, stop)) = self.release {
            // Keep both phases visible even for a long hold and a short outro.
            let (before, after) = times.split_at_mut(N / 2);
            let tick = 1.0 / TICK;
            let last = (release - tick).max(0.0);
            for (i, time) in before.iter_mut().enumerate() {
                *time = (fractions[i] * 2.0 * release).max(tick).min(last);
            }
            before[N / 2 - 1] = last;
            let n = after.len();
            for (i, time) in after.iter_mut().enumerate() {
                *time =
                    release + ((self.show - release) * 0.8 * i as f64 / (n - 1) as f64).max(tick);
            }
            if stop > release {
                after[1] = release + ((stop - release) * 0.5).max(tick);
                after[n - 1] = stop + (self.show - stop) * 0.5;
                after[n - 1] = after[n - 1].min(self.show - tick);
            }
        }
        if let Some(impact) = self.impact {
            let end = match self.release {
                Some((release, _)) if impact < release => release,
                Some((_, stop)) => stop,
                None => self.show,
            };
            let at = (impact + 2.0 / TICK).min(end - 1.0 / TICK);
            if let Some(nearest) = times
                .iter_mut()
                .min_by(|a, b| (**a - at).abs().total_cmp(&(**b - at).abs()))
            {
                *nearest = at;
            }
        }
        times.sort_by(f64::total_cmp);
        times
    }
}

/// Conservative decay window after emission ends, including the runtime's
/// four levels of sub-emitters and particle trails.
fn emitter_tail(bundle: &Bundle, id: &str, depth: u32) -> Result<f32, og_cook::runtime::LoadError> {
    use og_cook::fx::cooked::Resource;
    let em = bundle.emitter(id, &bundle.read(id)?)?;
    let mut child = 0.0_f32;
    if depth < 4 {
        for sub in &em.data.sub_emitters {
            if let Some(Resource::Emitter(id)) = em.resources.get(sub.emitter.index()) {
                child = child.max(emitter_tail(bundle, id, depth + 1)?);
            }
        }
    }
    Ok(em.data.max_lifetime() + em.data.trail.as_ref().map_or(0.0, |t| t.lifetime) + child)
}

/// Whether an emitter of this look (its own default without one) shows by the scene's light.
fn lit_by_the_scene(look: Option<FxLook>) -> bool {
    matches!(
        look,
        None | Some(FxLook::Medium { .. } | FxLook::Surface { .. })
    )
}

/// Read each timeline independently: no fixed observation window or scene events.
fn timeline(
    bundle: &Bundle,
    effect: &Effect,
    a: &Args,
    params: &BTreeMap<String, f32>,
) -> Result<(Timing, Value), (u8, String)> {
    let (mut tm, variant) = read_timeline(bundle, effect, a, params)?;
    if let Some(ticks) = &a.ticks {
        let limit = (tm.show * TICK).ceil();
        if f64::from(*ticks.last().unwrap()) > limit {
            return Err((
                2,
                format!(
                    "{}: --ticks exceeds the preview window of {limit:.0} ticks",
                    effect.id
                ),
            ));
        }
        tm.ticks = Some(ticks.clone());
    }
    Ok((tm, variant))
}

fn read_timeline(
    bundle: &Bundle,
    effect: &Effect,
    a: &Args,
    params: &BTreeMap<String, f32>,
) -> Result<(Timing, Value), (u8, String)> {
    let id = &effect.id;
    if effect.factory == "vfx2d" {
        let sheet = bundle.load_flipbook(id).map_err(|e| (1, e.to_string()))?;
        let clip = sheet
            .clips
            .first()
            .ok_or_else(|| (1, format!("{id}: missing effect clip")))?;
        let frame = sheet
            .frames
            .first()
            .ok_or_else(|| (1, format!("{id}: empty effect sheet")))?;
        let impact = clip
            .events
            .iter()
            .find(|(_, name)| name == IMPACT)
            .map(|(i, _)| clip.durations[..*i as usize].iter().sum());
        let mut timing = Timing::new(
            clip.duration(),
            clip.mode != og_anim::FlipMode::Once,
            impact,
            vec!["flipbook".into()],
        );
        for (i, name) in &clip.events {
            let seconds: f32 = clip.durations[..*i as usize].iter().sum();
            timing
                .beats
                .push(((f64::from(seconds) * TICK).round() as u32, name.clone()));
        }
        timing.beats.sort_by_key(|e| e.0);
        return Ok((timing, json!({"pivot": frame.pivot})));
    }
    let bytes = bundle.read(id).map_err(|e| (1, e.to_string()))?;
    if effect.factory == "particles" {
        let em = bundle
            .emitter(id, &bytes)
            .map_err(|e| (1, e.to_string()))?
            .data;
        let mut timing = Timing::new(em.duration, em.looping, None, vec!["emitter".into()]);
        timing.lit.extend(lit_by_the_scene(em.look).then_some(0));
        if !em.looping {
            timing.show = timing.show.max(f64::from(em.duration + em.max_lifetime()));
        }
        return Ok((timing, json!({"emitter":true,"seed":a.seed.unwrap_or(1)})));
    }
    let vfx = bundle.vfx(id, &bytes).map_err(|e| (1, e.to_string()))?;
    if let Some(last) = a.layers.as_ref().and_then(|v| v.last())
        && *last as usize >= vfx.elements.len()
    {
        return Err((
            2,
            format!(
                "{id}: --layers index {last} out of range for {} elements",
                vfx.elements.len()
            ),
        ));
    }
    let params = ordered_params(id, &vfx.params, params).map_err(|e| (2, e))?;
    let values = vfx.values(&params);
    let mut elements = Vec::new();
    let mut lit = Vec::new();
    let mut parts = Vec::new();
    let mut grounded = false;
    let mut tail = 0.0_f32;
    let mut layers = Vec::new();
    for (i, e) in vfx.elements.iter().enumerate() {
        let selected = a.layers.as_ref().is_none_or(|v| v.contains(&(i as u32)));
        let enabled = vfx.plays(i, &values);
        layers.push(json!({"index": i, "kind": e.kind.name(), "selected": selected, "enabled": enabled,
            "at": e.at, "life": e.life, "amount": vfx.amount(i, &values), "stretch": vfx.stretch(i, &values)}));
        if !selected || !enabled {
            continue;
        }
        elements.push(e.kind.name().to_string());
        let shows_by_light = match &e.kind {
            VfxKind::Emitter { id, .. } => {
                let em = bundle.read(id).and_then(|bytes| bundle.emitter(id, &bytes));
                lit_by_the_scene(em.map_err(|e| (1, e.to_string()))?.data.look)
            }
            VfxKind::Solid { .. } | VfxKind::Debris(_) => true,
            _ => false,
        };
        lit.extend(shows_by_light.then_some(i));
        if matches!(
            e.kind,
            VfxKind::Mesh { .. }
                | VfxKind::Solid { .. }
                | VfxKind::Beam { .. }
                | VfxKind::Glow { .. }
                | VfxKind::Flipbook { .. }
        ) {
            let tick = |s: f32| (f64::from(s) * TICK).round() as u32;
            parts.push((tick(e.at), tick(e.at + e.life)));
        }
        grounded |= match &e.kind {
            VfxKind::Decal { .. } => true,
            // Raised, what falls would not reach the ground it is to land on.
            VfxKind::Contact { .. } => e.velocity.y < 0.0 || e.acceleration.y < 0.0,
            VfxKind::Trail { ground, .. } => *ground > 0.0,
            VfxKind::Mesh { shape, .. } | VfxKind::Solid { shape, .. } => matches!(
                shape,
                VfxShape::Generated(EffectShape::Spikes { .. } | EffectShape::Cracks { .. })
            ),
            _ => false,
        };
        if a.release_ticks.is_some() {
            tail = tail.max(match &e.kind {
                VfxKind::Emitter { id, .. } => {
                    emitter_tail(bundle, id, 0).map_err(|e| (1, e.to_string()))?
                }
                VfxKind::Trail { lifetime, .. } => *lifetime,
                _ => 0.0,
            });
        }
    }
    let mut timing = Timing::new(vfx.duration, vfx.looping, None, elements);
    timing.events(&vfx, a.release_ticks);
    timing.layers = layers;
    timing.lit = lit;
    timing.parts = parts;
    timing.grounded = grounded;
    let mut variant = json!({"params":params,"seed":a.seed.unwrap_or(1)});
    if let Some(layers) = &a.layers {
        variant["layers"] = json!(layers);
    }
    if let Some(ticks) = a.release_ticks {
        variant["releaseTicks"] = json!(ticks);
        timing.released(&vfx, ticks, f64::from(tail));
    }
    Ok((timing, variant))
}

/// Writes a sheet, packed as small as PNG allows: it is written once and
/// kept (a pack pins one per effect), and the encoder's default leaves a
/// sheet several times larger.
fn save(sheet: RgbaImage, path: &Path) -> Result<(), String> {
    use image::codecs::png::{CompressionType, FilterType, PngEncoder};
    let file = std::fs::File::create(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let encoder = PngEncoder::new_with_quality(
        std::io::BufWriter::new(file),
        CompressionType::Best,
        FilterType::Adaptive,
    );
    image::DynamicImage::ImageRgba8(sheet)
        .to_rgb8()
        .write_with_encoder(encoder)
        .map_err(|e| format!("{}: {e}", path.display()))
}

fn open(path: &Path) -> Result<RgbaImage, String> {
    image::open(path)
        .map(|i| i.to_rgba8())
        .map_err(|e| format!("{}: {e}", path.display()))
}

/// The shot camera for a box: the centre it looks at and how far it stands.
fn framing(b: Option<Bounds>) -> ([f64; 3], f64) {
    let (centre, radius) = match b {
        None => (DEFAULT_CENTRE, DEFAULT_RADIUS),
        Some(b) => {
            let c: [f64; 3] = std::array::from_fn(|i| (b.min[i] + b.max[i]) / 2.0);
            let r = (0..3)
                .map(|i| (b.max[i] - b.min[i]).powi(2))
                .sum::<f64>()
                .sqrt()
                / 2.0;
            (c, r.max(MIN_RADIUS))
        }
    };
    // The box's sphere inside the vertical field of view, with a margin.
    let distance = radius / (VIEW_FOV / 2.0).to_radians().sin() * 1.1;
    (centre, distance)
}

/// Waits until no other preview runs in this project.
fn turn(path: &Path) -> Result<std::fs::File, String> {
    let why = |e: std::io::Error| format!("{}: {e}", path.display());
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir).map_err(why)?;
    }
    let file = std::fs::File::create(path).map_err(why)?;
    if file.try_lock().is_err() {
        eprintln!("og preview vfx: waiting for this project's other preview to finish");
        file.lock().map_err(why)?;
    }
    Ok(file)
}

fn view_command(b: Option<Bounds>, lift: f64, layered: bool) -> String {
    let (mut c, distance) = framing(b);
    c[1] += lift;
    // A mark on the ground (a decal, a ground ring) is looked down on: from
    // the side it is a line.
    let flat = b.is_some_and(|b| {
        let side = (b.max[0] - b.min[0]).max(b.max[2] - b.min[2]);
        b.max[1] - b.min[1] < side * FLAT_SHARE
    });
    // A jet, a bolt or a slash's reach is a dot from its front.
    let long = b.is_some_and(|b| b.max[2] - b.min[2] > (b.max[0] - b.min[0]) * LONG_SHARE);
    let dir = match (flat, long) {
        _ if layered => VIEW_DIR_LAYERED,
        (true, _) => VIEW_DIR_FLAT,
        (_, true) => VIEW_DIR_LONG,
        _ => VIEW_DIR,
    };
    let len = dir.iter().map(|v| v * v).sum::<f64>().sqrt();
    let p: [f64; 3] = std::array::from_fn(|i| c[i] + dir[i] / len * distance);
    format!(
        "eye:{:.4}:{:.4}:{:.4}:{:.4}:{:.4}:{:.4}:{VIEW_FOV}",
        p[0], p[1], p[2], c[0], c[1], c[2]
    )
}

/// What the shots of one effect gave.
struct Shots {
    sheet: PathBuf,
    draws: u64,
    /// Its particles over the frames: slots, live, spawned (`particles`).
    particles: Value,
    /// Each element over the frames (`layers`).
    layers: Value,
    /// Order-independent transparency's overflow over the frames.
    transparency: Value,
    /// The engine's warnings of the run that name the effect.
    warnings: Vec<String>,
    /// Ticks from the effect's start to each frame.
    ticks: Vec<u32>,
}

/// Step 3: the shots of each effect, tiled into its sheet under `out`.
fn shots(
    stage: &Stage,
    bundle: &Path,
    size: (u32, u32),
    effects: &[Effect],
    timing: &[Timing],
    boxes: &[Option<Measured>],
    out: &Path,
) -> Result<Vec<Shots>, String> {
    let mut done = Vec::new();
    let all: Vec<usize> = (0..effects.len()).collect();
    let hud = stage.context["hud"] == true;
    for chunk in all.chunks(if hud { 1 } else { CHUNK }) {
        let mut commands = Vec::new();
        if !hud {
            commands.push("0:stage:show".to_string());
        }
        let mut t = 0.5;
        // Each effect's frame times, in the chunk's order.
        let mut taken = Vec::new();
        for &i in chunk {
            let tm = &timing[i];
            // Round the origin once, so every offset lands on its requested probe tick.
            let start = ((t + 0.2) * TICK).round() / TICK;
            // An effect that leaves a mark lasts as long as the mark: its
            // shots are spread over the time it drew anything else and a
            // quarter more, so the last shows what is left.
            let span = match boxes[i] {
                Some(m) if !tm.looping && tm.elements.iter().any(|e| e == "decal") => {
                    (m.busy * MARK_TAIL).min(1.0) * tm.show
                }
                _ => tm.show,
            };
            let ticks = tm.sheet_ticks(span);
            if !hud {
                let lift = if stage.context["enabled"] == true {
                    0.0
                } else {
                    boxes[i].map_or(0.0, |m| m.lift())
                };
                commands.push(format!(
                    "{:.3}:{}",
                    t + 0.1,
                    view_command(
                        boxes[i].map(|m| m.core),
                        lift,
                        stage.context["layered"] == true
                    )
                ));
                commands.push(format!("{:.3}:lift:{lift:.4}", t + 0.1));
            }
            commands.push(format!("{start:.3}:play:{}", effects[i].id));
            for (n, &tick) in ticks.iter().enumerate() {
                let at = start + f64::from(tick) / TICK;
                commands.push(format!("{at:.3}:screenshot:s{i}-{n}.png"));
                if !hud {
                    commands.push(format!("{at:.3}:dump_render:s{i}-{n}.json"));
                }
            }
            t = start
                + tm.show
                    .max((f64::from(*ticks.last().unwrap()) + 1.0) / TICK);
            if !hud {
                commands.push(format!("{t:.3}:clear"));
            }
            taken.push(ticks);
        }
        let (summary, dir) = stage.run(bundle, size, commands, t + 0.3, &[])?;
        // "WARN tick N: <text>", the run's log; each effect keeps the
        // texts that quote its id, or all warnings in a solo HUD run.
        let logged: Vec<&str> = summary["warnings"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(Value::as_str)
            .map(|l| l.split_once(": ").map_or(l, |(_, text)| text))
            .collect();
        for (&i, ticks) in chunk.iter().zip(taken) {
            let quoted = format!("'{}'", effects[i].id);
            let mut warnings: Vec<String> = logged
                .iter()
                .filter(|w| hud || w.contains(&quoted))
                .map(|w| w.to_string())
                .collect();
            if timing[i].elements.is_empty() {
                warnings.push("No elements active for these parameters".into());
            }
            let context = &stage.context;
            let lit = &timing[i].lit;
            if context["stage"] == "dusk" && context["enabled"] != true && !lit.is_empty() {
                let lit: Vec<_> = lit.iter().map(|i| format!("[{i}]")).collect();
                warnings.push(format!(
                    "{} show by the scene's light (smoke, dust, debris, solids), and this dusk is dim: add --stage day to judge them",
                    lit.join(", ")
                ));
            }
            // Key frames are a row of their own, over their frames.
            let keys = &timing[i].keys;
            let (cols, rows) = if keys.is_empty() {
                grid(ticks.len())
            } else {
                (keys.len() as u32, 1)
            };
            let top = if keys.is_empty() { 0 } else { size.1 };
            let mut sheet = RgbaImage::new(size.0 * cols, top + size.1 * rows);
            for (n, key) in keys.iter().enumerate() {
                let key = boxed(&open(&key.image)?, size);
                image::imageops::overlay(&mut sheet, &key, n as i64 * i64::from(size.0), 0);
            }
            let mut draws = 0;
            let mut frames = Vec::new();
            for n in 0..ticks.len() as u32 {
                let frame = open(&dir.join(format!("s{i}-{n}.png")))?;
                image::imageops::overlay(
                    &mut sheet,
                    &frame,
                    i64::from((n % cols) * size.0),
                    i64::from(top + (n / cols) * size.1),
                );
                let tick = ticks[n as usize];
                let beats = timing[i].beats.iter();
                let beat = beats.take_while(|b| b.0 <= tick).last();
                crate::contact_sheet::text(
                    &mut sheet,
                    (n % cols) * size.0 + 8,
                    top + (n / cols) * size.1 + 8,
                    &format!(
                        "{} {}",
                        crate::contact_sheet::label(f64::from(tick) / TICK, u64::from(tick)),
                        beat.map_or(String::new(), |b| b.1.to_uppercase())
                    ),
                    2,
                );
                if hud {
                    continue;
                }
                let dump = dir.join(format!("s{i}-{n}.json"));
                let dump: Value = std::fs::read(&dump)
                    .ok()
                    .and_then(|b| serde_json::from_slice(&b).ok())
                    .ok_or_else(|| format!("{}: no render dump", dump.display()))?;
                draws = draws.max(dump["draws"].as_u64().unwrap_or(0));
                if let Some(limits) = dump["vfx"]["limited"].as_array() {
                    for limit in limits.iter().filter(|l| l["asset"] == effects[i].id) {
                        warnings.push(format!(
                            "{}: particle share {}",
                            limit["limit"], limit["share"]
                        ));
                    }
                }
                frames.push(dump);
            }
            let (particles, layers, transparency) = if hud {
                (Value::Null, Value::Null, Value::Null)
            } else {
                frame_facts(&frames, &effects[i].id)
            };
            warnings.sort();
            warnings.dedup();
            let path = out.join(format!("{}.png", effects[i].id));
            if let Some(parent) = path.parent() {
                std::fs::create_dir_all(parent)
                    .map_err(|e| format!("{}: {e}", parent.display()))?;
            }
            save(sheet, &path)?;
            done.push(Shots {
                sheet: path,
                draws,
                particles,
                layers,
                transparency,
                warnings,
                ticks,
            });
        }
        stage.done(&dir);
    }
    Ok(done)
}

/// What the shots' render dumps say of `effect`, alone on the stage:
/// its particles (the peak of their slots and live count, the particles
/// spawned by the last frame shot, the frames whose live count compute had
/// not read back yet), each element's frames enabled, active and drawn with
/// its system's peaks (a cue's frames null), and the transparency overflow.
/// Unknown is null, never 0.
fn frame_facts(frames: &[Value], effect: &str) -> (Value, Value, Value) {
    let peak = |group: &str, key: &str| frames.iter().filter_map(|f| f[group][key].as_u64()).max();
    let unknown = frames
        .iter()
        .filter(|f| f["particles"]["alive"].is_null())
        .count();
    let particles = json!({
        "capacity": peak("particles", "capacity"),
        "peakAlive": peak("particles", "alive"),
        "peakCpu": peak("particles", "cpu"),
        "spawned": peak("particles", "spawned"),
        "aliveLag": peak("particles", "aliveLag"),
        "aliveUnknownFrames": unknown,
        "gpuSpills": peak("particles", "gpuSpills"),
    });
    let mut layers: BTreeMap<u64, Value> = BTreeMap::new();
    for f in frames {
        let mine = f["vfx"]["effects"]
            .as_array()
            .into_iter()
            .flatten()
            .filter(|e| e["asset"] == effect);
        for e in mine {
            for l in e["layers"].as_array().into_iter().flatten() {
                let Some(index) = l["index"].as_u64() else {
                    continue;
                };
                let row = layers.entry(index).or_insert_with(|| {
                    json!({
                        "index": index, "kind": l["kind"], "enabled": false,
                        "activeFrames": l["active"].is_boolean().then_some(0), "drawnFrames": l["drawn"].is_boolean().then_some(0),
                        "peakAlive": null, "spawned": null,
                        "path": null, "halfRes": false, "spilled": false, "minShare": null, "minThinning": null,
                    })
                });
                let add = |row: &mut Value, k: &str, yes: bool| {
                    if let Some(n) = row[k].as_u64() {
                        row[k] = json!(n + u64::from(yes));
                    }
                };
                row["enabled"] = json!(row["enabled"] == true || l["enabled"] == true);
                add(row, "activeFrames", l["active"] == true);
                add(row, "drawnFrames", l["drawn"] == true);
                if let Some(share) = e["share"].as_f64() {
                    row["minShare"] =
                        json!(row["minShare"].as_f64().map_or(share, |m| m.min(share)));
                }
                let s = &l["particles"];
                if !s.is_null() {
                    row["path"] = s["path"].clone();
                    row["halfRes"] = json!(row["halfRes"] == true || s["halfRes"] == true);
                    row["spilled"] = json!(row["spilled"] == true || s["spilled"] == true);
                    if let Some(t) = s["thinning"].as_f64() {
                        row["minThinning"] =
                            json!(row["minThinning"].as_f64().map_or(t, |m| m.min(t)));
                    }
                    for (k, from) in [("peakAlive", "alive"), ("spawned", "spawned")] {
                        if let Some(a) = s[from].as_u64() {
                            row[k] = json!(row[k].as_u64().map_or(a, |m| m.max(a)));
                        }
                    }
                }
            }
        }
    }
    fn t(f: &Value) -> &Value {
        &f["transparency"]
    }
    let oit = frames.iter().any(|f| t(f)["oit"] == true);
    let transparency = json!({
        "oit": oit,
        "layers": peak("transparency", "layers"),
        "peakFallbackPixels": frames.iter().filter(|f| t(f)["oit"] == true && t(f)["fallbackLag"].is_u64())
            .filter_map(|f| t(f)["fallbackPixels"].as_u64()).max(),
        "fallbackLag": peak("transparency", "fallbackLag"),
    });
    (
        particles,
        Value::Array(layers.into_values().collect()),
        transparency,
    )
}

/// A rendered frame of a trace: its tick, its milliseconds and each
/// pass's, on the GPU ([`gpu_frames`]) or the CPU ([`cpu_frames`]).
type GpuFrame = (f64, f64, Vec<(String, f64)>);

/// The trace's rendered frames as the CPU spent them: recording and
/// submitting each frame and each of its passes (the draws a pass issues
/// are its CPU time).
fn cpu_frames(trace: &Path) -> Result<Vec<GpuFrame>, String> {
    let text = std::fs::read(trace).map_err(|e| format!("{}: {e}", trace.display()))?;
    let doc: Value =
        serde_json::from_slice(&text).map_err(|e| format!("{}: {e}", trace.display()))?;
    let none = Vec::new();
    let events = doc["traceEvents"]
        .as_array()
        .or(doc.as_array())
        .unwrap_or(&none);
    let mut frames: std::collections::BTreeMap<u64, (f64, Vec<(String, f64)>)> = Default::default();
    for e in events.iter().filter(|e| e["ph"] == "X") {
        let (Some(tick), Some(name)) = (e["args"]["tick"].as_u64(), e["name"].as_str()) else {
            continue;
        };
        let ms = e["dur"].as_f64().unwrap_or(0.0) / 1000.0;
        let slot = frames.entry(tick).or_default();
        if e["cat"] == "render" && name.starts_with("frame ") {
            slot.0 += ms;
        } else if e["cat"] == "pass" {
            match slot.1.iter_mut().find(|p| p.0 == name) {
                Some(p) => p.1 += ms,
                None => slot.1.push((name.to_string(), ms)),
            }
        }
    }
    Ok(frames
        .into_iter()
        .filter(|(_, f)| f.0 > 0.0)
        .map(|(tick, (ms, passes))| (tick as f64, ms, passes))
        .collect())
}

fn gpu_frames(trace: &Path) -> Result<Vec<GpuFrame>, String> {
    let text = std::fs::read(trace).map_err(|e| format!("{}: {e}", trace.display()))?;
    let doc: Value =
        serde_json::from_slice(&text).map_err(|e| format!("{}: {e}", trace.display()))?;
    let none = Vec::new();
    let events = doc["traceEvents"]
        .as_array()
        .or(doc.as_array())
        .unwrap_or(&none);
    let mut renders: Vec<(f64, f64)> = events
        .iter()
        .filter(|e| {
            e["ph"] == "X"
                && e["cat"] == "render"
                && e["name"].as_str().is_some_and(|n| n.starts_with("frame "))
        })
        .map(|e| {
            (
                e["ts"].as_f64().unwrap_or(0.0),
                e["args"]["tick"].as_f64().unwrap_or(0.0),
            )
        })
        .collect();
    renders.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut frames: std::collections::BTreeMap<u64, (f64, Vec<(String, f64)>)> = Default::default();
    for e in events {
        if e["cat"] != "gpu" || e["ph"] != "X" {
            continue;
        }
        let Some(f) = e["args"]["frame"].as_u64() else {
            continue;
        };
        let ms = e["dur"].as_f64().unwrap_or(0.0) / 1000.0;
        let name = e["name"].as_str().unwrap_or_default();
        let slot = frames.entry(f).or_default();
        if name.starts_with("gpu frame") {
            // Waits between its passes are the driver's, and come and go.
            slot.0 = ms - e["args"]["idle"].as_f64().unwrap_or(0.0);
        } else if name.ends_with(" (in flight)") {
            // The same pass again, waits included.
        } else if let Some(p) = slot.1.iter_mut().find(|p| p.0 == name) {
            p.1 += ms;
        } else {
            slot.1.push((name.to_string(), ms));
        }
    }
    Ok(frames
        .into_iter()
        .filter_map(|(f, (total, passes))| {
            renders
                .get(f as usize)
                .map(|&(_, tick)| (tick, total, passes))
        })
        .collect())
}

fn median(mut v: Vec<f64>) -> f64 {
    v.sort_by(f64::total_cmp);
    match v.len() {
        0 => 0.0,
        n if n % 2 == 1 => v[n / 2],
        n => (v[n / 2 - 1] + v[n / 2]) / 2.0,
    }
}

/// The 90th percentile: an effect's heavy moment without one frame's
/// scheduling noise.
fn p90(mut v: Vec<f64>, default: f64) -> f64 {
    v.sort_by(f64::total_cmp);
    v.get(((0.9 * v.len() as f64) as usize).min(v.len().saturating_sub(1)))
        .copied()
        .unwrap_or(default)
}

fn round3(x: f64) -> f64 {
    (x * 1000.0).round() / 1000.0
}

/// How often the cost run plays an effect.
const PLAYS: usize = 3;

/// Step 4: one effect's cost from its own traced run.
fn cost(
    stage: &Stage,
    bundle: &Path,
    size: (u32, u32),
    effect: &Effect,
    timing: &Timing,
    b: Option<Bounds>,
    lift: f64,
) -> Result<Value, String> {
    let start = BASE_FROM + GAP;
    // Whole ticks, so that every play falls on the same frames.
    let every = ((timing.show + GAP) * TICK).ceil();
    let from = |play: usize| start * TICK + every * play as f64;
    let end = (from(PLAYS - 1)) / TICK + timing.show;
    let trace = stage.scratch.join("trace.json");
    let _ = std::fs::remove_file(&trace);
    let mut commands = vec![
        "0:stage:show".to_string(),
        format!(
            "0.1:{}",
            view_command(b, lift, stage.context["layered"] == true)
        ),
        format!("0.1:lift:{lift:.4}"),
    ];
    for play in 0..PLAYS {
        let at = from(play) / TICK;
        commands.push(format!("{at:.4}:play:{}", effect.id));
        commands.push(format!("{:.4}:clear", at + timing.show));
    }
    let trace_arg = trace.to_string_lossy().into_owned();
    let (summary, dir) = stage.run(bundle, size, commands, end + 0.1, &["--trace", &trace_arg])?;
    stage.done(&dir);
    let frames = gpu_frames(&trace)?;
    let _ = std::fs::remove_file(&trace);
    let base: Vec<_> = (frames.iter())
        .filter(|f| f.0 >= BASE_FROM * TICK && f.0 < start * TICK)
        .collect();
    let Some((tick, top)) = dearest(&frames, &from, timing.show * TICK) else {
        return Err(format!(
            "{}: the trace has no GPU times (the renderer `{}` reports none)",
            effect.id,
            summary["renderer"].as_str().unwrap_or("?")
        ));
    };
    let was = median(base.iter().map(|f| f.1).collect());
    let pass = |frames: &[&GpuFrame], name: &str| {
        let of = |f: &&GpuFrame| f.2.iter().find(|p| p.0 == name).map_or(0.0, |p| p.1);
        median(frames.iter().map(of).collect())
    };
    let mut passes = serde_json::Map::new();
    for (name, _) in top.iter().flat_map(|f| &f.2) {
        let more = pass(&top, name) - pass(&base, name);
        if more >= 0.01 {
            passes.insert(name.clone(), json!(round3(more)));
        }
    }
    Ok(json!({
        "renderer": summary["renderer"],
        "size": format!("{}x{}", size.0, size.1),
        "baselineMs": round3(was),
        "peakMs": round3((median(top.iter().map(|f| f.1).collect()) - was).max(0.0)),
        "peakSeconds": round3(tick / TICK),
        "peakPasses": passes,
    }))
}

/// The tick of an effect whose frame costs most, and that frame of each of its
/// plays, which begin at tick `from(play)`: the median of them is what counts.
fn dearest<'a>(
    frames: &'a [GpuFrame],
    from: &dyn Fn(usize) -> f64,
    ticks: f64,
) -> Option<(f64, Vec<&'a GpuFrame>)> {
    let at = |t: f64| frames.iter().find(|f| f.0 == t);
    let ms = |plays: &[&GpuFrame]| median(plays.iter().map(|f| f.1).collect());
    (WARM as u32..=ticks as u32)
        .map(f64::from)
        .map(|t| (t, (0..PLAYS).filter_map(|p| at(from(p) + t)).collect()))
        .filter(|(_, plays): &(f64, Vec<_>)| plays.len() * 2 > PLAYS)
        .max_by(|a, b| ms(&a.1).total_cmp(&ms(&b.1)))
}

/// `--together`: every effect at once on a grid, one traced run.
fn together(
    stage: &Stage,
    bundle: &Path,
    size: (u32, u32),
    effects: &[Effect],
    timing: &[Timing],
    out: &Path,
) -> Result<Value, String> {
    let n = effects.len();
    let cols = (n as f64).sqrt().ceil() as usize;
    let rows = n.div_ceil(cols);
    let place = |i: usize| {
        (
            ((i % cols) as f64 - (cols - 1) as f64 / 2.0) * SPACING,
            ((i / cols) as f64 - (rows - 1) as f64 / 2.0) * SPACING,
        )
    };
    let half = [cols as f64 * SPACING / 2.0, rows as f64 * SPACING / 2.0];
    let grid = Bounds {
        min: [-half[0], 0.0, -half[1]],
        max: [half[0], 2.0, half[1]],
        clipped: false,
    };
    let start = BASE_FROM + GAP;
    let show = timing.iter().map(|t| t.show).fold(0.2, f64::max);
    let end = start + show;
    let release = timing
        .iter()
        .filter_map(|t| t.release.map(|r| r.0))
        .max_by(f64::total_cmp);
    let shots = match release {
        Some(at) => [at - 1.0 / TICK, at + 1.0 / TICK, at + (show - at) * 0.65],
        None => [0.1, 0.4, 1.0].map(|t: f64| t.min(show)),
    };
    let mut commands = vec![
        "0:stage:show".to_string(),
        format!(
            "0.1:{}",
            view_command(Some(grid), 0.0, stage.context["layered"] == true)
        ),
    ];
    for (i, e) in effects.iter().enumerate() {
        let (x, z) = place(i);
        commands.push(format!("{start:.3}:add:{x}:{z}:{}", e.id));
    }
    for (k, t) in shots.iter().enumerate() {
        commands.push(format!("{:.3}:screenshot:together-{k}.png", start + t));
    }
    commands.push(format!("{end:.3}:clear"));
    let trace = stage.scratch.join("trace.json");
    let _ = std::fs::remove_file(&trace);
    let trace_arg = trace.to_string_lossy().into_owned();
    let (summary, dir) = stage.run(bundle, size, commands, end + 0.1, &["--trace", &trace_arg])?;
    let mut sheet = RgbaImage::new(size.0 * 3, size.1);
    for k in 0..shots.len() {
        let frame = open(&dir.join(format!("together-{k}.png")))?;
        image::imageops::overlay(&mut sheet, &frame, i64::from(k as u32 * size.0), 0);
    }
    let sheet_path = out.join("together.png");
    save(sheet, &sheet_path)?;
    stage.done(&dir);
    let gpu = gpu_frames(&trace)?;
    let cpu = cpu_frames(&trace)?;
    let _ = std::fs::remove_file(&trace);
    // Each clock's frame, then each pass the effects grew by a microsecond
    // or more.
    let growth = |frames: &[GpuFrame]| {
        let base: Vec<_> = frames
            .iter()
            .filter(|f| f.0 >= BASE_FROM * TICK && f.0 < start * TICK)
            .collect();
        let window: Vec<_> = frames
            .iter()
            .filter(|f| f.0 >= start * TICK + WARM && f.0 <= end * TICK)
            .collect();
        if base.is_empty() || window.is_empty() {
            return None;
        }
        let row = |of: &dyn Fn(&GpuFrame) -> f64| {
            let was = median(base.iter().map(|f| of(f)).collect());
            let all: Vec<f64> = window.iter().map(|f| of(f)).collect();
            json!({
                "emptyMs": round3(was),
                "peakMs": round3((p90(all.clone(), was) - was).max(0.0)),
                "typicalMs": round3((median(all) - was).max(0.0)),
            })
        };
        let mut names: Vec<&str> = Vec::new();
        for f in base.iter().chain(&window) {
            for (name, _) in &f.2 {
                if !names.contains(&name.as_str()) {
                    names.push(name);
                }
            }
        }
        let mut passes = serde_json::Map::new();
        for name in names {
            let r = row(&|f: &GpuFrame| f.2.iter().find(|p| p.0 == name).map_or(0.0, |p| p.1));
            if r["peakMs"].as_f64().unwrap_or(0.0) >= 0.001 {
                passes.insert(name.to_string(), r);
            }
        }
        Some((row(&|f: &GpuFrame| f.1), passes))
    };
    let Some((frame, passes)) = growth(&gpu) else {
        return Err(format!(
            "the trace has no GPU times (the renderer `{}` reports none)",
            summary["renderer"].as_str().unwrap_or("?")
        ));
    };
    let (cpu_frame, cpu_passes) = growth(&cpu).ok_or("the trace has no rendered frames")?;
    Ok(json!({
        "effects": effects.iter().map(|e| e.id.as_str()).collect::<Vec<_>>(),
        "spacing": SPACING,
        "context": stage.context,
        "variants": stage.variants,
        "renderer": summary["renderer"],
        "size": format!("{}x{}", size.0, size.1),
        "shownSeconds": round3(show),
        "releaseSeconds": release.map(round3),
        "frameSeconds": shots.map(round3),
        "sheet": sheet_path,
        "frame": frame,
        "passes": passes,
        "cpu": { "frame": cpu_frame, "passes": cpu_passes },
    }))
}

fn round2(v: [f64; 3]) -> [f64; 3] {
    v.map(|x| (x * 100.0).round() / 100.0)
}

/// The record's core back as a box.
fn core_of(record: &Value) -> Option<Bounds> {
    let v = |k: &str| -> Option<[f64; 3]> {
        let a = record["core"][k].as_array()?;
        Some([
            a.first()?.as_f64()?,
            a.get(1)?.as_f64()?,
            a.get(2)?.as_f64()?,
        ])
    };
    Some(Bounds {
        min: v("min")?,
        max: v("max")?,
        clipped: false,
    })
}

/// Key each record on its own cooked dependency closure, not unrelated effects
/// that happened to be previewed in the same batch.
fn content_key(index: &mut og_cook::cook::assets::Index, id: &str, context: &[String]) -> String {
    use og_core::hash::{hash_bytes, hash_words};
    index.roots = context.iter().cloned().collect();
    index.roots.insert(id.to_owned());
    let reachable = index.reachable();
    let hashes: BTreeMap<_, _> = index
        .assets
        .iter()
        .filter(|asset| reachable.contains(&asset.id))
        .map(|asset| (&asset.id, &asset.hash))
        .collect();
    let digest = hash_words(
        hashes
            .into_iter()
            .flat_map(|(key, hash)| [hash_bytes(key.as_bytes()), hash_bytes(hash.as_bytes())]),
    );
    format!("{digest:016x}")
}

/// What is not as it was when `record` was made: its cost would be of another
/// picture. Empty when nothing is.
fn changed_since(
    record: &Value,
    effect: &Effect,
    context: &Value,
    variant: &Value,
    content: &str,
) -> Vec<String> {
    let mut out = Vec::new();
    let mut say = |name: &str, was: &Value, now: &Value| {
        if was == now {
            return;
        }
        let (was, now) = (was.to_string(), now.to_string());
        out.push(if was.len() + now.len() > 120 {
            format!("another {name}")
        } else {
            format!("{name} {now}, was {was}")
        });
    };
    say("effect", &record["effect"], &json!(effect.id));
    say("type", &record["type"], &json!(effect.factory));
    for (was, now) in [(&record["context"], context), (&record["variant"], variant)] {
        let mut names: Vec<&String> = [was, now]
            .into_iter()
            .filter_map(Value::as_object)
            .flat_map(serde_json::Map::keys)
            .collect();
        names.sort();
        names.dedup();
        for name in names {
            say(name, &was[name], &now[name]);
        }
    }
    if record["contentHash"] != content {
        out.push("the effect or what it uses was edited".into());
    }
    out
}

fn go_typed(a: &Args) -> Result<(Vec<Value>, String), (u8, String)> {
    let fail = |e: String| (1, e);
    let p = Project::open(Path::new(&a.project)).map_err(fail)?;
    if !p.manifest {
        return Err((
            1,
            format!(
                "{}: no og-project.json; a preview plays an effect of a project's assets (--project DIR)",
                p.root.display()
            ),
        ));
    }
    let package =
        project::engine_package(Some(&p.root)).ok_or((1, project::NO_ENGINE.to_string()))?;
    let checked =
        og_cook::cook::source_project::Project::open(&p.root).map_err(|e| fail(e.to_string()))?;
    let index = og_cook::cook::source_index::Index::open(&p.root, &checked)
        .map_err(|e| fail(e.to_string()))?;
    let effects: Vec<Effect> = a
        .effects
        .iter()
        .map(|e| asset_id(&p.root, e, &index, a.hud_unit.is_some()))
        .collect::<Result<_, _>>()
        .map_err(|e| (if a.hud_unit.is_some() { 2 } else { 1 }, e))?;
    if a.layers.is_some() && effects.iter().any(|e| e.factory != "vfx") {
        return Err((
            2,
            "--layers requires file.vfx; baked sheets and standalone emitters have no composition"
                .into(),
        ));
    }
    if a.params_file.is_some() && effects.iter().any(|e| e.factory != "vfx") {
        return Err((2, "--params-file requires file.vfx".into()));
    }
    if !a.params.is_empty() && effects.iter().any(|e| e.factory == "particles") {
        return Err((
            2,
            "--params requires file.vfx; file.particles has no parameters".into(),
        ));
    }
    let pixel: Vec<&str> = effects
        .iter()
        .filter(|e| e.factory == "vfx2d")
        .map(|e| e.id.as_str())
        .collect();
    if !pixel.is_empty() && pixel.len() != effects.len() {
        return Err((2, "preview `type vfx` and `type vfx2d` effects in separate calls: one stage is 3D, the other 2D".into()));
    }
    let dim = if pixel.is_empty() { "3d" } else { "2d" };
    if dim == "2d"
        && (!a.params.is_empty()
            || a.seed.is_some()
            || !a.motion.is_empty()
            || a.release_ticks.is_some())
    {
        return Err((
            2,
            "--params, --motion, --seed and --release require file.vfx; file.vfx2d is baked at cook time"
                .into(),
        ));
    }
    if a.layered && effects.iter().any(|e| e.factory != "vfx") {
        return Err((
            2,
            "--layered shows file.vfx in 2D; file.vfx2d always is".into(),
        ));
    }
    if dim == "2d"
        && (a.project_look
            || !a.look.is_empty()
            || !a.scene.is_empty()
            || a.camera.is_some()
            || a.position != [0.0; 3])
    {
        return Err((
            2,
            "look/scene/position/camera preview options currently require file.vfx (3D)".into(),
        ));
    }
    let out = a
        .out
        .as_ref()
        .map(|o| std::path::absolute(o).unwrap_or_else(|_| PathBuf::from(o)))
        .unwrap_or_else(|| p.root.join("og-out/vfx-preview"));
    std::fs::create_dir_all(&out).map_err(|e| fail(format!("{}: {e}", out.display())))?;
    let record_path = |e: &Effect| out.join(format!("{}.json", e.id));
    let look = if a.project_look {
        crate::project::snapshot(&p.root).map_err(fail)?["startup"]["look"]
            .as_str()
            .map(str::to_owned)
            .ok_or_else(|| {
                (
                    2,
                    "--project-look requires project.ts's look declaration".into(),
                )
            })?
    } else {
        a.look.clone()
    };
    let mut roots: Vec<_> = effects.iter().map(|e| e.id.clone()).collect();
    for context in [&look, &a.scene]
        .into_iter()
        .filter(|id| !id.is_empty() && !id.starts_with('@'))
    {
        let id = index
            .entries
            .get(context)
            .or_else(|| index.entries.values().find(|e| &e.file == context))
            .ok_or_else(|| fail(format!("{context}: no checked preview context declaration")))?;
        roots.push(id.id.clone());
    }
    eprintln!(
        "og preview vfx: cooking {} selected root(s) and their dependencies",
        roots.len()
    );
    let context_roots = roots[effects.len()..].to_vec();
    let scratch = match a.live {
        Some(port) => p
            .work_dir()
            .join(format!("vfx-live-{port}-{}", std::process::id())),
        None => p.work_dir().join("vfx-preview"),
    };
    // One at a time in a project: two would draw into each other's stage, and
    // time each other's work. Freed when this returns.
    let _turn = match a.live {
        Some(_) => None,
        None => Some(turn(&scratch.with_extension("lock")).map_err(fail)?),
    };
    live::prepare(&p, &scratch, dim).map_err(fail)?;
    let mut context = if let Some(unit) = a.hud_unit {
        json!({"hud":true, "unit":unit, "size":a.size, "engine":p.engine})
    } else {
        json!({
            "enabled": !look.is_empty() || !a.scene.is_empty() || a.camera.is_some() || a.position != [0.0; 3],
            "look": look, "scene": a.scene, "position": a.position, "camera": a.camera,
            "motion": a.motion,
            "sockets": a.sockets,
            "layered": a.layered,
            "stage": a.stage, "size": a.size, "quality": a.quality, "engine": p.engine,
        })
    };
    if let Some(ticks) = &a.ticks {
        context["ticks"] = json!(ticks);
    }
    let mut stage = Stage {
        project: &p,
        package: &package,
        scratch: scratch.clone(),
        runs: Default::default(),
        quality: &a.quality,
        keep: a.keep,
        context,
        variants: BTreeMap::new(),
    };
    // Mounting the HUD also loads the UI pack and its string tables. Cook
    // the preview's own import graph, regardless of what the game imports.
    let mut code = og_cook::cook::CodeGraph::default();
    let hud = if a.hud_unit.is_some() {
        for e in &effects {
            stage.variants.insert(e.id.clone(), json!({"emitter":e.factory == "particles", "params":a.params, "seed":a.seed.unwrap_or(1), "layers":a.layers}));
        }
        let bundle = stage.bundle(dim, a.size, "tier").map_err(fail)?;
        code =
            og_cook::cook::CodeGraph::read(&project::graph_of(&bundle), &p.root).map_err(fail)?;
        Some(bundle)
    } else {
        None
    };
    let watched = a
        .live
        .map(|_| live::sources(&p.root, a.params_file.as_deref(), &out))
        .transpose()
        .map_err(fail)?;
    let mut report = crate::cook::cook_roots(&p.root, roots.clone(), code.clone()).map_err(fail)?;
    eprintln!("og preview vfx: {}", crate::cook::summary(&report));
    let mut cooked = Bundle::open(&p.root.join("cooked")).map_err(|e| fail(e.to_string()))?;
    let overrides = || match &a.params_file {
        Some(path) => live::params(path),
        None => Ok(a.params.clone()),
    };
    let params = overrides().map_err(fail)?;
    let mut timing = Vec::new();
    for e in &effects {
        let (tm, variant) = timeline(&cooked, e, a, &params)?;
        timing.push(tm);
        stage.variants.entry(e.id.clone()).or_insert(variant);
    }
    let keys = match &a.keys {
        Some(dir) => key_frames(dir, &timing[0].beats).map_err(|e| (2, e))?,
        None => Vec::new(),
    };
    if !keys.is_empty() {
        let cells = 2 * keys.len() as u64;
        if u64::from(a.size.0) * u64::from(a.size.1) * cells > 64 * 1024 * 1024 {
            return Err((
                2,
                "--keys sheet exceeds 64 megapixels; reduce --size".into(),
            ));
        }
        timing[0].ticks = Some(keys.iter().map(|k| k.tick).collect());
        timing[0].keys = keys;
    }
    let show = match hud {
        Some(bundle) => bundle,
        None => stage.bundle(dim, a.size, "tier").map_err(fail)?,
    };
    if let (Some(port), Some(seen)) = (a.live, watched) {
        let effect = &effects[0];
        let plan = |tm: &Timing,
                    variant: &Value,
                    cooked: &Bundle,
                    report: &og_cook::cook::Report| {
            let mut setup = vec![];
            if a.hud_unit.is_none() && dim == "3d" {
                setup.push(
                    view_command(None, 0., a.layered)
                        .split(':')
                        .map(str::to_owned)
                        .collect::<Vec<_>>(),
                );
            }
            let play = if a.hud_unit.is_some() {
                json!(["hud_variant", effect.id, variant.to_string()])
            } else {
                json!(["variant", effect.id, variant.to_string()])
            };
            let duration = (tm.show * TICK).ceil() as u64;
            json!({"setup":setup, "apply":play, "warm":a.hud_unit.is_none(), "cycle":{"clear":["clear"], "duration":duration},
                "size":a.size, "ticks":a.ticks, "events":tm.event_ticks(), "out":out, "contentHash":live::content_hash(cooked,report)})
        };
        let mut variant = stage.variants[&effect.id].clone();
        if a.hud_unit.is_some() {
            variant["params"] = json!(params);
        }
        let initial = plan(&timing[0], &variant, &cooked, &report);
        let mut dirty = false;
        let result = live::run(
            live::Host {
                root: &p.root,
                package: &package,
                scratch: &scratch,
            },
            &show,
            port,
            seen,
            initial,
            |recook| {
                dirty |= recook;
                if dirty {
                    let updated = crate::cook::cook_roots(&p.root, roots.clone(), code.clone())?;
                    cooked = Bundle::open(&p.root.join("cooked")).map_err(|e| e.to_string())?;
                    report = updated;
                    dirty = false;
                }
                let params = overrides()?;
                let (tm, mut variant) =
                    timeline(&cooked, effect, a, &params).map_err(|(_, e)| e)?;
                if a.hud_unit.is_some() {
                    variant = stage.variants[&effect.id].clone();
                    variant["params"] = json!(params);
                }
                Ok(plan(&tm, &variant, &cooked, &report))
            },
        );
        stage.done(&scratch);
        return result
            .map(|()| (vec![], "Live preview closed".into()))
            .map_err(fail);
    }
    if a.together {
        if dim == "2d" {
            return Err((
                2,
                "--together places 3D effects (type vfx) on a grid".into(),
            ));
        }
        let record = together(&stage, &show, a.size, &effects, &timing, &out).map_err(fail)?;
        let path = out.join("together.json");
        std::fs::write(
            &path,
            format!(
                "{}\n",
                serde_json::to_string_pretty(&record).unwrap_or_default()
            ),
        )
        .map_err(|e| fail(format!("{}: {e}", path.display())))?;
        drop(show);
        if !a.keep {
            let _ = std::fs::remove_dir_all(&scratch);
        }
        let mut human = String::new();
        let f = &record["frame"];
        let _ = writeln!(
            human,
            "{} effects at once, {} m apart, at {} on {}: GPU +{} ms at the peak, +{} ms typical, over an empty frame of {} ms",
            effects.len(),
            SPACING,
            record["size"].as_str().unwrap_or_default(),
            record["renderer"].as_str().unwrap_or("?"),
            f["peakMs"],
            f["typicalMs"],
            f["emptyMs"]
        );
        for (name, r) in record["passes"].as_object().into_iter().flatten() {
            let _ = writeln!(
                human,
                "  {name}: +{} ms peak, +{} ms typical (empty {} ms)",
                r["peakMs"], r["typicalMs"], r["emptyMs"]
            );
        }
        let _ = writeln!(
            human,
            "  sheet {}",
            record["sheet"].as_str().unwrap_or_default()
        );
        return Ok((vec![record], human));
    }
    let mut assets = og_cook::cook::assets::Index::read(&p.root).map_err(fail)?;
    let mut records: Vec<Value> = Vec::new();
    if a.cost_only {
        for e in &effects {
            let path = record_path(e);
            let record = std::fs::read(&path)
                .ok()
                .and_then(|b| serde_json::from_slice::<Value>(&b).ok())
                .ok_or_else(|| fail(format!("{}: --cost-only reads an earlier preview's record; run `og preview vfx {} --no-cost` with the same --out first", path.display(), e.id)))?;
            let changed = changed_since(
                &record,
                e,
                &stage.context,
                &stage.variants[&e.id],
                &content_key(&mut assets, &e.id, &context_roots),
            );
            if !changed.is_empty() {
                return Err((
                    2,
                    format!(
                        "{}: --cost-only times the picture this record is of, and that is no longer this one: {}. Give it the same flags, or run without --cost-only for both",
                        path.display(),
                        changed.join("; ")
                    ),
                ));
            }
            records.push(record);
        }
    } else {
        let boxes = if dim == "3d" && a.hud_unit.is_none() {
            eprintln!("og preview vfx: measuring bounds");
            let measure = stage.bundle(dim, a.size, "off").map_err(fail)?;
            bounds(&stage, &measure, &effects, &timing, &a.motion).map_err(fail)?
        } else {
            vec![None; effects.len()]
        };
        eprintln!("og preview vfx: drawing {} effect sheet(s)", effects.len());
        let sheets = shots(&stage, &show, a.size, &effects, &timing, &boxes, &out).map_err(fail)?;
        for (((e, tm), b), s) in effects.iter().zip(&timing).zip(&boxes).zip(&sheets) {
            let core = b.map(|m| json!({ "min": round2(m.core.min), "max": round2(m.core.max) }));
            let bounds = b.map(|m| {
                let b = m.reach;
                let size: [f64; 3] = std::array::from_fn(|i| b.max[i] - b.min[i]);
                json!({
                    "min": round2(b.min), "max": round2(b.max), "size": round2(size),
                    "anchor": if m.centred() { "centre" } else { "ground" },
                    "belowOrigin": (m.below * 100.0).round() / 100.0,
                    "clipped": b.clipped,
                })
            });
            records.push(json!({
                "effect": e.id,
                "type": e.factory,
                "variant": stage.variants[&e.id],
                "contentHash": content_key(&mut assets, &e.id, &context_roots),
                "sheet": s.sheet,
                "durationSeconds": round3(tm.duration),
                "loop": tm.looping,
                "impactSeconds": tm.impact.map(round3),
                "events": tm.event_ticks(),
                "releaseSeconds": tm.release.map(|r| round3(r.0)),
                "shownSeconds": round3(tm.show),
                "frameSeconds": s.ticks.iter().map(|&t| round3(f64::from(t) / TICK)).collect::<Vec<_>>(),
                "frameTicks": s.ticks,
                "columns": if tm.keys.is_empty() { grid(s.ticks.len()).0 } else { tm.keys.len() as u32 },
                "keys": tm.keys.iter().map(|k| json!({"event": k.event, "tick": k.tick, "image": k.image})).collect::<Vec<_>>(),
                "layers": tm.layers,
                "elements": tm.elements,
                "bounds": bounds,
                "core": core,
                "raised": if stage.context["enabled"] == true { 0.0 } else { b.map_or(0.0, |m| (m.lift() * 100.0).round() / 100.0) },
                "context": stage.context,
                "draws": a.hud_unit.is_none().then_some(s.draws),
                "particles": s.particles,
                "layers": s.layers,
                "transparency": s.transparency,
                "warnings": s.warnings,
                "cost": Value::Null,
            }));
        }
    }
    if a.cost {
        for ((e, tm), record) in effects.iter().zip(&timing).zip(&mut records) {
            let lift = record["raised"].as_f64().unwrap_or(0.0);
            record["cost"] =
                cost(&stage, &show, a.size, e, tm, core_of(record), lift).map_err(fail)?;
        }
    }
    for (e, record) in effects.iter().zip(&records) {
        let path = record_path(e);
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)
                .map_err(|e| fail(format!("{}: {e}", parent.display())))?;
        }
        std::fs::write(
            &path,
            format!(
                "{}\n",
                serde_json::to_string_pretty(record).unwrap_or_default()
            ),
        )
        .map_err(|e| fail(format!("{}: {e}", path.display())))?;
    }
    drop(show);
    if !a.keep {
        let _ = std::fs::remove_dir_all(&scratch);
    }
    let mut human = String::new();
    for r in &records {
        let b = &r["bounds"];
        let size = if let Some(unit) = a.hud_unit {
            format!("HUD Effect, {unit} CSS px per unit")
        } else if r["type"] == "vfx2d" {
            "a pixel effect, drawn at whole screen pixels".to_string()
        } else if b.is_null() {
            "nothing measurable".to_string()
        } else {
            format!(
                "{} x {} x {} m{}, {}",
                b["size"][0],
                b["size"][1],
                b["size"][2],
                if b["clipped"] == true {
                    " at least"
                } else {
                    ""
                },
                if b["anchor"] == "centre" {
                    "about its origin (anchor centre)"
                } else {
                    "standing on its origin (anchor ground)"
                }
            )
        };
        let length = if r["loop"] == true {
            "loops".to_string()
        } else {
            format!("{} s", r["durationSeconds"])
        };
        let impact = r["impactSeconds"]
            .as_f64()
            .map_or(String::new(), |t| format!(", impact at {t} s"));
        let release = r["releaseSeconds"]
            .as_f64()
            .map_or(String::new(), |t| format!(", release at {t} s"));
        let _ = writeln!(
            human,
            "{}: {length}{impact}{release}; {size}",
            r["effect"].as_str().unwrap_or_default()
        );
        if a.hud_unit.is_none() {
            let p = &r["particles"];
            let _ = writeln!(
                human,
                "  draws {}, particle slots {}, live at most {}, spawned {}",
                r["draws"], p["capacity"], p["peakAlive"], p["spawned"]
            );
            let t = &r["transparency"];
            if t["oit"] == true && t["layers"].as_u64().is_some_and(|n| n > 0) {
                let _ = writeln!(
                    human,
                    "  transparency: {} layers a pixel, at most {} pixels over them",
                    t["layers"], t["peakFallbackPixels"]
                );
            } else if t["oit"] == true {
                let _ = writeln!(human, "  transparency: weighted, no per-pixel layers");
            }
            for l in r["layers"].as_array().into_iter().flatten() {
                let frames = if l["activeFrames"].is_null() {
                    "a cue, not drawn".to_string()
                } else {
                    format!(
                        "active in {} frames, drawn in {}",
                        l["activeFrames"], l["drawnFrames"]
                    )
                };
                let mut live = if l["peakAlive"].is_null() {
                    String::new()
                } else {
                    format!(", live at most {}", l["peakAlive"])
                };
                if let Some(t) = l["minThinning"].as_f64().filter(|t| *t < 1.0) {
                    let _ = write!(live, ", thinned to {t}");
                }
                if l["spilled"] == true {
                    live.push_str(", spilled to the CPU");
                }
                if l["halfRes"] == true {
                    live.push_str(", half resolution");
                }
                let _ = writeln!(
                    human,
                    "  [{}] {}: {}{frames}{live}",
                    l["index"],
                    l["kind"].as_str().unwrap_or_default(),
                    if l["enabled"] == false {
                        "disabled, "
                    } else {
                        ""
                    },
                );
            }
        }
        if let Some(c) = r["cost"].as_object() {
            let passes = c["peakPasses"].as_object();
            let of: Vec<String> = (passes.into_iter().flatten())
                .map(|(name, ms)| format!("{name} +{ms}"))
                .collect();
            let grown = match c["peakMs"].as_f64() {
                Some(ms) if ms >= LEAST_MS => format!(
                    "+{ms} ms at its peak, {} s in, over an empty frame of {} ms ({})",
                    c["peakSeconds"],
                    c["baselineMs"],
                    of.join(", ")
                ),
                _ => format!(
                    "too little to tell from the wavering of an empty frame of {} ms",
                    c["baselineMs"]
                ),
            };
            let _ = writeln!(
                human,
                "  GPU {grown} at {} on {}",
                c["size"].as_str().unwrap_or_default(),
                c["renderer"].as_str().unwrap_or("?")
            );
        }
        for w in r["warnings"].as_array().into_iter().flatten() {
            let _ = writeln!(human, "  warning: {}", w.as_str().unwrap_or_default());
        }
        let _ = writeln!(human, "  sheet {}", r["sheet"].as_str().unwrap_or_default());
    }
    Ok((records, human))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn preview_loop_requires_standalone_cli_and_one_effect() {
        let mut ctx = ProjectCtx::from_env(None, false, None, true).unwrap();
        ctx.root = Some(ctx.caller_cwd.clone());
        let request = || {
            serde_json::from_value::<PreviewVfxReq>(json!({
                "live":47881, "effects":["base/fx"], "ticks":"0,7-8"
            }))
            .unwrap()
        };
        assert!(args_from_req(&ctx, request()).is_err());
        ctx.stream_to_stdout = true;
        let args = args_from_req(&ctx, request()).unwrap();
        assert_eq!(args.ticks, Some(vec![0, 7, 8]));
        let mut multiple = request();
        multiple.effects.push("base/other".into());
        assert!(args_from_req(&ctx, multiple).is_err());
        let mut cost = request();
        cost.cost_only = true;
        assert!(args_from_req(&ctx, cost).is_err());
    }

    #[test]
    fn sweep_replay_keeps_the_layer_delay_and_socket_span() {
        let mut sweep =
            json!({"rate":30,"ticks":[1,3],"sockets":true,"motion":[[0,0,0,0,2,0],[4,0,0,0,1,0]]});
        let (poses, sockets) = preview_motion(sweep.to_string().as_bytes()).unwrap();
        assert!(sockets);
        assert_eq!(poses.len(), 7);
        assert_eq!(poses[2], poses[0]);
        assert_eq!(poses[4], unturned([2.0, 0.0, 0.0, 0.0, 1.5, 0.0]));
        assert_eq!(poses[6][0], 4.0);
        sweep["ticks"] = json!([1, 1]);
        assert!(preview_motion(sweep.to_string().as_bytes()).is_err());
    }

    #[test]
    fn a_move_rides_its_weapon_node_with_the_tip_as_second_socket() {
        let inspected = json!({"clip":"Thrust","perTick":[
            {"hand":[1,2,3],"handRotation":[0.5,0,0,0.5],"tip":[1,2,5],"tipSpeed":0},
            {"hand":[1,2,4],"handRotation":[0,0,0,1],"tip":[1,3,4],"tipSpeed":60}
        ]});
        let (poses, sockets) = preview_motion(inspected.to_string().as_bytes()).unwrap();
        assert!(sockets);
        assert_eq!(
            poses,
            [
                [1.0, 2.0, 3.0, 0.0, 0.0, 2.0, 0.5, 0.0, 0.0, 0.5],
                [1.0, 2.0, 4.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0]
            ]
        );
    }

    #[test]
    fn preview_distinguishes_capacity_missing_readbacks_and_measured_zero() {
        let frames = [
            json!({"particles":{"capacity":70,"alive":null},"transparency":{"oit":true,"fallbackLag":null}}),
            json!({"particles":{"capacity":60,"alive":43},"transparency":{"oit":true,"fallbackLag":1,"fallbackPixels":0}}),
        ];
        let (p, _, t) = frame_facts(&frames[..1], "hit");
        assert!(p["peakAlive"].is_null() && t["peakFallbackPixels"].is_null());
        let (p, _, t) = frame_facts(&frames, "hit");
        assert_eq!(p["capacity"], 70);
        assert_eq!(p["peakAlive"], 43);
        assert_eq!(p["aliveUnknownFrames"], 1);
        assert_eq!(t["peakFallbackPixels"], 0);
    }

    #[test]
    fn preview_indices_keep_the_requested_frames_in_playback_order() {
        assert_eq!(indices("0,2-4,9", "--ticks", 5).unwrap(), [0, 2, 3, 4, 9]);
        assert_eq!(grid(1), (1, 1));
        assert_eq!(grid(6), (3, 2));
        for bad in ["", "-1", "4-3", "1-2,2", "1,0", "0-4294967295", "1-5,6"] {
            assert!(indices(bad, "--ticks", 5).is_err(), "{bad}");
        }
    }

    #[test]
    fn hud_has_its_own_scale_and_rejects_world_options_even_at_defaults() {
        let mut req: PreviewVfxReq =
            serde_json::from_value(json!({"effects":["base/hit"],"hud":true})).unwrap();
        assert_eq!(hud_unit(&req), Ok(Some(1.0)));
        req.unit = Some(0.0);
        assert!(hud_unit(&req).is_err());
        req.unit = Some(100.0);
        req.position = Some("0,0,0".into());
        assert!(hud_unit(&req).unwrap_err().contains("--position"));
        req.position = None;
        req.cost_only = true;
        assert!(hud_unit(&req).unwrap_err().contains("--cost-only"));
        req.cost_only = false;
        assert_eq!(hud_unit(&req), Ok(Some(100.0)));
        req.hud = false;
        assert!(hud_unit(&req).is_err());
    }

    #[test]
    fn release_is_a_positive_spawn_relative_tick() {
        for seconds in [0.0, -1.0, f64::NAN, f64::INFINITY, f64::MAX] {
            assert!(release_ticks(seconds).is_err());
        }
        assert_eq!(release_ticks(0.001), Ok(1));
        assert_eq!(release_ticks(0.304), Ok(18));
    }

    #[test]
    fn a_short_burst_is_the_peak_and_one_plays_noise_is_not() {
        let from = |play: usize| 100.0 + 50.0 * play as f64;
        let mut frames = Vec::new();
        for play in 0..PLAYS {
            for t in 0..40 {
                let burst = if t == 21 { 3.0 } else { 1.0 };
                let noise = if play == 1 && t == 30 { 9.0 } else { 0.0 };
                frames.push((from(play) + f64::from(t), burst + noise, Vec::new()));
            }
        }
        let (tick, plays) = dearest(&frames, &from, 39.0).unwrap();
        assert_eq!((tick, plays.len()), (21.0, PLAYS));
    }

    #[test]
    fn key_frames_are_named_after_the_effects_events() {
        let dir = std::env::temp_dir().join(format!("og-keys-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let beats = [(12, "charge".to_string()), (30, "burst".to_string())];
        for name in ["burst.png", "burst+6.png", "charge+3.jpg", "notes.txt"] {
            std::fs::write(dir.join(name), b"").unwrap();
        }
        let keys = key_frames(&dir, &beats).unwrap();
        let seen: Vec<_> = keys.iter().map(|k| (k.tick, k.event.as_str())).collect();
        assert_eq!(seen, [(15, "charge"), (30, "burst"), (36, "burst")]);
        std::fs::write(dir.join("fade.png"), b"").unwrap();
        let why = key_frames(&dir, &beats).unwrap_err();
        assert!(
            why.contains("fade.png") && why.contains("charge, burst"),
            "{why}"
        );
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn sheet_reserves_neighboring_beats_but_never_changes_explicit_ticks() {
        let mut tm = Timing::new(1.8, false, None, vec![]);
        tm.beats = vec![
            (18, "flash".into()),
            (18, "sound".into()),
            (19, "bloom".into()),
        ];
        assert_eq!(tm.event_ticks()[2], json!({"tick":19,"name":"bloom"}));
        let frames = tm.sheet_ticks(tm.show);
        assert_eq!(frames.len(), 6);
        assert!(frames.windows(2).any(|pair| pair == [18, 24]));
        // A flash over before its beat is shown has a frame of its own.
        tm.parts = vec![(19, 22), (19, 60)];
        let frames = tm.sheet_ticks(tm.show);
        assert!(frames.windows(3).any(|three| three == [18, 20, 24]));
        tm.ticks = Some(vec![12]);
        assert_eq!(tm.sheet_ticks(tm.show), [12]);
    }

    #[test]
    fn release_shows_hold_outro_and_decay_in_both_passes() {
        let mut fx = Vfx {
            duration: 1.5,
            looping: false,
            sustain: Some([0.304, 1.0]),
            events: vec![og_cook::vfx::VfxEventKey {
                name: IMPACT.into(),
                time: 1.25,
            }],
            elements: vec![],
            params: vec![],
        };
        let preview = |fx: &Vfx, ticks| {
            let mut tm = Timing::new(fx.duration, fx.looping, None, vec![]);
            tm.events(fx, Some(ticks));
            tm.released(fx, ticks, 0.75);
            tm
        };
        let short = preview(
            &Vfx {
                sustain: Some([0.30, 0.301]),
                ..fx.clone()
            },
            60,
        );
        // The hold occupies tick 18 alone. Releasing at 60 resumes at 19.
        assert_eq!((short.impact.unwrap() * TICK).round(), 116.0);
        assert_eq!((short.release.unwrap().1 * TICK).round(), 131.0);
        let tm = preview(&fx, 600);
        assert_eq!(tm.impact, Some(10.25));
        assert_eq!(tm.show, 11.25);
        for times in [
            tm.samples(SAMPLES, tm.show).to_vec(),
            tm.samples(FRACTIONS, 0.1).to_vec(),
        ] {
            assert!(times.is_sorted());
            assert!(times.iter().any(|&t| t < 10.0));
            assert!(times.contains(&(10.25 + 2.0 / TICK)));
            assert!(times.iter().any(|&t| t > 10.5));
            assert!(times.iter().all(|&t| t < tm.show));
        }
        assert_eq!(preview(&fx, 18).impact, Some(0.55));
        let early = preview(&fx, 12);
        assert_eq!(early.impact, None);
        assert_eq!(early.show, 0.95);

        fx.sustain = None;
        fx.looping = true;
        let looped = preview(&fx, 30);
        assert_eq!(looped.impact, None);
        assert_eq!(looped.show, 1.25);
        assert!(looped.samples(FRACTIONS, looped.show)[3] > 0.5);
    }

    #[test]
    fn late_impacts_are_measured_and_shown_before_clear() {
        for looping in [false, true] {
            let tm = Timing::new(6.0, looping, Some(5.0), vec![]);
            assert_eq!(tm.show, 6.0);
            let at = 5.0 + 2.0 / TICK;
            assert!(tm.samples(SAMPLES, tm.show).contains(&at));
            assert!(tm.samples(FRACTIONS, tm.show).contains(&at));
        }
        let end = Timing::new(1.0, false, Some(1.0), vec![]);
        assert!(
            end.samples(FRACTIONS, end.show)
                .iter()
                .all(|&t| t < end.show)
        );
    }

    #[test]
    fn overrides_follow_asset_order_and_keep_unset_defaults() {
        let params = [
            VfxParam {
                name: "size".into(),
                default: 2.0,
            },
            VfxParam {
                name: "active".into(),
                default: 1.0,
            },
        ];
        let overrides = BTreeMap::from([("active".into(), 0.0)]);
        assert_eq!(
            ordered_params("fx", &params, &overrides).unwrap(),
            [2.0, 0.0]
        );
        assert!(ordered_params("fx", &params[..1], &overrides).is_err());
    }

    #[test]
    fn content_key_tracks_referenced_assets_but_not_other_batch_members() {
        use og_cook::cook::assets::{Asset, Index};
        let asset = |id: &str| Asset {
            id: id.to_owned(),
            source: String::new(),
            kind: String::new(),
            file: String::new(),
            group: None,
            bytes: 0,
            hash: "first".into(),
            perceptual: None,
            refs: Default::default(),
            provenance: None,
        };
        let mut index = Index {
            assets: vec![asset("hit"), asset("sparks"), asset("smoke")],
            ..Index::default()
        };
        index.assets[0].refs.insert("sparks".into());
        let original = content_key(&mut index, "hit", &[]);
        index.assets[2].hash = "second".into();
        assert_eq!(original, content_key(&mut index, "hit", &[]));
        index.assets[1].hash = "second".into();
        assert_ne!(original, content_key(&mut index, "hit", &[]));
    }

    #[test]
    fn cost_only_rejects_stale_or_different_variants() {
        let effect = Effect {
            id: "base/hit".into(),
            factory: "vfx".into(),
        };
        let context = json!({"quality":"high","size":[960,540]});
        let variant = json!({"params":[0.5],"seed":42,"releaseTicks":60});
        let record = json!({"effect":effect.id,"type":"vfx","context":context,"variant":variant,"contentHash":"abc"});
        let accepts = |r: &Value| changed_since(r, &effect, &context, &variant, "abc").is_empty();
        assert!(accepts(&record));
        let mut hud = record.clone();
        hud["context"]["hud"] = json!(true);
        assert!(!accepts(&hud));
        for path in [
            "/variant/params/0",
            "/variant/seed",
            "/variant/releaseTicks",
            "/context/quality",
            "/context/size",
            "/contentHash",
            "/effect",
            "/variant",
        ] {
            let mut stale = record.clone();
            *stale.pointer_mut(path).unwrap() = Value::Null;
            assert!(!accepts(&stale), "{path}");
        }
        // It names what differs, not everything that could.
        let mut other = variant.clone();
        other["seed"] = json!(7);
        assert_eq!(
            changed_since(&record, &effect, &context, &other, "abc"),
            ["seed 7, was 42"]
        );
    }
}
