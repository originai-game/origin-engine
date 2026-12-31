//! `og build [project] [--publish] [--out DIR] [--assets URL] [--content URL] [--modules cdn|local] [--json] [--no-check]`: cook,
//! type-check (crate::check; a type error builds nothing, and a publish
//! build is always checked: `--publish` refuses `--no-check`), then export
//! the game into `<project>/dist` (or `publish.out` of project.ts): the
//! player shell (`index.html`, `play.js`), the engine Worker bundle
//! `game.js`, the web host (`origin-engine.js`, `origin-engine_bg.wasm`),
//! the Basis transcoder, `cooked/`, the icons, `licences/` (the project's
//! NOTICE and the licence texts under its and its modules' `assets/`),
//! `og-build.json`, `_headers`
//! and, with the project's isolation, `origingame.runtime.json`.
//! `--publish` takes the `publish` build of the web host, whose probe keeps
//! only the player-facing members (hello, tick, state, pick, entity, input,
//! capture), minifies, and adds the PWA (`manifest.webmanifest`, `sw.js`).
//! project.ts's `publish` block is checked here (`publish.rs`) and handed
//! over as JSON; `packages/engine/src/node/web-build.ts` writes the files
//! and prints the size table.

use crate::action::subprocess::run_bun_action;
use crate::action::{Action, ActionOutput, PositionalArg, ProjectCtx, Scope};
use crate::output_error::OgCliError;
use crate::project::{self, Project};
use og_core::reflect::source::schemars::{self, JsonSchema};
use serde::Deserialize;
use serde_json::Value;
use std::io::Write;
use std::path::Path;

#[derive(Clone, Debug, Default, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct BuildReq {
    /// Optional project directory.
    #[serde(default)]
    pub input: Option<String>,
    /// Build minified publish/PWA release bundle (always type-checked).
    #[serde(default)]
    pub publish: bool,
    /// Output directory (default `<project>/dist` or `publish.out`).
    #[serde(default)]
    pub out: Option<String>,
    /// Asset base URL override for `cooked/`.
    #[serde(default)]
    pub assets: Option<String>,
    /// Content base URL override for `og.load.data`.
    #[serde(default)]
    pub content: Option<String>,
    /// Split engine module delivery: `"cdn"` or `"local"`.
    #[serde(default)]
    pub modules: Option<String>,
    /// Skip type-checking (forbidden with `--publish`).
    #[serde(default)]
    pub no_check: bool,
}

pub struct BuildAction;

impl Action for BuildAction {
    type Req = BuildReq;
    type Resp = Value;

    const NAME: &'static str = "build";
    const CLI_PATH: &'static str = "build";
    const SUMMARY: &'static str = "Cook, check and build a web export";
    const SCOPE: Scope = Scope::Author;
    const POSITIONALS: &'static [PositionalArg] = &[PositionalArg {
        field: "input",
        required: false,
        variadic: false,
    }];
    const LAUNCHER_INPUT_INDEX: Option<usize> = Some(0);

    fn run(&self, ctx: &ProjectCtx, req: BuildReq) -> Result<ActionOutput<Value>, OgCliError> {
        build_trace("cli-start");
        let check = !req.no_check;
        if req.publish && !check {
            return Err(OgCliError::new(
                "CLI_INVALID_ARGS",
                "--publish builds what players get and is always type-checked; drop --no-check",
            ));
        }
        let assets =
            match req.assets.as_deref() {
                Some(a) => Some(crate::publish::asset_base(a).map_err(|why| {
                    OgCliError::new("CLI_INVALID_ARGS", format!("--assets {why}"))
                })?),
                None => None,
            };
        let content =
            match req.content.as_deref() {
                Some(c) => Some(crate::publish::asset_base(c).map_err(|why| {
                    OgCliError::new("CLI_INVALID_ARGS", format!("--content {why}"))
                })?),
                None => None,
            };
        let modules = match req.modules.as_deref() {
            None => None,
            Some(m @ ("cdn" | "local")) => Some(m),
            Some(_) => {
                return Err(OgCliError::new(
                    "CLI_INVALID_ARGS",
                    "--modules takes cdn or local",
                ));
            }
        };
        let dir = match req.input.as_deref() {
            Some(p) => ctx.resolve_caller_path(p),
            None => ctx.root.clone().unwrap_or_else(|| ctx.caller_cwd.clone()),
        };
        let p = Project::open(&dir).map_err(|e| OgCliError::new("CLI_PROJECT_ERROR", e))?;
        if !p.manifest {
            return Err(OgCliError::new(
                "CLI_NO_PROJECT",
                format!(
                    "{} is not a project (no og-project.json); og build makes a play page from a project",
                    p.root.display()
                ),
            ));
        }
        let mut settings =
            crate::publish::settings(&p.root).map_err(|e| OgCliError::new("CLI_BUILD_ERROR", e))?;
        if let Some(a) = assets {
            settings["publish"]["assets"] = serde_json::json!(a);
        }
        if let Some(c) = content {
            settings["publish"]["content"] = serde_json::json!(c);
        }
        if let Some(m) = modules {
            settings["publish"]["modules"] = serde_json::json!(m);
        }
        let package = project::engine_package(Some(&p.root))
            .ok_or_else(|| OgCliError::new("CLI_NO_ENGINE", project::NO_ENGINE))?;
        let mut events = Vec::new();
        prepare_web_ctx(
            &p,
            &package,
            req.publish,
            check,
            ctx,
            &mut events,
            "og build",
        )
        .map_err(|e| OgCliError::new("CLI_BUILD_ERROR", e))?;
        let out = req
            .out
            .as_deref()
            .map_or_else(|| p.root.join(&p.out), |o| ctx.resolve_caller_path(o));
        let mut cmd = web_build(&p, &package, &settings, &out, req.publish);
        cmd.current_dir(&p.root);
        if ctx.json || ctx.fields.is_some() || !ctx.stream_to_stdout {
            cmd.arg("--json");
        }
        build_trace("export-spawn");
        let mut result = run_bun_action(&mut cmd, ctx, &[])?;
        if !events.is_empty() {
            events.extend(result.events);
            result.events = events;
        }
        Ok(result)
    }
}

pub fn prepare_web_ctx(
    p: &Project,
    package: &Path,
    publish: bool,
    check: bool,
    ctx: &ProjectCtx,
    events: &mut Vec<Value>,
    label: &str,
) -> Result<(), String> {
    if let Some(n) = project::pin_notice(p, package) {
        eprintln!("{label}: {n}");
    }
    reject_preview_lightmaps(&p.root).map_err(|e| format!("{label}: {e}"))?;
    if p.has_assets() && check {
        // `cook_with` and `require_with_ctx` (`tsgo`) are independent: overlap
        // asset cooking with TypeScript checking so neither stalls the other.
        build_trace("cook-start");
        build_trace("check-start");
        let (cook_res, check_res) = std::thread::scope(|s| {
            let cook_h = s.spawn(|| {
                crate::cook::code_graph(&p.root)
                    .and_then(|code| crate::cook::cook_with(&p.root, 0, true, publish, code))
            });
            let check_res = crate::check::require_with_ctx(p, package, ctx, events)
                .map_err(|e| format!("{label}: {e}"));
            let cook_res = cook_h
                .join()
                .map_err(|_| format!("{label}: asset cook worker panicked"))
                .and_then(|r| r);
            (cook_res, check_res)
        });
        let r = cook_res?;
        if !ctx.json && ctx.stream_to_stdout {
            println!("{}", crate::cook::summary(&r));
        }
        build_trace("cook-complete");
        check_res?;
    } else {
        if p.has_assets() {
            build_trace("cook-start");
            let r = crate::cook::code_graph(&p.root)
                .and_then(|code| crate::cook::cook_with(&p.root, 0, true, publish, code))?;
            if !ctx.json && ctx.stream_to_stdout {
                println!("{}", crate::cook::summary(&r));
            }
            build_trace("cook-complete");
        }
        if check {
            build_trace("check-start");
            crate::check::require_with_ctx(p, package, ctx, events)
                .map_err(|e| format!("{label}: {e}"))?;
        }
    }
    Ok(())
}

fn build_trace(event: &str) {
    if let Some(path) = std::env::var_os("OG_BUILD_TRACE")
        && let Ok(mut file) = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(path)
    {
        let at = std::time::UNIX_EPOCH
            .elapsed()
            .unwrap_or_default()
            .as_millis();
        let row = serde_json::json!({"event": event, "pid": std::process::id(), "at": at});
        let _ = file.write_all(format!("{row}\n").as_bytes());
    }
}

/// `web-build.ts` writing the export of `p` (cooked already) into `out`,
/// with project.ts's checked `settings` (`og build`, `og run --device`).
pub fn web_build(
    p: &Project,
    package: &Path,
    settings: &serde_json::Value,
    out: &Path,
    publish: bool,
) -> std::process::Command {
    let mut cmd = project::bun(package, "src/node/web-build.ts");
    project::attach_preloaded(&mut cmd, p);
    cmd.arg("--project")
        .arg(&p.root)
        .arg("--entry")
        .arg(&p.entry)
        .arg("--out")
        .arg(out)
        .arg("--settings")
        .arg(settings.to_string());
    if publish {
        cmd.arg("--publish");
    }
    cmd
}

/// Scans `content/lightmaps/*.ts` across the project (and module roots) and
/// rejects any lightmap baked with [`og_bake::BakeProfile::PreviewGpu`].
fn reject_preview_lightmaps(root: &Path) -> Result<(), String> {
    fn scan_dir(dir: &Path) -> Result<(), String> {
        let Ok(entries) = std::fs::read_dir(dir) else {
            return Ok(());
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_dir() {
                scan_dir(&path)?;
            } else if path.extension().and_then(|e| e.to_str()) == Some("ts")
                && let Ok(text) = std::fs::read_to_string(&path)
            {
                og_bake::reject_preview_source_for_release(&path.display().to_string(), &text)
                    .map_err(|e| e.to_string())?;
            }
        }
        Ok(())
    }
    scan_dir(&root.join("content/lightmaps"))?;
    for parent in ["modules", "packages"] {
        if let Ok(entries) = std::fs::read_dir(root.join(parent)) {
            for entry in entries.flatten() {
                let lm_dir = entry.path().join("content/lightmaps");
                if lm_dir.is_dir() {
                    scan_dir(&lm_dir)?;
                }
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reject_preview_lightmaps_blocks_preview_gpu_output() {
        let dir = std::env::temp_dir().join(format!(
            "og-preview-lm-{}-{}",
            std::process::id(),
            std::time::UNIX_EPOCH
                .elapsed()
                .unwrap_or_default()
                .as_nanos()
        ));
        let lm_dir = dir.join("content/lightmaps");
        std::fs::create_dir_all(&lm_dir).unwrap();
        let lm_file = lm_dir.join("level.ts");
        std::fs::write(
            &lm_file,
            "// Written by og bake lightmaps\nexport default file.lightmap({});\n",
        )
        .unwrap();
        reject_preview_lightmaps(&dir).expect("canonical lightmap allowed");

        std::fs::write(
            &lm_file,
            format!(
                "// {}\nexport default file.lightmap({{}});\n",
                og_bake::PREVIEW_MARKER
            ),
        )
        .unwrap();
        let err = reject_preview_lightmaps(&dir)
            .expect_err("PreviewGpu lightmap must be rejected by og build");
        assert!(
            err.contains("BakeProfile::PreviewGpu"),
            "unexpected err: {err}"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn prepare_web_enforces_typecheck_when_requested() {
        let dir = std::env::temp_dir().join(format!(
            "og-prepare-web-{}-{}",
            std::process::id(),
            std::time::UNIX_EPOCH
                .elapsed()
                .unwrap_or_default()
                .as_nanos()
        ));
        std::fs::create_dir_all(dir.join("src")).unwrap();
        let pkg_dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../packages/engine");
        let pkg_json: serde_json::Value =
            serde_json::from_slice(&std::fs::read(pkg_dir.join("package.json")).unwrap()).unwrap();
        let version = pkg_json["version"].as_str().unwrap();
        std::fs::write(
            dir.join("og-project.json"),
            format!("{{\"engine\":\"{version}\"}}\n"),
        )
        .unwrap();
        std::fs::write(
            dir.join("project.ts"),
            "import { defineProject } from \"@origingame/engine/author\";\nexport default defineProject({ name: \"PrepTest\", id: \"prep-test\", entry: \"src/main.ts\" });\n",
        )
        .unwrap();
        std::fs::write(
            dir.join("src/main.ts"),
            "const bad: number = \"not-a-number\";\nexport default bad;\n",
        )
        .unwrap();

        let p = Project::open(&dir).expect("temp project opens");
        let ctx = ProjectCtx::from_env(Some(&dir), false, None, true).expect("ctx");
        let mut events = Vec::new();
        // Without check (and with no assets/), prepare_web_ctx succeeds.
        prepare_web_ctx(&p, &pkg_dir, false, false, &ctx, &mut events, "og build")
            .expect("prepare_web_ctx without check succeeds");
        // With check = true (as `og build --publish` and `og run --device` require),
        // prepare_web_ctx rejects the broken TypeScript file with the caller's label.
        let err = prepare_web_ctx(
            &p,
            &pkg_dir,
            true,
            true,
            &ctx,
            &mut events,
            "og run --device",
        )
        .expect_err("prepare_web_ctx with check=true must fail on type error");
        assert!(
            err.starts_with("og run --device: "),
            "expected label prefix, got: {err}"
        );

        let _ = std::fs::remove_dir_all(&dir);
    }
}
