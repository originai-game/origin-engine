//! `og inspect scene <frame> [--design <picture>]`: the picture a scene was designed in
//! (`og brief scene`) above the game's own frame, in one image, and under it
//! what such a picture may hold, part by part: for each thing, the project's
//! files that name an entry which draws it, or the entries that would. It reads
//! the sources and never the frame; whether the place wants the rest is the
//! picture's to say.

use crate::action::{Action, ActionOutput, PositionalArg, ProjectCtx, Scope};
use crate::output_error::OgCliError;
use image::{Rgba, RgbaImage, imageops};
use og_core::reflect::source::schemars::{self, JsonSchema};
use serde::Deserialize;
use serde_json::{Value, json};
use std::fmt::Write as _;
use std::path::Path;

/// The width both are drawn at.
const WIDTH: u32 = 1280;
const GAP: u32 = 8;
const LABEL: u32 = 22;

#[derive(Clone, Debug, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct InspectSceneReq {
    /// The game's frame from where the design is seen (`og play "screenshot:scene.png"`).
    pub frame: String,
    /// The picture the scene was designed in, drawn above the frame; left out for a design in words.
    #[serde(default)]
    pub design: Option<String>,
    /// Where to write the two in one image (default `og-out/scene.png`).
    #[serde(default)]
    pub out: Option<String>,
}

pub struct InspectSceneAction;

impl Action for InspectSceneAction {
    type Req = InspectSceneReq;
    type Resp = Value;

    const NAME: &'static str = "inspect.scene";
    const CLI_PATH: &'static str = "inspect scene";
    const SUMMARY: &'static str = "Set a frame of the game beside the picture its scene was designed in, with what draws each thing";
    const SCOPE: Scope = Scope::Author;
    const POSITIONALS: &'static [PositionalArg] = &[PositionalArg {
        field: "frame",
        required: true,
        variadic: false,
    }];

    fn run(
        &self,
        ctx: &ProjectCtx,
        req: InspectSceneReq,
    ) -> Result<ActionOutput<Value>, OgCliError> {
        let root = ctx.require_root()?;
        let frame = open(&ctx.resolve_caller_path(&req.frame))?;
        let design = (req.design.as_deref())
            .map(|design| open(&ctx.resolve_caller_path(design)))
            .transpose()?;
        let out = req.out.as_deref().map_or_else(
            || root.join("og-out/scene.png"),
            |out| ctx.resolve_caller_path(out),
        );
        let io = |e: String| OgCliError::new("CLI_IO_ERROR", format!("{}: {e}", out.display()));
        if let Some(dir) = out.parent() {
            std::fs::create_dir_all(dir).map_err(|e| io(e.to_string()))?;
        }
        sheet(design.as_ref(), &frame)
            .save(&out)
            .map_err(|e| io(e.to_string()))?;
        let parts = parts(root)?;
        let shown = out.strip_prefix(root).unwrap_or(&out).display().to_string();
        let drawn = match design {
            Some(_) => "the design above, the frame below",
            None => "the frame, to read beside the design",
        };
        let human = format!("{shown}: {drawn}\n\n{}", text(&parts));
        Ok(
            ActionOutput::new(json!({ "ok": true, "out": shown, "parts": parts }))
                .with_human(human)
                .with_images(vec![out]),
        )
    }
}

fn open(path: &Path) -> Result<RgbaImage, OgCliError> {
    let image = image::open(path)
        .map_err(|e| OgCliError::new("CLI_INSPECT_ERROR", format!("{}: {e}", path.display())))?;
    Ok(image.to_rgba8())
}

/// The design above the frame, at one width.
fn sheet(design: Option<&RgbaImage>, frame: &RgbaImage) -> RgbaImage {
    let scaled = |img: &RgbaImage| {
        let height = (u64::from(img.height()) * u64::from(WIDTH) / u64::from(img.width())).max(1);
        imageops::resize(img, WIDTH, height as u32, imageops::FilterType::Triangle)
    };
    let panels: Vec<_> = (design.map(|design| (scaled(design), "DESIGN")).into_iter())
        .chain([(scaled(frame), "GAME")])
        .collect();
    let height: u32 = panels.iter().map(|(p, _)| p.height() + LABEL + GAP).sum();
    let mut out = RgbaImage::from_pixel(WIDTH, height, Rgba([18, 18, 22, 255]));
    let mut y = 0;
    for (panel, label) in &panels {
        crate::contact_sheet::text(&mut out, 4, y + 4, label, 2);
        imageops::overlay(&mut out, panel, 0, i64::from(y + LABEL));
        y += panel.height() + LABEL + GAP;
    }
    out
}

/// What a scene may show, with the project's files that name each entry
/// (the knowledge package's scene.ts owns the list).
fn parts(root: &Path) -> Result<Value, OgCliError> {
    let output = scene(root, &[])?;
    serde_json::from_slice(&output)
        .map_err(|e| OgCliError::new("CLI_INSPECT_ERROR", format!("scene.ts: {e}")))
}

/// Up to three starting lines for what the project does not name, when they
/// differ from those last shown. They are an aside to a check that passed:
/// none where scene.ts cannot say.
pub(super) fn starts(root: &Path) -> Option<String> {
    let lines = String::from_utf8(scene(root, &["check"]).ok()?).ok()?;
    let shown = root.join(".og/check/scene-starts");
    if std::fs::read_to_string(&shown).unwrap_or_default() == lines {
        return None;
    }
    std::fs::create_dir_all(shown.parent()?).ok()?;
    std::fs::write(shown, &lines).ok()?;
    (!lines.is_empty()).then_some(lines)
}

/// scene.ts's answer for a project.
fn scene(root: &Path, args: &[&str]) -> Result<Vec<u8>, OgCliError> {
    let engine = crate::project::engine_package(Some(root))
        .ok_or_else(|| OgCliError::new("CLI_NO_ENGINE", crate::project::NO_ENGINE))?;
    let script = [
        "knowledge/scripts/scene.ts",
        "../knowledge/scripts/scene.ts",
    ]
    .into_iter()
    .find(|script| engine.join(script).is_file())
    .ok_or_else(|| {
        OgCliError::new(
            "CLI_NO_ENGINE",
            "engine package has no knowledge/scripts/scene.ts",
        )
    })?;
    let mut cmd = crate::project::bun(&engine, script);
    cmd.current_dir(root).arg(root).args(args);
    if let Ok(p) = crate::project::Project::open(root) {
        // Which list a game has is its look's to say, read as cooked.
        og_cook::cook::prepare_look(&p.root)
            .map_err(|e| OgCliError::new("CLI_COOK_ERROR", e.to_string()))?;
        crate::project::attach_preloaded(&mut cmd, &p);
    }
    let failed = |e: String| OgCliError::new("CLI_INSPECT_ERROR", format!("scene.ts: {e}"));
    let output = cmd.output().map_err(|e| failed(e.to_string()))?;
    if !output.status.success() {
        return Err(failed(String::from_utf8_lossy(&output.stderr).into_owned()));
    }
    Ok(output.stdout)
}

fn text(parts: &Value) -> String {
    let mut drawn = String::new();
    let mut rest = String::new();
    let mut defaults = String::new();
    for part in parts.as_array().into_iter().flatten() {
        let name = part["part"].as_str().unwrap_or_default();
        let mut here = Vec::new();
        for thing in part["things"].as_array().into_iter().flatten() {
            let seen = thing["seen"].as_str().unwrap_or_default();
            let used = thing["use"]
                .as_array()
                .map(Vec::as_slice)
                .unwrap_or_default();
            let mut found = false;
            for item in used {
                let entry = item["name"].as_str().unwrap_or_default();
                if let Some(path) = item["in"][0].as_str() {
                    found = true;
                    let source = format!("{entry} ({path})");
                    if !here.contains(&source) {
                        here.push(source);
                    }
                }
            }
            let Some(first) = used.first().and_then(|u| u["name"].as_str()) else {
                continue;
            };
            if let Some(what) = thing["unasked"].as_str() {
                let _ = writeln!(defaults, "  {first}: {what}");
            }
            if found {
                continue;
            }
            if let Some(line) = thing["write"].as_str() {
                let _ = writeln!(rest, "  {seen}: {line}");
            } else if thing["unasked"].is_null() {
                let _ = writeln!(rest, "  {seen}: og api show {first}");
            }
        }
        if !here.is_empty() {
            let _ = writeln!(drawn, "  {name}: {}", here.join(", "));
        }
    }
    let mut out = String::from(
        "From src/, content/ and lib/, not pixels. For gaps in the picture, use your own entity and variable names.\n",
    );
    for (title, lines) in [
        ("Not named in source", rest),
        ("Defaults", defaults),
        ("Found in source (all matches: --json)", drawn),
    ] {
        if !lines.is_empty() {
            let _ = write!(out, "\n{title}:\n{lines}");
        }
    }
    out
}
