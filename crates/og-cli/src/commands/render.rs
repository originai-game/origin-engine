//! `og render [project] --commands "..." | --commands-file <f> | --timeline <name> [--fps F] [--from S] [--to S]
//! [--size WxH] [--out DIR | out.mp4 | out.webm] [--frames png|jpg] [--audio]
//! [--contact-sheet COLS] [--jobs N] [--seed S] [--full-cook] [--json] [--no-check]`
//!
//! The video producer. The game runs headless on the
//! native host at its own tick (`packages/engine/src/node/render.ts`); the
//! world is drawn once every `rate / fps` ticks (the fps must divide the
//! tick rate, else the error names the nearest that do) and that frame is
//! read back through the capture hook (og-probe's `Capture::frame`: no
//! second draw, no PNG, no JSON-RPC) and streamed here, where it is
//!
//! - written as `frames/00000.png` (or `.jpg`) when `--out` is a directory
//!   or `--frames` is given;
//! - piped to `ffmpeg` as raw RGBA when `--out` names an `.mp4` (H.264,
//!   yuv420p, CRF 18) or a `.webm` (VP9, CRF 32), with the capture mixer's
//!   WAV muxed in with `--audio` (AAC or Opus). Without ffmpeg (`og doctor`
//!   says where it was looked for; `OG_FFMPEG` names one) the frames are
//!   written beside the file instead and the run says so;
//! - hashed: `frames.json` lists every frame's tick, time and the SHA-256 of
//!   its RGBA bytes, and the audio's SHA-256. Two runs of one script give
//!   the same list (the engine is deterministic and the frame is read, not
//!   encoded, before hashing).
//!
//! `--contact-sheet COLS` writes a grid PNG of frames spaced over the range
//! with their times and ticks (`contact_sheet.rs`): the review surface.
//!
//! `--jobs N` splits the range in N parts, run at once. Each part runs the
//! script from tick 0, drawing from the first adapting exposure or the
//! start of TAA warm-up, whichever comes first. Only frames in the range
//! are sent to the encoder; ffmpeg
//! concatenates the parts. A part never starts from another process's
//! world: what lives outside the world (terrains and other assets the
//! script loaded, the UI) would be missing from it. With `--audio`, a
//! leader process simulates the whole range without drawing and renders
//! the audio.
//!
//! `--keyframes` also writes the frames where something happened, a sheet
//! of them and `timeline.json` (`keyframes.rs`): each frame record carries
//! the probe's timeline events since the frame before. `--keyframe-change`
//! and `--keyframe-gap` set what counts as a visual change.
//!
//! `--timeline <name>` is `--commands "0:timeline:play:<name>"` (before any
//! `--commands` given too) with the range `--to` defaulting to the
//! checked TS timeline's `duration`. The name is its canonical content ID.

use crate::action::registry;
use crate::action::subprocess::stamp_ok;
use crate::action::{Action, ActionOutput, PositionalArg, ProjectCtx, Scope};
use crate::contact_sheet;
use crate::keyframes::{self, KeyframeArgs, Picker};
use crate::output_error::OgCliError;
use crate::project::{self, Project};
use og_core::reflect::source::schemars::{self, JsonSchema};
use serde::Deserialize;
use serde_json::{Value, json};
use std::io::{BufReader, Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, Command, Stdio};

const USAGE: &str = "usage: og render [project] --commands \"t:action[:args];...\" | --commands-file <f> | --timeline <name> [--fps F] [--from S] [--to S] [--size WxH] [--out DIR|out.mp4|out.webm] [--frames png|jpg] [--audio] [--contact-sheet COLS] [--keyframes [--keyframe-change F] [--keyframe-gap S]] [--jobs N] [--seed S] [--full-cook] [--json] [--no-check]";

/// TAA warm-up frames before a range, unsent.
const WARMUP: u32 = 8;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FrameFormat {
    Png,
    Jpg,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Container {
    Mp4,
    Webm,
}

#[derive(Clone, Debug, Default, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct RenderReq {
    /// Optional project directory.
    #[serde(default)]
    pub input: Option<String>,
    /// Inline probe command script (`t:action[:args];...`).
    #[serde(default)]
    pub commands: Option<String>,
    /// File containing probe commands.
    #[serde(default)]
    pub commands_file: Option<String>,
    /// Canonical content ID of an indexed TS timeline to play.
    #[serde(default)]
    pub timeline: Option<String>,
    /// Output frame rate (must divide tick rate; default 30).
    #[serde(default)]
    pub fps: Option<u32>,
    /// Start time in seconds (default 0.0). Earlier frames replay for exposure adaptation.
    #[serde(default)]
    pub from: Option<f64>,
    /// End time in seconds (defaults to timeline duration when `--timeline` is set).
    #[serde(default)]
    pub to: Option<f64>,
    /// Frame dimensions `WIDTHxHEIGHT` (default `1280x720`).
    #[serde(default)]
    pub size: Option<String>,
    /// Output directory or `.mp4`/`.webm` video path.
    #[serde(default)]
    pub out: Option<String>,
    /// Frame image format: `"png"` or `"jpg"`.
    #[serde(default)]
    pub frames: Option<String>,
    /// Render and mux audio WAV.
    #[serde(default)]
    pub audio: bool,
    /// Write a review contact sheet with this many columns.
    #[serde(default)]
    pub contact_sheet: Option<u32>,
    /// Extract keyframes and `timeline.json`.
    #[serde(default)]
    pub keyframes: bool,
    /// Mean FLIP change threshold for keyframes `(0, 1]`.
    #[serde(default)]
    pub keyframe_change: Option<f32>,
    /// Minimum gap in seconds between keyframes.
    #[serde(default)]
    pub keyframe_gap: Option<f64>,
    /// Parallel render workers (default 1). Each replays its own exposure history.
    #[serde(default)]
    pub jobs: Option<u32>,
    /// Deterministic RNG seed.
    #[serde(default)]
    pub seed: Option<i64>,
    /// Cook full model LODs, impostors and compressed textures instead of fast preview assets.
    #[serde(default)]
    pub full_cook: bool,
    /// Skip type checking before bundling.
    #[serde(default)]
    pub no_check: bool,
}

pub struct RenderAction;

impl Action for RenderAction {
    type Req = RenderReq;
    type Resp = Value;

    const NAME: &'static str = "render";
    const CLI_PATH: &'static str = "render";
    const SUMMARY: &'static str = "Render a scripted run to frames, video and a contact sheet";
    const SCOPE: Scope = Scope::Author;
    const POSITIONALS: &'static [PositionalArg] = &[PositionalArg {
        field: "input",
        required: false,
        variadic: false,
    }];
    const LAUNCHER_INPUT_INDEX: Option<usize> = Some(0);

    fn run(&self, ctx: &ProjectCtx, req: RenderReq) -> Result<ActionOutput<Value>, OgCliError> {
        let invalid = |msg: String| OgCliError::new("CLI_INVALID_ARGS", msg);
        let fail = |msg: String| OgCliError::new("CLI_COMMAND_FAILED", msg);

        let commands = if let Some(file) = req.commands_file.as_deref() {
            let path = ctx.resolve_caller_path(file);
            Some(
                std::fs::read_to_string(&path)
                    .map_err(|e| invalid(format!("--commands-file {file}: {e}")))?
                    .lines()
                    .filter(|line| !line.trim().is_empty() && !line.trim_start().starts_with('#'))
                    .collect::<Vec<_>>()
                    .join(";")
                    .trim()
                    .to_string(),
            )
        } else {
            req.commands.clone()
        };

        let fps = match req.fps {
            None => 30,
            Some(n) if n > 0 => n,
            Some(n) => {
                return Err(invalid(format!(
                    "--fps takes a whole number above 0, not `{n}`"
                )));
            }
        };
        let from = match req.from {
            None => 0.0,
            Some(s) if s.is_finite() && s >= 0.0 => s,
            Some(s) => {
                return Err(invalid(format!(
                    "--from takes seconds, 0 or more, not `{s}`"
                )));
            }
        };
        let to_arg = match req.to {
            None => None,
            Some(s) if s.is_finite() && s >= 0.0 => Some(s),
            Some(s) => {
                return Err(invalid(format!("--to takes seconds, 0 or more, not `{s}`")));
            }
        };
        let size = match req.size.as_deref() {
            None => (1280, 720),
            Some(v) => v
                .split_once('x')
                .and_then(|(w, h)| Some((w.parse().ok()?, h.parse().ok()?)))
                .filter(|&(w, h): &(u32, u32)| w > 0 && h > 0 && w <= 8192 && h <= 8192)
                .ok_or_else(|| {
                    invalid(format!(
                        "--size takes WIDTHxHEIGHT, such as 1280x720, not `{v}`"
                    ))
                })?,
        };
        let frames_fmt = match req.frames.as_deref() {
            None => None,
            Some("png") => Some(FrameFormat::Png),
            Some("jpg" | "jpeg") => Some(FrameFormat::Jpg),
            Some(v) => {
                return Err(invalid(format!("--frames takes png or jpg, not `{v}`")));
            }
        };
        let contact_sheet_cols = match req.contact_sheet {
            None => None,
            Some(n) if n > 0 => Some(n),
            Some(n) => {
                return Err(invalid(format!(
                    "--contact-sheet takes a whole number above 0, not `{n}`"
                )));
            }
        };
        let mut keyframes_cfg = req.keyframes.then(KeyframeArgs::default);
        if let Some(c) = req.keyframe_change {
            if !(c.is_finite() && c > 0.0 && c <= 1.0) {
                return Err(invalid(format!(
                    "--keyframe-change takes a mean FLIP above 0 up to 1, such as 0.02, not `{c}`"
                )));
            }
            keyframes_cfg
                .get_or_insert_with(KeyframeArgs::default)
                .change = c;
        }
        if let Some(g) = req.keyframe_gap {
            if !(g.is_finite() && g >= 0.0) {
                return Err(invalid(format!(
                    "--keyframe-gap takes seconds, 0 or more, not `{g}`"
                )));
            }
            keyframes_cfg.get_or_insert_with(KeyframeArgs::default).gap = g;
        }
        let jobs_req = match req.jobs {
            None => 1,
            Some(n) if n > 0 => n,
            Some(n) => {
                return Err(invalid(format!(
                    "--jobs takes a whole number above 0, not `{n}`"
                )));
            }
        };

        if commands.is_none() && req.timeline.is_none() {
            return Err(invalid(format!(
                "say what plays: --commands, --commands-file or --timeline. {USAGE}"
            )));
        }
        if req.timeline.is_none() && to_arg.is_none() {
            return Err(invalid(
                "--to names where the render ends, in seconds (--timeline defaults it to the timeline's duration)".into(),
            ));
        }
        if let Some(to) = to_arg
            && to <= from
        {
            return Err(invalid(format!("--to {to} is not after --from {from}")));
        }

        let project_path = match req.input.as_deref() {
            Some(p) => ctx.resolve_caller_path(p),
            None => ctx.root.clone().unwrap_or_else(|| ctx.caller_cwd.clone()),
        };
        let p = Project::open(&project_path).map_err(fail)?;
        let package = project::engine_package(Some(&p.root))
            .ok_or_else(|| OgCliError::new("CLI_NO_ENGINE", project::NO_ENGINE))?;
        if let Some(n) = project::pin_notice(&p, &package) {
            eprintln!("og render: {n}");
        }

        let mut script = commands.unwrap_or_default();
        let mut to = to_arg;
        if let Some(name) = &req.timeline {
            let play = format!("0:timeline:play:{name}");
            script = if script.is_empty() {
                play
            } else {
                format!("{play};{script}")
            };
            if to.is_none() {
                to = Some(timeline_duration(&p.root, name).map_err(fail)?);
            }
        }
        let to = to.expect("validated above");
        if to <= from {
            return Err(invalid(format!("--to {to} is not after --from {from}")));
        }
        let total = ((to - from) * f64::from(fps)).round().max(1.0) as u32;
        let ff = ffmpeg();
        let out = match req.out.as_deref() {
            Some(o) => ctx.resolve_caller_path(o),
            None => p.root.join("og-out/render"),
        };
        let layout = Layout::of(&out, frames_fmt, ff.is_some());
        if out.extension().is_some_and(|e| e == "mp4" || e == "webm") && ff.is_none() {
            eprintln!(
                "og render: no ffmpeg (OG_FFMPEG or PATH; og doctor): writing the frames to {} instead of {}",
                layout
                    .frames
                    .as_ref()
                    .map_or(String::new(), |f| f.0.display().to_string()),
                out.display()
            );
        }
        if layout.video.is_some() && (size.0 % 2 == 1 || size.1 % 2 == 1) {
            return Err(invalid(format!(
                "--size {}x{}: a video's width and height are even (yuv420p)",
                size.0, size.1
            )));
        }
        std::fs::create_dir_all(&layout.dir)
            .map_err(|e| fail(format!("{}: {e}", layout.dir.display())))?;
        if let Some((d, _)) = &layout.frames {
            let _ = std::fs::remove_dir_all(d);
            std::fs::create_dir_all(d).map_err(|e| fail(format!("{}: {e}", d.display())))?;
        }
        let mut events = Vec::new();
        let bundle = crate::run::prepare_traced_ctx(
            &p,
            &package,
            !req.no_check,
            ctx,
            &mut events,
            None,
            req.full_cook,
        )
        .map_err(fail)?;
        let work = std::env::temp_dir().join(format!("og-render-{}", std::process::id()));
        std::fs::create_dir_all(&work).map_err(|e| fail(e.to_string()))?;
        let commands_file = work.join("commands.txt");
        std::fs::write(&commands_file, &script).map_err(|e| fail(e.to_string()))?;

        let seed_str = req.seed.map(|s| s.to_string());
        let base = |extra: &[String]| -> Command {
            let mut c = project::bun(&package, "src/node/render.ts");
            project::attach_preloaded(&mut c, &p);
            c.arg("--entry").arg(&bundle);
            if p.manifest {
                c.arg("--root").arg(&p.root);
            }
            c.args(["--fps", &fps.to_string(), "--from", &from.to_string()])
                .args(["--size", &format!("{}x{}", size.0, size.1)])
                .arg("--commands-file")
                .arg(&commands_file)
                .args(["--warmup", &WARMUP.to_string()])
                .args(["--clock", "1767225600000"])
                .arg("--out")
                .arg(layout.file("outputs"));
            if let Some(s) = &seed_str {
                c.args(["--seed", s]);
            }
            c.args(extra);
            c
        };
        let jobs = jobs_req.min(total);
        let per = total.div_ceil(jobs);
        let picks = contact_sheet_cols
            .map(|cols| contact_sheet::picks(total as usize, cols))
            .unwrap_or_default();
        let wav = req.audio.then(|| layout.file("audio.wav"));
        let t0 = std::time::Instant::now();

        let mut leader = None;
        if jobs > 1
            && let Some(w) = &wav
        {
            let extra = vec![
                "--leader".to_string(),
                "--end".into(),
                total.to_string(),
                "--audio".into(),
                w.display().to_string(),
            ];
            let mut cmd = base(&extra);
            cmd.stdout(Stdio::piped());
            leader = Some(
                cmd.spawn()
                    .map_err(|e| fail(format!("{} ({e})", project::NO_BUN)))?,
            );
        }
        let plan = |j: u32| -> JobPlan {
            let first = j * per;
            let count = per.min(total - first);
            let mut extra = vec![
                "--first".to_string(),
                first.to_string(),
                "--count".into(),
                count.to_string(),
            ];
            if jobs == 1
                && let Some(w) = &wav
            {
                extra.push("--audio".into());
                extra.push(w.display().to_string());
            }
            JobPlan {
                cmd: base(&extra),
                layout: layout.clone(),
                picks: picks.clone(),
                segment: match (&ff, &layout.video) {
                    (Some((bin, _)), Some((_, c))) => Some((
                        bin.clone(),
                        work.join(format!(
                            "segment{j}.{}",
                            if *c == Container::Mp4 { "mp4" } else { "webm" }
                        )),
                        *c,
                    )),
                    _ => None,
                },
                size,
                fps,
                picker: keyframes_cfg.map(|k| Picker::new(k, &layout.dir)),
            }
        };
        let handles: Vec<_> = (0..jobs)
            .map(|j| {
                let pj = plan(j);
                std::thread::spawn(move || run_job(pj))
            })
            .collect();
        let mut leader_end = Value::Null;
        if let Some(mut l) = leader {
            let mut stdout = l.stdout.take().expect("piped");
            while let Some((head, _)) = read_record(&mut stdout).map_err(fail)? {
                if head["kind"] == "end" {
                    leader_end = head;
                }
            }
            let s = l.wait().map_err(|e| fail(e.to_string()))?;
            if !s.success() || leader_end.is_null() {
                return Err(fail(format!(
                    "the leader process failed ({s}); its stderr is above"
                )));
            }
        }
        let mut outs = Vec::new();
        for h in handles {
            outs.push(
                h.join()
                    .map_err(|_| fail("a job thread panicked".into()))?
                    .map_err(fail)?,
            );
        }
        let elapsed = t0.elapsed().as_secs_f64();

        let end = if leader_end.is_null() {
            outs.last().expect("one job at least").end.clone()
        } else {
            leader_end.clone()
        };
        let mut warnings: Vec<String> = Vec::new();
        for o in &outs {
            for w in o.end["warnings"].as_array().into_iter().flatten() {
                if let Some(w) = w.as_str()
                    && !warnings.iter().any(|x| x == w)
                {
                    warnings.push(w.to_string());
                }
            }
        }
        let frames: Vec<FrameMeta> = outs.iter().flat_map(|o| o.frames.iter().cloned()).collect();

        let mut video_file = None;
        if let (Some((bin, _)), Some((path, c))) = (&ff, &layout.video) {
            let ext = if *c == Container::Mp4 { "mp4" } else { "webm" };
            let segments: Vec<PathBuf> = (0..jobs)
                .map(|j| work.join(format!("segment{j}.{ext}")))
                .collect();
            let silent = work.join(format!("video.{ext}"));
            if segments.len() == 1 {
                std::fs::rename(&segments[0], &silent).map_err(|e| fail(e.to_string()))?;
            } else {
                let list = work.join("segments.txt");
                let text: String = segments
                    .iter()
                    .map(|s| format!("file '{}'\n", s.display()))
                    .collect();
                std::fs::write(&list, text).map_err(|e| fail(e.to_string()))?;
                ffmpeg_run(
                    bin,
                    &[
                        "-f",
                        "concat",
                        "-safe",
                        "0",
                        "-i",
                        &list.to_string_lossy(),
                        "-c",
                        "copy",
                        &silent.to_string_lossy(),
                    ],
                )
                .map_err(fail)?;
            }
            match &wav {
                Some(w) => {
                    let codec = if *c == Container::Mp4 {
                        ["-c:a", "aac", "-b:a", "192k"]
                    } else {
                        ["-c:a", "libopus", "-b:a", "160k"]
                    };
                    let mut args = vec![
                        "-i",
                        silent.to_str().unwrap_or_default(),
                        "-i",
                        w.to_str().unwrap_or_default(),
                        "-map",
                        "0:v",
                        "-map",
                        "1:a",
                        "-c:v",
                        "copy",
                    ];
                    args.extend(codec);
                    args.extend(["-shortest", path.to_str().unwrap_or_default()]);
                    ffmpeg_run(bin, &args).map_err(fail)?;
                }
                None => {
                    std::fs::copy(&silent, path).map_err(|e| fail(e.to_string()))?;
                }
            }
            video_file = Some(path.clone());
        }

        let mut timeline_file = None;
        if keyframes_cfg.is_some() {
            let mut kept = Vec::new();
            let mut kf_events = Vec::new();
            let last = outs.len() - 1;
            for (j, o) in outs.iter_mut().enumerate() {
                if let Some(mut picker) = o.picker.take() {
                    if j == last {
                        picker.end().map_err(fail)?;
                    }
                    kept.append(&mut picker.kept);
                    kf_events.append(&mut picker.events);
                }
            }
            let head = json!({
                "rate": end["rate"],
                "fps": fps,
                "fromTick": end["fromTick"],
                "ticksPerFrame": end["step"],
                "frames": frames.len(),
                "width": size.0,
                "height": size.1,
                "commands": script,
                "framesJson": "frames.json",
            });
            let (path, _) = keyframes::write(&layout.dir, kept, kf_events, head).map_err(fail)?;
            timeline_file = Some(path);
        }

        let mut sheet_file = None;
        if let Some(cols) = contact_sheet_cols {
            let mut thumbs: Vec<_> = outs
                .iter_mut()
                .flat_map(|o| std::mem::take(&mut o.thumbs))
                .collect();
            thumbs.sort_by_key(|t| t.0);
            let cells: Vec<_> = thumbs
                .into_iter()
                .map(|(_, img, label)| (img, label))
                .collect();
            let path = layout.file("contact-sheet.png");
            contact_sheet::sheet(&cells, cols)
                .save(&path)
                .map_err(|e| fail(format!("{}: {e}", path.display())))?;
            sheet_file = Some(path);
        }

        let rel = |path: &Path| {
            path.strip_prefix(&layout.dir)
                .unwrap_or(path)
                .to_string_lossy()
                .into_owned()
        };
        let manifest = json!({
            "fps": fps,
            "rate": end["rate"],
            "from": from,
            "to": to,
            "fromTick": end["fromTick"],
            "ticksPerFrame": end["step"],
            "width": size.0,
            "height": size.1,
            "commands": script,
            "jobs": jobs,
            "tier": outs[0].end["tier"],
            "hash": end["hash"],
            "frames": frames.iter().map(|f| {
                let mut v = json!({ "index": f.index, "tick": f.tick, "time": f.time, "sha256": f.sha256 });
                if let Some(file) = &f.file { v["file"] = json!(file); }
                v
            }).collect::<Vec<_>>(),
            "audio": wav.as_ref().map(|w| json!({ "file": rel(w), "sha256": end["wavSha256"] })),
            "video": video_file.as_ref().map(|v| rel(v)),
            "contactSheet": sheet_file.as_ref().map(|s| rel(s)),
            "timeline": timeline_file.as_ref().map(|t| rel(t)),
            "warnings": warnings,
        });
        let manifest_path = layout.file("frames.json");
        std::fs::write(
            &manifest_path,
            serde_json::to_string_pretty(&manifest).unwrap_or_default() + "\n",
        )
        .map_err(|e| fail(format!("{}: {e}", manifest_path.display())))?;
        let _ = std::fs::remove_dir_all(&work);

        let complete = (frames.len() as u32) >= total;
        if !complete {
            warnings.push(format!("{} of {total} frames were rendered", frames.len()));
        }
        let mut summary = stamp_ok(
            json!({
                "event": "render",
                "frames": frames.len(),
                "expected": total,
                "seconds": elapsed,
                "framesPerSecond": frames.len() as f64 / elapsed.max(1e-9),
                "framesJson": manifest_path,
                "video": video_file,
                "contactSheet": sheet_file,
                "timeline": timeline_file,
                "audio": wav,
                "ffmpeg": ff.as_ref().map(|f| f.1.clone()),
                "warnings": warnings,
            }),
            complete,
        );
        if !complete {
            summary["error"] = OgCliError::new(
                "CLI_COMMAND_FAILED",
                format!(
                    "{} of {total} frames: the script quit before --to",
                    frames.len()
                ),
            )
            .to_value();
        }

        let mut base_dirs = vec![p.root.clone(), layout.dir.clone()];
        if !base_dirs.contains(&ctx.caller_cwd) {
            base_dirs.push(ctx.caller_cwd.clone());
        }
        let mut images = registry::extract_image_paths(
            &summary,
            &["/contactSheet", "/frames", "/keyframes"],
            &base_dirs,
        );
        if let Some(sheet) = &sheet_file
            && sheet.is_file()
            && !images.contains(sheet)
        {
            images.push(sheet.clone());
        }

        let mut human = format!(
            "og render: {} frames ({}x{} at {} fps, {}s to {}s) in {:.1}s ({:.2} frames/s) on {}\n",
            frames.len(),
            size.0,
            size.1,
            fps,
            from,
            to,
            elapsed,
            frames.len() as f64 / elapsed.max(1e-9),
            outs[0].end["tier"].as_str().unwrap_or("?")
        );
        for (what, path) in [
            ("video", &video_file),
            ("contact sheet", &sheet_file),
            ("timeline", &timeline_file),
            ("audio", &wav),
        ] {
            if let Some(path) = path {
                human.push_str(&format!("  {what:<13} {}\n", path.display()));
            }
        }
        if let Some((d, _)) = &layout.frames {
            human.push_str(&format!("  {:<13} {}\n", "frames", d.display()));
        }
        human.push_str(&format!(
            "  {:<13} {}\n",
            "frames.json",
            manifest_path.display()
        ));
        for w in &warnings {
            human.push_str(&format!("  {w}\n"));
        }
        if !complete && !ctx.json && ctx.stream_to_stdout {
            eprintln!(
                "og render: {} of {total} frames: the script quit before --to",
                frames.len()
            );
        }

        Ok(ActionOutput::new(summary)
            .with_events(events)
            .with_images(images)
            .with_human(human)
            .with_exit_code(if complete { 0 } else { 1 }))
    }
}

/// Where a render writes.
#[derive(Clone, Debug, PartialEq)]
pub struct Layout {
    /// The video, when `--out` named one.
    pub video: Option<(PathBuf, Container)>,
    /// The directory of frames.json, the sheet, the WAV and the script's outputs.
    pub dir: PathBuf,
    /// Prefix of the files beside a video (`intro.` of `intro.mp4`), empty for a directory.
    pub prefix: String,
    /// The frames' directory and format, when frames are written.
    pub frames: Option<(PathBuf, FrameFormat)>,
}

impl Layout {
    pub fn of(out: &Path, frames: Option<FrameFormat>, ffmpeg: bool) -> Layout {
        let container = match out.extension().and_then(|e| e.to_str()) {
            Some(e) if e.eq_ignore_ascii_case("mp4") => Some(Container::Mp4),
            Some(e) if e.eq_ignore_ascii_case("webm") => Some(Container::Webm),
            _ => None,
        };
        match container {
            None => Layout {
                video: None,
                dir: out.to_path_buf(),
                prefix: String::new(),
                frames: Some((out.join("frames"), frames.unwrap_or(FrameFormat::Png))),
            },
            Some(c) => {
                let dir = out.parent().unwrap_or(Path::new(".")).to_path_buf();
                let stem = out.file_stem().unwrap_or_default().to_string_lossy();
                // Without ffmpeg the frames are what the render leaves.
                let frames = match (frames, ffmpeg) {
                    (Some(f), _) => Some(f),
                    (None, false) => Some(FrameFormat::Png),
                    (None, true) => None,
                };
                Layout {
                    video: ffmpeg.then(|| (out.to_path_buf(), c)),
                    prefix: format!("{stem}."),
                    frames: frames.map(|f| (dir.join(format!("{stem}-frames")), f)),
                    dir,
                }
            }
        }
    }

    fn file(&self, name: &str) -> PathBuf {
        self.dir.join(format!("{}{name}", self.prefix))
    }
}

/// The `ffmpeg` og render pipes to: `OG_FFMPEG`, else `ffmpeg` on PATH;
/// `None` when it does not answer `-version`. Its version line, for og doctor.
pub fn ffmpeg() -> Option<(PathBuf, String)> {
    let bin = std::env::var_os("OG_FFMPEG")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("ffmpeg"));
    let out = Command::new(&bin).arg("-version").output().ok()?;
    if !out.status.success() {
        return None;
    }
    let text = String::from_utf8_lossy(&out.stdout);
    let version = text
        .lines()
        .next()?
        .split_whitespace()
        .nth(2)
        .unwrap_or("?")
        .to_string();
    Some((bin, version))
}

/// The duration from the same checked TS snapshot and binding as cook.
fn timeline_duration(root: &Path, name: &str) -> Result<f64, String> {
    og_cook::cook::timeline::read(root)?
        .get(name)
        .map(|t| f64::from(t.duration))
        .ok_or_else(|| format!("{name}: not an indexed TS timeline; use its canonical content ID"))
}

/// One frame's line of frames.json.
#[derive(Clone, Debug)]
struct FrameMeta {
    index: u64,
    tick: u64,
    time: f64,
    sha256: String,
    file: Option<String>,
}

/// What one bun process of the render reported.
struct JobOut {
    frames: Vec<FrameMeta>,
    thumbs: Vec<(usize, image::RgbaImage, String)>,
    picker: Option<Picker>,
    end: Value,
}

/// Reads one record (length, JSON, payload) of render.ts's stdout.
fn read_record(r: &mut impl Read) -> Result<Option<(Value, Vec<u8>)>, String> {
    let mut len = [0u8; 4];
    match r.read_exact(&mut len) {
        Ok(()) => {}
        Err(e) if e.kind() == std::io::ErrorKind::UnexpectedEof => return Ok(None),
        Err(e) => return Err(e.to_string()),
    }
    let mut head = vec![0u8; u32::from_le_bytes(len) as usize];
    r.read_exact(&mut head).map_err(|e| e.to_string())?;
    let head: Value = serde_json::from_slice(&head).map_err(|e| format!("a bad record: {e}"))?;
    let mut payload = vec![0u8; head["bytes"].as_u64().unwrap_or(0) as usize];
    r.read_exact(&mut payload).map_err(|e| e.to_string())?;
    Ok(Some((head, payload)))
}

fn write_frame(path: &Path, w: u32, h: u32, rgba: &[u8], f: FrameFormat) -> Result<(), String> {
    let img = image::RgbaImage::from_raw(w, h, rgba.to_vec()).ok_or("a short frame")?;
    let file = std::fs::File::create(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let mut out = std::io::BufWriter::new(file);
    match f {
        FrameFormat::Png => {
            let enc = image::codecs::png::PngEncoder::new_with_quality(
                &mut out,
                image::codecs::png::CompressionType::Fast,
                image::codecs::png::FilterType::Adaptive,
            );
            img.write_with_encoder(enc)
        }
        FrameFormat::Jpg => {
            let rgb = image::DynamicImage::ImageRgba8(img).to_rgb8();
            rgb.write_with_encoder(image::codecs::jpeg::JpegEncoder::new_with_quality(
                &mut out, 92,
            ))
        }
    }
    .map_err(|e| format!("{}: {e}", path.display()))
}

/// ffmpeg reading raw RGBA frames on stdin into `out` (video only).
fn encoder(
    ffmpeg: &Path,
    size: (u32, u32),
    fps: u32,
    container: Container,
    out: &Path,
) -> Result<(Child, ChildStdin), String> {
    let mut c = Command::new(ffmpeg);
    c.args(["-hide_banner", "-loglevel", "error", "-y", "-f", "rawvideo"])
        .args(["-pix_fmt", "rgba", "-s", &format!("{}x{}", size.0, size.1)])
        .args(["-r", &fps.to_string(), "-i", "-", "-an"]);
    match container {
        Container::Mp4 => c.args([
            "-c:v", "libx264", "-preset", "medium", "-crf", "18", "-pix_fmt", "yuv420p",
        ]),
        Container::Webm => c.args([
            "-c:v",
            "libvpx-vp9",
            "-b:v",
            "0",
            "-crf",
            "32",
            "-row-mt",
            "1",
            "-pix_fmt",
            "yuv420p",
        ]),
    };
    c.arg(out).stdin(Stdio::piped());
    let mut child = c
        .spawn()
        .map_err(|e| format!("cannot start {}: {e}", ffmpeg.display()))?;
    let stdin = child.stdin.take().expect("piped");
    Ok((child, stdin))
}

fn ffmpeg_run(ffmpeg: &Path, args: &[&str]) -> Result<(), String> {
    let out = Command::new(ffmpeg)
        .args(["-hide_banner", "-loglevel", "error", "-y"])
        .args(args)
        .output()
        .map_err(|e| format!("cannot start {}: {e}", ffmpeg.display()))?;
    if out.status.success() {
        Ok(())
    } else {
        Err(format!(
            "ffmpeg {}: {}",
            args.join(" "),
            String::from_utf8_lossy(&out.stderr).trim()
        ))
    }
}

/// Everything a job thread needs.
struct JobPlan {
    cmd: Command,
    layout: Layout,
    picks: Vec<usize>,
    segment: Option<(PathBuf, PathBuf, Container)>,
    size: (u32, u32),
    fps: u32,
    picker: Option<Picker>,
}

/// Runs one bun process of the render: its frames written, encoded and hashed.
fn run_job(mut p: JobPlan) -> Result<JobOut, String> {
    p.cmd.stdout(Stdio::piped());
    let mut child = p
        .cmd
        .spawn()
        .map_err(|e| format!("{} ({e})", project::NO_BUN))?;
    let mut stdout = BufReader::with_capacity(1 << 20, child.stdout.take().expect("piped"));
    let mut enc = match &p.segment {
        Some((ff, out, c)) => Some(encoder(ff, p.size, p.fps, *c, out)?),
        None => None,
    };
    let mut out = JobOut {
        frames: Vec::new(),
        thumbs: Vec::new(),
        picker: p.picker.take(),
        end: Value::Null,
    };
    let result = (|| -> Result<(), String> {
        while let Some((head, rgba)) = read_record(&mut stdout)? {
            match head["kind"].as_str() {
                Some("frame") => {
                    let (w, h) = (
                        head["width"].as_u64().unwrap_or(0) as u32,
                        head["height"].as_u64().unwrap_or(0) as u32,
                    );
                    let index = head["index"].as_u64().unwrap_or(0);
                    let mut meta = FrameMeta {
                        index,
                        tick: head["tick"].as_u64().unwrap_or(0),
                        time: head["time"].as_f64().unwrap_or(0.0),
                        sha256: head["sha256"].as_str().unwrap_or("").to_string(),
                        file: None,
                    };
                    if let Some((dir, f)) = &p.layout.frames {
                        let ext = if *f == FrameFormat::Png { "png" } else { "jpg" };
                        let name = format!("{index:05}.{ext}");
                        write_frame(&dir.join(&name), w, h, &rgba, *f)?;
                        meta.file = Some(
                            dir.strip_prefix(&p.layout.dir)
                                .unwrap_or(dir)
                                .join(&name)
                                .to_string_lossy()
                                .into_owned(),
                        );
                    }
                    if let Some((_, stdin)) = enc.as_mut() {
                        stdin
                            .write_all(&rgba)
                            .map_err(|e| format!("ffmpeg stopped taking frames: {e}"))?;
                    }
                    if let Some(picker) = out.picker.as_mut() {
                        let events = head["events"].as_array().cloned().unwrap_or_default();
                        // The tick rate from the frame's own tick and time; at
                        // time 0 every event is at tick 0, whatever the rate.
                        let rate = if meta.time > 0.0 {
                            meta.tick as f64 / meta.time
                        } else {
                            1.0
                        };
                        picker.frame((index, meta.tick, meta.time), w, h, &rgba, &events, rate)?;
                    }
                    if p.picks.binary_search(&(index as usize)).is_ok() {
                        let label = contact_sheet::label(meta.time, meta.tick);
                        out.thumbs.push((
                            index as usize,
                            contact_sheet::thumbnail(w, h, rgba),
                            label,
                        ));
                    }
                    out.frames.push(meta);
                }
                Some("end") => out.end = head,
                other => return Err(format!("an unknown record `{other:?}`")),
            }
        }
        Ok(())
    })();
    let status = child.wait().map_err(|e| e.to_string())?;
    if let Some((mut c, stdin)) = enc {
        drop(stdin);
        let s = c.wait().map_err(|e| e.to_string())?;
        if !s.success() && result.is_ok() {
            return Err(format!("ffmpeg failed encoding a segment ({s})"));
        }
    }
    result?;
    if !status.success() {
        return Err(format!(
            "the game process exited with {status} (its stderr is above)"
        ));
    }
    if out.end.is_null() {
        return Err("the game process ended without its end record".into());
    }
    Ok(out)
}
