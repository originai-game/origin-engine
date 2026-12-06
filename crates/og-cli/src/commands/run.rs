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

use crate::project::{self, Project};
use std::path::Path;
use std::process::ExitCode;

const USAGE: &str = "usage: og run [project|entry] [--headless] [--commands \"t:action[:args];...\" | --commands-file <f>] [--seed S] [--port P] [--ticks N] [--out DIR] [--size WxH] [--setup action[:arg]]... [--audio null|device|<out.wav>] [--content <dir>] [--platform-store <file.json>] [--platform-fake <file.json>] [--server <url>] [--player <id>] [--clock <UTC ms>] [--locale <tag>] [--trace <out.json>] [--perf <dir> [--budget <line>=<ms>]...] [--gpu-serial] [--profile <out.cpuprofile|out.md>] [--room ws://127.0.0.1:P/<room>|wss://<host>/<room>] [--shared ws://127.0.0.1:P/|wss://<host>/|https://<host>:P/ [--shared-token-file <f>] [--shared-cert-hash <hex>]] [--capture-only] [--forks N] [--restart-at S [--restart-keep Type.field,...]] [--json] [--no-check]\n       og run --device chrome|safari|android[:serial]|iphone[:udid] [project] [--seconds N] [--port P] [--out DIR] [--size WxH] [--headed] [--chrome <path>] [--cert <pem> --key <pem>] [--host <ip>] [--json]";

/// What `og run` was asked.
pub struct RunArgs {
    pub project: String,
    pub headless: bool,
    pub forward: Vec<String>,
    pub out: Option<String>,
    pub port: Option<String>,
    /// Type-check before bundling (not `--no-check`).
    pub check: bool,
    pub json: bool,
    /// `--device`: the browser target and device.ts's own options.
    pub device: Option<crate::device::DeviceArgs>,
    /// `--trace`: the Chrome trace's path (absolute).
    pub trace: Option<std::path::PathBuf>,
    /// `--profile`: the CPU profile's path (absolute).
    pub profile: Option<std::path::PathBuf>,
    /// `--gpu-serial`: every render-graph pass waits for the one before it.
    pub gpu_serial: bool,
    /// `--perf`: the directory perf.json and perf.txt go to (absolute).
    pub perf: Option<std::path::PathBuf>,
    /// `--budget <line>=<ms>`: over the project's `perf` budgets.
    pub budgets: Vec<(String, f64)>,
    /// Native-only options given (refused with `--device`).
    native: Vec<String>,
}

pub fn parse(args: &[&str]) -> Result<RunArgs, String> {
    let mut r = RunArgs {
        project: ".".into(),
        headless: false,
        forward: Vec::new(),
        out: None,
        port: None,
        check: true,
        json: false,
        device: None,
        trace: None,
        profile: None,
        gpu_serial: false,
        perf: None,
        budgets: Vec::new(),
        native: Vec::new(),
    };
    let mut device_forward = Vec::new();
    let mut i = 0;
    while i < args.len() {
        match args[i] {
            "--headless" => {
                r.headless = true;
                r.native.push(args[i].into());
            }
            "--json" => {
                r.json = true;
                r.forward.push(args[i].into());
                device_forward.push(args[i].to_string());
            }
            "--require-checked" => {
                r.forward.push(args[i].into());
                device_forward.push(args[i].into());
            }
            "--no-check" => {
                r.check = false;
                r.native.push(args[i].into());
            }
            "--gpu-serial" => {
                r.gpu_serial = true;
                r.native.push(args[i].into());
            }
            "--no-render" | "--capture-only" => {
                r.forward.push(args[i].into());
                r.native.push(args[i].into());
            }
            f @ "--headed" => device_forward.push(f.to_string()),
            flag @ ("--device" | "--seconds" | "--host" | "--chrome" | "--cert" | "--key") => {
                let Some(v) = args.get(i + 1) else {
                    return Err(format!("{flag} needs a value. {USAGE}"));
                };
                match flag {
                    "--device" => {
                        r.device = Some(crate::device::DeviceArgs {
                            target: v.to_string(),
                            forward: Vec::new(),
                        })
                    }
                    "--seconds" | "--host" => {
                        device_forward.extend([flag.to_string(), v.to_string()])
                    }
                    _ => device_forward.extend([
                        flag.to_string(),
                        std::path::absolute(v)
                            .map_err(|e| format!("{flag} {v}: {e}"))?
                            .display()
                            .to_string(),
                    ]),
                }
                i += 1;
            }
            flag @ ("--ticks"
            | "--seed"
            | "--setup"
            | "--commands"
            | "--commands-file"
            | "--size"
            | "--out"
            | "--port"
            | "--audio"
            | "--content"
            | "--platform-store"
            | "--platform-fake"
            | "--server"
            | "--player"
            | "--clock"
            | "--locale"
            | "--trace"
            | "--perf"
            | "--budget"
            | "--profile"
            | "--room"
            | "--forks"
            | "--restart-at"
            | "--restart-keep"
            | "--shared"
            | "--shared-token-file"
            | "--shared-cert-hash") => {
                let Some(v) = args.get(i + 1) else {
                    return Err(format!("{flag} needs a value. {USAGE}"));
                };
                match flag {
                    "--out" => r.out = Some(v.to_string()),
                    "--port" => r.port = Some(v.to_string()),
                    "--commands-file" => {
                        // Validate like replay record, but never put the script in argv.
                        std::fs::read_to_string(v)
                            .map_err(|e| format!("--commands-file {v}: {e}"))?;
                        let path = std::path::absolute(v)
                            .map_err(|e| format!("--commands-file {v}: {e}"))?;
                        r.forward.extend([flag.into(), path.display().to_string()]);
                        r.native.push(flag.into());
                    }
                    "--trace" => {
                        r.trace =
                            Some(std::path::absolute(v).map_err(|e| format!("--trace {v}: {e}"))?);
                        r.native.push(flag.into());
                    }
                    "--perf" => {
                        r.perf =
                            Some(std::path::absolute(v).map_err(|e| format!("--perf {v}: {e}"))?);
                        r.native.push(flag.into());
                    }
                    "--budget" => {
                        let parsed = v.rsplit_once('=').and_then(|(line, ms)| {
                            Some((line.to_string(), ms.parse::<f64>().ok()?))
                        });
                        let Some(b) = parsed.filter(|(_, ms)| ms.is_finite() && *ms >= 0.0) else {
                            return Err(format!(
                                "--budget takes <line>=<ms>, such as \"gpu frame=16.6\". {USAGE}"
                            ));
                        };
                        r.budgets.push(b);
                        r.native.push(flag.into());
                    }
                    "--profile" => {
                        let path =
                            std::path::absolute(v).map_err(|e| format!("--profile {v}: {e}"))?;
                        if path.file_name().is_none() {
                            return Err(format!("--profile {v}: not a file's path. {USAGE}"));
                        }
                        r.profile = Some(path);
                        r.native.push(flag.into());
                    }
                    "--size" => {
                        r.forward.extend([flag.into(), v.to_string()]);
                        device_forward.extend([flag.to_string(), v.to_string()]);
                    }
                    "--audio"
                    | "--content"
                    | "--platform-store"
                    | "--platform-fake"
                    | "--shared-token-file" => {
                        // A path is the caller's, not bun's working directory's.
                        let v = match *v {
                            "null" | "device" if flag == "--audio" => v.to_string(),
                            path => std::path::absolute(path)
                                .map_err(|e| format!("{flag} {path}: {e}"))?
                                .display()
                                .to_string(),
                        };
                        r.forward.push(flag.into());
                        r.forward.push(v);
                        r.native.push(flag.into());
                    }
                    _ => {
                        r.forward.push(flag.into());
                        r.forward.push(v.to_string());
                        r.native.push(flag.into());
                    }
                }
                i += 1;
            }
            other if other.starts_with('-') => {
                return Err(format!("unknown option `{other}`. {USAGE}"));
            }
            other => r.project = other.to_string(),
        }
        i += 1;
    }
    match &mut r.device {
        Some(d) => {
            if let Some(f) = r.native.first() {
                return Err(format!(
                    "{f} is a native run's option; og run --device takes --seconds, --port, --out, --size, --headed, --chrome, --cert, --key, --host, --json and --require-checked"
                ));
            }
            d.forward = device_forward;
        }
        None => {
            if let Some(f) = device_forward.iter().find(|f| {
                f.starts_with("--")
                    && !matches!(f.as_str(), "--json" | "--size" | "--require-checked")
            }) {
                return Err(format!("{f} goes with --device. {USAGE}"));
            }
        }
    }
    Ok(r)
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

pub fn run(args: &[&str]) -> ExitCode {
    let a = match parse(args) {
        Ok(a) => a,
        Err(e) => {
            eprintln!("og run: {e}");
            return ExitCode::from(2);
        }
    };
    if let Some(d) = &a.device {
        return crate::device::run(&a.project, a.out.as_deref(), a.port.as_deref(), d);
    }
    let p = match Project::open(Path::new(&a.project)) {
        Ok(p) => p,
        Err(e) => {
            eprintln!("og run: {e}");
            return ExitCode::FAILURE;
        }
    };
    let Some(package) = project::engine_package(Some(&p.root)) else {
        eprintln!("og run: {}", project::NO_ENGINE);
        return ExitCode::FAILURE;
    };
    if let Some(n) = project::pin_notice(&p, &package) {
        eprintln!("og run: {n}");
    }
    let bundle = match prepare_traced(&p, &package, a.check, a.json, a.trace.as_deref()) {
        Ok(b) => b,
        Err(e) => {
            eprintln!("og run: {e}");
            return ExitCode::FAILURE;
        }
    };
    let mut cmd = match &a.profile {
        Some(profile) => profiled(&package, profile),
        None => project::bun(&package, "src/node/run.ts"),
    };
    cmd.arg("--entry").arg(&bundle).args(&a.forward);
    if p.manifest {
        cmd.arg("--root").arg(&p.root);
    }
    cmd.arg("--out").arg(
        a.out
            .clone()
            .unwrap_or_else(|| p.root.join("og-out").display().to_string()),
    );
    if let Some(port) = &a.port {
        cmd.arg("--port").arg(port);
    }
    if !a.headless {
        cmd.arg("--realtime");
    }
    if let Some(trace) = &a.trace {
        cmd.arg("--trace").arg(trace).arg("--trace-append");
    }
    if let Some(perf) = &a.perf {
        // The project's budgets, each overridden by a --budget of its line.
        let mut budgets = serde_json::Map::new();
        for (line, ms) in p.budgets.iter().chain(&a.budgets) {
            budgets.insert(line.clone(), serde_json::json!(ms));
        }
        cmd.arg("--perf")
            .arg(perf)
            .arg("--budgets")
            .arg(serde_json::Value::Object(budgets).to_string());
    }
    if a.gpu_serial {
        cmd.env("OG_GPU_SERIAL", "1");
    }
    // A profile or a serial GPU is this run's own process's, never the
    // resident host's.
    if a.profile.is_none() && !a.gpu_serial {
        match crate::session::try_run(&p.root, &package, &cmd) {
            Ok(Some(code)) => return code,
            Ok(None) => {}
            Err(error) => {
                eprintln!("og run: {error}");
                return ExitCode::FAILURE;
            }
        }
    }
    let code = supervise(cmd, a.port.is_some());
    if let Some(profile) = &a.profile
        && let Err(e) = profile_markdown(&package, profile)
    {
        eprintln!("og run: {e}");
        return ExitCode::FAILURE;
    }
    code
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
fn supervise(mut cmd: std::process::Command, probing: bool) -> ExitCode {
    use std::io::{BufRead, BufReader, Write};
    use std::sync::{Arc, Mutex};
    cmd.stderr(std::process::Stdio::piped());
    cmd.env("OG_RUN_PARENT", std::process::id().to_string());
    tie_to_parent(&mut cmd);
    let mut child = match cmd.spawn() {
        Ok(c) => c,
        Err(e) => {
            eprintln!("og run: {} ({e})", project::NO_BUN);
            return ExitCode::FAILURE;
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
            return ExitCode::FAILURE;
        }
    };
    if let Some(r) = reader {
        let _ = r.join();
    }
    if status.success() {
        return ExitCode::SUCCESS;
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
    ExitCode::from(code)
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
