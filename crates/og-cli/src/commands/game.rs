//! Pure-Rust shell-less background game lifecycle (`og game start|status|logs|stop`).
//!
//! Starts a probe-enabled game process detached under `<project>/.og/game-<port>.json`,
//! exposes status and bounded log tailing (64 KiB), and stops only processes recorded
//! by this manager (never killing unowned PIDs).

use crate::commands::probe;
use og_core::reflect::source::schemars::{self, JsonSchema};
use serde::{Deserialize, Serialize};
use serde_json::json;
use std::fs::{self, File, OpenOptions};
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

const MAX_LOG_BYTES: u64 = 64 * 1024;
pub(crate) const DEFAULT_START_TIMEOUT_SECS: u64 = 30;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct GameRecord {
    pid: u32,
    port: u16,
    log_file: String,
    started_at_ms: u64,
    engine_build: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct GameStatus {
    pub running: bool,
    pub ready: bool,
    pub port: u16,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub pid: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tick: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub log_file: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub engine_build: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct GameLogs {
    pub port: u16,
    pub log_file: String,
    pub bytes: usize,
    pub text: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct GameStop {
    pub stopped: bool,
    pub port: u16,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub pid: Option<u32>,
    pub method: String,
}

fn project_root(root: &Path) -> Result<PathBuf, String> {
    let abs = root
        .canonicalize()
        .map_err(|e| format!("{}: {e}", root.display()))?;
    abs.ancestors()
        .find(|p| p.join("og-project.json").is_file())
        .map(Path::to_path_buf)
        .ok_or_else(|| format!("{}: no og-project.json found", abs.display()))
}

fn state_path(root: &Path, port: u16) -> PathBuf {
    root.join(".og").join(format!("game-{port}.json"))
}

fn log_path(root: &Path, port: u16) -> PathBuf {
    root.join(".og").join(format!("game-{port}.log"))
}

fn lock_game(root: &Path) -> Result<File, String> {
    let dir = root.join(".og");
    fs::create_dir_all(&dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    let lock = OpenOptions::new()
        .create(true)
        .read(true)
        .write(true)
        .truncate(false)
        .open(dir.join("game.lock"))
        .map_err(|e| format!("cannot open game lock: {e}"))?;
    lock.lock()
        .map_err(|e| format!("cannot acquire game lock: {e}"))?;
    Ok(lock)
}

fn read_record(root: &Path, port: u16) -> Option<GameRecord> {
    let bytes = fs::read(state_path(root, port)).ok()?;
    serde_json::from_slice(&bytes).ok()
}

fn write_record(root: &Path, record: &GameRecord) -> Result<(), String> {
    let path = state_path(root, record.port);
    let data = serde_json::to_vec_pretty(record).map_err(|e| e.to_string())?;
    og_cook::cook::atomic_write(&path, &data).map_err(|e| format!("{}: {e}", path.display()))
}

fn read_log_tail(path: &Path, tail_lines: Option<usize>) -> Result<(usize, String), String> {
    let mut file = match File::open(path) {
        Ok(f) => f,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok((0, String::new())),
        Err(e) => return Err(format!("{}: {e}", path.display())),
    };
    let len = file.metadata().map_err(|e| e.to_string())?.len();
    let start = len.saturating_sub(MAX_LOG_BYTES);
    if start > 0 {
        file.seek(SeekFrom::Start(start))
            .map_err(|e| e.to_string())?;
    }
    let mut buf = Vec::new();
    file.read_to_end(&mut buf).map_err(|e| e.to_string())?;
    let mut text = String::from_utf8_lossy(&buf).into_owned();
    if let Some(n) = tail_lines {
        let lines: Vec<&str> = text.lines().collect();
        let skip = lines.len().saturating_sub(n);
        text = lines[skip..].join("\n");
    }
    let bytes = text.len();
    Ok((bytes, text))
}

fn probe_ready(port: u16) -> Option<(Option<u64>, Option<String>)> {
    let hello =
        probe::call_with_timeout(port, "hello", json!({}), Duration::from_millis(400)).ok()?;
    if hello.get("error").is_some() {
        return None;
    }
    let build = hello
        .pointer("/result/hostBuildId")
        .or_else(|| hello.pointer("/result/build"))
        .and_then(|v| v.as_str())
        .map(str::to_owned);
    let tick = probe::call_with_timeout(port, "tick", json!({}), Duration::from_millis(400))
        .ok()
        .and_then(|v| v.get("result").and_then(|r| r.as_u64()));
    Some((tick, build))
}

fn pid_alive(pid: u32) -> bool {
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
        let _ = pid;
        false
    }
}

fn terminate_owned_pid(pid: u32) {
    #[cfg(unix)]
    {
        // SAFETY: `pid` was spawned by `game::start` and recorded in `.og/game-<port>.json`.
        unsafe {
            libc::kill(pid as libc::pid_t, libc::SIGTERM);
        }
    }
    #[cfg(not(unix))]
    {
        let _ = pid;
    }
}

/// Start a detached probe-enabled game process for `root` on `port`, giving
/// up once it has written nothing to its log for `timeout_secs`.
pub fn start(
    root: &Path,
    port: u16,
    timeout_secs: u64,
    headless: bool,
    no_check: bool,
) -> Result<GameStatus, String> {
    if port == 0 {
        return Err("port must be between 1 and 65535".into());
    }
    let root = project_root(root)?;
    let _lock = lock_game(&root)?;

    if let Some(existing) = read_record(&root, port) {
        if probe_ready(port).is_some() || pid_alive(existing.pid) {
            return Err(format!(
                "game already running on port {port} (pid {}); stop it with `og game stop --port {port}` first",
                existing.pid
            ));
        }
        let _ = fs::remove_file(state_path(&root, port));
    } else if probe_ready(port).is_some() {
        return Err(format!(
            "port {port} is already serving a probe owned by another process"
        ));
    }

    let log_file = log_path(&root, port);
    let log_out = OpenOptions::new()
        .create(true)
        .write(true)
        .truncate(true)
        .open(&log_file)
        .map_err(|e| format!("{}: {e}", log_file.display()))?;
    let log_err = log_out.try_clone().map_err(|e| e.to_string())?;

    let exe = crate::action::cli::og_executable();
    let mut cmd = Command::new(exe);
    cmd.arg("run")
        .arg(&root)
        .arg("--port")
        .arg(port.to_string());
    if headless {
        cmd.arg("--headless");
    }
    if no_check {
        cmd.arg("--no-check");
    }
    cmd.stdin(Stdio::null())
        .stdout(Stdio::from(log_out))
        .stderr(Stdio::from(log_err));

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

    let mut child = cmd
        .spawn()
        .map_err(|e| format!("failed to spawn background game: {e}"))?;
    let pid = child.id();
    let started_at_ms = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0);
    let record = GameRecord {
        pid,
        port,
        log_file: log_file.to_string_lossy().into_owned(),
        started_at_ms,
        engine_build: og_core::build_identity::engine().to_string(),
    };
    write_record(&root, &record)?;

    // The wait is for silence, not for the whole start: a first cook writes
    // its progress to the log for minutes, and a game that is still writing
    // is not stuck.
    let quiet = Duration::from_secs(timeout_secs.max(1));
    let log_len = || fs::metadata(&log_file).map(|m| m.len()).unwrap_or(0);
    let mut seen = log_len();
    let mut deadline = Instant::now() + quiet;
    loop {
        let len = log_len();
        if len != seen {
            seen = len;
            deadline = Instant::now() + quiet;
        }
        if let Some((tick, build)) = probe_ready(port) {
            return Ok(GameStatus {
                running: true,
                ready: true,
                port,
                pid: Some(pid),
                tick,
                log_file: Some(record.log_file),
                engine_build: build.or(Some(record.engine_build)),
            });
        }
        if let Ok(Some(exit)) = child.try_wait() {
            let _ = fs::remove_file(state_path(&root, port));
            let (_, tail) = read_log_tail(&log_file, Some(40)).unwrap_or((0, String::new()));
            return Err(format!(
                "game exited early ({exit}) before probe became ready on port {port}:\n{tail}"
            ));
        }
        if Instant::now() >= deadline {
            let _ = child.kill();
            let _ = child.wait();
            let _ = fs::remove_file(state_path(&root, port));
            let (_, tail) = read_log_tail(&log_file, Some(40)).unwrap_or((0, String::new()));
            return Err(format!(
                "no probe on port {port} and nothing written to the log for {timeout_secs}s:\n{tail}"
            ));
        }
        std::thread::sleep(Duration::from_millis(80));
    }
}

/// Inspect status of a managed background game on `port`.
pub fn status(root: &Path, port: u16) -> Result<GameStatus, String> {
    let root = project_root(root)?;
    let record = read_record(&root, port);
    let ready = probe_ready(port);
    let pid = record.as_ref().map(|r| r.pid);
    let alive = pid.is_some_and(pid_alive);
    let running = ready.is_some() || alive;
    Ok(GameStatus {
        running,
        ready: ready.is_some(),
        port,
        pid,
        tick: ready.as_ref().and_then(|(t, _)| *t),
        log_file: record.as_ref().map(|r| r.log_file.clone()),
        engine_build: ready
            .and_then(|(_, b)| b)
            .or_else(|| record.map(|r| r.engine_build)),
    })
}

/// Read up to 64 KiB of recent logs from a managed background game on `port`.
pub fn logs(root: &Path, port: u16, tail_lines: Option<usize>) -> Result<GameLogs, String> {
    let root = project_root(root)?;
    let path = read_record(&root, port)
        .map(|r| PathBuf::from(r.log_file))
        .unwrap_or_else(|| log_path(&root, port));
    let (bytes, text) = read_log_tail(&path, tail_lines)?;
    Ok(GameLogs {
        port,
        log_file: path.to_string_lossy().into_owned(),
        bytes,
        text,
    })
}

/// Stop a managed background game on `port`. Refuses to kill unowned processes.
pub fn stop(root: &Path, port: u16) -> Result<GameStop, String> {
    let root = project_root(root)?;
    let _lock = lock_game(&root)?;
    let Some(record) = read_record(&root, port) else {
        return Ok(GameStop {
            stopped: false,
            port,
            pid: None,
            method: "not-managed".into(),
        });
    };

    let mut method = "already-exited".to_string();
    if probe_ready(port).is_some() {
        let _ = probe::call_with_timeout(
            port,
            "commands",
            json!({ "script": "0:quit" }),
            Duration::from_secs(2),
        );
        method = "probe-quit".into();
        let deadline = Instant::now() + Duration::from_secs(2);
        while Instant::now() < deadline && pid_alive(record.pid) {
            std::thread::sleep(Duration::from_millis(50));
        }
    }
    if pid_alive(record.pid) {
        terminate_owned_pid(record.pid);
        method = "signal".into();
        let deadline = Instant::now() + Duration::from_secs(2);
        while Instant::now() < deadline && pid_alive(record.pid) {
            std::thread::sleep(Duration::from_millis(50));
        }
    }
    let _ = fs::remove_file(state_path(&root, port));
    Ok(GameStop {
        stopped: !pid_alive(record.pid),
        port,
        pid: Some(record.pid),
        method,
    })
}
