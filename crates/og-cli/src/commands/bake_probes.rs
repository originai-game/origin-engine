//! `og bake probes [project] [--commands "action[:args];..."] [--settle S]
//! [--size WxH]`: renders the project's baked og.ReflectionProbe captures
//! on the native host and writes them under its cook cache
//! (`cooked/probes/<key>.ogb`, og-cook's `cook::probes`), where the
//! runtime loads them instead of drawing them on first use.
//!
//! The project runs headless (`og run`) with the given commands (to reach
//! the scene or station whose probes are to be baked; none: the start
//! scene); `--settle` seconds (default 0.5) after the last of them is done
//! the `bake_probes` dump reads back every probe the renderer captured that frame, and each becomes a
//! file. A probe already baked samples its file and is not captured
//! again: delete `cooked/probes/` to bake every probe anew. A bake is keyed
//! by the probe's position, box and face size and its room's content (the
//! meshes, materials, textures, terrain and lights in its box), so a probe
//! that moves, changes size or whose room changes draws its own capture
//! until it is baked again. Each bake's record (`cooked/probes/<key>.ogb`)
//! names the model assets in its room and, when the game's code built
//! part of it, the source's hash: `og doctor --project` reports the bakes
//! whose assets or code changed since.

use crate::action::subprocess::stamp_ok;
use crate::action::{Action, ActionOutput, PositionalArg, ProjectCtx, Scope};
use crate::output_error::OgCliError;
use crate::project::Project;
use og_core::reflect::source::schemars::{self, JsonSchema};
use serde::Deserialize;
use serde_json::Value;
use std::path::Path;

#[derive(Clone, Debug, Default, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct BakeProbesReq {
    /// Optional project directory.
    #[serde(default)]
    pub input: Option<String>,
    /// Probe commands to reach the target scene/station (`action[:args];...`).
    #[serde(default)]
    pub commands: Option<String>,
    /// Seconds the scene settles after the commands before its probes are captured (default 0.5).
    #[serde(default)]
    pub settle: Option<f64>,
    /// Capture viewport size `WxH` (default `640x360`).
    #[serde(default)]
    pub size: Option<String>,
}

pub struct BakeProbesAction;

impl Action for BakeProbesAction {
    type Req = BakeProbesReq;
    type Resp = Value;

    const NAME: &'static str = "bake.probes";
    const CLI_PATH: &'static str = "bake probes";
    const SUMMARY: &'static str = "Bake reflection probe captures";
    const SCOPE: Scope = Scope::Author;
    const POSITIONALS: &'static [PositionalArg] = &[PositionalArg {
        field: "input",
        required: false,
        variadic: false,
    }];
    const LAUNCHER_INPUT_INDEX: Option<usize> = Some(0);

    fn run(&self, ctx: &ProjectCtx, req: BakeProbesReq) -> Result<ActionOutput<Value>, OgCliError> {
        let project = match req.input.as_deref() {
            Some(p) => ctx.resolve_caller_path(p),
            None => ctx.root.clone().unwrap_or_else(|| ctx.caller_cwd.clone()),
        };
        let commands = req
            .commands
            .as_deref()
            .unwrap_or("")
            .trim_end_matches(';')
            .to_string();
        let settle = req.settle.unwrap_or(0.5);
        let size = req.size.as_deref().unwrap_or("640x360");
        let (n, mut human) = bake(&project, &commands, settle, size)
            .map_err(|e| OgCliError::new("CLI_BAKE_ERROR", e))?;
        let payload = serde_json::json!({
            "target": "probes",
            "count": n,
            "out": "cooked/probes",
        });
        human.push_str(&payload.to_string());
        human.push('\n');
        Ok(ActionOutput::new(stamp_ok(payload, true)).with_human(human))
    }
}

fn bake(
    project: &Path,
    commands: &str,
    settle: f64,
    size: &str,
) -> Result<(usize, String), String> {
    use std::fmt::Write as _;
    let p = Project::open(project)?;
    let out = std::env::temp_dir().join(format!("og-bake-probes-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&out);
    let script = format!(
        "{commands}{}wait:{settle};bake_probes:probes.json;wait:0.05;quit",
        if commands.is_empty() { "" } else { ";" },
    );
    let exe = crate::action::cli::og_executable();
    let status = std::process::Command::new(exe)
        .arg("run")
        .arg(&p.root)
        .env("OG_BAKE_PROBES", "1")
        .args(["--headless", "--size", size, "--out"])
        .arg(&out)
        .args(["--commands", &script])
        .stdout(std::process::Stdio::null())
        .status()
        .map_err(|e| e.to_string())?;
    if !status.success() {
        return Err(format!("the run failed ({status})"));
    }
    let path = out.join("probes.json");
    let text = std::fs::read_to_string(&path)
        .map_err(|e| format!("{}: {e} (did the commands end the run?)", path.display()))?;
    let _ = std::fs::remove_dir_all(&out);
    let dump: serde_json::Value = serde_json::from_str(&text).map_err(|e| e.to_string())?;
    let probes = dump["probes"].as_array().cloned().unwrap_or_default();
    let code = code_hash(&p.root);
    let bundle =
        og_cook::runtime::Bundle::open(&p.root.join("cooked")).map_err(|e| e.to_string())?;
    let mut human = String::new();
    for pr in &probes {
        let key = pr["key"].as_str().ok_or("a probe without a key")?;
        let three = |k: &str| -> [f32; 3] {
            std::array::from_fn(|i| pr[k][i].as_f64().unwrap_or(0.0) as f32)
        };
        let record = og_cook::cook::probes::ProbeRecord {
            position: three("position"),
            size: three("box"),
            room: pr["room"].as_str().unwrap_or("").to_string(),
            commands: commands.to_string(),
            assets: pr["assets"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(|a| a.as_str())
                .map(|a| (a.to_string(), bundle.output(a).map_or(0, |o| o.hash)))
                .collect(),
            code: pr["built"].as_bool().unwrap_or(false).then_some(code),
        };
        let face = pr["size"].as_u64().ok_or("a probe without a size")? as u32;
        let levels: Vec<Vec<f32>> = pr["levels"]
            .as_array()
            .ok_or("a probe without levels")?
            .iter()
            .map(|l| {
                l.as_array()
                    .map(|v| v.iter().map(|x| x.as_f64().unwrap_or(0.0) as f32).collect())
                    .unwrap_or_default()
            })
            .collect();
        let file = og_cook::cook::probes::write_probe(&p.root, key, face, &levels, &record)
            .map_err(|e| e.to_string())?;
        let _ = writeln!(human, "  {key} ({face}²) -> {}", file.display());
    }
    Ok((probes.len(), human))
}

/// The hash of the game's source (every file under `src/`, by path): a
/// bake whose room the code built part of is stale once it changes.
pub fn code_hash(root: &Path) -> u64 {
    fn walk(dir: &Path, out: &mut Vec<std::path::PathBuf>) {
        let Ok(rd) = std::fs::read_dir(dir) else {
            return;
        };
        for e in rd.flatten() {
            let p = e.path();
            if p.is_dir() {
                walk(&p, out);
            } else {
                out.push(p);
            }
        }
    }
    let src = root.join("src");
    let mut files = Vec::new();
    walk(&src, &mut files);
    files.sort();
    let mut h = og_core::hash::StableHasher::new();
    for f in files {
        h.write_str(&f.strip_prefix(&src).unwrap_or(&f).to_string_lossy());
        h.write(&std::fs::read(&f).unwrap_or_default());
    }
    h.finish()
}
