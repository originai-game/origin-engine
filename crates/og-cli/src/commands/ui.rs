//! `og inspect ui` and `og preview ui`: a project's
//! screens laid out over breakpoints × locales × text scale on
//! the native host (packages/engine/src/node/ui-run.ts), each cell driven
//! by a command script. `check` reports every rule of ui-check.ts with the
//! element paths, what was found and the prop that sets it, and every
//! measure (contrast, text size, touch target, text scale, primary actions,
//! element count) with no bar, into DIR/check.json and check.txt (default
//! `<project>/og-out/ui-check`); it exits 0 when it ran, whatever it found,
//! and 1 when it could not run; `preview` writes a contact sheet per screen
//! plus index.json (default `<project>/og-out/ui-preview`), or with
//! `--film` a filmstrip of a motion at chosen times.
//!
//! Without `--screen`, every screen the project declares: project.ts's
//! `ui { screen "<name>" "<commands>" ... }` entries and its `screens { title
//! "<commands>" play ... results ... }` block (og inspect art's); without
//! those, ui-run.ts takes the values the game's show command enumerates in
//! its usage (`<a|b|c>`, the kit's `show:`), else the screens the
//! playtests take screenshots of, else the start screen.

use crate::action::subprocess::run_bun_action;
use crate::action::{Action, ActionOutput, ProjectCtx, Scope};
use crate::output_error::OgCliError;
use crate::project::{self, Project};
use og_core::reflect::source::schemars::{self, JsonSchema};
use serde::Deserialize;
use serde_json::{Value, json};
use std::path::Path;
use std::process::{Command, ExitCode};

pub mod extensions;

#[derive(Clone, Debug, Default, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct InspectUiReq {
    /// Screens to measure (`<name>` or `<name>=<commands>`).
    #[serde(default)]
    pub screen: Vec<String>,
    /// Show template override.
    #[serde(default)]
    pub show: Option<String>,
    /// Comma-separated breakpoints (`desktop,ultrawide,phonePortrait,phoneLandscape,tablet`).
    #[serde(default)]
    pub breakpoints: Option<String>,
    /// Comma-separated locales (`game,pseudo,<cjk>,<rtl>`).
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

    fn run(&self, ctx: &ProjectCtx, req: InspectUiReq) -> Result<ActionOutput<Value>, OgCliError> {
        let mut forward = Vec::new();
        for s in &req.screen {
            forward.extend(["--screen".to_owned(), s.clone()]);
        }
        if let Some(v) = &req.show {
            forward.extend(["--show".to_owned(), v.clone()]);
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
    /// Screens to preview (`<name>` or `<name>=<commands>`).
    #[serde(default)]
    pub screen: Vec<String>,
    /// Show template override.
    #[serde(default)]
    pub show: Option<String>,
    /// Comma-separated breakpoints.
    #[serde(default)]
    pub breakpoints: Option<String>,
    /// Comma-separated locales.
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
    /// Start the live UI workbench server instead of rendering sheets.
    #[serde(default)]
    pub live: bool,
    /// Print the UI workbench component catalogue (with `--live`).
    #[serde(default)]
    pub list: bool,
    /// Include built-in engine UI components (with `--live`).
    #[serde(default)]
    pub builtin: bool,
    /// Workbench HTTP port (with `--live`, default 47810).
    #[serde(default)]
    pub port: Option<u16>,
    /// Workbench bind host (with `--live`, default 127.0.0.1).
    #[serde(default)]
    pub host: Option<String>,
}

pub struct PreviewUiAction;

impl Action for PreviewUiAction {
    type Req = PreviewUiReq;
    type Resp = Value;

    const NAME: &'static str = "preview.ui";
    const CLI_PATH: &'static str = "preview ui";
    const SUMMARY: &'static str = "Render UI contact sheets or a timed filmstrip";
    const SCOPE: Scope = Scope::Author;

    fn run(&self, ctx: &ProjectCtx, req: PreviewUiReq) -> Result<ActionOutput<Value>, OgCliError> {
        if req.live {
            if !ctx.stream_to_stdout {
                return Err(OgCliError::new(
                    "MCP_BLOCKING_COMMAND",
                    "preview ui --live starts a blocking workbench server and is not allowed here",
                ));
            }
            return run_live_typed(
                ctx,
                req.list,
                req.builtin,
                req.port,
                req.host.as_deref(),
            );
        }
        let mut forward = Vec::new();
        for s in &req.screen {
            forward.extend(["--screen".to_owned(), s.clone()]);
        }
        if let Some(v) = &req.show {
            forward.extend(["--show".to_owned(), v.clone()]);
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
        if let Some(v) = &req.film {
            forward.extend(["--film".to_owned(), v.clone()]);
        }
        if let Some(v) = &req.at {
            forward.extend(["--at".to_owned(), v.clone()]);
        }
        if req.require_checked {
            forward.push("--require-checked".to_owned());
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
        let catalogue =
            crate::ui_components::workbench(&p.root, builtin.then_some(ui.as_path()))
                .map_err(|e| OgCliError::new("CLI_UI_ERROR", e))?;
        let val = serde_json::to_value(&catalogue)
            .map_err(|e| OgCliError::new("CLI_SERIALIZE_ERROR", e.to_string()))?;
        let human = val.to_string();
        return Ok(ActionOutput::new(crate::action::subprocess::stamp_ok(val, true)).with_human(human));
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
    let bundle =
        project::bundle_native(&p, &package).map_err(|e| OgCliError::new("CLI_BUILD_ERROR", e))?;
    if p.has_assets() {
        og_cook::cook::CodeGraph::read(&project::graph_of(&bundle), &p.root)
            .and_then(|code| crate::cook::cook_with(&p.root, 0, false, false, true, code))
            .map_err(|e| OgCliError::new("CLI_COOK_ERROR", e))?;
    }
    let dir = if preview { "ui-preview" } else { "ui-check" };
    let out_dir = out.map_or_else(
        || p.root.join("og-out").join(dir),
        |o| ctx.resolve_caller_path(o),
    );
    if ctx.json || ctx.fields.is_some() || !ctx.stream_to_stdout {
        forward.push("--json".to_owned());
    }
    let mode = if preview { "preview" } else { "check" };
    let given = forward.iter().any(|a| a == "--screen");
    let declared = if given {
        Vec::new()
    } else {
        declared_screens(&p.root).map_err(|e| OgCliError::new("CLI_UI_ERROR", e))?
    };
    let mut playtests = Vec::new();
    if !given && declared.is_empty() {
        crate::test::files(&p.root.join("tests"), ".og.ts", &mut playtests);
    }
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
    for (name, commands) in &declared {
        cmd.arg("--screen").arg(format!("{name}={commands}"));
    }
    for t in &playtests {
        cmd.arg("--playtest").arg(t);
    }
    run_bun_action(&mut cmd, ctx, &["/frames", "/sheets", "/film"])
}

/// Persistent UI-only Worker; discovery parses TSX without running the game's entry.
pub fn live(args: &[&str]) -> ExitCode {
    let mut root = ".";
    let mut port = "47810";
    let mut host = "127.0.0.1";
    let builtin = args.contains(&"--builtin");
    let mut i = 0;
    while i < args.len() {
        match args[i] {
            "--port" | "--host" | "--project" if i + 1 < args.len() => {
                match args[i] {
                    "--port" => port = args[i + 1],
                    "--host" => host = args[i + 1],
                    _ => root = args[i + 1],
                }
                i += 1;
            }
            "--list" | "--json" | "--builtin" => {}
            a if !a.starts_with('-') => root = a,
            a => {
                eprintln!("og ui: unknown option {a}");
                return ExitCode::from(2);
            }
        }
        i += 1;
    }
    let result = (|| -> Result<ExitCode, String> {
        let p = Project::open(Path::new(root))?;
        let package = project::engine_package(Some(&p.root)).ok_or(project::NO_ENGINE)?;
        if args.contains(&"--list") {
            let ui = package.join("src/ui");
            let catalogue =
                crate::ui_components::workbench(&p.root, builtin.then_some(ui.as_path()))?;
            println!(
                "{}",
                serde_json::to_string(&catalogue).map_err(|e| e.to_string())?
            );
            return Ok(ExitCode::SUCCESS);
        }
        Ok(crate::dev::web_dev(
            &p,
            &package,
            port,
            host,
            None,
            false,
            false,
            Some(builtin),
        ))
    })();
    result.unwrap_or_else(|error| {
        eprintln!("og ui: {error}");
        ExitCode::FAILURE
    })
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
