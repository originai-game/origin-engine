//! `og run [project|entry] [--headless] [--commands "t:action[:args];..." | --commands-file <f>] [--seed S]
//! [--port P] [--ticks N] [--out DIR] [--size WxH] [--setup action[:arg]]...
//! [--audio null|device|<out.wav>] [--content <dir>] [--platform-store <file.json>] [--platform-fake <file.json>] [--clock <UTC ms>] [--locale <tag>] [--trace <out.json>] [--perf <dir> [--budget <line>=<ms>]...] [--gpu-serial] [--profile <out.cpuprofile|out.md>] [--capture-only] [--forks N] [--restart-at S [--restart-keep Type.field,...]] [--json] [--no-check]`
//!
//! Cooks the project, type-checks it (crate::check: a type error stops the
//! run before anything is bundled, its diagnostics printed, or with
//! `--json` as the `check` event on the run's stream; `--no-check` skips
//! it), bundles its entry for the native host and runs it with
//! `packages/engine/src/node/run.ts` under bun on the napi addon: the probe is
//! mounted, `--commands` are scheduled through og-probe, outputs
//! (`screenshot`, `dump_*`) are written under `--out` (default
//! `<project>/og-out`) at the probe's `Output::file_name()`, and `--port`
//! serves the probe at `ws://127.0.0.1:<port>/probe` (`og probe`). `--audio
//! out.wav` renders the run's audio with a capture mixer into a 16-bit WAV
//! (relative to the current directory; its SHA-256 is in `--json`'s summary,
//! the same for two runs of the same script). og.platform's calls are
//! answered from a local store, in memory unless `--platform-store
//! file.json` keeps it in a file, and its purchases, ads, achievements,
//! identity and share calls are faked, each succeeding unless
//! `--platform-fake file.json` (a LocalFake) scripts it; `og.platform.now` reads the system clock,
//! or with `--clock <UTC ms>` a clock that starts there and moves with the
//! ticks (reproducible, as playtests run). `--trace out.json` writes the
//! run in the Chrome trace format (`trace.rs`): the cook, each tick with its
//! systems, each frame with its render passes, each load; with
//! `--gpu-serial` every render-graph pass waits for the one before it, so a
//! pass's time alone on the GPU is its cost in isolation (the frame is
//! slower: a feature's cost in the real frame is `og cost`'s; never in a
//! publish build, whose engine has no such switch). `--profile
//! out.cpuprofile` samples the game's TypeScript (and the engine's package
//! under it) while it runs, bun's CPU profiler: a `.cpuprofile` opens in
//! Chrome's and VS Code's profile views, a path ending `.md` is the same
//! profile as tables to read (hot functions by self time, the call tree);
//! time inside the engine shows on the binding that called it. `--room
//! ws://127.0.0.1:P/<room>` joins that room through `og relay` (og.platform's
//! rooms, og.net's lockstep; a run in a room keeps going until `quit` or
//! --ticks, waiting for the other players). `--locale ja` is the locale og.i18n is
//! asked for (default: none, the base table). `--content <dir>` is the
//! content base og.load.data reads catalogs from;
//! without it a data load fails `unavailable`. Native runs
//! are always headless: `--headless` is accepted, and without it the run is
//! paced by the wall clock instead of as fast as it can go.
//! With `ORIGIN_FRAMES_SOCKET` set (Origin Runner sets it when Origin
//! Desktop draws the game), the run also shows its frames in that window
//! through shared GPU memory and renders at the size it asks for
//! (og-render's `shared_frames`); `og dev` does the same.
//!
//! `og run --device chrome|safari|android[:serial]|iphone[:udid] [project]
//! [--seconds N] [--port P] [--out DIR] [--size WxH] [--headed]
//! [--chrome <path>] [--cert <pem> --key <pem>] [--host <ip>] [--json]`
//! plays the publish build in a real browser instead and reports its first
//! frame and frame times (`device.rs`).

use crate::action::subprocess::run_bun_action;
use crate::action::{Action, ActionOutput, PositionalArg, ProjectCtx, Scope};
use crate::output_error::OgCliError;
use crate::project::{self, Project};
use og_core::reflect::source::schemars::{self, JsonSchema};
use serde::Deserialize;
use serde_json::{Value, json};
use std::path::Path;

const USAGE: &str = "usage: og run [project|entry] [--headless] [--commands \"t:action[:args];...\" | --commands-file <f>] [--seed S] [--port P] [--ticks N] [--out DIR] [--size WxH] [--setup action[:arg]]... [--audio null|device|<out.wav>] [--content <dir>] [--platform-store <file.json>] [--platform-fake <file.json>] [--server <url>] [--player <id>] [--clock <UTC ms>] [--locale <tag>] [--trace <out.json>] [--perf <dir> [--budget <line>=<ms>]...] [--gpu-serial] [--profile <out.cpuprofile|out.md>] [--room ws://127.0.0.1:P/<room>|wss://<host>/<room>] [--shared ws://127.0.0.1:P/|wss://<host>/|https://<host>:P/ [--shared-token-file <f>] [--shared-cert-hash <hex>]] [--capture-only] [--forks N] [--restart-at S [--restart-keep Type.field,...]] [--json] [--no-check]\n       og run --device chrome|safari|android[:serial]|iphone[:udid] [project] [--seconds N] [--port P] [--out DIR] [--size WxH] [--headed] [--chrome <path>] [--cert <pem> --key <pem>] [--host <ip>] [--json]";

#[derive(Clone, Debug, Default, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct RunReq {
    /// Optional project directory or entry file.
    #[serde(default)]
    pub input: Option<String>,
    /// Run as fast as possible without wall-clock pacing.
    #[serde(default)]
    pub headless: bool,
    /// Inline probe command script (`t:action[:args];...`).
    #[serde(default)]
    pub commands: Option<String>,
    /// File containing probe commands.
    #[serde(default)]
    pub commands_file: Option<String>,
    /// Deterministic RNG seed.
    #[serde(default)]
    pub seed: Option<i64>,
    /// Loopback probe WebSocket port.
    #[serde(default)]
    pub port: Option<u16>,
    /// Maximum ticks to simulate.
    #[serde(default)]
    pub ticks: Option<u64>,
    /// Output directory (default `<project>/og-out`).
    #[serde(default)]
    pub out: Option<String>,
    /// Frame size `WxH`.
    #[serde(default)]
    pub size: Option<String>,
    /// Repeatable setup actions (`action[:arg]`).
    #[serde(default)]
    pub setup: Vec<String>,
    /// Audio backend: `"null"`, `"device"`, or WAV output path.
    #[serde(default)]
    pub audio: Option<String>,
    /// Content catalog directory.
    #[serde(default)]
    pub content: Option<String>,
    /// Local platform store JSON file.
    #[serde(default)]
    pub platform_store: Option<String>,
    /// Scripted platform fake JSON file.
    #[serde(default)]
    pub platform_fake: Option<String>,
    /// Server URL.
    #[serde(default)]
    pub server: Option<String>,
    /// Player ID.
    #[serde(default)]
    pub player: Option<String>,
    /// Deterministic starting UTC clock in milliseconds.
    #[serde(default)]
    pub clock: Option<i64>,
    /// Initial locale tag.
    #[serde(default)]
    pub locale: Option<String>,
    /// Write Chrome trace JSON to this path.
    #[serde(default)]
    pub trace: Option<String>,
    /// Write `perf.json` and `perf.txt` into this directory.
    #[serde(default)]
    pub perf: Option<String>,
    /// Repeatable perf budget overrides (`<line>=<ms>`).
    #[serde(default)]
    pub budget: Vec<String>,
    /// Serialize every render-graph pass on the GPU.
    #[serde(default)]
    pub gpu_serial: bool,
    /// Write CPU profile (`.cpuprofile` or `.md`) to this path.
    #[serde(default)]
    pub profile: Option<String>,
    /// Multiplayer relay room WebSocket URL.
    #[serde(default)]
    pub room: Option<String>,
    /// Shared world-server URL.
    #[serde(default)]
    pub shared: Option<String>,
    /// Auth token file for `--shared`.
    #[serde(default)]
    pub shared_token_file: Option<String>,
    /// Self-signed certificate hash for `--shared`.
    #[serde(default)]
    pub shared_cert_hash: Option<String>,
    /// Skip rendering passes.
    #[serde(default)]
    pub no_render: bool,
    /// Render only capture frames.
    #[serde(default)]
    pub capture_only: bool,
    /// Number of deterministic fork processes.
    #[serde(default)]
    pub forks: Option<u32>,
    /// Restart simulation at this time in seconds.
    #[serde(default)]
    pub restart_at: Option<f64>,
    /// Component fields preserved across `--restart-at`.
    #[serde(default)]
    pub restart_keep: Vec<String>,
    /// Skip type checking before bundling.
    #[serde(default)]
    pub no_check: bool,
    /// Fail if any frame check is unchecked.
    #[serde(default)]
    pub require_checked: bool,
    /// Run publish build in a real browser (`chrome|safari|android[:serial]|iphone[:udid]`).
    #[serde(default)]
    pub device: Option<String>,
    /// Duration in seconds for `--device`.
    #[serde(default)]
    pub seconds: Option<f64>,
    /// Launch visible browser window for `--device`.
    #[serde(default)]
    pub headed: bool,
    /// Chrome executable path for `--device`.
    #[serde(default)]
    pub chrome: Option<String>,
    /// TLS certificate PEM for `--device`.
    #[serde(default)]
    pub cert: Option<String>,
    /// TLS key PEM for `--device`.
    #[serde(default)]
    pub key: Option<String>,
    /// Host IP for `--device`.
    #[serde(default)]
    pub host: Option<String>,
}

pub struct RunAction;

impl Action for RunAction {
    type Req = RunReq;
    type Resp = Value;

    const NAME: &'static str = "run";
    const CLI_PATH: &'static str = "run";
    const SUMMARY: &'static str = "Cook, check and run a game with its probe";
    const SCOPE: Scope = Scope::Author;
    const POSITIONALS: &'static [PositionalArg] = &[PositionalArg {
        field: "input",
        required: false,
        variadic: false,
    }];
    const LAUNCHER_INPUT_INDEX: Option<usize> = Some(0);

    fn run(&self, ctx: &ProjectCtx, req: RunReq) -> Result<ActionOutput<Value>, OgCliError> {
        let invalid = |msg: String| OgCliError::new("CLI_INVALID_ARGS", msg);
        let emit_json = ctx.json || ctx.fields.is_some() || !ctx.stream_to_stdout;

        let mut forward: Vec<String> = Vec::new();
        let mut device_forward: Vec<String> = Vec::new();
        let mut native_flags: Vec<&'static str> = Vec::new();

        if emit_json {
            forward.push("--json".into());
            device_forward.push("--json".into());
        }
        if req.require_checked {
            forward.push("--require-checked".into());
            device_forward.push("--require-checked".into());
        }
        if let Some(size) = &req.size {
            forward.extend(["--size".into(), size.clone()]);
            device_forward.extend(["--size".into(), size.clone()]);
        }

        // Device-only options
        if req.headed {
            device_forward.push("--headed".into());
        }
        if let Some(secs) = req.seconds {
            device_forward.extend(["--seconds".into(), secs.to_string()]);
        }
        if let Some(host) = &req.host {
            device_forward.extend(["--host".into(), host.clone()]);
        }
        if let Some(chrome) = &req.chrome {
            let p = ctx.resolve_caller_path(chrome);
            device_forward.extend(["--chrome".into(), p.display().to_string()]);
        }
        if let Some(cert) = &req.cert {
            let p = ctx.resolve_caller_path(cert);
            device_forward.extend(["--cert".into(), p.display().to_string()]);
        }
        if let Some(key) = &req.key {
            let p = ctx.resolve_caller_path(key);
            device_forward.extend(["--key".into(), p.display().to_string()]);
        }

        // Native-only options
        if req.headless {
            native_flags.push("--headless");
        }
        if req.no_check {
            native_flags.push("--no-check");
        }
        if req.gpu_serial {
            native_flags.push("--gpu-serial");
        }
        if req.no_render {
            forward.push("--no-render".into());
            native_flags.push("--no-render");
        }
        if req.capture_only {
            forward.push("--capture-only".into());
            native_flags.push("--capture-only");
        }
        if let Some(v) = &req.commands {
            forward.extend(["--commands".into(), v.clone()]);
            native_flags.push("--commands");
        }
        if let Some(v) = &req.commands_file {
            let path = ctx.resolve_caller_path(v);
            std::fs::read_to_string(&path)
                .map_err(|e| invalid(format!("--commands-file {v}: {e}")))?;
            forward.extend(["--commands-file".into(), path.display().to_string()]);
            native_flags.push("--commands-file");
        }
        if let Some(v) = req.seed {
            forward.extend(["--seed".into(), v.to_string()]);
            native_flags.push("--seed");
        }
        if let Some(v) = req.ticks {
            forward.extend(["--ticks".into(), v.to_string()]);
            native_flags.push("--ticks");
        }
        for s in &req.setup {
            forward.extend(["--setup".into(), s.clone()]);
            native_flags.push("--setup");
        }
        if let Some(v) = &req.audio {
            let resolved = match v.as_str() {
                "null" | "device" => v.clone(),
                path => ctx.resolve_caller_path(path).display().to_string(),
            };
            forward.extend(["--audio".into(), resolved]);
            native_flags.push("--audio");
        }
        for (flag, val) in [
            ("--content", &req.content),
            ("--platform-store", &req.platform_store),
            ("--platform-fake", &req.platform_fake),
            ("--shared-token-file", &req.shared_token_file),
        ] {
            if let Some(v) = val {
                let p = ctx.resolve_caller_path(v);
                forward.extend([flag.into(), p.display().to_string()]);
                native_flags.push(flag);
            }
        }
        for (flag, val) in [
            ("--server", &req.server),
            ("--player", &req.player),
            ("--locale", &req.locale),
            ("--room", &req.room),
            ("--shared", &req.shared),
            ("--shared-cert-hash", &req.shared_cert_hash),
        ] {
            if let Some(v) = val {
                forward.extend([flag.into(), v.clone()]);
                native_flags.push(flag);
            }
        }
        if let Some(v) = req.clock {
            forward.extend(["--clock".into(), v.to_string()]);
            native_flags.push("--clock");
        }
        if let Some(v) = req.forks {
            forward.extend(["--forks".into(), v.to_string()]);
            native_flags.push("--forks");
        }
        if let Some(v) = req.restart_at {
            forward.extend(["--restart-at".into(), v.to_string()]);
            native_flags.push("--restart-at");
        }
        for k in &req.restart_keep {
            forward.extend(["--restart-keep".into(), k.clone()]);
            native_flags.push("--restart-keep");
        }
        let trace = req.trace.as_deref().map(|v| {
            native_flags.push("--trace");
            ctx.resolve_caller_path(v)
        });
        let perf = req.perf.as_deref().map(|v| {
            native_flags.push("--perf");
            ctx.resolve_caller_path(v)
        });
        let mut budgets: Vec<(String, f64)> = Vec::new();
        for v in &req.budget {
            let parsed = v
                .rsplit_once('=')
                .and_then(|(line, ms)| Some((line.to_string(), ms.parse::<f64>().ok()?)));
            let Some(b) = parsed.filter(|(_, ms)| ms.is_finite() && *ms >= 0.0) else {
                return Err(invalid(format!(
                    "--budget takes <line>=<ms>, such as \"gpu frame=16.6\". {USAGE}"
                )));
            };
            budgets.push(b);
            native_flags.push("--budget");
        }
        let profile = match req.profile.as_deref() {
            Some(v) => {
                let path = ctx.resolve_caller_path(v);
                if path.file_name().is_none() {
                    return Err(invalid(format!("--profile {v}: not a file's path. {USAGE}")));
                }
                native_flags.push("--profile");
                Some(path)
            }
            None => None,
        };

        let project_path = match req.input.as_deref() {
            Some(p) => ctx.resolve_caller_path(p),
            None => ctx
                .root
                .clone()
                .unwrap_or_else(|| ctx.caller_cwd.clone()),
        };
        let out_path = req.out.as_deref().map(|o| ctx.resolve_caller_path(o));

        if let Some(target) = &req.device {
            if let Some(f) = native_flags.first() {
                return Err(invalid(format!(
                    "{f} is a native run's option; og run --device takes --seconds, --port, --out, --size, --headed, --chrome, --cert, --key, --host, --json and --require-checked"
                )));
            }
            let d = crate::device::DeviceArgs {
                target: target.clone(),
                forward: device_forward,
            };
            return crate::device::run_typed(&project_path, out_path, req.port, &d, ctx);
        }
        if let Some(f) = device_forward.iter().find(|f| {
            f.starts_with("--")
                && !matches!(f.as_str(), "--json" | "--size" | "--require-checked")
        }) {
            return Err(invalid(format!("{f} goes with --device. {USAGE}")));
        }

        let p = Project::open(&project_path)
            .map_err(|e| OgCliError::new("CLI_PROJECT_ERROR", e))?;
        let package = project::engine_package(Some(&p.root))
            .ok_or_else(|| OgCliError::new("CLI_NO_ENGINE", project::NO_ENGINE))?;
        if let Some(n) = project::pin_notice(&p, &package) {
            eprintln!("og run: {n}");
        }
        let mut events = Vec::new();
        let bundle =
            prepare_traced_ctx(&p, &package, !req.no_check, ctx, &mut events, trace.as_deref())
                .map_err(|e| OgCliError::new("CLI_BUILD_ERROR", e))?;
        let mut cmd = match &profile {
            Some(prof) => profiled(&package, prof),
            None => project::bun(&package, "src/node/run.ts"),
        };
        cmd.arg("--entry").arg(&bundle).args(&forward);
        if p.manifest {
            cmd.arg("--root").arg(&p.root);
        }
        cmd.arg("--out")
            .arg(out_path.unwrap_or_else(|| p.root.join("og-out")));
        if let Some(port) = req.port {
            cmd.arg("--port").arg(port.to_string());
        }
        if !req.headless {
            cmd.arg("--realtime");
        }
        if let Some(trace_path) = &trace {
            cmd.arg("--trace").arg(trace_path).arg("--trace-append");
        }
        if let Some(perf_path) = &perf {
            let mut map = serde_json::Map::new();
            for (line, ms) in p.budgets.iter().chain(&budgets) {
                map.insert(line.clone(), serde_json::json!(ms));
            }
            cmd.arg("--perf")
                .arg(perf_path)
                .arg("--budgets")
                .arg(serde_json::Value::Object(map).to_string());
        }
        if req.gpu_serial {
            cmd.env("OG_GPU_SERIAL", "1");
        }

        if !emit_json {
            let code = supervise_code(cmd, req.port.is_some());
            if let Some(prof) = &profile {
                profile_markdown(&package, prof)
                    .map_err(|e| OgCliError::new("CLI_COMMAND_FAILED", e))?;
            }
            return Ok(ActionOutput::new(json!({ "ok": code == 0 }))
                .with_human("")
                .with_exit_code(code));
        }

        cmd.env("OG_RUN_PARENT", std::process::id().to_string());
        tie_to_parent(&mut cmd);
        let mut result = run_bun_action(&mut cmd, ctx, &["/outputs", "/screenshots"])?;
        if let Some(prof) = &profile {
            profile_markdown(&package, prof)
                .map_err(|e| OgCliError::new("CLI_COMMAND_FAILED", e))?;
        }
        if !events.is_empty() {
            events.extend(result.events);
            result.events = events;
        }
        Ok(result)
    }
}

/// [`prepare`], routing type-check events through `ctx` (zero direct stdout in MCP/Code Mode).
pub fn prepare_with_ctx(
    p: &Project,
    package: &Path,
    check: bool,
    ctx: &ProjectCtx,
    events: &mut Vec<Value>,
) -> Result<project::NativeBundle, String> {
    prepare_traced_ctx(p, package, check, ctx, events, None)
}

/// [`prepare_traced`], routing type-check events through `ctx`.
pub fn prepare_traced_ctx(
    p: &Project,
    package: &Path,
    check: bool,
    ctx: &ProjectCtx,
    events: &mut Vec<Value>,
    trace: Option<&Path>,
) -> Result<project::NativeBundle, String> {
    let origin = crate::trace::epoch_ms();
    if check {
        crate::check::require_with_ctx(p, package, ctx, events)?;
    }
    let bundle = project::bundle_native(p, package)?;
    let mut cook_spans = Vec::new();
    if p.has_assets() {
        let code = og_cook::cook::CodeGraph::read(&project::graph_of(&bundle), &p.root)?;
        let report = crate::cook::cook_with(&p.root, 0, false, false, true, code)?;
        cook_spans = crate::trace::cook_events(&report, origin, origin);
        let cooked = report
            .assets
            .iter()
            .flat_map(|a| a.outputs.iter())
            .filter(|o| o.cooked)
            .count();
        if cooked > 0 {
            eprintln!("{}", crate::cook::summary(&report));
        }
    }
    if let Some(path) = trace {
        crate::trace::write_prelude(path, cook_spans, origin)?;
    }
    Ok(bundle)
}

/// Type-check when `check` (the diagnostics printed, as the `check` event
/// with `json`), bundle, and cook (when the project has assets) with the
/// bundle's import graph; the bundle's path.
pub fn prepare(
    p: &Project,
    package: &Path,
    check: bool,
    json: bool,
) -> Result<project::NativeBundle, String> {
    prepare_traced(p, package, check, json, None)
}

/// [`prepare`], and with `trace` the trace's first part written there: its
/// origin (now) and the cook's spans (`trace.rs`).
pub fn prepare_traced(
    p: &Project,
    package: &Path,
    check: bool,
    json: bool,
    trace: Option<&Path>,
) -> Result<project::NativeBundle, String> {
    let origin = crate::trace::epoch_ms();
    if check {
        crate::check::require(p, package, json)?;
    }
    // The bundle first: its import graph is the cook's input (what the
    // code reaches decides the built-in UI and string tables it carries).
    let bundle = project::bundle_native(p, package)?;
    let mut cook_spans = Vec::new();
    if p.has_assets() {
        let code = og_cook::cook::CodeGraph::read(&project::graph_of(&bundle), &p.root)?;
        let report = crate::cook::cook_with(&p.root, 0, false, false, true, code)?;
        cook_spans = crate::trace::cook_events(&report, origin, origin);
        let cooked = report
            .assets
            .iter()
            .flat_map(|a| a.outputs.iter())
            .filter(|o| o.cooked)
            .count();
        if cooked > 0 {
            eprintln!("{}", crate::cook::summary(&report));
        }
    }
    if let Some(path) = trace {
        crate::trace::write_prelude(path, cook_spans, origin)?;
    }
    Ok(bundle)
}


/// Lines of the game process's stderr kept for the report when it dies.
const TAIL_LINES: usize = 40;

/// The run's bun command under bun's CPU profiler, the `.cpuprofile` JSON
/// written as the process exits: to `out`, or for an `out` ending `.md` to
/// [`profile_json`], which [`profile_markdown`] then renders.
fn profiled(package: &Path, out: &Path) -> std::process::Command {
    let json = profile_json(out).unwrap_or_else(|| out.to_path_buf());
    let mut c = std::process::Command::new("bun");
    c.env(project::ENGINE_BUILD, og_core::build_identity::engine());
    c.arg("--cpu-prof");
    let dir = json.parent().unwrap_or(Path::new("."));
    c.arg(format!("--cpu-prof-dir={}", dir.display()));
    c.arg(format!(
        "--cpu-prof-name={}",
        json.file_name().unwrap_or_default().to_string_lossy()
    ));
    c.arg(package.join("src/node/run.ts"));
    c
}

/// Where bun writes the JSON profile an `out.md` is rendered from (beside
/// it, hidden), or `None` when `out` is the JSON itself.
fn profile_json(out: &Path) -> Option<std::path::PathBuf> {
    out.extension().is_some_and(|e| e == "md").then(|| {
        let name = out.file_name().unwrap_or_default().to_string_lossy();
        out.with_file_name(format!(".{name}.cpuprofile"))
    })
}

/// Renders the profile of an `out.md` from bun's JSON (src/node/profile-md.ts):
/// its frames are mapped through the bundle's source map, so every sample
/// names the game's source, where bun's own markdown named the bundle for a
/// sample without a position.
fn profile_markdown(package: &Path, out: &Path) -> Result<(), String> {
    let Some(json) = profile_json(out) else {
        return Ok(());
    };
    if !json.exists() {
        return Err(format!("no CPU profile at {}", json.display()));
    }
    let status = project::bun(package, "src/node/profile-md.ts")
        .arg(&json)
        .arg(out)
        .status()
        .map_err(|e| format!("{} ({e})", project::NO_BUN))?;
    let _ = std::fs::remove_file(&json);
    if status.success() {
        Ok(())
    } else {
        Err(format!(
            "the CPU profile did not render to {}",
            out.display()
        ))
    }
}

/// Runs the game process, passing its output through, and when it dies with
/// a failure reports at once: its exit status (or signal), whether its probe
/// had started listening, and its last stderr lines. The exit code is the
/// process's (128 + the signal when it was killed by one).
fn supervise_code(mut cmd: std::process::Command, probing: bool) -> u8 {
    use std::io::{BufRead, BufReader, Write};
    use std::sync::{Arc, Mutex};
    cmd.stderr(std::process::Stdio::piped());
    cmd.env("OG_RUN_PARENT", std::process::id().to_string());
    tie_to_parent(&mut cmd);
    let mut child = match cmd.spawn() {
        Ok(c) => c,
        Err(e) => {
            eprintln!("og run: {} ({e})", project::NO_BUN);
            return 1;
        }
    };
    #[cfg(windows)]
    kill_with_parent(&child);
    let tail = Arc::new(Mutex::new(std::collections::VecDeque::<String>::new()));
    let reader = child.stderr.take().map(|stderr| {
        let tail = tail.clone();
        std::thread::spawn(move || {
            let mut err = std::io::stderr();
            for line in BufReader::new(stderr).lines().map_while(Result::ok) {
                let _ = writeln!(err, "{line}");
                let mut t = tail.lock().unwrap_or_else(|p| p.into_inner());
                if t.len() == TAIL_LINES {
                    t.pop_front();
                }
                t.push_back(line);
            }
        })
    });
    let status = match child.wait() {
        Ok(s) => s,
        Err(e) => {
            eprintln!("og run: lost the game process ({e})");
            return 1;
        }
    };
    if let Some(r) = reader {
        let _ = r.join();
    }
    if status.success() {
        return 0;
    }
    let tail = tail.lock().unwrap_or_else(|p| p.into_inner());
    let (how, code) = describe(&status);
    eprintln!(
        "og run: the game process {how}{}; its last {} stderr line(s):",
        if probing {
            " (its probe stops answering)"
        } else {
            ""
        },
        tail.len()
    );
    for line in tail
        .iter()
        .rev()
        .take(8)
        .collect::<Vec<_>>()
        .into_iter()
        .rev()
    {
        eprintln!("  | {line}");
    }
    code
}

/// The game process ends with `og run`, however `og run` ends (SIGTERM,
/// SIGINT, SIGKILL, its own parent killing it), so its probe never outlives
/// it on the port. Linux: the kernel sends the child SIGTERM when og dies.
/// Windows: [`kill_with_parent`]. macOS has neither; there the child
/// watches for being re-parented (OG_RUN_PARENT, src/node/run.ts).
fn tie_to_parent(cmd: &mut std::process::Command) {
    #[cfg(target_os = "linux")]
    {
        use std::os::unix::process::CommandExt;
        let parent = std::process::id() as libc::pid_t;
        // SAFETY: prctl and getppid are async-signal-safe and touch only the
        // child's own state between fork and exec.
        unsafe {
            cmd.pre_exec(move || {
                if libc::prctl(libc::PR_SET_PDEATHSIG, libc::SIGTERM) != 0 {
                    return Err(std::io::Error::last_os_error());
                }
                // og died before the call above: no signal will come.
                if libc::getppid() != parent {
                    libc::_exit(143);
                }
                Ok(())
            });
        }
    }
    #[cfg(not(target_os = "linux"))]
    let _ = cmd;
}

/// Puts the game process in a Job object that kills it when the job's last
/// handle closes: og never closes it, so the job ends with og.
#[cfg(windows)]
fn kill_with_parent(child: &std::process::Child) {
    use std::os::windows::io::AsRawHandle;
    use windows_sys::Win32::System::JobObjects::{
        AssignProcessToJobObject, CreateJobObjectW, JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE,
        JOBOBJECT_EXTENDED_LIMIT_INFORMATION, JobObjectExtendedLimitInformation,
        SetInformationJobObject,
    };
    // SAFETY: the job handle is checked before use and deliberately kept
    // open for og's lifetime; the limit struct is plain data, zero-valid.
    unsafe {
        let job = CreateJobObjectW(std::ptr::null(), std::ptr::null());
        if job.is_null() {
            eprintln!("og run: warning: no job object; the game may outlive og run");
            return;
        }
        let mut limits: JOBOBJECT_EXTENDED_LIMIT_INFORMATION = std::mem::zeroed();
        limits.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
        let set = SetInformationJobObject(
            job,
            JobObjectExtendedLimitInformation,
            (&raw const limits).cast(),
            std::mem::size_of::<JOBOBJECT_EXTENDED_LIMIT_INFORMATION>() as u32,
        );
        if set == 0 || AssignProcessToJobObject(job, child.as_raw_handle() as _) == 0 {
            eprintln!("og run: warning: no job object; the game may outlive og run");
        }
    }
}

/// How a process ended and the exit code `og run` reports for it.
fn describe(status: &std::process::ExitStatus) -> (String, u8) {
    if let Some(c) = status.code() {
        return (format!("exited with status {c}"), c.clamp(1, 255) as u8);
    }
    #[cfg(unix)]
    {
        use std::os::unix::process::ExitStatusExt;
        if let Some(sig) = status.signal() {
            return (
                format!("was killed by signal {sig}"),
                (128 + sig).clamp(1, 255) as u8,
            );
        }
    }
    ("ended without a status".into(), 1)
}
