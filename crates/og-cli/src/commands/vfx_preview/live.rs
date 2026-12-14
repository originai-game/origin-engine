//! Keep the native host and stage bundle, replacing the isolated world only
//! after both the selected dependency closure and its timeline validate.
use super::{Stage, project};
use crate::relay;
use serde_json::Value;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

pub(super) struct Sources {
    files: Vec<(PathBuf, SystemTime)>,
    params: Option<SystemTime>,
}

pub(super) fn params(path: &Path) -> Result<std::collections::BTreeMap<String, f32>, String> {
    let bytes = std::fs::read(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let params: std::collections::BTreeMap<String, f32> =
        serde_json::from_slice(&bytes).map_err(|e| format!("{}: {e}", path.display()))?;
    if params.values().any(|v| !v.is_finite()) {
        return Err("--params-file requires finite values".into());
    }
    Ok(params)
}

pub(super) fn sources(root: &Path, params: Option<&Path>) -> Result<Sources, String> {
    let files = og_cook::cook::source_project::files(root)
        .map_err(|e| e.to_string())?
        .into_iter()
        .filter(|p| {
            Some(p.as_path()) != params
                && !p.starts_with(root.join("src"))
                && !p.starts_with(root.join("server"))
        })
        .map(|p| {
            p.metadata()
                .and_then(|m| m.modified())
                .map(|t| (p, t))
                .map_err(|e| e.to_string())
        })
        .collect::<Result<_, _>>()?;
    Ok(Sources {
        files,
        params: params.and_then(|p| p.metadata().ok()?.modified().ok()),
    })
}

pub(super) fn run(
    stage: &Stage<'_>,
    bundle: &Path,
    port: u16,
    mut seen: Sources,
    initial: Value,
    params: Option<&Path>,
    mut rebuild: impl FnMut(bool) -> Result<Value, String>,
) -> Result<(), String> {
    let root = &stage.project.root;
    let mut host = project::bun(stage.package, "src/node/live-preview.ts")
        .arg("--entry")
        .arg(bundle)
        .arg("--root")
        .arg(root)
        .arg("--project")
        .arg(&stage.scratch)
        .arg("--out")
        .arg(&stage.scratch)
        .arg("--port")
        .arg(port.to_string())
        .stdin(std::process::Stdio::piped())
        .spawn()
        .map_err(|e| e.to_string())?;
    let mut input = host.stdin.take().unwrap();
    relay::start(relay::Target::Process(host.id()));
    let result = (|| -> std::io::Result<_> {
        let mut current = initial;
        writeln!(input, "{current}")?;
        loop {
            if let Some(status) = host.try_wait()? {
                return Ok(status);
            }
            std::thread::sleep(Duration::from_millis(60));
            let now = match sources(root, params) {
                Ok(files) => files,
                Err(error) => {
                    eprintln!("og preview vfx: {error}");
                    continue;
                }
            };
            let recook = now.files != seen.files;
            if !recook && now.params == seen.params {
                continue;
            }
            seen = now;
            match rebuild(recook) {
                Ok(plan) if plan != current => {
                    writeln!(input, "{plan}")?;
                    current = plan;
                }
                Ok(_) => println!(
                    "{}",
                    serde_json::json!({"event":"unchanged", "contentHash":current["contentHash"]})
                ),
                Err(error) => println!(
                    "{}",
                    serde_json::json!({"event":"rejected", "error":error, "retained":current["contentHash"]})
                ),
            }
        }
    })();
    drop(input);
    relay::stop();
    let status = result.map_err(|e| e.to_string())?;
    if !status.success() {
        return Err(format!("preview host: {status}"));
    }
    Ok(())
}
