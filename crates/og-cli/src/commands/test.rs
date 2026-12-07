//! `og test [project] [--filter <path>] [--skip <path>] [--jobs auto|N] [--json] [--no-check]`: the project's type check
//! (crate::check), its bun tests (`*.test.ts`), then each playtest file
//! `tests/*.og.ts` in its own `bun test` (`packages/engine/src/node/playtest-run.ts`):
//! a bun:test file whose tests `await runPlaytest({ commands })`, each call
//! running through the warm `OG_SESSION` worker pool (or a fresh headless
//! process when `OG_SESSION=0`) on the bundle built here.
//! A test that made no assertion fails. Fails when anything fails, and when
//! there was nothing to run. A type error fails the run and the
//! playtests do not run (there is no bundle); the bun tests still do.
//! `--json` makes stdout JSON Lines and nothing else (the prose, the bun
//! tests' report and the summary go to stderr): the `check` event first
//! (unless `--no-check`), one `playtest` event per playtest file that ran,
//! in the files' order, and a `test` event last (`TestReport`).
//! `--filter` selects suite files by a case-sensitive substring of their
//! project-relative path (with `/` separators), before any tests execute;
//! `--skip` (repeatable) leaves out the suites whose path contains its
//! substring, after `--filter` (a kit's playtests but its style sheets).
//! `--jobs auto|N` runs up to N playtest files at once (default `auto` =
//! `clamp(floor(cpus / 2), 1, 4)`), each one's output printed whole, in the
//! files' order, once it and the ones before it have ended.
//!
//! Without a renderer (the platform's engine and probe sandboxes,
//! `OG_RENDERER=none`) a playtest's screenshots and `run.frame` checks are
//! frames unchecked, never passed: each file lists its own, the summary
//! counts them, and they never change the exit status unless
//! `--require-checked` is requested.

use crate::project::{self, Project};
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode};
use std::time::Instant;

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

pub fn run(args: &[&str]) -> ExitCode {
    // Web replays are TS tooling, use no GPU, and run the same Worker in
    // JSC and V8. Dispatch before selecting the native hardware harness.
    if args.contains(&"--host") {
        let Some(package) = project::engine_package(None) else {
            eprintln!("og test: {}", project::NO_ENGINE);
            return ExitCode::FAILURE;
        };
        return match project::bun(&package, "src/node/web-test.ts")
            .args(args)
            .status()
        {
            Ok(status) => ExitCode::from(status.code().unwrap_or(1) as u8),
            Err(error) => {
                eprintln!("og test: cannot start web replay: {error}");
                ExitCode::FAILURE
            }
        };
    }
    let started = Instant::now();
    let mut project = ".";
    let mut json = false;
    let mut check = true;
    let mut require_checked = false;
    let mut filter = None;
    let mut skip: Vec<&str> = Vec::new();
    let mut affected = None;
    let mut jobs = auto_jobs();
    let mut args = args.iter();
    while let Some(a) = args.next() {
        match *a {
            "--json" => json = true,
            "--no-check" => check = false,
            "--require-checked" => require_checked = true,
            "--affected" => {
                let Some(base) = args.next().filter(|v| !v.is_empty() && !v.starts_with('-'))
                else {
                    eprintln!("og test: --affected needs a Git revision (for example HEAD)");
                    return ExitCode::from(2);
                };
                affected = Some(*base);
            }
            "--filter" => {
                let Some(value) = args.next().filter(|v| !v.is_empty() && !v.starts_with('-'))
                else {
                    eprintln!("og test: --filter needs a nonempty suite path substring");
                    return ExitCode::from(2);
                };
                filter = Some(*value);
            }
            "--skip" => {
                let Some(value) = args.next().filter(|v| !v.is_empty() && !v.starts_with('-'))
                else {
                    eprintln!("og test: --skip needs a nonempty suite path substring");
                    return ExitCode::from(2);
                };
                skip.push(value);
            }
            "--jobs" => {
                let Some(raw) = args.next() else {
                    eprintln!("og test: --jobs needs 'auto' or a number from 1");
                    return ExitCode::from(2);
                };
                if *raw == "auto" {
                    jobs = auto_jobs();
                } else if let Some(n) = raw.parse::<usize>().ok().filter(|&n| n > 0) {
                    jobs = n;
                } else {
                    eprintln!("og test: --jobs needs 'auto' or a number from 1");
                    return ExitCode::from(2);
                }
            }
            a if a.starts_with('-') => {
                eprintln!(
                    "og test: unknown option `{a}`. usage: og test [project] [--filter <path>] [--skip <path>] [--jobs auto|N] [--json] [--no-check]"
                );
                return ExitCode::from(2);
            }
            a => project = a,
        }
    }
    let p = match Project::open(Path::new(project)) {
        Ok(p) => p,
        Err(e) => {
            eprintln!("og test: {e}");
            return ExitCode::FAILURE;
        }
    };
    let Some(package) = project::engine_package(Some(&p.root)) else {
        eprintln!("og test: {}", project::NO_ENGINE);
        return ExitCode::FAILURE;
    };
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
            eprintln!("og test: no suite paths match --filter `{filter}`");
            return ExitCode::FAILURE;
        }
    }
    if !skip.is_empty() {
        let kept = |path: &PathBuf| {
            let r = rel(path);
            !skip.iter().any(|s| r.contains(s))
        };
        unit.retain(kept);
        playtests.retain(kept);
        if unit.is_empty() && playtests.is_empty() {
            eprintln!("og test: --skip `{}` leaves no suites", skip.join("`, `"));
            return ExitCode::FAILURE;
        }
    }
    if unit.is_empty() && playtests.is_empty() {
        eprintln!(
            "og test: {} has no tests: add tests/*.og.ts playtests (see the template's tests/smoke.og.ts) or *.test.ts files",
            p.root.display()
        );
        return ExitCode::FAILURE;
    }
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
        let selection = match selection {
            Ok(selection) => selection,
            Err(error) => {
                eprintln!("og test: affected selection failed: {error}");
                return ExitCode::FAILURE;
            }
        };
        let total = unit.len() + playtests.len();
        unit.retain(|file| selection.selected.contains(file));
        playtests.retain(|file| selection.selected.contains(file));
        counts.skip(total - unit.len() - playtests.len());
        eprintln!(
            "og test: {} unaffected suite(s) skipped: {}",
            counts.skipped, selection.reason
        );
    }
    let mut adapter_errors = std::collections::BTreeSet::new();
    // --no-check skips types, never freshness (unit tests can read cooked data too).
    if p.has_assets()
        && let Err(e) = crate::cook::cook_fast(&p.root, 0)
    {
        eprintln!("og test: {e}");
        return ExitCode::FAILURE;
    }
    let checked = if check {
        match crate::check::gate(&p, &package, json) {
            Ok(r) => {
                if !r.ok() {
                    eprintln!("og test: {}", crate::check::refusal(&r));
                    counts.record_check_failure();
                }
                Some(Ok(r))
            }
            Err(e) => {
                eprintln!("og test: {e}");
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
    // With --json stdout is the events alone; the prose goes to stderr.
    let say = |line: String| {
        if json {
            eprintln!("{line}");
        } else {
            println!("{line}");
        }
    };
    let mut suites: Vec<serde_json::Value> = Vec::new();
    let mut shots: Vec<String> = Vec::new();
    let mut total_cases: usize = 0;
    if !unit.is_empty() {
        say(format!("og test: bun test ({} file(s))", unit.len()));
        let unit_started = Instant::now();
        match Command::new("bun")
            .arg("test")
            .args(&unit)
            .current_dir(&p.root)
            .stdout(if json {
                std::process::Stdio::from(std::io::stderr())
            } else {
                std::process::Stdio::inherit()
            })
            .status()
        {
            Ok(s) => {
                let ok = s.success();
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
            Err(e) => {
                eprintln!("og test: {} ({e})", project::NO_BUN);
                return ExitCode::FAILURE;
            }
        }
    }
    if !playtests.is_empty() && check_failed {
        counts.skip(playtests.len());
        say(format!(
            "og test: the {} playtest(s) did not run: the type check failed",
            playtests.len()
        ));
    } else if !playtests.is_empty() {
        let bundle = match crate::run::prepare(&p, &package, false, json) {
            Ok(b) => b,
            Err(e) => {
                eprintln!("og test: {e}");
                return ExitCode::FAILURE;
            }
        };
        // Each playtest file's result line, for the frames it left unchecked.
        struct TempDirGuard(PathBuf);
        impl Drop for TempDirGuard {
            fn drop(&mut self) {
                let _ = std::fs::remove_dir_all(&self.0);
            }
        }
        static TEST_TMP_SEQ: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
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
        let session_args = match crate::session::playtest_args(&p.root, &package) {
            Ok(args) => args,
            Err(e) => {
                eprintln!("og test: {e}");
                return ExitCode::FAILURE;
            }
        };
        let command = |i: usize, t: &PathBuf| {
            let mut cmd = project::bun(&package, "src/node/playtest-run.ts");
            cmd.args(&session_args);
            cmd.arg("--file").arg(t).arg("--entry").arg(&bundle);
            cmd.arg("--result").arg(results.join(format!("{i}.json")));
            if p.manifest {
                cmd.arg("--root").arg(&p.root);
            }
            if json {
                cmd.arg("--json");
            }
            cmd
        };
        let statuses = if jobs == 1 || playtests.len() <= 1 {
            let mut statuses = Vec::new();
            for (i, t) in playtests.iter().enumerate() {
                let status = command(i, t).status();
                let started_ok = status.is_ok();
                statuses.push(status.map(|s| (s.success(), 0usize)));
                if !started_ok {
                    break;
                }
            }
            statuses
        } else {
            parallel(&playtests, jobs, command)
        };
        for (i, status) in statuses.iter().enumerate() {
            let (suite_ok, worker_id) = match status {
                Ok(pair) => *pair,
                Err(e) => {
                    eprintln!("og test: {} ({e})", project::NO_BUN);
                    let _ = std::fs::remove_dir_all(&results);
                    return ExitCode::FAILURE;
                }
            };
            let mut suite_unchecked = 0;
            let mut suite_ms = 0u64;
            let mut suite_cases = Vec::new();
            if let Ok(bytes) = std::fs::read(results.join(format!("{i}.json")))
                && let Ok(result) = serde_json::from_slice::<serde_json::Value>(&bytes)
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
                "ok": suite_ok,
                "durationMs": suite_ms,
                "workerId": worker_id,
                "cases": suite_cases,
            }));
            counts.record_playtest(suite_ok, suite_unchecked);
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
    if json {
        println!(
            "{}",
            serde_json::json!({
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
                "renderer": if adapter_errors.is_empty() { serde_json::Value::Null } else { serde_json::json!("none") },
                "adapterError": adapter_errors.first(),
                "adapterErrors": adapter_errors,
                "check": match &checked {
                    Some(Ok(r)) => r.brief(),
                    // A checker that failed.
                    Some(Err(e)) => serde_json::json!({ "ok": false, "error": e }),
                    None => serde_json::Value::Null,
                },
            })
        );
    }
    say(format!(
        "og test: {passed} suite(s) passed, {failed} failed, {unchecked_suites} unchecked, {skipped} skipped; {unchecked} GPU frame/expectation checks unchecked"
    ));
    if ok {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    }
}

/// Runs each playtest's command, `jobs` at a time, and prints each one's
/// output whole once it and every playtest before it have ended, so the
/// log reads in the playtests' order. Returns `(ok, worker_id)` per suite.
fn parallel(
    playtests: &[PathBuf],
    jobs: usize,
    command: impl Fn(usize, &PathBuf) -> Command + Sync,
) -> Vec<std::io::Result<(bool, usize)>> {
    use std::io::Write;
    use std::sync::atomic::{AtomicUsize, Ordering};
    let next = AtomicUsize::new(0);
    let (send, receive) = std::sync::mpsc::channel();
    let mut done: Vec<Option<(usize, std::io::Result<std::process::Output>)>> =
        playtests.iter().map(|_| None).collect();
    let mut statuses = Vec::new();
    std::thread::scope(|scope| {
        for worker_id in 0..jobs.min(playtests.len()) {
            let send = send.clone();
            let (next, command) = (&next, &command);
            scope.spawn(move || {
                loop {
                    let i = next.fetch_add(1, Ordering::Relaxed);
                    let Some(t) = playtests.get(i) else { break };
                    let _ = send.send((i, worker_id, command(i, t).output()));
                }
            });
        }
        drop(send);
        for (i, worker_id, output) in receive {
            done[i] = Some((worker_id, output));
            while let Some(Some((wid, output))) = done.get_mut(statuses.len()).map(Option::take) {
                statuses.push(output.map(|o| {
                    let _ = std::io::stdout().write_all(&o.stdout);
                    let _ = std::io::stderr().write_all(&o.stderr);
                    (o.status.success(), wid)
                }));
            }
        }
    });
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
