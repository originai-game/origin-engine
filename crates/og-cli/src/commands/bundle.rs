//! `og build [project] [--publish] [--out DIR] [--assets URL] [--content URL] [--modules cdn|local] [--json] [--no-check]`: cook,
//! type-check (crate::check; a type error builds nothing, and a publish
//! build is always checked: `--publish` refuses `--no-check`), then export
//! the game into `<project>/dist` (or `publish.out` of project.ts): the
//! player shell (`index.html`, `play.js`), the engine Worker bundle
//! `game.js`, the web host (`origin-engine.js`, `origin-engine_bg.wasm`),
//! the Basis transcoder, `cooked/`, the icons, `og-build.json`, `_headers`
//! and, with the project's isolation, `origingame.runtime.json`.
//! `--publish` takes the `publish` build of the web host, whose probe keeps
//! only the player-facing members (hello, tick, state, pick, entity, input,
//! capture), minifies, and adds the PWA (`manifest.webmanifest`, `sw.js`).
//! project.ts's `publish` block is checked here (`publish.rs`) and handed
//! over as JSON; `packages/engine/src/node/web-build.ts` writes the files
//! and prints the size table. Layout and contract: docs/web-export.md.

use crate::project::{self, Project};
use std::io::Write;
use std::path::Path;
use std::process::ExitCode;

const USAGE: &str = "usage: og build [project] [--publish] [--out DIR] [--assets URL] [--content URL] [--modules cdn|local] [--json] [--no-check]";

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

pub fn run(args: &[&str]) -> ExitCode {
    build_trace("cli-start");
    let mut project = ".".to_string();
    let mut publish = false;
    let mut json = false;
    let mut check = true;
    let mut out = None;
    let mut assets = None;
    let mut content = None;
    let mut modules = None;
    let mut i = 0;
    while i < args.len() {
        match args[i] {
            "--publish" => publish = true,
            "--json" => json = true,
            "--no-check" => check = false,
            "--out" => {
                let Some(o) = args.get(i + 1) else {
                    eprintln!("og build: --out takes a directory. {USAGE}");
                    return ExitCode::from(2);
                };
                out = Some(o.to_string());
                i += 1;
            }
            // The asset base, over project.ts's `publish { assets }`: where
            // the platform serves this build's cooked/ (docs/web-export.md
            // §Asset base).
            // The content base, over project.ts's `publish { content }`:
            // where og.load.data reads catalogs.
            flag @ ("--assets" | "--content") => {
                let Some(a) = args.get(i + 1) else {
                    eprintln!("og build: {flag} takes a URL. {USAGE}");
                    return ExitCode::from(2);
                };
                match crate::publish::asset_base(a) {
                    Ok(a) if flag == "--assets" => assets = Some(a),
                    Ok(a) => content = Some(a),
                    Err(why) => {
                        eprintln!("og build: {flag} {why}");
                        return ExitCode::from(2);
                    }
                }
                i += 1;
            }
            // Where a publish build's split engine modules come from
            // (docs/web-export.md §Modules): the CDN (the default) or a copy
            // in the output, for an offline or self-hosted build.
            "--modules" => match args.get(i + 1) {
                Some(&m @ ("cdn" | "local")) => {
                    modules = Some(m);
                    i += 1;
                }
                _ => {
                    eprintln!("og build: --modules takes cdn or local. {USAGE}");
                    return ExitCode::from(2);
                }
            },
            a if a.starts_with('-') => {
                eprintln!("og build: unknown option `{a}`. {USAGE}");
                return ExitCode::from(2);
            }
            a => project = a.to_string(),
        }
        i += 1;
    }
    if publish && !check {
        eprintln!(
            "og build: --publish builds what players get and is always type-checked; drop --no-check"
        );
        return ExitCode::from(2);
    }
    let p = match Project::open(Path::new(&project)) {
        Ok(p) if p.manifest => p,
        Ok(p) => {
            eprintln!(
                "og build: {} is not a project (no og-project.json); og build makes a play page from a project",
                p.root.display()
            );
            return ExitCode::FAILURE;
        }
        Err(e) => {
            eprintln!("og build: {e}");
            return ExitCode::FAILURE;
        }
    };
    let mut settings = match crate::publish::settings(&p.root) {
        Ok(s) => s,
        Err(e) => {
            eprintln!("og build: {e}");
            return ExitCode::FAILURE;
        }
    };
    if let Some(a) = assets {
        settings["publish"]["assets"] = serde_json::json!(a);
    }
    if let Some(c) = content {
        settings["publish"]["content"] = serde_json::json!(c);
    }
    if let Some(m) = modules {
        settings["publish"]["modules"] = serde_json::json!(m);
    }
    let Some(package) = project::engine_package(Some(&p.root)) else {
        eprintln!("og build: {}", project::NO_ENGINE);
        return ExitCode::FAILURE;
    };
    if let Err(e) = prepare_web(&p, &package, publish, check, json, "og build") {
        eprintln!("{e}");
        return ExitCode::FAILURE;
    }
    let out = out.unwrap_or_else(|| p.root.join(&p.out).display().to_string());
    let mut cmd = web_build(&p, &package, &settings, Path::new(&out), publish);
    if json {
        cmd.arg("--json");
    }
    build_trace("export-spawn");
    match cmd.status() {
        Ok(s) => project::exit_of(s),
        Err(e) => {
            eprintln!("og build: {} ({e})", project::NO_BUN);
            ExitCode::FAILURE
        }
    }
}

/// Shared preparation for web exports (`og build`, `og run --device`):
/// engine pin notice, web cook (with `publish` overrides and code graph),
/// and type/content/style check when `check` is true.
pub(crate) fn prepare_web(
    p: &Project,
    package: &Path,
    publish: bool,
    check: bool,
    json: bool,
    label: &str,
) -> Result<(), String> {
    if let Some(n) = project::pin_notice(p, package) {
        eprintln!("{label}: {n}");
    }
    reject_preview_lightmaps(&p.root).map_err(|e| format!("{label}: {e}"))?;
    if p.has_assets() {
        build_trace("cook-start");
        let r = crate::cook::code_graph(&p.root)
            .and_then(|code| crate::cook::cook_with(&p.root, 0, true, publish, false, code))?;
        if !json {
            println!("{}", crate::cook::summary(&r));
        }
        build_trace("cook-complete");
    }
    if check {
        build_trace("check-start");
        crate::check::require(p, package, json).map_err(|e| format!("{label}: {e}"))?;
    }
    Ok(())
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
        // Without check (and with no assets/), prepare_web succeeds.
        prepare_web(&p, &pkg_dir, false, false, true, "og build")
            .expect("prepare_web without check succeeds");
        // With check = true (as `og build --publish` and `og run --device` require),
        // prepare_web rejects the broken TypeScript file with the caller's label.
        let err = prepare_web(&p, &pkg_dir, true, true, true, "og run --device")
            .expect_err("prepare_web with check=true must fail on type error");
        assert!(
            err.starts_with("og run --device: "),
            "expected label prefix, got: {err}"
        );

        let _ = std::fs::remove_dir_all(&dir);
    }
}
