//! `og inspect ui` and `og preview ui` (docs/ui.md §6): a project's
//! screens laid out over styles × layouts × breakpoints × locales × text scale on
//! the native host (packages/engine/src/node/ui-run.ts), each cell driven
//! by a command script. `check` reports every rule of ui-check.ts with the
//! element paths, what was found and the prop that sets it, and every
//! measure (contrast, text size, touch target, text scale, primary actions,
//! element count) with no bar, into DIR/check.json and check.txt (default
//! `<project>/og-out/ui-check`); it exits 0 when it ran, whatever it found,
//! and 1 when it could not run; `preview` writes a contact sheet per screen,
//! style and layout, plus index.json (default `<project>/og-out/ui-preview`), or with
//! `--film` a filmstrip of a motion at chosen times.
//!
//! Without `--screen`, every screen the project declares: project.ts's
//! `ui { screen "<name>" "<commands>" ... }` entries and its `screens { title
//! "<commands>" play ... results ... }` block (og inspect art's); without
//! those, ui-run.ts takes the values the game's show command enumerates in
//! its usage (`<a|b|c>`, the kit's `show:`), else the screens the
//! playtests take screenshots of, else the start screen.

use crate::project::{self, Project};
use std::path::Path;
use std::process::{Command, ExitCode};

pub(crate) mod eject;
pub mod extensions;
pub(crate) mod recipes;

const USAGE: &str = "usage: og inspect ui [--project <dir>] [--screen <name>[=<commands>]]... [--show <template>] [--styles a,b] [--style-cmd <template>] [--layouts @layouts/standard,base/ui/hud] [--breakpoints desktop,ultrawide,phonePortrait,phoneLandscape,tablet] [--locales game,pseudo,<cjk>,<rtl>] [--scales 100,150] [--high-contrast] [--settle S] [--out DIR] [--json]\n       og preview ui [same options] [--film <commands> --at t,...]";

/// Options forwarded to ui-run.ts with their value.
const VALUED: [&str; 11] = [
    "--screen",
    "--show",
    "--styles",
    "--style-cmd",
    "--layouts",
    "--breakpoints",
    "--locales",
    "--scales",
    "--settle",
    "--film",
    "--at",
];

pub fn inspect(args: &[&str]) -> ExitCode {
    execute(args, false)
}

pub fn preview(args: &[&str]) -> ExitCode {
    if args.contains(&"--live") {
        return live(
            &args
                .iter()
                .copied()
                .filter(|a| *a != "--live")
                .collect::<Vec<_>>(),
        );
    }
    execute(args, true)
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

fn execute(rest: &[&str], preview: bool) -> ExitCode {
    let mut project = ".";
    let mut out: Option<&str> = None;
    let mut forward: Vec<&str> = Vec::new();
    let mut i = 0;
    while i < rest.len() {
        match rest[i] {
            "--json" | "--high-contrast" | "--require-checked" => forward.push(rest[i]),
            "--out" if i + 1 < rest.len() => {
                out = Some(rest[i + 1]);
                i += 1;
            }
            a if VALUED.contains(&a) && i + 1 < rest.len() => {
                if a == "--film" && !preview {
                    eprintln!("og inspect ui: --film requires `og preview ui`. {USAGE}");
                    return ExitCode::from(2);
                }
                forward.extend([a, rest[i + 1]]);
                i += 1;
            }
            a if a.starts_with('-') => {
                eprintln!("UI: unknown option `{a}`. {USAGE}");
                return ExitCode::from(2);
            }
            a => project = a,
        }
        i += 1;
    }
    let p = match Project::open(Path::new(project)) {
        Ok(p) => p,
        Err(e) => {
            eprintln!("UI: {e}");
            return ExitCode::FAILURE;
        }
    };
    let Some(package) = project::engine_package(Some(&p.root)) else {
        eprintln!("UI: {}", project::NO_ENGINE);
        return ExitCode::FAILURE;
    };
    if let Some(n) = project::pin_notice(&p, &package) {
        eprintln!("UI: {n}");
    }
    let bundle = match project::bundle_native(&p, &package) {
        Ok(b) => b,
        Err(e) => {
            eprintln!("UI: {e}");
            return ExitCode::FAILURE;
        }
    };
    if p.has_assets() {
        let cooked = og_cook::cook::CodeGraph::read(&project::graph_of(&bundle), &p.root)
            .and_then(|code| crate::cook::cook_with(&p.root, 0, false, false, true, code));
        if let Err(e) = cooked {
            eprintln!("UI: {e}");
            return ExitCode::FAILURE;
        }
    }
    let dir = if preview { "ui-preview" } else { "ui-check" };
    let out = out.map_or_else(
        || p.root.join("og-out").join(dir),
        |o| {
            let o = Path::new(o);
            if o.is_absolute() {
                o.to_path_buf()
            } else {
                std::env::current_dir().unwrap_or_default().join(o)
            }
        },
    );
    let mode = if preview { "preview" } else { "check" };
    match spawn(mode, &p, &package, &bundle, &out, &forward) {
        Ok(code) => code,
        Err(e) => {
            eprintln!("UI: {e}");
            ExitCode::FAILURE
        }
    }
}

/// Runs ui-run.ts's `check` or `preview` into `out` on the cooked project's
/// native bundle; without a `--screen` in `forward`, over every screen the
/// project declares.
pub fn spawn(
    mode: &str,
    p: &Project,
    package: &Path,
    bundle: &Path,
    out: &Path,
    forward: &[&str],
) -> Result<ExitCode, String> {
    let given = forward.contains(&"--screen");
    let declared = if given {
        Vec::new()
    } else {
        declared_screens(&p.root)?
    };
    let mut playtests = Vec::new();
    if !given && declared.is_empty() {
        crate::test::files(&p.root.join("tests"), ".og.ts", &mut playtests);
    }
    let mut cmd: Command = project::bun(package, "src/node/ui-run.ts");
    cmd.arg(mode)
        .arg("--entry")
        .arg(bundle)
        .arg("--root")
        .arg(&p.root)
        .arg("--out")
        .arg(out)
        .args(forward);
    for (name, commands) in &declared {
        cmd.arg("--screen").arg(format!("{name}={commands}"));
    }
    for t in &playtests {
        cmd.arg("--playtest").arg(t);
    }
    if let Some(code) = crate::session::try_run(&p.root, package, &cmd)? {
        return Ok(code);
    }
    cmd.status()
        .map(project::exit_of)
        .map_err(|e| format!("{} ({e})", project::NO_BUN))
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
