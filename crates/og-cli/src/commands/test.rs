//! `og test [project] [--filter <path>] [--skip <path>] [--jobs auto|N] [--json] [--no-check]`: the project's type check
//! (crate::check), its bun tests (`*.test.ts`), then each playtest file
//! `tests/*.og.ts` in its own `bun test` (`packages/engine/src/node/playtest-run.ts`):
//! a bun:test file whose tests `await runPlaytest({ commands })`, each call
//! running in an isolated headless process on the bundle built here.
//! A test that made no assertion fails. Fails when anything fails, and when
//! there was nothing to run. A type error fails the run and the
//! playtests do not run (there is no bundle); the bun tests still do.
//! `--json` makes stdout JSON Lines and nothing else (the prose, the bun
//! tests' report and the summary go to stderr): the `check` event first
//! (unless `--no-check`), one `playtest` event per playtest file that ran,
//! in the files' order, and a `test` event last (`TestReport`). A `playtest`
//! event's `shots` are the PNGs under its output and its `shotFacts` say
//! what each PNG a `screenshot` step wrote is of (`TestShotFacts`): the
//! pass, tick, seed, size, backend, engine build, the camera's and the
//! inputs' digests, the world's hash and the file's SHA-256.
//! `--filter` selects suite files by a case-sensitive substring of their
//! project-relative path (with `/` separators), before any tests execute;
//! `--skip` (repeatable) leaves out the suites whose path contains its
//! substring, after `--filter` (a kit's playtests but its style sheets).
//! `--jobs auto|N` runs up to N playtest files at once (default `auto` =
//! `clamp(floor(cpus / 2), 1, 4)`), each one's output printed whole, in the
//! files' order, once it and the ones before it have ended. A file whose
//! `runPlaytest` holds a frame budget runs alone, after the others.
//! The first run of a project on an engine build compiles its shaders: then
//! the first file runs alone and the rest find them in the driver's cache.
//!
//! Without a renderer (the platform's engine and probe sandboxes,
//! `OG_RENDERER=none`) a playtest's screenshots and `run.frame` checks are
//! frames unchecked, never passed: each file lists its own, the summary
//! counts them, and they never change the exit status unless
//! `--require-checked` is requested.

use crate::action::registry;
use crate::action::subprocess::{read_json_stream, run_bun_action};
use crate::action::{Action, ActionOutput, PositionalArg, ProjectCtx, Scope};
use crate::output_error::OgCliError;
use crate::project::{self, Project};
use og_core::reflect::source::schemars::{self, JsonSchema};
use serde::Deserialize;
use serde_json::Value;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Instant;

#[derive(Clone, Debug, Deserialize, JsonSchema)]
#[serde(untagged)]
pub enum JobsSpec {
    Num(usize),
    Str(String),
}

#[derive(Clone, Debug, Default, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct TestReq {
    /// Optional project directory.
    #[serde(default)]
    pub input: Option<String>,
    /// Case-sensitive substring filter on project-relative suite paths.
    #[serde(default)]
    pub filter: Option<String>,
    /// Repeatable substring patterns of suites to skip.
    #[serde(default)]
    pub skip: Vec<String>,
    /// Git revision base for affected-only suite selection.
    #[serde(default)]
    pub affected: Option<String>,
    /// Parallel playtest worker count (`"auto"` or positive integer).
    #[serde(default)]
    pub jobs: Option<JobsSpec>,
    /// Skip type checking before running tests.
    #[serde(default)]
    pub no_check: bool,
    /// Fail if any GPU frame or expectation check is unchecked.
    #[serde(default)]
    pub require_checked: bool,
    /// Run web host replay (`"web"`).
    #[serde(default)]
    pub host: Option<String>,
    /// Tick count for `--host web`.
    #[serde(default)]
    pub ticks: Option<u64>,
    /// Random seed for `--host web`.
    #[serde(default)]
    pub seed: Option<i64>,
    /// Input script file for `--host web`.
    #[serde(default)]
    pub inputs: Option<String>,
    /// Screenshot capture path for `--host web`.
    #[serde(default)]
    pub capture: Option<String>,
    /// Frame dimensions `WxH` for `--host web`.
    #[serde(default)]
    pub size: Option<String>,
    /// Warmup frame count for `--host web`.
    #[serde(default)]
    pub frames: Option<u32>,
    /// Repeatable setup actions (`action[:arg]`) for `--host web`.
    #[serde(default)]
    pub setup: Vec<String>,
}

pub struct TestAction;

impl Action for TestAction {
    type Req = TestReq;
    type Resp = Value;

    const NAME: &'static str = "test";
    const CLI_PATH: &'static str = "test";
    const SUMMARY: &'static str = "Run project tests in parallel or validate the web host. `OG_RENDERER=none og test` plays them without a GPU: the simulation is the same, frame checks go unchecked";
    const SCOPE: Scope = Scope::Author;
    const POSITIONALS: &'static [PositionalArg] = &[PositionalArg {
        field: "input",
        required: false,
        variadic: false,
    }];
    const LAUNCHER_INPUT_INDEX: Option<usize> = Some(0);

    fn run(&self, ctx: &ProjectCtx, req: TestReq) -> Result<ActionOutput<Value>, OgCliError> {
        let invalid = |msg: &str| OgCliError::new("CLI_INVALID_ARGS", msg);
        let project_path = match req.input.as_deref() {
            Some(p) => ctx.resolve_caller_path(p),
            None => ctx.root.clone().unwrap_or_else(|| ctx.caller_cwd.clone()),
        };
        // A suite taken for the game's entry would run every suite against a file that is no game.
        if let Some(name) = project_path
            .to_str()
            .filter(|p| p.ends_with(".og.ts") || p.ends_with(".test.ts"))
        {
            let stem = name.rsplit('/').next().unwrap_or(name);
            return Err(invalid(&format!(
                "og test takes a project, not a suite: og test --filter {stem}"
            )));
        }

        // Web replays are TS tooling, use no GPU, and run the same Worker in
        // JSC and V8. Dispatch before selecting the native hardware harness.
        if let Some(host) = &req.host {
            let package = project::engine_package(Some(&project_path))
                .or_else(|| project::engine_package(None))
                .ok_or_else(|| OgCliError::new("CLI_NO_ENGINE", project::NO_ENGINE))?;
            let mut cmd = project::bun(&package, "src/node/web-test.ts");
            cmd.arg(&project_path).args(["--host", host]);
            if req.no_check {
                cmd.arg("--no-check");
            }
            if let Some(v) = req.ticks {
                cmd.args(["--ticks", &v.to_string()]);
            }
            if let Some(v) = req.seed {
                cmd.args(["--seed", &v.to_string()]);
            }
            if let Some(v) = &req.inputs {
                cmd.arg("--inputs").arg(ctx.resolve_caller_path(v));
            }
            if let Some(v) = &req.capture {
                cmd.arg("--capture").arg(ctx.resolve_caller_path(v));
            }
            if let Some(v) = &req.size {
                cmd.args(["--size", v]);
            }
            if let Some(v) = req.frames {
                cmd.args(["--frames", &v.to_string()]);
            }
            for s in &req.setup {
                cmd.args(["--setup", s]);
            }
            if ctx.json || ctx.fields.is_some() || !ctx.stream_to_stdout {
                cmd.arg("--json");
            }
            return run_bun_action(&mut cmd, ctx, &["/capture", "/shots"]);
        }

        let started = Instant::now();
        let check = !req.no_check;
        let require_checked = req.require_checked;
        let filter = match req.filter.as_deref() {
            Some(v) if v.is_empty() || v.starts_with('-') => {
                return Err(invalid("--filter needs a nonempty suite path substring"));
            }
            other => other,
        };
        for s in &req.skip {
            if s.is_empty() || s.starts_with('-') {
                return Err(invalid("--skip needs a nonempty suite path substring"));
            }
        }
        let affected = match req.affected.as_deref() {
            Some(v) if v.is_empty() || v.starts_with('-') => {
                return Err(invalid(
                    "--affected needs a Git revision (for example HEAD)",
                ));
            }
            other => other,
        };
        let jobs = match &req.jobs {
            None => auto_jobs(),
            Some(JobsSpec::Num(n)) if *n > 0 => *n,
            Some(JobsSpec::Str(s)) if s == "auto" => auto_jobs(),
            Some(JobsSpec::Str(s)) => s
                .parse::<usize>()
                .ok()
                .filter(|&n| n > 0)
                .ok_or_else(|| invalid("--jobs needs 'auto' or a number from 1"))?,
            Some(_) => return Err(invalid("--jobs needs 'auto' or a number from 1")),
        };

        let p =
            Project::open(&project_path).map_err(|e| OgCliError::new("CLI_PROJECT_ERROR", e))?;
        let package = project::engine_package(Some(&p.root))
            .ok_or_else(|| OgCliError::new("CLI_NO_ENGINE", project::NO_ENGINE))?;
        if let Some(n) = project::pin_notice(&p, &package) {
            eprintln!("og test: {n}");
        }
        let mut unit = Vec::new();
        files(&p.root, ".test.ts", &mut unit);
        let mut playtests = Vec::new();
        files(&p.root.join("tests"), ".og.ts", &mut playtests);
        let rel = |path: &PathBuf| {
            path.strip_prefix(&p.root)
                .expect("discovered tests are inside the project")
                .to_string_lossy()
                .replace('\\', "/")
        };
        if let Some(filter) = filter {
            let matches = |path: &PathBuf| rel(path).contains(filter);
            unit.retain(matches);
            playtests.retain(matches);
            if unit.is_empty() && playtests.is_empty() {
                return Err(OgCliError::new(
                    "CLI_NO_TESTS",
                    format!("no suite paths match --filter `{filter}`"),
                ));
            }
        }
        if !req.skip.is_empty() {
            let kept = |path: &PathBuf| {
                let r = rel(path);
                !req.skip.iter().any(|s| r.contains(s.as_str()))
            };
            unit.retain(kept);
            playtests.retain(kept);
            if unit.is_empty() && playtests.is_empty() {
                return Err(OgCliError::new(
                    "CLI_NO_TESTS",
                    format!("--skip `{}` leaves no suites", req.skip.join("`, `")),
                ));
            }
        }
        if unit.is_empty() && playtests.is_empty() {
            return Err(OgCliError::new(
                "CLI_NO_TESTS",
                format!(
                    "{} has no tests: add tests/*.og.ts playtests (see the template's tests/smoke.og.ts) or *.test.ts files",
                    p.root.display()
                ),
            ));
        }

        let live_stream = ctx.stream_to_stdout && ctx.fields.is_none();
        let emit_json = ctx.json || !live_stream;

        let mut counts = SuiteAccounting::default();
        if let Some(base) = affected {
            #[derive(serde::Deserialize)]
            struct Selection {
                selected: std::collections::BTreeSet<PathBuf>,
                reason: String,
            }
            let selection = project::bun(&package, "src/node/affected.ts")
                .arg(&p.root)
                .arg(&p.entry)
                .arg(base)
                .args(unit.iter().chain(&playtests))
                .output();
            let selection = match selection {
                Ok(output) if output.status.success() => {
                    serde_json::from_slice::<Selection>(&output.stdout).map_err(|e| e.to_string())
                }
                Ok(output) => Err(String::from_utf8_lossy(&output.stderr).into_owned()),
                Err(error) => Err(error.to_string()),
            };
            let selection = selection.map_err(|error| {
                OgCliError::new(
                    "CLI_COMMAND_FAILED",
                    format!("affected selection failed: {error}"),
                )
            })?;
            let total = unit.len() + playtests.len();
            unit.retain(|file| selection.selected.contains(file));
            playtests.retain(|file| selection.selected.contains(file));
            counts.skip(total - unit.len() - playtests.len());
            if live_stream {
                eprintln!(
                    "og test: {} unaffected suite(s) skipped: {}",
                    counts.skipped, selection.reason
                );
            }
        }

        // Only the gate supplies run-local directories keyed by the complete inputs.
        // Match discovered paths exactly, never by --skip's substring semantics.
        let receipts = std::env::var_os("OG_GATE_PLAYTESTS").map(PathBuf::from);
        if let Some(dir) = &receipts
            && let Some(previous) = std::env::var_os("OG_GATE_PREVIOUS_PLAYTESTS")
        {
            let previous = PathBuf::from(previous);
            playtests.retain(|file| {
                let path = rel(file);
                if std::fs::read(previous.join(&path)).ok().as_deref() != Some(path.as_bytes()) {
                    return true;
                }
                eprintln!("REUSED {path} (exact input receipt)");
                save_pass(dir, &path);
                false
            });
        }

        let mut adapter_errors = std::collections::BTreeSet::new();
        // Playtests cook from the bundle graph below. Only unit tests need
        // cooked assets before that bundle exists.
        if !unit.is_empty() && p.has_assets() {
            crate::cook::cook(&p.root, 0, false)
                .map_err(|e| OgCliError::new("CLI_COOK_ERROR", e))?;
        }

        let mut events: Vec<Value> = Vec::new();
        let checked = if check {
            match crate::check::gate_with_ctx(&p, &package, ctx, &mut events) {
                Ok(r) => {
                    if !r.ok() {
                        if live_stream {
                            eprintln!("og test: {}", crate::check::refusal(&r));
                        }
                        counts.record_check_failure();
                    }
                    Some(Ok(r))
                }
                Err(e) => {
                    if live_stream {
                        eprintln!("og test: {e}");
                    }
                    counts.record_check_failure();
                    Some(Err(e))
                }
            }
        } else {
            None
        };
        let check_failed = match &checked {
            Some(Ok(r)) => !r.ok(),
            Some(Err(_)) => true,
            None => false,
        };

        let say = |line: String| {
            if !live_stream {
                return;
            }
            if ctx.json {
                eprintln!("{line}");
            } else {
                println!("{line}");
            }
        };

        let mut suites: Vec<Value> = Vec::new();
        let mut shots: Vec<String> = Vec::new();
        let mut total_cases: usize = 0;

        if !unit.is_empty() {
            say(format!("og test: bun test ({} file(s))", unit.len()));
            let unit_started = Instant::now();
            let unit_res = if live_stream {
                Command::new("bun")
                    .arg("test")
                    .args(&unit)
                    .current_dir(&p.root)
                    .stdout(if ctx.json {
                        std::process::Stdio::from(std::io::stderr())
                    } else {
                        std::process::Stdio::inherit()
                    })
                    .status()
                    .map(|s| s.success())
            } else {
                Command::new("bun")
                    .arg("test")
                    .args(&unit)
                    .current_dir(&p.root)
                    .output()
                    .map(|o| o.status.success())
            };
            let ok = unit_res
                .map_err(|e| OgCliError::new("CLI_NO_BUN", format!("{} ({e})", project::NO_BUN)))?;
            counts.record_unit(ok);
            let unit_ms = unit_started.elapsed().as_millis() as u64;
            let file_label = if unit.len() == 1 {
                rel(&unit[0])
            } else {
                format!("*.test.ts ({} files)", unit.len())
            };
            let status_str = if ok { "passed" } else { "failed" };
            total_cases += unit.len();
            suites.push(serde_json::json!({
                "file": file_label,
                "ok": ok,
                "durationMs": unit_ms,
                "workerId": 0,
                "cases": unit.iter().map(|u| serde_json::json!({
                    "name": rel(u),
                    "status": status_str,
                    "durationMs": unit_ms,
                })).collect::<Vec<_>>(),
            }));
        }

        if !playtests.is_empty() && check_failed {
            counts.skip(playtests.len());
            say(format!(
                "og test: the {} playtest(s) did not run: the type check failed",
                playtests.len()
            ));
        } else if !playtests.is_empty() {
            let bundle = crate::run::prepare_with_ctx(&p, &package, false, ctx, &mut events)
                .map_err(|e| OgCliError::new("CLI_BUILD_ERROR", e))?;
            struct TempDirGuard(PathBuf);
            impl Drop for TempDirGuard {
                fn drop(&mut self) {
                    let _ = std::fs::remove_dir_all(&self.0);
                }
            }
            static TEST_TMP_SEQ: std::sync::atomic::AtomicU64 =
                std::sync::atomic::AtomicU64::new(0);
            let results_dir = {
                let seq = TEST_TMP_SEQ.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                #[cfg(unix)]
                {
                    use std::os::unix::fs::DirBuilderExt;
                    // SAFETY: `geteuid()` is a pure POSIX query with no memory preconditions.
                    let uid = unsafe { libc::geteuid() };
                    let base = std::env::temp_dir().join(format!("og-uid-{uid}"));
                    let mut b = std::fs::DirBuilder::new();
                    b.recursive(true).mode(0o700);
                    let _ = b.create(&base);
                    base.join(format!("og-test-{}-{seq}", std::process::id()))
                }
                #[cfg(not(unix))]
                {
                    std::env::temp_dir().join(format!("og-test-{}-{seq}", std::process::id()))
                }
            };
            let _results_guard = TempDirGuard(results_dir.clone());
            let results = results_dir;
            // A checkout rebuild atomically replaces both files. Keep their
            // original inodes beside this run's bundle for every suite.
            let host = std::env::current_exe().ok().and_then(|exe| {
                let platform = exe.file_name()?.to_str()?.strip_prefix("og.")?;
                let addon = std::env::var_os("OG_NATIVE_ADDON")
                    .filter(|path| !path.is_empty())
                    .map(PathBuf::from)
                    .unwrap_or_else(|| {
                        package.join(format!("native/origin-engine.{platform}.node"))
                    });
                let pinned_bin = bundle.with_file_name(if cfg!(windows) { "og.exe" } else { "og" });
                let pinned_addon = bundle.with_file_name("origin-engine.node");
                // Installed packages and cross-device temp dirs may not
                // permit links. Keep normal package resolution in that case.
                std::fs::hard_link(&exe, &pinned_bin).ok()?;
                std::fs::hard_link(addon, &pinned_addon).ok()?;
                Some((pinned_bin, pinned_addon))
            });
            let lavapipe_threads =
                (jobs > 1 && playtests.len() > 1 && std::env::var_os("LP_NUM_THREADS").is_none())
                    .then(|| {
                        let cpus = std::thread::available_parallelism()
                            .map(std::num::NonZeroUsize::get)
                            .unwrap_or(1);
                        (cpus / jobs).max(1).to_string()
                    });
            let command = |i: usize, t: &PathBuf, beside: bool| {
                let mut cmd = project::bun(&package, "src/node/playtest-run.ts");
                if beside {
                    cmd.env("OG_PLAYTEST_BESIDE", "1");
                    if let Some(threads) = &lavapipe_threads {
                        cmd.env("LP_NUM_THREADS", threads);
                    }
                }
                cmd.env_remove("OG_GATE_PLAYTESTS")
                    .env_remove("OG_GATE_PREVIOUS_PLAYTESTS");
                if let Some((bin, addon)) = &host {
                    cmd.env("OG_BIN", bin)
                        .env("OG_NATIVE_ADDON", addon)
                        .env("OG_ENGINE_PACKAGE", &package);
                }
                cmd.arg("--file").arg(t).arg("--entry").arg(&bundle);
                cmd.arg("--result").arg(results.join(format!("{i}.json")));
                if p.manifest {
                    cmd.arg("--root").arg(&p.root);
                }
                if emit_json {
                    cmd.arg("--json");
                }
                cmd
            };
            // Publish only after the runner exits successfully, even if a later
            // suite hangs or the gate is interrupted before ordered log output.
            let finished = |i: usize, success: bool| {
                let Some(dir) = &receipts else { return success };
                if !success {
                    return false;
                }
                let file = &playtests[i];
                let result = std::fs::read(results.join(format!("{i}.json")))
                    .ok()
                    .and_then(|bytes| serde_json::from_slice::<Value>(&bytes).ok());
                if let Some(result) = result
                    && completed(&result, file)
                {
                    if result["uncheckedCount"] == 0 {
                        save_pass(dir, &rel(file));
                    }
                    return true;
                }
                eprintln!(
                    "og test: {} has skipped cases or incomplete results",
                    rel(file)
                );
                false
            };
            let statuses = if jobs == 1 || playtests.len() <= 1 {
                let mut statuses = Vec::new();
                for (i, t) in playtests.iter().enumerate() {
                    if live_stream {
                        let status = command(i, t, false).status();
                        let started_ok = status.is_ok();
                        statuses
                            .push(status.map(|s| (finished(i, s.success()), 0usize, Vec::new())));
                        if !started_ok {
                            break;
                        }
                    } else {
                        let out = command(i, t, false).output();
                        let started_ok = out.is_ok();
                        statuses
                            .push(out.map(|o| (finished(i, o.status.success()), 0usize, o.stdout)));
                        if !started_ok {
                            break;
                        }
                    }
                }
                statuses
            } else {
                let compiled = shaders_compiled(&p.root);
                let cold = compiled.as_ref().is_some_and(|mark| !mark.exists());
                if cold {
                    eprintln!(
                        "og test: {} runs alone first and compiles the shaders for the rest",
                        rel(&playtests[0])
                    );
                }
                let statuses =
                    parallel(&playtests, jobs, cold, live_stream, &rel, command, finished);
                if cold
                    && let Some(mark) = compiled
                    && matches!(statuses.first(), Some(Ok((true, ..))))
                    && let Some(dir) = mark.parent()
                {
                    // Without the mark the next run only compiles alone again.
                    let _ = std::fs::create_dir_all(dir).and_then(|()| std::fs::write(&mark, ""));
                }
                statuses
            };
            for (i, status) in statuses.iter().enumerate() {
                let (suite_ok, worker_id, captured_stdout) = match status {
                    Ok(triple) => triple,
                    Err(e) => {
                        let _ = std::fs::remove_dir_all(&results);
                        return Err(OgCliError::new(
                            "CLI_NO_BUN",
                            format!("{} ({e})", project::NO_BUN),
                        ));
                    }
                };
                if !live_stream
                    && !captured_stdout.is_empty()
                    && let Ok((evs, _, _)) = read_json_stream(captured_stdout.as_slice(), false)
                {
                    events.extend(evs);
                }
                let mut suite_unchecked = 0;
                let mut suite_ms = 0u64;
                let mut suite_cases = Vec::new();
                if let Ok(bytes) = std::fs::read(results.join(format!("{i}.json")))
                    && let Ok(result) = serde_json::from_slice::<Value>(&bytes)
                {
                    suite_unchecked = result["uncheckedCount"]
                        .as_u64()
                        .map(|n| n as usize)
                        .unwrap_or_else(|| result["unchecked"].as_array().map_or(0, Vec::len));
                    suite_ms = result["durationMs"]
                        .as_u64()
                        .or_else(|| result["ms"].as_u64())
                        .unwrap_or(0);
                    if let Some(cases) = result["cases"].as_array() {
                        suite_cases = cases.clone();
                    }
                    if let Some(suite_shots) = result["shots"].as_array() {
                        for s in suite_shots.iter().filter_map(|v| v.as_str()) {
                            if !shots.iter().any(|existing| existing == s) {
                                shots.push(s.to_owned());
                            }
                        }
                    }
                    if let Some(errors) = result["adapterErrors"].as_array() {
                        adapter_errors
                            .extend(errors.iter().filter_map(|v| v.as_str().map(str::to_owned)));
                    }
                }
                total_cases += suite_cases.len();
                suites.push(serde_json::json!({
                    "file": rel(&playtests[i]),
                    "ok": *suite_ok,
                    "durationMs": suite_ms,
                    "workerId": *worker_id,
                    "cases": suite_cases,
                }));
                counts.record_playtest(*suite_ok, suite_unchecked);
            }
            let _ = std::fs::remove_dir_all(&results);
        }

        let total = counts.total();
        let passed = counts.passed;
        let failed = counts.failed;
        let unchecked_suites = counts.unchecked_suites;
        let unchecked = counts.unchecked;
        let skipped = counts.skipped;
        let ok = counts.ok(require_checked);
        let test_event = serde_json::json!({
            "event": "test",
            "ok": ok,
            "host": "native",
            "jobs": jobs,
            "durationMs": started.elapsed().as_millis() as u64,
            "simAbiId": og_core::build_identity::sim_abi(),
            "summary": {
                "suites": total,
                "cases": total_cases,
                "passed": passed,
                "failed": failed,
                "skipped": skipped,
                "uncheckedSuites": unchecked_suites,
                "uncheckedCount": unchecked,
            },
            "suites": suites,
            "shots": shots,
            "renderer": if adapter_errors.is_empty() { Value::Null } else { serde_json::json!("none") },
            "adapterError": adapter_errors.first(),
            "adapterErrors": adapter_errors,
            "check": match &checked {
                Some(Ok(r)) => r.brief(),
                Some(Err(e)) => serde_json::json!({ "ok": false, "error": e }),
                None => Value::Null,
            },
        });
        let summary_line = format!(
            "og test: {passed} suite(s) passed, {failed} failed, {unchecked_suites} unchecked, {skipped} skipped; {unchecked} GPU frame/expectation checks unchecked"
        );
        if ctx.json && live_stream {
            eprintln!("{summary_line}");
        }

        let mut base_dirs = vec![p.root.clone()];
        if !base_dirs.contains(&ctx.caller_cwd) {
            base_dirs.push(ctx.caller_cwd.clone());
        }
        let images = registry::extract_image_paths(&test_event, &["/shots"], &base_dirs);

        Ok(ActionOutput::new(test_event)
            .with_events(events)
            .with_images(images)
            .with_human(summary_line)
            .with_exit_code(if ok { 0 } else { 1 }))
    }
}

fn completed(result: &Value, file: &Path) -> bool {
    let Some(unchecked) = result["uncheckedCount"].as_u64() else {
        return false;
    };
    result["event"] == "playtest"
        && result["ok"] == true
        && result["file"].as_str().map(Path::new) == Some(file)
        && result["failures"].as_array().is_some_and(Vec::is_empty)
        && result["unchecked"]
            .as_array()
            .is_some_and(|a| a.len() as u64 == unchecked)
        && result["status"]
            == if unchecked == 0 {
                "passed"
            } else {
                "unchecked"
            }
        && result["cases"].as_array().is_some_and(|cases| {
            !cases.is_empty()
                && result["tests"] == cases.len()
                && cases.iter().all(|c| c["status"] == "passed")
        })
}

fn save_pass(dir: &Path, path: &str) {
    let receipt = dir.join(path);
    let pending = receipt.with_extension("part");
    if let Err(error) = std::fs::create_dir_all(receipt.parent().unwrap())
        .and_then(|()| std::fs::write(&pending, path))
        .and_then(|()| std::fs::rename(pending, receipt))
    {
        eprintln!("og test: could not record {path}: {error}");
    }
}

fn auto_jobs() -> usize {
    let cpus = std::thread::available_parallelism()
        .map(usize::from)
        .unwrap_or(2);
    (cpus / 2).clamp(1, 4)
}

pub(crate) fn files(dir: &Path, suffix: &str, out: &mut Vec<PathBuf>) {
    let Ok(read) = std::fs::read_dir(dir) else {
        return;
    };
    let mut entries: Vec<_> = read.flatten().map(|e| e.path()).collect();
    entries.sort();
    for p in entries {
        let name = p.file_name().and_then(|n| n.to_str()).unwrap_or("");
        if p.is_dir() {
            if !matches!(name, "node_modules" | ".og" | "og-out" | "dist" | "cooked")
                && !name.starts_with('.')
            {
                files(&p, suffix, out);
            }
        } else if name.ends_with(suffix) {
            out.push(p);
        }
    }
}

/// The mark that this engine build has compiled the shaders of the project at
/// `root` into the driver's cache, or `None` when nothing is drawn. The drivers
/// do not say what their caches hold; one emptied since costs what it did
/// before the mark, a compile in every suite.
fn shaders_compiled(root: &Path) -> Option<PathBuf> {
    if std::env::var("OG_RENDERER").is_ok_and(|v| v == "none") {
        return None;
    }
    let of = (
        og_core::build_identity::engine(),
        root,
        std::env::var_os("MESA_SHADER_CACHE_DIR"),
    );
    let name = og_cook::cook::materials::hash(format!("{of:?}").as_bytes());
    Some(og_render::user_cache_dir("playtest-shaders")?.join(name))
}

/// A playtest file's exit code when it measures a frame budget and others play
/// beside it (`PLAYTEST_ALONE` in `packages/engine/src/node/playtest-files.ts`).
const ALONE: i32 = 75;

/// Runs each playtest's command, `jobs` at a time, and prints each one's
/// output whole once it and every playtest before it have ended, so the
/// log reads in the playtests' order. A file that measures a frame budget
/// ends with [`ALONE`] and runs again after the others, one at a time: no
/// test waits for another inside its own timeout. With `first_alone` the first
/// file ends before the rest start. Returns `(ok, worker_id, captured_stdout)` per suite.
fn parallel(
    playtests: &[PathBuf],
    jobs: usize,
    first_alone: bool,
    live_stream: bool,
    rel: &dyn Fn(&PathBuf) -> String,
    command: impl Fn(usize, &PathBuf, bool) -> Command + Sync,
    finished: impl Fn(usize, bool) -> bool,
) -> Vec<std::io::Result<(bool, usize, Vec<u8>)>> {
    use std::io::Write;
    use std::sync::atomic::{AtomicUsize, Ordering};
    let next = AtomicUsize::new(usize::from(first_alone));
    let (send, receive) = std::sync::mpsc::channel();
    let mut done: Vec<_> = playtests.iter().map(|_| None).collect();
    let mut statuses = Vec::new();
    let mut end = |i: usize, worker_id: usize, output: std::io::Result<std::process::Output>| {
        let ok = finished(i, output.as_ref().is_ok_and(|o| o.status.success()));
        done[i] = Some((worker_id, ok, output));
        while let Some(Some((wid, ok, output))) = done.get_mut(statuses.len()).map(Option::take) {
            statuses.push(output.map(|o| {
                if live_stream {
                    let _ = std::io::stdout().write_all(&o.stdout);
                    let _ = std::io::stderr().write_all(&o.stderr);
                    (ok, wid, Vec::new())
                } else {
                    (ok, wid, o.stdout)
                }
            }));
        }
    };
    if first_alone {
        end(0, 0, command(0, &playtests[0], false).output());
    }
    let mut alone = Vec::new();
    std::thread::scope(|scope| {
        for worker_id in 0..jobs.min(playtests.len()) {
            let send = send.clone();
            let (next, command) = (&next, &command);
            scope.spawn(move || {
                loop {
                    let i = next.fetch_add(1, Ordering::Relaxed);
                    let Some(t) = playtests.get(i) else { break };
                    let _ = send.send((i, worker_id, command(i, t, true).output()));
                }
            });
        }
        drop(send);
        let mut playing: Vec<_> = (usize::from(first_alone)..playtests.len()).collect();
        for (i, worker_id, output) in receive {
            playing.retain(|&p| p != i);
            if output
                .as_ref()
                .is_ok_and(|o| o.status.code() == Some(ALONE))
            {
                let others: Vec<_> = playing.iter().map(|&p| rel(&playtests[p])).collect();
                eprintln!(
                    "og test: {} measures a frame budget and runs alone, after {}",
                    rel(&playtests[i]),
                    if others.is_empty() {
                        "the others".into()
                    } else {
                        others.join(", ")
                    }
                );
                alone.push(i);
            } else {
                end(i, worker_id, output);
            }
        }
    });
    for i in alone {
        end(i, 0, command(i, &playtests[i], false).output());
    }
    statuses
}

/// Direct suite-level accounting for `og test` and its `--json` summary contract.
#[derive(Default, Debug, PartialEq, Eq)]
struct SuiteAccounting {
    passed: usize,
    failed: usize,
    unchecked_suites: usize,
    unchecked: usize,
    skipped: usize,
}

impl SuiteAccounting {
    fn record_check_failure(&mut self) {
        self.failed += 1;
    }

    fn record_unit(&mut self, ok: bool) {
        if ok {
            self.passed += 1;
        } else {
            self.failed += 1;
        }
    }

    fn record_playtest(&mut self, ok: bool, unchecked_count: usize) {
        self.unchecked += unchecked_count;
        if !ok {
            self.failed += 1;
        } else if unchecked_count > 0 {
            self.unchecked_suites += 1;
        } else {
            self.passed += 1;
        }
    }

    fn skip(&mut self, count: usize) {
        self.skipped += count;
    }

    fn total(&self) -> usize {
        self.passed + self.failed + self.unchecked_suites
    }

    fn ok(&self, require_checked: bool) -> bool {
        self.failed == 0 && (!require_checked || self.unchecked == 0)
    }
}

#[cfg(test)]
mod tests {
    use super::SuiteAccounting;

    #[test]
    fn gate_requires_complete_playtest_evidence() {
        let file = std::path::Path::new("tests/play.og.ts");
        let pass = serde_json::json!({
            "event": "playtest", "file": file, "ok": true, "status": "passed",
            "uncheckedCount": 0, "unchecked": [], "failures": [],
            "tests": 1, "cases": [{"status": "passed"}]
        });
        assert!(super::completed(&pass, file));
        for patch in [
            serde_json::json!({"ok": false}),
            serde_json::json!({"file": "other.og.ts"}),
            serde_json::json!({"unchecked": ["frame"]}),
            serde_json::json!({"uncheckedCount": 1}),
            serde_json::json!({"status": "unchecked"}),
            serde_json::json!({"tests": 2}),
            serde_json::json!({"cases": [{"status":"skipped"}]}),
        ] {
            let mut result = pass.clone();
            result
                .as_object_mut()
                .unwrap()
                .extend(patch.as_object().unwrap().clone());
            assert!(!super::completed(&result, file));
        }
    }

    #[test]
    fn check_failure_marks_unrun_playtests_skipped_never_passed() {
        let mut counts = SuiteAccounting::default();
        counts.record_check_failure();
        counts.record_unit(true);
        counts.skip(3); // 3 playtests did not run because type check failed
        assert_eq!(counts.passed, 1);
        assert_eq!(counts.failed, 1);
        assert_eq!(counts.unchecked_suites, 0);
        assert_eq!(counts.skipped, 3);
        assert_eq!(counts.total(), 2);
        assert_eq!(
            counts.total(),
            counts.passed + counts.failed + counts.unchecked_suites
        );
        assert!(!counts.ok(false));
    }

    #[test]
    fn check_failure_with_only_playtests_reports_zero_passed() {
        let mut counts = SuiteAccounting::default();
        counts.record_check_failure();
        counts.skip(4);
        assert_eq!(counts.passed, 0);
        assert_eq!(counts.failed, 1);
        assert_eq!(counts.skipped, 4);
        assert_eq!(counts.total(), 1);
        assert!(!counts.ok(false));
    }

    #[test]
    fn playtests_classify_into_passed_failed_and_unchecked_suites() {
        let mut counts = SuiteAccounting::default();
        counts.skip(2); // skipped via --affected
        counts.record_unit(true);
        counts.record_playtest(true, 0);
        counts.record_playtest(true, 3);
        counts.record_playtest(false, 2);
        assert_eq!(counts.passed, 2);
        assert_eq!(counts.failed, 1);
        assert_eq!(counts.unchecked_suites, 1);
        assert_eq!(counts.unchecked, 5);
        assert_eq!(counts.skipped, 2);
        assert_eq!(counts.total(), 4);
        assert!(!counts.ok(false));
    }

    #[test]
    fn unchecked_suites_respect_require_checked_flag() {
        let mut counts = SuiteAccounting::default();
        counts.record_playtest(true, 2);
        assert_eq!(counts.passed, 0);
        assert_eq!(counts.unchecked_suites, 1);
        assert_eq!(counts.total(), 1);
        assert!(counts.ok(false));
        assert!(!counts.ok(true));
    }
}
