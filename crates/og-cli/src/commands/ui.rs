//! `og inspect ui` and `og preview ui`: a project's
//! screens laid out over breakpoints × locales × text scale on
//! the native host (packages/engine/src/node/ui-run.ts), each cell driven
//! by a command script. Each cell starts the game, so a screen is one cell
//! (the desktop, the game's locale) unless `--breakpoints`, `--locales` or
//! `--all` (every breakpoint in four locales) widens the matrix. `check` reports every rule of ui-check.ts with the
//! element paths, what was found and the prop that sets it, and every
//! measure (contrast, text size, touch target, text scale, primary actions,
//! element count) with no bar, into DIR/check.json and check.txt (default
//! `<project>/og-out/ui-check`); it exits 0 when it ran, whatever it found,
//! and 1 when it could not run; `preview` writes a contact sheet per screen
//! plus index.json (default `<project>/og-out/ui-preview`), or with
//! `--film` a filmstrip of a motion at chosen times, or with `--skin` the
//! painted parts of the game's skin.
//!
//! Without `--screen`, every screen the project declares: project.ts's
//! `ui { screen "<name>" "<commands>" ... }` entries and its `screens { title
//! "<commands>" play ... results ... }` block (og inspect art's); without
//! those, ui-run.ts takes the values the game's show command enumerates in
//! its usage (`<a|b|c>`, the kit's `show:`), else the screens the
//! playtests take screenshots of, else the start screen.

use crate::action::subprocess::run_bun_action;
use crate::action::{Action, ActionOutput, PositionalArg, ProjectCtx, Scope};
use crate::output_error::OgCliError;
use crate::project::{self, Project};
use og_core::reflect::source::schemars::{self, JsonSchema};
use serde::Deserialize;
use serde_json::{Value, json};
use std::path::Path;
use std::process::{Command, ExitCode};

pub mod extensions;
mod live;

#[derive(Clone, Debug, Default, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct InspectUiReq {
    /// The project (default: the one here).
    #[serde(default)]
    pub input: Option<String>,
    /// Screens to measure (`<name>` or `<name>=<commands>`).
    #[serde(default)]
    pub screen: Vec<String>,
    /// Show template override.
    #[serde(default)]
    pub show: Option<String>,
    /// Every breakpoint in the game's locale, the pseudo-locale, a CJK and a right-to-left one, each cell a start of the game; without it a screen is one cell, the desktop in the game's locale.
    #[serde(default)]
    pub all: bool,
    /// Comma-separated breakpoints (`desktop,ultrawide,phonePortrait,phoneLandscape,tablet`); default `desktop`.
    #[serde(default)]
    pub breakpoints: Option<String>,
    /// Comma-separated locales (`game,pseudo,<cjk>,<rtl>`); default `game`.
    #[serde(default)]
    pub locales: Option<String>,
    /// Comma-separated text scales (`100,150`).
    #[serde(default)]
    pub scales: Option<String>,
    /// Measure high-contrast mode.
    #[serde(default)]
    pub high_contrast: bool,
    /// Settle duration in seconds.
    #[serde(default)]
    pub settle: Option<f64>,
    /// Output directory for `check.json`, `check.txt`, and captures.
    #[serde(default)]
    pub out: Option<String>,
    /// Fail when any cell is unchecked.
    #[serde(default)]
    pub require_checked: bool,
}

pub struct InspectUiAction;

impl Action for InspectUiAction {
    type Req = InspectUiReq;
    type Resp = Value;

    const NAME: &'static str = "inspect.ui";
    const CLI_PATH: &'static str = "inspect ui";
    const SUMMARY: &'static str = "Measure UI layout across screens, locales and breakpoints";
    const SCOPE: Scope = Scope::Author;
    const POSITIONALS: &'static [PositionalArg] = &[PositionalArg {
        field: "input",
        required: false,
        variadic: false,
    }];

    fn run(&self, ctx: &ProjectCtx, req: InspectUiReq) -> Result<ActionOutput<Value>, OgCliError> {
        let ctx = &within(ctx, req.input.as_deref());
        let mut forward = Vec::new();
        for s in &req.screen {
            forward.extend(["--screen".to_owned(), s.clone()]);
        }
        if let Some(v) = &req.show {
            forward.extend(["--show".to_owned(), v.clone()]);
        }
        if req.all {
            forward.push("--all".to_owned());
        }
        if let Some(v) = &req.breakpoints {
            forward.extend(["--breakpoints".to_owned(), v.clone()]);
        }
        if let Some(v) = &req.locales {
            forward.extend(["--locales".to_owned(), v.clone()]);
        }
        if let Some(v) = &req.scales {
            forward.extend(["--scales".to_owned(), v.clone()]);
        }
        if req.high_contrast {
            forward.push("--high-contrast".to_owned());
        }
        if let Some(v) = req.settle {
            forward.extend(["--settle".to_owned(), v.to_string()]);
        }
        if req.require_checked {
            forward.push("--require-checked".to_owned());
        }
        run_ui_action(ctx, false, req.out.as_deref(), forward)
    }
}

#[derive(Clone, Debug, Default, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PreviewUiReq {
    /// The project (default: the one here).
    #[serde(default)]
    pub input: Option<String>,
    /// Re-render on save (standalone CLI, no --fields). NDJSON ready/rejected events carry an increasing revision; live.json points at the last successful output.
    #[serde(default)]
    pub live: bool,
    /// Screens to preview (`<name>` or `<name>=<commands>`).
    #[serde(default)]
    pub screen: Vec<String>,
    /// Show template override.
    #[serde(default)]
    pub show: Option<String>,
    /// Every breakpoint in the game's locale, the pseudo-locale, a CJK and a right-to-left one; without it a screen is one cell, the desktop in the game's locale.
    #[serde(default)]
    pub all: bool,
    /// Comma-separated surfaces to draw each screen on: `desktop` (the default), `desktopHd`, `ultrawide`, `tablet`, `phonePortrait` (390x844) and `phoneLandscape` (844x390), the last three with their safe area and the touch controls.
    #[serde(default)]
    pub breakpoints: Option<String>,
    /// Comma-separated locales; default `game`.
    #[serde(default)]
    pub locales: Option<String>,
    /// Comma-separated text scales.
    #[serde(default)]
    pub scales: Option<String>,
    /// Preview in high-contrast mode.
    #[serde(default)]
    pub high_contrast: bool,
    /// Settle duration in seconds.
    #[serde(default)]
    pub settle: Option<f64>,
    /// Draw the game's skin instead of its screens: every painted part, each stretched frame at four sizes and in its states, each whole picture with its openings, and what of it does not load.
    #[serde(default)]
    pub skin: bool,
    /// Filmstrip command script.
    #[serde(default)]
    pub film: Option<String>,
    /// Comma-separated sample times for `--film`.
    #[serde(default)]
    pub at: Option<String>,
    /// Output directory for sheets/frames/filmstrip.
    #[serde(default)]
    pub out: Option<String>,
    /// Fail when any cell is unchecked.
    #[serde(default)]
    pub require_checked: bool,
}

pub struct PreviewUiAction;

impl Action for PreviewUiAction {
    type Req = PreviewUiReq;
    type Resp = Value;

    const NAME: &'static str = "preview.ui";
    const CLI_PATH: &'static str = "preview ui";
    const SUMMARY: &'static str = "Screenshots of the UI's screens on a desktop, a phone or a tablet (--breakpoints), or a timed filmstrip, on save with --live";
    const SCOPE: Scope = Scope::Author;
    const POSITIONALS: &'static [PositionalArg] = &[PositionalArg {
        field: "input",
        required: false,
        variadic: false,
    }];

    fn run(&self, ctx: &ProjectCtx, req: PreviewUiReq) -> Result<ActionOutput<Value>, OgCliError> {
        let ctx = &within(ctx, req.input.as_deref());
        let mut forward = Vec::new();
        for s in &req.screen {
            forward.extend(["--screen".to_owned(), s.clone()]);
        }
        if let Some(v) = &req.show {
            forward.extend(["--show".to_owned(), v.clone()]);
        }
        if req.all {
            forward.push("--all".to_owned());
        }
        if let Some(v) = &req.breakpoints {
            forward.extend(["--breakpoints".to_owned(), v.clone()]);
        }
        if let Some(v) = &req.locales {
            forward.extend(["--locales".to_owned(), v.clone()]);
        }
        if let Some(v) = &req.scales {
            forward.extend(["--scales".to_owned(), v.clone()]);
        }
        if req.high_contrast {
            forward.push("--high-contrast".to_owned());
        }
        if let Some(v) = req.settle {
            forward.extend(["--settle".to_owned(), v.to_string()]);
        }
        if req.skin {
            forward.push("--skin".to_owned());
        }
        if let Some(v) = &req.film {
            forward.extend(["--film".to_owned(), v.clone()]);
        }
        if let Some(v) = &req.at {
            forward.extend(["--at".to_owned(), v.clone()]);
        }
        if req.require_checked {
            forward.push("--require-checked".to_owned());
        }
        if req.live {
            return live::run(ctx, req.out.as_deref(), &forward);
        }
        run_ui_action(ctx, true, req.out.as_deref(), forward)
    }
}

pub(crate) fn run_live_typed(
    ctx: &ProjectCtx,
    list: bool,
    builtin: bool,
    port: Option<u16>,
    host: Option<&str>,
) -> Result<ActionOutput<Value>, OgCliError> {
    let root = ctx.require_root()?;
    let p = Project::open(root).map_err(|e| OgCliError::new("CLI_PROJECT_ERROR", e))?;
    let package = project::engine_package(Some(&p.root))
        .ok_or_else(|| OgCliError::new("CLI_NO_ENGINE", project::NO_ENGINE))?;
    if list {
        let ui = package.join("src/ui");
        let catalogue = crate::ui_components::workbench(&p.root, builtin.then_some(ui.as_path()))
            .map_err(|e| OgCliError::new("CLI_UI_ERROR", e))?;
        let val = serde_json::to_value(&catalogue)
            .map_err(|e| OgCliError::new("CLI_SERIALIZE_ERROR", e.to_string()))?;
        let human = val.to_string();
        return Ok(
            ActionOutput::new(crate::action::subprocess::stamp_ok(val, true)).with_human(human),
        );
    }
    let port_str = port.unwrap_or(47810).to_string();
    let host_str = host.unwrap_or("127.0.0.1");
    let code = crate::dev::web_dev(
        &p,
        &package,
        &port_str,
        host_str,
        None,
        false,
        false,
        Some(builtin),
    );
    let ok = code == ExitCode::SUCCESS;
    Ok(ActionOutput::new(json!({ "ok": ok }))
        .with_human("")
        .with_exit_code(if ok { 0 } else { 1 }))
}

/// The command's context in the project it is given.
fn within(ctx: &ProjectCtx, input: Option<&str>) -> ProjectCtx {
    let mut ctx = ctx.clone();
    if let Some(input) = input {
        ctx.root = Some(ctx.resolve_caller_path(input));
    }
    ctx
}

fn run_ui_action(
    ctx: &ProjectCtx,
    preview: bool,
    out: Option<&str>,
    mut forward: Vec<String>,
) -> Result<ActionOutput<Value>, OgCliError> {
    let root = ctx.require_root()?;
    let p = Project::open(root).map_err(|e| OgCliError::new("CLI_PROJECT_ERROR", e))?;
    let package = project::engine_package(Some(&p.root))
        .ok_or_else(|| OgCliError::new("CLI_NO_ENGINE", project::NO_ENGINE))?;
    if let Some(n) = project::pin_notice(&p, &package) {
        eprintln!("UI: {n}");
    }
    let bundle = prepare(&p, &package, &mut forward)?;
    let dir = if preview { "ui-preview" } else { "ui-check" };
    let out_dir = out.map_or_else(
        || p.root.join("og-out").join(dir),
        |o| ctx.resolve_caller_path(o),
    );
    if ctx.json || ctx.fields.is_some() || !ctx.stream_to_stdout {
        forward.push("--json".to_owned());
    }
    let mode = if preview { "preview" } else { "check" };
    let mut cmd: Command = project::bun(&package, "src/node/ui-run.ts");
    cmd.current_dir(&p.root)
        .arg(mode)
        .arg("--entry")
        .arg(&bundle)
        .arg("--root")
        .arg(&p.root)
        .arg("--out")
        .arg(&out_dir)
        .args(&forward);
    run_bun_action(&mut cmd, ctx, &["/frames", "/sheets", "/film"])
}

fn prepare(
    p: &Project,
    package: &Path,
    forward: &mut Vec<String>,
) -> Result<project::NativeBundle, OgCliError> {
    let bundle =
        project::bundle_native(p, package).map_err(|e| OgCliError::new("CLI_BUILD_ERROR", e))?;
    if p.has_assets() {
        og_cook::cook::CodeGraph::read(&project::graph_of(&bundle), &p.root)
            .and_then(|code| crate::cook::cook_with(&p.root, 0, false, false, code))
            .map_err(|e| OgCliError::new("CLI_COOK_ERROR", e))?;
    }
    if !forward.iter().any(|a| a == "--screen") {
        let declared = declared_screens(&p.root).map_err(|e| OgCliError::new("CLI_UI_ERROR", e))?;
        if declared.is_empty() {
            let mut playtests = Vec::new();
            crate::test::files(&p.root.join("tests"), ".og.ts", &mut playtests);
            for t in playtests {
                forward.extend(["--playtest".to_owned(), t.to_string_lossy().into_owned()]);
            }
        }
        for (name, commands) in declared {
            forward.extend(["--screen".to_owned(), format!("{name}={commands}")]);
        }
    }
    Ok(bundle)
}

#[derive(Clone, Debug, Default, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct UiReq {
    /// Optional project directory.
    #[serde(default)]
    pub input: Option<String>,
    /// Print the UI workbench component catalogue and exit.
    #[serde(default)]
    pub list: bool,
    /// Include built-in engine UI components.
    #[serde(default)]
    pub builtin: bool,
    /// Workbench HTTP port (default 47810).
    #[serde(default)]
    pub port: Option<u16>,
    /// Workbench bind host (default `127.0.0.1`).
    #[serde(default)]
    pub host: Option<String>,
}

pub struct UiAction;

impl Action for UiAction {
    type Req = UiReq;
    type Resp = Value;

    const NAME: &'static str = "ui";
    const CLI_PATH: &'static str = "ui";
    const SUMMARY: &'static str = "Develop isolated UI fixtures and mocks in a live workbench";
    const SCOPE: Scope = Scope::Author;
    const BLOCKING: bool = true;
    const POSITIONALS: &'static [PositionalArg] = &[PositionalArg {
        field: "input",
        required: false,
        variadic: false,
    }];
    const LAUNCHER_INPUT_INDEX: Option<usize> = Some(0);

    fn run(&self, ctx: &ProjectCtx, req: UiReq) -> Result<ActionOutput<Value>, OgCliError> {
        let mut scoped = ctx.clone();
        if let Some(dir) = req.input.as_deref() {
            scoped.root = Some(ctx.resolve_caller_path(dir));
        }
        run_live_typed(
            &scoped,
            req.list,
            req.builtin,
            req.port,
            req.host.as_deref(),
        )
    }
}

/// Named capture scripts from the checked project.ts configuration.
fn declared_screens(root: &Path) -> Result<Vec<(String, String)>, String> {
    Ok(og_cook::cook::source_project::Project::open(root)
        .map_err(|e| e.to_string())?
        .input
        .screens
        .into_iter()
        .collect())
}
