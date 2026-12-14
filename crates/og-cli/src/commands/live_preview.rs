//! Keep the native host and stage bundle, replacing the isolated world only
//! after both the selected dependency closure and its parameters validate.
use crate::{project, relay};
use og_cook::runtime::Bundle;
use serde_json::{Value, json};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

mod studio;
pub use studio::PreviewLiveAction;

pub(super) struct Host<'a> {
    pub root: &'a Path,
    pub package: &'a Path,
    pub scratch: &'a Path,
}

pub(super) fn prepare(p: &project::Project, scratch: &Path, dim: &str) -> Result<(), String> {
    let _ = std::fs::remove_dir_all(scratch);
    std::fs::create_dir_all(scratch).map_err(|e| format!("{}: {e}", scratch.display()))?;
    // Isolate boot scene, seed and look while loading assets from the real project.
    std::fs::write(
        scratch.join("og-project.json"),
        json!({"engine":p.engine}).to_string(),
    )
    .map_err(|e| e.to_string())?;
    std::fs::write(scratch.join("entry.ts"), "export {};\n").map_err(|e| e.to_string())?;
    std::fs::write(scratch.join("project.ts"), format!(
        "import {{ defineProject }} from '@origingame/engine/author';\nexport default defineProject({{name:'Preview',id:'preview',entry:'entry.ts',create:{{form:'{dim}'}}}});\n"
    )).map_err(|e| e.to_string())
}

pub(super) fn content_hash(cooked: &Bundle, report: &og_cook::cook::Report) -> String {
    // A partial cook retains unrelated outputs in the project manifest.
    let selected: std::collections::BTreeSet<_> = report
        .assets
        .iter()
        .flat_map(|asset| asset.outputs.iter().map(|output| &output.id))
        .collect();
    let hash = og_core::hash::hash_words(
        cooked
            .manifest()
            .outputs()
            .filter(|o| selected.contains(&o.id))
            .flat_map(|o| [og_core::hash::hash_bytes(o.id.as_bytes()), o.hash]),
    );
    format!("{hash:016x}")
}

pub(super) fn size(text: Option<&str>) -> Result<(u32, u32), String> {
    let v = text.unwrap_or("960x540");
    v.split_once('x')
        .and_then(|(w, h)| Some((w.parse().ok()?, h.parse().ok()?)))
        .filter(|&(w, h): &(u32, u32)| w >= 16 && h >= 16)
        .ok_or_else(|| format!("--size {v}: <width>x<height>"))
}

pub(super) fn indices(text: &str, flag: &str, limit: usize) -> Result<Vec<u32>, String> {
    let invalid = || format!("{flag}: expected up to {limit} increasing indices, e.g. 1,3-5");
    let mut result = Vec::new();
    for part in text.split(',') {
        let (a, b) = part.split_once('-').unwrap_or((part, part));
        let start = a.parse::<u32>().map_err(|_| invalid())?;
        let end = b.parse::<u32>().map_err(|_| invalid())?;
        if start > end
            || result.last().is_some_and(|&last| last >= start)
            || (end - start) as usize >= limit - result.len()
        {
            return Err(invalid());
        }
        result.extend(start..=end);
    }
    Ok(result)
}

pub(super) struct Sources {
    files: Vec<(PathBuf, SystemTime)>,
    params: Option<PathBuf>,
    modified: Option<SystemTime>,
    out: PathBuf,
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

pub(super) fn sources(root: &Path, params: Option<&Path>, out: &Path) -> Result<Sources, String> {
    let out = out
        .canonicalize()
        .map_err(|e| format!("{}: {e}", out.display()))?;
    let params = params.map(|path| path.canonicalize().unwrap_or_else(|_| path.to_owned()));
    let files = og_cook::cook::source_project::files(root)
        .map_err(|e| e.to_string())?
        .into_iter()
        .filter(|p| {
            Some(p) != params.as_ref()
                && !p.starts_with(root.join("src"))
                && !p.starts_with(root.join("server"))
                && !is_capture(p, &out)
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
        modified: params
            .as_ref()
            .and_then(|p| p.metadata().ok()?.modified().ok()),
        params,
        out,
    })
}

// --out can be the project root. Ignore only live-<pid>-<revision>/<tick>.png.
fn is_capture(path: &Path, out: &Path) -> bool {
    let Some(dir) = path.parent().filter(|dir| dir.parent() == Some(out)) else {
        return false;
    };
    dir.file_name()
        .and_then(|n| n.to_str())
        .and_then(|n| n.strip_prefix("live-"))
        .and_then(|n| n.split_once('-'))
        .is_some_and(|(pid, rev)| pid.parse::<u32>().is_ok() && rev.parse::<u64>().is_ok())
        && path.extension().is_some_and(|e| e == "png")
        && path
            .file_stem()
            .is_some_and(|n| n.to_string_lossy().parse::<u32>().is_ok())
}

pub(super) fn run(
    stage: Host<'_>,
    bundle: &Path,
    port: u16,
    mut seen: Sources,
    initial: Value,
    mut rebuild: impl FnMut(bool) -> Result<Value, String>,
) -> Result<(), String> {
    let root = stage.root;
    let mut host = project::bun(stage.package, "src/node/live-preview.ts")
        .arg("--entry")
        .arg(bundle)
        .arg("--root")
        .arg(root)
        .arg("--project")
        .arg(stage.scratch)
        .arg("--out")
        .arg(stage.scratch)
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
            let now = match sources(root, seen.params.as_deref(), &seen.out) {
                Ok(files) => files,
                Err(error) => {
                    eprintln!("og preview: {error}");
                    continue;
                }
            };
            let recook = now.files != seen.files;
            if !recook && now.modified == seen.modified {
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

#[test]
fn edits_and_capture_outputs_do_not_invalidate_cooked_assets() {
    let root = std::env::temp_dir().join(format!("og-live-test-{}", std::process::id()));
    std::fs::create_dir_all(root.join("live-12-3")).unwrap();
    let root = root.canonicalize().unwrap();
    let params = root.join("params.json");
    let scan = || sources(&root, Some(&params), &root).unwrap();
    let before = scan();
    std::fs::write(&params, "{}").unwrap();
    std::fs::write(root.join("live-12-3/8.png"), []).unwrap();
    let edited = scan();
    assert_ne!(before.modified, edited.modified);
    assert_eq!(before.files, edited.files);
    std::fs::write(root.join("live-12-3/stone.png"), []).unwrap();
    assert_ne!(edited.files, scan().files);
    std::fs::remove_dir_all(root).unwrap();
}
