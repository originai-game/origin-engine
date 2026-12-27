//! `og play ["<steps>"] [--save tests/<name>.og.ts | <name>.mp4 | <name>.input.json]`: plays the
//! game by steps, a call at a time.
//!
//! The first call opens the game: `og run` beside the terminal, its probe
//! served, at `<project>/.og/play-<port>.json`. The clock stands between two
//! calls (the probe's `steps` with `hold`), so the calls play as one script
//! would, however long its player thinks. `quit` as the last step closes it;
//! only a game this command opened is ever stopped.

use crate::action::{Action, ActionOutput, PositionalArg, ProjectCtx, Scope};
use crate::commands::probe;
use crate::output_error::OgCliError;
use og_core::reflect::source::schemars::{self, JsonSchema};
use og_probe::command::{self, CommandStep};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::fmt::Write as _;
use std::fs::{self, File, OpenOptions};
use std::io::{Read, Seek, SeekFrom, Write as _};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

const MAX_LOG_BYTES: u64 = 64 * 1024;
const MAX_LOG_LINES: usize = 40;
/// A game opening may write nothing to its log for this long: a stage of a
/// large project's first cook says nothing until it is over.
const QUIET: Duration = Duration::from_secs(300);
/// A game played may answer nothing for this long: a first frame compiles.
const SILENT: Duration = Duration::from_secs(120);
/// `og.platform.now`, as a playtest pins it (`PLAYTEST_CLOCK`).
const CLOCK: &str = "1767225600000";
const SIZE: &str = "1280x720";
/// What a game opened plays first: its first screen is there to act on.
const FIRST: &str = "wait:0.5";

#[derive(Clone, Debug, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PlayReq {
    /// The steps to play, `action[:args];...`, each once the one before it is
    /// done: `ui:activate:#start;go:door;screenshot:door.png`. `help` lists
    /// them, `go` and `play` move the player, `quit` closes the game. None:
    /// open the game and say where it is.
    #[serde(default)]
    pub steps: Option<String>,
    /// Keep everything played since the game was opened: a test
    /// (`tests/<name>.og.ts`) or a video (`<name>.mp4`), which play the steps
    /// again and so find their way in a game that changed; or the input
    /// itself, tick by tick (`<name>.input.json`), which the step
    /// `replay:<name>.input.json` gives a game just opened: the same run to
    /// the bit, to compare its pictures before and after a change of looks.
    #[serde(default)]
    pub save: Option<String>,
    /// Frame size `WxH` the game opens at (1280x720).
    #[serde(default)]
    pub size: Option<String>,
    /// Open it in a window, at the pace of the clock, for someone to watch.
    #[serde(default)]
    pub headed: bool,
    /// Open it drawing every frame. Otherwise only the frames a picture
    /// needs are drawn: its own, and before it one every tenth of a second,
    /// or every tick while cloth, a fluid or thrown water moves. The ticks
    /// are the same, and so is what the pictures show.
    #[serde(default)]
    pub every_frame: bool,
    /// Open it without the type check.
    #[serde(default)]
    pub no_check: bool,
    /// Loopback probe port (47800 or `$OG_PROBE_PORT`): one game a port.
    #[serde(default)]
    pub port: Option<u16>,
}

/// A step and what came of it.
#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct Played {
    pub step: String,
    /// The ticks it began and was done at.
    pub from: u64,
    pub tick: u64,
    pub ok: bool,
    /// Why it failed.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub reason: String,
    /// The files it wrote.
    #[serde(default, rename(deserialize = "wrote"))]
    pub files: Vec<String>,
}

#[derive(Debug, Clone, Serialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct PlayAnswer {
    /// Whether every step was done.
    pub ok: bool,
    pub port: u16,
    /// Whether the game is still open, its clock standing at `tick`.
    pub open: bool,
    pub tick: u64,
    /// Ticks a second.
    pub rate: u32,
    pub steps: Vec<Played>,
    /// The steps after the one that failed.
    pub not_played: Vec<String>,
    /// GameDesc.facts now.
    pub facts: Value,
    /// What the game asserts (og.assert, the default invariants) and was
    /// first broken meanwhile: a saved test fails on it.
    pub violations: Vec<String>,
    /// What the game logged meanwhile, but for the steps' own lines.
    pub log: Vec<String>,
    pub log_file: String,
    /// The file `--save` wrote.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub saved: Option<String>,
}

/// A game this command opened.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Open {
    pid: u32,
    port: u16,
    log_file: PathBuf,
    /// Where its files go.
    out: PathBuf,
    opened_at_ms: u64,
    size: String,
    /// It answered, and its clock stands for the calls.
    ready: bool,
    /// The steps played since, as they were written.
    played: Vec<String>,
    /// The first step that failed after the game had gone on for it: what
    /// was played from there is no script.
    broken: Option<String>,
    /// What `--save` wrote since: no source of the game.
    saved: Vec<PathBuf>,
}

/// What the game was given since it was opened, a JSON line each.
fn given_path(root: &Path, port: u16) -> PathBuf {
    root.join(".og").join(format!("play-{port}.given.jsonl"))
}

fn state_path(root: &Path, port: u16) -> PathBuf {
    root.join(".og").join(format!("play-{port}.json"))
}

/// One `og play` at a time in a project.
fn lock(root: &Path) -> Result<File, String> {
    let dir = root.join(".og");
    fs::create_dir_all(&dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    let lock = (OpenOptions::new().create(true).read(true).write(true))
        .truncate(false)
        .open(dir.join("play.lock"))
        .map_err(|e| format!("cannot open the play lock: {e}"))?;
    lock.lock()
        .map_err(|e| format!("cannot take the play lock: {e}"))?;
    Ok(lock)
}

impl Open {
    fn read(root: &Path, port: u16) -> Option<Open> {
        serde_json::from_slice(&fs::read(state_path(root, port)).ok()?).ok()
    }

    fn write(&self, root: &Path) -> Result<(), String> {
        let path = state_path(root, self.port);
        let data = serde_json::to_vec_pretty(self).map_err(|e| e.to_string())?;
        og_cook::cook::atomic_write(&path, &data).map_err(|e| format!("{}: {e}", path.display()))
    }

    /// The log from byte `from`, at most its last 64 KiB.
    fn log(&self, from: u64) -> String {
        let read = || -> std::io::Result<String> {
            let mut file = File::open(&self.log_file)?;
            let end = file.metadata()?.len();
            file.seek(SeekFrom::Start(from.max(end.saturating_sub(MAX_LOG_BYTES))))?;
            let mut bytes = Vec::new();
            file.read_to_end(&mut bytes)?;
            Ok(String::from_utf8_lossy(&bytes).into_owned())
        };
        read().unwrap_or_default()
    }

    fn log_end(&self) -> u64 {
        fs::metadata(&self.log_file).map_or(0, |m| m.len())
    }

    /// The log's last lines, for a game that is gone.
    fn tail(&self) -> String {
        let log = self.log(0);
        let lines: Vec<&str> = log.lines().collect();
        lines[lines.len().saturating_sub(MAX_LOG_LINES)..].join("\n")
    }

    /// Ends it: asked first, then told.
    fn close(&self, root: &Path) {
        if answers(self.port) {
            let _ = probe::call_with_timeout(
                self.port,
                "commands",
                json!({ "script": "quit" }),
                Duration::from_secs(2),
            );
            gone(self.pid);
        }
        if alive(self.pid) {
            terminate(self.pid);
            gone(self.pid);
        }
        let _ = fs::remove_file(state_path(root, self.port));
        let _ = fs::remove_file(given_path(root, self.port));
    }
}

fn answers(port: u16) -> bool {
    probe::call_with_timeout(port, "tick", json!({}), Duration::from_secs(2))
        .is_ok_and(|a| a.get("result").is_some())
}

/// Waits a while for a process to end.
fn gone(pid: u32) {
    let giving_up = Instant::now() + Duration::from_secs(3);
    while Instant::now() < giving_up && alive(pid) {
        std::thread::sleep(Duration::from_millis(50));
    }
}

fn alive(pid: u32) -> bool {
    #[cfg(unix)]
    {
        // A process that exited and nobody reaped (its starter is gone and
        // the container has no init) still answers `kill(pid, 0)`: its stat
        // says it is a zombie, and it is not running.
        #[cfg(target_os = "linux")]
        if let Ok(stat) = fs::read_to_string(format!("/proc/{pid}/stat"))
            && stat
                .rsplit_once(')')
                .is_some_and(|(_, rest)| rest.trim_start().starts_with('Z'))
        {
            return false;
        }
        // SAFETY: `kill(pid, 0)` only checks process existence without sending a signal.
        unsafe { libc::kill(pid as libc::pid_t, 0) == 0 }
    }
    #[cfg(not(unix))]
    {
        Command::new("tasklist")
            .args(["/NH", "/FI", &format!("PID eq {pid}")])
            .output()
            .is_ok_and(|o| String::from_utf8_lossy(&o.stdout).contains(&pid.to_string()))
    }
}

fn terminate(pid: u32) {
    #[cfg(unix)]
    {
        // SAFETY: `open` started `pid`, in a session of its own, and recorded it.
        unsafe {
            libc::kill(-(pid as libc::pid_t), libc::SIGTERM);
        }
    }
    #[cfg(not(unix))]
    {
        let _ = Command::new("taskkill")
            .args(["/T", "/F", "/PID", &pid.to_string()])
            .output();
    }
}

/// `og run` of the project with the flags both a game being played and its
/// video take.
fn run_command(root: &Path, size: &str, out: &Path) -> Command {
    let mut cmd = Command::new(crate::action::cli::og_executable());
    cmd.arg("run").arg(root);
    cmd.args(["--clock", CLOCK, "--size", size, "--out"])
        .arg(out);
    cmd.stdin(Stdio::null());
    cmd
}

/// Starts the game, its clock standing before the first tick.
fn open(root: &Path, port: u16, req: &PlayReq) -> Result<Open, String> {
    if answers(port) {
        return Err(format!(
            "port {port} serves a game `og play` did not open; close it, or play on another with --port"
        ));
    }
    let log_file = root.join(".og").join(format!("play-{port}.log"));
    let log = File::create(&log_file).map_err(|e| format!("{}: {e}", log_file.display()))?;
    let err = log.try_clone().map_err(|e| e.to_string())?;
    let size = req.size.clone().unwrap_or_else(|| SIZE.into());
    let out = root.join("og-out").join("play");
    let mut cmd = run_command(root, &size, &out);
    cmd.args(["--port", &port.to_string(), "--commands", "pause"]);
    if !req.headed {
        cmd.arg("--headless");
        if !req.every_frame {
            cmd.arg("--capture-only");
        }
    }
    if req.no_check {
        cmd.arg("--no-check");
    }
    cmd.stdout(Stdio::from(log)).stderr(Stdio::from(err));
    #[cfg(unix)]
    {
        use std::os::unix::process::CommandExt;
        // SAFETY: `setsid()` is async-signal-safe and detaches the child into its own session.
        unsafe {
            cmd.pre_exec(|| {
                libc::setsid();
                Ok(())
            });
        }
    }
    let mut child = (cmd.spawn()).map_err(|e| format!("cannot start `og run`: {e}"))?;
    let game = Open {
        pid: child.id(),
        port,
        log_file,
        out,
        opened_at_ms: (SystemTime::now().duration_since(UNIX_EPOCH)).map_or(0, |d| d.as_millis())
            as u64,
        size,
        ready: false,
        played: Vec::new(),
        broken: None,
        saved: Vec::new(),
    };
    game.write(root)?;
    File::create(given_path(root, port)).map_err(|e| e.to_string())?;
    // It outlives this call; one that ends during it is reaped.
    std::thread::spawn(move || child.wait());
    Ok(game)
}

/// Waits until a game being opened answers, in this call or a later one when
/// this is cut short.
/// `first` is what it plays before the call's own steps, if anything.
fn wait_open(root: &Path, game: &mut Open, first: Option<&str>) -> Result<(), String> {
    // It waits for silence, not for the whole start: a first cook writes its
    // progress to the log for minutes, and a game that still writes is not stuck.
    let mut seen = 0;
    let mut deadline = Instant::now() + QUIET;
    let failed = loop {
        let end = game.log_end();
        if end != seen {
            (seen, deadline) = (end, Instant::now() + QUIET);
        }
        if answers(game.port) {
            // The hold is the calls' from here on.
            let script = std::iter::once("resume").chain(first);
            let script = script.collect::<Vec<_>>().join(";");
            let played = ask(game.port, json!({ "script": script, "hold": true }))
                .and_then(|_| settle(root, game.port, |_| ()));
            if let Err(e) = played {
                gone(game.pid);
                if alive(game.pid) {
                    return Err(e);
                }
                break "the game ended as it opened".to_owned();
            }
            game.played.extend(first.map(str::to_owned));
            game.ready = true;
            return game.write(root);
        }
        if !alive(game.pid) {
            break "the game did not open".to_owned();
        }
        if Instant::now() >= deadline {
            break format!(
                "the game did not open: nothing was written to its log for {} s",
                QUIET.as_secs()
            );
        }
        std::thread::sleep(Duration::from_millis(80));
    };
    terminate(game.pid);
    let _ = fs::remove_file(state_path(root, game.port));
    Err(format!("{failed}:\n{}", game.tail()))
}

/// One `steps` call's answer.
fn ask(port: u16, params: Value) -> Result<Value, String> {
    let mut answer = probe::call_with_timeout(port, "steps", params, SILENT)?;
    if let Some(e) = answer.get("error") {
        return Err(e["message"].as_str().unwrap_or("the probe failed").into());
    }
    let result = answer["result"].take();
    match result.get("refused").and_then(Value::as_str) {
        Some(why) => Err(why.to_owned()),
        None => Ok(result),
    }
}

/// Reads until no step is left, telling each as it is done: the last answer.
/// What the game was given meanwhile is kept for `--save`.
fn settle(root: &Path, port: u16, mut tell: impl FnMut(Played)) -> Result<Value, String> {
    let path = given_path(root, port);
    let mut kept = (OpenOptions::new().append(true).open(&path))
        .map_err(|e| format!("{}: {e}", path.display()))?;
    loop {
        let read = ask(port, json!({}))?;
        let given = read["given"].as_array().into_iter().flatten();
        kept.write_all(
            given
                .map(|g| format!("{g}\n"))
                .collect::<String>()
                .as_bytes(),
        )
        .map_err(|e| format!("{}: {e}", path.display()))?;
        for d in read["done"].as_array().into_iter().flatten() {
            tell(serde_json::from_value(d.clone()).map_err(|e| e.to_string())?);
        }
        if read["left"] == json!(0) {
            return Ok(read);
        }
        std::thread::sleep(Duration::from_millis(50));
    }
}

/// What of `texts` was played, for `--save`: a step that failed without the
/// game going on left nothing behind, and one that waited in vain waited.
fn keep(game: &mut Open, texts: &[String], steps: &[CommandStep], done: &[Played]) -> Vec<String> {
    let mut left: Vec<&Played> = done.iter().collect();
    let mut not_played = Vec::new();
    for (text, step) in texts.iter().zip(steps) {
        let name = step.to_string();
        let Some(i) = left.iter().position(|d| d.step == name) else {
            not_played.push(text.clone());
            continue;
        };
        let d = left.remove(i);
        if d.ok {
            game.played.push(text.clone());
        } else if d.tick > d.from && step.action == "wait" {
            game.played.push(format!("wait:{}", step.args[0]));
        } else if d.tick > d.from && step.action != "on" {
            game.broken.get_or_insert_with(|| text.clone());
        }
    }
    not_played
}

/// The newest file of the project written since the game was opened.
fn changed(root: &Path, game: &Open) -> Option<PathBuf> {
    const MADE: [&str; 5] = ["node_modules", "cooked", "dist", "og-out", "tests"];
    let mut dirs = vec![root.to_owned()];
    while let Some(dir) = dirs.pop() {
        for entry in fs::read_dir(&dir).ok()?.flatten() {
            let name = entry.file_name();
            let name = name.to_string_lossy();
            let Ok(meta) = entry.metadata() else { continue };
            if name.starts_with('.') || MADE.contains(&name.as_ref()) {
                continue;
            }
            if meta.is_dir() {
                dirs.push(entry.path());
            } else if (meta.modified().ok())
                .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
                .is_some_and(|t| t.as_millis() as u64 > game.opened_at_ms)
                && !game.saved.contains(&entry.path())
            {
                return entry.path().strip_prefix(root).ok().map(Path::to_owned);
            }
        }
    }
    None
}

/// The test that plays `game`'s steps.
fn test_file(game: &Open, name: &str) -> String {
    let mut out = String::from(
        "import { expect, test } from \"bun:test\";\nimport { runPlaytest } from \"@origingame/engine/playtest\";\n\n",
    );
    let _ = writeln!(out, "test({}, async () => {{", json!(name));
    out.push_str("  const run = await runPlaytest({\n");
    if game.size != SIZE {
        let _ = writeln!(out, "    size: {},", json!(game.size));
    }
    out.push_str("    commands: [\n");
    for step in game.played.iter().map(String::as_str).chain(["quit"]) {
        let _ = writeln!(out, "      {},", json!(step));
    }
    out.push_str("    ].join(\";\"),\n  });\n  expect(run.quit, \"played to the end\").toBe(true);\n}, 600_000);\n");
    out
}

/// Plays `game`'s steps again from the start, drawn into the video `to`.
fn film(root: &Path, game: &Open, tick: u64, rate: u32, to: &Path) -> Result<(), String> {
    let seconds = tick.div_ceil(u64::from(rate.max(1))) + 1;
    let dir = root.join(".og").join(format!("film-{}", game.port));
    let _ = fs::remove_dir_all(&dir);
    let script = format!(
        "record:start:play.mp4:{}:60:{seconds};{};record:stop;quit",
        game.size,
        game.played.join(";")
    );
    let ran = run_command(root, &game.size, &dir)
        .args(["--headless", "--no-check", "--commands", &script])
        .output()
        .map_err(|e| format!("cannot start `og run`: {e}"))?;
    let video = dir.join("play.mp4");
    let moved = if video.is_file() {
        fs::copy(&video, to)
            .map(|_| ())
            .map_err(|e| format!("{}: {e}", to.display()))
    } else {
        let err = String::from_utf8_lossy(&ran.stderr);
        let lines: Vec<&str> = err.lines().collect();
        Err(format!(
            "no video: {}",
            lines[lines.len().saturating_sub(8)..].join("\n")
        ))
    };
    let _ = fs::remove_dir_all(&dir);
    moved
}

/// Checks `--save` before anything is played.
fn save_path(ctx: &ProjectCtx, to: &str) -> Result<PathBuf, String> {
    let path = ctx.resolve_caller_path(to);
    let test = to.ends_with(".og.ts");
    if !test && !to.ends_with(".mp4") && !to.ends_with(".input.json") {
        return Err(format!(
            "--save {to}: name a test (`tests/<name>.og.ts`), a video (`<name>.mp4`) or the input itself (`<name>.input.json`)"
        ));
    }
    if test && path.exists() {
        return Err(format!(
            "--save {to}: it exists; name another, or delete it"
        ));
    }
    Ok(path)
}

fn save(root: &Path, game: &Open, tick: u64, rate: u32, path: &Path) -> Result<(), String> {
    let name = path.file_name().unwrap_or_default().to_string_lossy();
    let input = name.ends_with(".input.json");
    if let Some(dir) = path.parent() {
        fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    }
    if input {
        let given = given_path(root, game.port);
        let lines = fs::read_to_string(&given).map_err(|e| format!("{}: {e}", given.display()))?;
        let given = lines.lines().collect::<Vec<_>>().join(",\n");
        let take = format!("{{\"ticks\":{tick},\"given\":[\n{given}\n]}}\n");
        return fs::write(path, take).map_err(|e| format!("{}: {e}", path.display()));
    }
    match name.strip_suffix(".og.ts") {
        Some(name) => {
            fs::write(path, test_file(game, name)).map_err(|e| format!("{}: {e}", path.display()))
        }
        None => film(root, game, tick, rate, path),
    }
}

/// The assertions first violated since the last call.
fn violations(port: u16) -> Vec<String> {
    let answer = probe::call_with_timeout(port, "assertion_events", json!({}), SILENT);
    let events = answer.map(|mut a| a["result"]["events"].take());
    (events.unwrap_or_default().as_array().into_iter().flatten())
        .filter(|e| e["outcome"] == "violated")
        .map(|e| {
            let text = |key: &str| e[key].as_str().unwrap_or_default();
            let on = match text("entity") {
                "" => String::new(),
                entity => format!(" on {entity}"),
            };
            let seen = match &e["value"] {
                Value::Null => &e["details"],
                value => value,
            };
            let (name, message) = (text("name"), text("message"));
            format!("tick {}: {name}{on}: {message} ({seen})", e["tick"])
        })
        .collect()
}

/// The lines the steps' own report does not already say.
fn told(log: &str, steps: &[Played]) -> Vec<String> {
    let said = |line: &str| {
        // A value read is what the step was for.
        if let Some(rest) = line.strip_prefix("INFO tick ") {
            return !rest
                .split_once(": ")
                .is_some_and(|(_, t)| t.starts_with("get "));
        }
        steps.iter().filter(|s| !s.ok).any(|s| {
            let action = s.step.split(':').next().unwrap_or_default();
            (line.strip_prefix(&format!("WARN tick {}: ", s.tick))).is_some_and(|text| {
                text.starts_with("expect ")
                    || text.starts_with(&format!("{action}: "))
                    || text.contains(&s.reason)
            })
        })
    };
    let lines: Vec<&str> = (log.lines())
        .filter(|l| !l.trim().is_empty() && !l.starts_with("tick ") && !said(l))
        .collect();
    let first = lines.len().saturating_sub(MAX_LOG_LINES);
    lines[first..].iter().map(|l| (*l).to_owned()).collect()
}

fn human(
    a: &PlayAnswer,
    opened: bool,
    unsaved: bool,
    unchecked: bool,
    stale: Option<&Path>,
) -> String {
    let rate = f64::from(a.rate.max(1));
    let mut out = String::new();
    for s in &a.steps {
        let took = (s.tick.saturating_sub(s.from)) as f64 / rate;
        let _ = write!(out, "{} {}", if s.ok { "done  " } else { "FAILED" }, s.step);
        if took > 0.0 {
            let _ = write!(out, "  ({took:.1} s)");
        }
        out.push('\n');
        if !s.reason.is_empty() {
            let _ = writeln!(out, "       {}", s.reason);
        }
        for f in &s.files {
            let _ = writeln!(out, "       {f}");
        }
    }
    if !a.not_played.is_empty() {
        let _ = writeln!(out, "not played: {}", a.not_played.join("; "));
    }
    for v in &a.violations {
        let _ = writeln!(out, "assertion failed at {v}");
    }
    for l in &a.log {
        let _ = writeln!(out, "log: {l}");
    }
    if let Some(f) = &a.saved {
        let _ = writeln!(out, "saved {f}");
        if unchecked {
            out.push_str("it checks that every step is done, not what came of them: play a step such as `expect:state:<fact>==<value>` before saving, and it checks that too\n");
        }
    }
    if unsaved {
        out.push_str("not saved: a step failed\n");
    }
    if let Some(f) = stale {
        let _ = writeln!(
            out,
            "{} changed since the game was opened, which still plays as it was; `og play quit` first, to play the change",
            f.display()
        );
    }
    let at = format!("tick {} ({:.1} s)", a.tick, a.tick as f64 / rate);
    if a.open {
        let _ = writeln!(out, "the game stands at {at}; facts {}", a.facts);
        if opened || a.steps.is_empty() {
            let _ = writeln!(
                out,
                "it waits for the next `og play \"<steps>\"` (`og play help` lists them; `og play quit` closes it); log {}",
                a.log_file
            );
        }
    } else {
        let _ = writeln!(out, "the game is closed, at {at}; facts {}", a.facts);
    }
    out
}

pub struct PlayAction;

impl Action for PlayAction {
    type Req = PlayReq;
    type Resp = PlayAnswer;
    const NAME: &'static str = "play";
    const CLI_PATH: &'static str = "play";
    const SUMMARY: &'static str =
        "Play the game by steps, a call at a time: it stays open, its clock standing between calls";
    const SCOPE: Scope = Scope::Author;
    const POSITIONALS: &'static [PositionalArg] = &[PositionalArg {
        field: "steps",
        required: false,
        variadic: false,
    }];

    fn run(&self, ctx: &ProjectCtx, req: PlayReq) -> Result<ActionOutput<PlayAnswer>, OgCliError> {
        let invalid = |e: String| OgCliError::new("CLI_INVALID_ARGS", e);
        let failed = |e: String| OgCliError::new("PLAY_FAILED", e);
        let root = ctx.require_root()?;
        let port = (req.port)
            .or_else(|| std::env::var("OG_PROBE_PORT").ok()?.parse().ok())
            .unwrap_or(probe::DEFAULT_PORT);
        let script = req.steps.as_deref().unwrap_or("");
        let mut steps = command::parse(script).map_err(|e| invalid(e.to_string()))?;
        let mut texts = command::texts(script);
        let quit = steps.last().is_some_and(|s| s.action == "quit");
        if quit {
            steps.pop();
            texts.pop();
        }
        if steps.iter().any(|s| s.action == "quit") {
            return Err(invalid("`quit` closes the game: write it last".into()));
        }
        let to = (req.save.as_deref().map(|to| save_path(ctx, to)).transpose()).map_err(invalid)?;

        let _lock = lock(root).map_err(failed)?;
        let open_now = Open::read(root, port).filter(|g| {
            let live = alive(g.pid);
            if !live {
                let _ = fs::remove_file(state_path(root, port));
            }
            live
        });
        let opened = open_now.is_none();
        let mut game = match open_now {
            Some(game) => {
                if req.size.as_ref().is_some_and(|s| *s != game.size) {
                    return Err(invalid(format!(
                        "the game is open at {}; `og play quit` first, to open it at another size",
                        game.size
                    )));
                }
                game
            }
            None if quit && steps.is_empty() && to.is_none() => {
                return Err(failed(format!("no game is open on port {port}")));
            }
            None => open(root, port, &req).map_err(failed)?,
        };
        // Input is what it was, whatever came of the steps.
        if let Some(step) = game.broken.as_ref()
            && to
                .as_ref()
                .is_some_and(|p| !p.to_string_lossy().ends_with(".input.json"))
        {
            return Err(failed(format!(
                "nothing is played or saved: `{step}` failed after the game had gone on for it; `og play quit`, then play it again without that step"
            )));
        }
        if !game.ready && !(quit && steps.is_empty()) {
            // A recording begins at the game's first tick.
            let replays =
                (steps.iter().find(|s| s.action != "on")).is_some_and(|s| s.action == "replay");
            wait_open(root, &mut game, (!replays).then_some(FIRST)).map_err(failed)?;
        }

        if !game.ready {
            game.close(root);
            return Err(failed(
                "the game was still being opened; it is closed".into(),
            ));
        }
        let from = game.log_end();
        let mut done: Vec<Played> = Vec::new();
        let asked = if steps.is_empty() {
            json!({ "hold": true })
        } else {
            json!({ "script": texts.join(";"), "hold": true })
        };
        let last = ask(port, asked).and_then(|_| {
            settle(root, port, |mut step| {
                step.files = (step.files.iter())
                    .map(|f| game.out.join(f))
                    .filter(|f| f.is_file())
                    .map(|f| f.display().to_string())
                    .collect();
                done.push(step);
            })
        });
        let last = match last {
            Ok(last) => last,
            Err(e) => {
                gone(game.pid);
                if alive(game.pid) {
                    return Err(failed(e));
                }
                let _ = fs::remove_file(state_path(root, port));
                return Err(failed(format!("the game ended:\n{}", game.tail())));
            }
        };
        let not_played = keep(&mut game, &texts, &steps, &done);
        game.write(root).map_err(failed)?;
        let facts = probe::call_with_timeout(port, "state", json!({}), SILENT)
            .map(|mut a| a["result"]["facts"].take())
            .unwrap_or_default();
        let ok = done.iter().all(|d| d.ok);
        let mut answer = PlayAnswer {
            ok,
            port,
            open: true,
            tick: last["tick"].as_u64().unwrap_or(0),
            rate: last["rate"].as_u64().unwrap_or(60) as u32,
            log: told(&game.log(from), &done),
            log_file: game.log_file.display().to_string(),
            steps: done,
            not_played,
            facts,
            violations: violations(port),
            saved: None,
        };
        let stale = (!opened).then(|| changed(root, &game)).flatten();
        let unsaved = to.is_some() && !ok;
        let unchecked = to
            .as_ref()
            .is_some_and(|p| p.extension().is_some_and(|e| e == "ts"))
            && !(game.played.iter())
                .any(|s| s.starts_with("expect:") || s.starts_with("invariant:"));
        if let Some(path) = to.filter(|_| ok) {
            save(root, &game, answer.tick, answer.rate, &path).map_err(failed)?;
            answer.saved = Some(path.display().to_string());
            game.saved.push(path);
            game.write(root).map_err(failed)?;
        }
        if quit {
            game.close(root);
            answer.open = false;
        }
        let text = human(&answer, opened, unsaved, unchecked, stale.as_deref());
        let images: Vec<PathBuf> = (answer.steps.iter())
            .flat_map(|s| &s.files)
            .filter(|f| f.ends_with(".png"))
            .map(PathBuf::from)
            .collect();
        Ok(ActionOutput::new(answer)
            .with_images(images)
            .with_human(text)
            .with_exit_code(u8::from(!ok)))
    }
}
