//! `og inspect video`: tools for the footage of an interactive film (og.flow's
//! segments).
//!
//! - `og inspect video <path> --edges [--out <dir>]` writes the first and last frame
//!   of a clip as PNG (`<stem>.first.png`, `<stem>.last.png`): the last
//!   frame is the seed an image-to-video model continues from for the next
//!   clip, the first lets an author check a cut joins. `path` is a media
//!   file (`.mp4`, `.webm`, `.mov`) or a checked `file.video` TS declaration, whose
//!   `source`, `maxSeconds` and `fps` it reads.

mod study;

use crate::action::{Action, ActionOutput, PositionalArg, ProjectCtx, Scope};
use crate::output_error::OgCliError;
use og_cook::cook::video::ffmpeg_bin;
use og_core::reflect::source::schemars::{self, JsonSchema};
use serde::Deserialize;
use serde_json::{Value, json};
use std::path::{Path, PathBuf};
use std::process::Command;

#[derive(Clone, Debug, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct InspectVideoReq {
    /// Video clip (`.mp4`, `.webm`, `.mov`) or `file.video` TS declaration.
    pub input: String,
    /// Extract first and last frames only (`<stem>.first.png`, `<stem>.last.png`).
    #[serde(default)]
    pub edges: bool,
    /// Sampling interval in seconds (default 0.25).
    #[serde(default)]
    pub interval: Option<f64>,
    /// Comma-separated explicit timestamps in seconds to capture.
    #[serde(default)]
    pub at: Option<String>,
    /// Rolling window duration in seconds (default 3.0).
    #[serde(default)]
    pub window: Option<f64>,
    /// Cut-change threshold in `0..=1` (default 0.35).
    #[serde(default)]
    pub cut_change: Option<f64>,
    /// Output directory for frames and contact sheet.
    #[serde(default)]
    pub out: Option<String>,
}

pub struct InspectVideoAction;

impl Action for InspectVideoAction {
    type Req = InspectVideoReq;
    type Resp = Value;

    const NAME: &'static str = "inspect.video";
    const CLI_PATH: &'static str = "inspect video";
    const SUMMARY: &'static str = "Study video frames or extract its edges";
    const SCOPE: Scope = Scope::Author;
    const POSITIONALS: &'static [PositionalArg] = &[PositionalArg {
        field: "input",
        required: true,
        variadic: false,
    }];

    fn run(
        &self,
        ctx: &ProjectCtx,
        req: InspectVideoReq,
    ) -> Result<ActionOutput<Value>, OgCliError> {
        let path = ctx.resolve_caller_path(&req.input);
        let out = req.out.as_deref().map(|o| ctx.resolve_caller_path(o));
        if req.edges {
            let (media, max_seconds) =
                resolve(&path).map_err(|e| OgCliError::new("CLI_INSPECT_ERROR", e))?;
            let stem = path
                .file_stem()
                .and_then(|s| s.to_str())
                .ok_or_else(|| OgCliError::new("CLI_INVALID_ARGS", "the path has no name"))?;
            let dir = out.unwrap_or_else(|| media.parent().unwrap_or(Path::new(".")).to_path_buf());
            std::fs::create_dir_all(&dir)
                .map_err(|e| OgCliError::new("CLI_IO_ERROR", format!("{}: {e}", dir.display())))?;
            let first = dir.join(format!("{stem}.first.png"));
            let last = dir.join(format!("{stem}.last.png"));
            write_frame(&media, Edge::First, max_seconds, &first)
                .map_err(|e| OgCliError::new("CLI_INSPECT_ERROR", e))?;
            write_frame(&media, Edge::Last, max_seconds, &last)
                .map_err(|e| OgCliError::new("CLI_INSPECT_ERROR", e))?;
            let data = json!({ "ok": true, "first": first, "last": last });
            let human = json!({ "first": &first, "last": &last }).to_string();
            return Ok(ActionOutput::new(data)
                .with_human(human)
                .with_images([first, last]));
        }
        let interval = req.interval.unwrap_or(0.25);
        if !interval.is_finite() || interval <= 0.0 {
            return Err(OgCliError::new(
                "CLI_INVALID_ARGS",
                "--interval expects a positive number",
            ));
        }
        let window = req.window.unwrap_or(3.0);
        if !window.is_finite() || window <= 0.0 {
            return Err(OgCliError::new(
                "CLI_INVALID_ARGS",
                "--window expects a positive number",
            ));
        }
        let cut_change = req.cut_change.unwrap_or(0.35);
        if !cut_change.is_finite() || !(0.0..=1.0).contains(&cut_change) {
            return Err(OgCliError::new(
                "CLI_INVALID_ARGS",
                "--cut-change must be in 0..1",
            ));
        }
        let mut at = Vec::new();
        if let Some(at_str) = &req.at {
            for t in at_str.split(',') {
                let n: f64 = t.trim().parse().map_err(|_| {
                    OgCliError::new(
                        "CLI_INVALID_ARGS",
                        format!("--at expects a number, got '{t}'"),
                    )
                })?;
                if !n.is_finite() || n < 0.0 {
                    return Err(OgCliError::new(
                        "CLI_INVALID_ARGS",
                        "--at expects nonnegative numbers",
                    ));
                }
                at.push(n);
            }
        }
        let (doc, sheet) = study::run_typed(&path, out, interval, window, cut_change, &at)
            .map_err(|e| OgCliError::new("CLI_INSPECT_ERROR", e))?;
        let human = doc.to_string();
        Ok(
            ActionOutput::new(crate::action::subprocess::stamp_ok(doc, true))
                .with_human(human)
                .with_images([sheet]),
        )
    }
}

/// The media file an argument names: a media file as given, or the
/// `source` of a checked `file.video` declaration in its owning module, with
/// the seconds kept (`maxSeconds`), if any.
fn resolve(path: &Path) -> Result<(PathBuf, Option<f64>), String> {
    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .map(str::to_ascii_lowercase);
    if matches!(ext.as_deref(), Some("mp4" | "webm" | "mov")) {
        return Ok((path.to_path_buf(), None));
    }
    if ext.as_deref() != Some("ts") {
        return Err(format!(
            "{} is neither a media file (.mp4, .webm, .mov) nor a file.video TS declaration",
            path.display()
        ));
    }
    let absolute = path
        .canonicalize()
        .map_err(|e| format!("{}: {e}", path.display()))?;
    let root = absolute
        .ancestors()
        .find(|p| p.join("og-project.json").is_file())
        .ok_or("a file.video declaration belongs to a project with og-project.json")?;
    let relative = absolute
        .strip_prefix(root)
        .map_err(|e| e.to_string())?
        .to_string_lossy()
        .replace('\\', "/");
    let (module, decl) = og_cook::cook::video::read(root, &relative)?;
    Ok((
        module.join(decl.source),
        decl.max_seconds.is_finite().then_some(decl.max_seconds),
    ))
}

enum Edge {
    First,
    Last,
}

/// Writes one frame of `media` as a PNG with ffmpeg. The last frame is the
/// one kept (`maxSeconds`, else the source's end): the model continues the
/// film from there. Uses fast `-sseof` / `-ss` seeking before falling back to
/// a full scan on tiny or sparse VFR clips.
fn write_frame(
    media: &Path,
    edge: Edge,
    max_seconds: Option<f64>,
    out: &Path,
) -> Result<(), String> {
    let run = |seek: Option<&[String]>, limit: Option<f64>| -> Result<bool, String> {
        let _ = std::fs::remove_file(out);
        let mut cmd = Command::new(ffmpeg_bin());
        cmd.args(["-v", "error", "-nostdin", "-y"]);
        if let Some(s) = seek {
            cmd.args(s);
        }
        cmd.arg("-i").arg(media);
        cmd.args(["-map", "0:v:0", "-an", "-fps_mode", "passthrough"]);
        match edge {
            Edge::First => {
                cmd.args(["-frames:v", "1"]);
            }
            Edge::Last => {
                if let Some(t) = limit.filter(|s| s.is_finite() && *s > 0.0) {
                    cmd.args(["-t", &t.to_string()]);
                }
            }
        }
        cmd.args(["-update", "1"]).arg(out);
        let r = cmd
            .output()
            .map_err(|e| format!("cannot run ffmpeg ({}): {e}", ffmpeg_bin().display()))?;
        if !r.status.success() {
            return Err(format!(
                "ffmpeg cannot read {}: {}",
                media.display(),
                String::from_utf8_lossy(&r.stderr).trim()
            ));
        }
        Ok(out.exists() && std::fs::metadata(out).is_ok_and(|m| m.len() > 0))
    };
    match edge {
        Edge::First => {
            if !run(None, None)? {
                return Err(format!(
                    "ffmpeg wrote no first frame for {}",
                    media.display()
                ));
            }
            Ok(())
        }
        Edge::Last => {
            let fast = match max_seconds.filter(|s| s.is_finite() && *s > 0.0) {
                Some(s) if s > 2.0 => {
                    let from = (s - 1.5).max(0.0);
                    run(Some(&["-ss".into(), format!("{from:.3}")]), Some(s - from))
                }
                None => run(Some(&["-sseof".into(), "-1.5".into()]), None),
                _ => Ok(false),
            };
            if matches!(fast, Ok(true)) {
                return Ok(());
            }
            if !run(None, max_seconds)? {
                return Err(format!(
                    "ffmpeg wrote no last frame for {}",
                    media.display()
                ));
            }
            Ok(())
        }
    }
}
