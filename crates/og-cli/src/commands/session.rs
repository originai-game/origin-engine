//! An optional worktree-local host. Refusal falls back before execution;
//! loss of an accepted request never retries a command with side effects.

use std::path::Path;
use std::process::{Command, ExitCode};

/// Flags that require a dedicated process rather than the resident session host.
/// Kept in exact parity with `REJECTED_SESSION_FLAGS` in `packages/engine/src/node/session.ts`.
pub(crate) const REJECTED_SESSION_FLAGS: &[&str] = &[
    "--handoff",
    "--port",
    "--project",
    "--realtime",
    "--restore",
    "--room",
    "--shared",
    "--shared-token-file",
    "--trace-append",
    "--watch",
    "--watch-refresh",
];

#[cfg(unix)]
mod local {
    use super::*;
    use crate::project;
    use serde::Deserialize;
    use std::collections::BTreeMap;
    use std::fs::{self, OpenOptions};
    use std::hash::{Hash, Hasher};
    use std::io::{BufRead, BufReader, Read, Seek, Write};
    use std::os::unix::ffi::OsStrExt;
    use std::os::unix::fs::{DirBuilderExt, MetadataExt, OpenOptionsExt, PermissionsExt};
    use std::os::unix::net::UnixStream;
    use std::path::PathBuf;
    use std::process::Stdio;

    /// One host per worktree and environment. A host serves only commands
    /// with its own environment (session.ts), so commands that differ in it
    /// (a test's OG_RENDERER, a terminal's variables) each start their own
    /// host instead of finding another's and running alone. The variables
    /// the shell changes per command are left out, as session.ts does.
    pub(crate) fn directory(project: &Path) -> Result<PathBuf, String> {
        let worktree = project
            .ancestors()
            .find(|path| path.join(".git").exists())
            .unwrap_or(project);
        let mut hash = std::hash::DefaultHasher::new();
        worktree.hash(&mut hash);
        std::env::vars_os()
            .filter(|(key, _)| !["_", "SHLVL", "PWD", "OLDPWD"].iter().any(|k| key == k))
            .collect::<BTreeMap<_, _>>()
            .hash(&mut hash);
        let key = format!("{:016x}", hash.finish());
        // SAFETY: `geteuid()` is a pure POSIX query with no memory preconditions.
        let uid = unsafe { libc::geteuid() };
        // SAFETY: `sockaddr_un` is a C POD struct of integer fields/arrays, so all-zero is valid.
        let limit = unsafe { std::mem::zeroed::<libc::sockaddr_un>() }
            .sun_path
            .len();
        let candidates = std::env::var_os("XDG_RUNTIME_DIR")
            .map(PathBuf::from)
            .into_iter()
            .chain([std::env::temp_dir(), PathBuf::from("/tmp")]);
        let mut reason = "no absolute runtime directory".to_string();
        for base in candidates.filter(|base| base.is_absolute()) {
            let root = base.join(format!("og-{uid}"));
            let dir = root.join(&key);
            // sun_path includes the terminating NUL. Count encoded bytes,
            // not characters; Darwin's limit is smaller than Linux's.
            if dir.join("host.sock").as_os_str().as_bytes().len() >= limit {
                reason = format!("{} exceeds sun_path's {limit} bytes", dir.display());
                continue;
            }
            let private = || -> std::io::Result<()> {
                match fs::DirBuilder::new().mode(0o700).create(&root) {
                    Ok(()) => {}
                    Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {}
                    Err(e) => return Err(e),
                }
                let metadata = fs::symlink_metadata(&root)?;
                if !metadata.is_dir() || metadata.uid() != uid || metadata.mode() & 0o077 != 0 {
                    return Err(std::io::Error::other(
                        "session runtime directory is not private to this user",
                    ));
                }
                Ok(())
            };
            match private() {
                Ok(()) => return Ok(dir),
                Err(e) => reason = format!("{}: {e}", root.display()),
            }
        }
        Err(format!(
            "cannot place session socket within sun_path's {limit}-byte limit: {reason}"
        ))
    }

    // A local build identity, not a cook-cache key. Replaced binaries and
    // edited host sources invalidate the host, even at the same version.
    pub(crate) fn build(package: &Path) -> Result<String, String> {
        fn stamp(path: &Path, hash: &mut impl Hasher) -> std::io::Result<()> {
            path.hash(hash);
            let m = fs::metadata(path)
                .map_err(|e| std::io::Error::new(e.kind(), format!("{}: {e}", path.display())))?;
            (
                m.dev(),
                m.ino(),
                m.len(),
                m.mtime(),
                m.mtime_nsec(),
                m.ctime(),
                m.ctime_nsec(),
            )
                .hash(hash);
            if m.is_dir() {
                let mut entries = fs::read_dir(path)?.collect::<Result<Vec<_>, _>>()?;
                entries.sort_by_key(|entry| entry.file_name());
                for entry in entries {
                    stamp(&entry.path(), hash)?;
                }
            }
            Ok(())
        }
        let mut hash = std::hash::DefaultHasher::new();
        let exe = std::env::current_exe().map_err(|e| e.to_string())?;
        stamp(&exe, &mut hash).map_err(|e| e.to_string())?;
        stamp(&package.join("src"), &mut hash).map_err(|e| e.to_string())?;
        let os = if cfg!(target_os = "macos") {
            "darwin"
        } else {
            std::env::consts::OS
        };
        let arch = if cfg!(target_arch = "aarch64") {
            "arm64"
        } else {
            "x64"
        };
        let addon = std::env::var_os("OG_NATIVE_ADDON")
            .map(PathBuf::from)
            .unwrap_or_else(|| package.join(format!("native/origin-engine.{os}-{arch}.node")));
        stamp(&addon, &mut hash).map_err(|e| e.to_string())?;
        Ok(format!("{:016x}", hash.finish()))
    }

    #[derive(Deserialize)]
    #[serde(tag = "event", rename_all = "lowercase")]
    enum Event {
        Accepted,
        Busy,
        Stdout { text: String },
        Stderr { text: String },
        Exit { code: u8 },
        Rejected { reason: String },
    }

    pub(crate) fn connect(project: &Path) -> Result<UnixStream, String> {
        use std::os::unix::process::CommandExt;
        use std::time::{Duration, Instant};
        let dir = directory(project)?;
        let socket = dir.join("host.sock");
        match UnixStream::connect(&socket) {
            Ok(stream) => return Ok(stream),
            Err(e)
                if matches!(
                    e.kind(),
                    std::io::ErrorKind::NotFound | std::io::ErrorKind::ConnectionRefused
                ) => {}
            Err(e) => return Err(e.to_string()),
        }
        // Start races converge on the host's inherited file lock.
        // Detached descriptors keep a caller's output pipe from staying open.
        // An unlinked file captures startup errors without a pipe held open
        // for the lifetime of the resident host, or competing starters sharing
        // and truncating each other's diagnostics.
        use std::sync::atomic::{AtomicU64, Ordering};
        static START: AtomicU64 = AtomicU64::new(0);
        fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
        fs::set_permissions(&dir, fs::Permissions::from_mode(0o700)).map_err(|e| e.to_string())?;
        let lock = OpenOptions::new()
            .create(true)
            .truncate(false)
            .read(true)
            .write(true)
            .mode(0o600)
            .open(dir.join("host.lock"))
            .map_err(|e| e.to_string())?;
        let deadline = Instant::now() + Duration::from_secs(10);
        while let Err(error) = lock.try_lock() {
            if let Ok(stream) = UnixStream::connect(&socket) {
                return Ok(stream);
            }
            if Instant::now() >= deadline {
                return Err(format!(
                    "resident host is still starting or retiring: {error}"
                ));
            }
            std::thread::sleep(Duration::from_millis(20));
        }
        if let Ok(stream) = UnixStream::connect(&socket) {
            return Ok(stream);
        }
        if socket.exists() {
            fs::remove_file(&socket).map_err(|e| e.to_string())?;
        }
        let inputs = dir.join("inputs");
        if inputs.exists() {
            fs::remove_dir_all(&inputs).map_err(|e| e.to_string())?;
        }
        let package = project::engine_package(Some(project)).ok_or(project::NO_ENGINE)?;
        let log = dir.join(format!(
            "startup-{}-{}.log",
            std::process::id(),
            START.fetch_add(1, Ordering::Relaxed)
        ));
        let mut errors = OpenOptions::new()
            .create_new(true)
            .read(true)
            .write(true)
            .mode(0o600)
            .open(&log)
            .map_err(|e| e.to_string())?;
        fs::remove_file(&log).map_err(|e| e.to_string())?;
        // The host inherits the locked descriptor for its entire lifetime.
        // No private CLI grammar or recursive session warm invocation exists.
        let mut cmd = project::bun(&package, "src/node/session.ts");
        cmd.arg(&socket).arg(build(&package)?);
        if let Ok(workers) = std::env::var("OG_SESSION_WORKERS")
            && !workers.is_empty()
        {
            cmd.arg("--workers").arg(workers);
        }
        let mut child = cmd
            .stdin(Stdio::from(lock))
            .stdout(Stdio::null())
            .stderr(Stdio::from(errors.try_clone().map_err(|e| e.to_string())?))
            .process_group(0)
            .spawn()
            .map_err(|e| format!("cannot start session: {e}"))?;
        let deadline = Instant::now() + Duration::from_secs(10);
        loop {
            if let Ok(stream) = UnixStream::connect(&socket) {
                // Reap this host if the caller is long lived; it is
                // otherwise adopted by the OS when the CLI exits.
                std::thread::spawn(move || {
                    let _ = child.wait();
                });
                return Ok(stream);
            }
            if let Some(status) = child.try_wait().map_err(|e| e.to_string())? {
                errors.rewind().map_err(|e| e.to_string())?;
                let mut reason = String::new();
                errors
                    .take(4096)
                    .read_to_string(&mut reason)
                    .map_err(|e| e.to_string())?;
                return Err(format!(
                    "session exited before becoming ready ({status}); no command was sent: {}",
                    reason.trim()
                ));
            }
            if Instant::now() >= deadline {
                std::thread::spawn(move || {
                    let _ = child.wait();
                });
                return Err(
                    "session did not become ready within 10 seconds; no command was sent".into(),
                );
            }
            std::thread::sleep(Duration::from_millis(20));
        }
    }

    pub fn try_run(
        project: &Path,
        package: &Path,
        command: &Command,
    ) -> Result<Option<ExitCode>, String> {
        if std::env::var("OG_SESSION").as_deref() == Ok("0")
            || !package.join("src/node/session.ts").is_file()
        {
            return Ok(None);
        }
        let argv = command
            .get_args()
            .skip(1)
            .map(|arg| arg.to_string_lossy().into_owned())
            .collect::<Vec<_>>();
        if argv
            .iter()
            .any(|arg| REJECTED_SESSION_FLAGS.contains(&arg.as_str()))
        {
            return Ok(None);
        }
        let kind = if command.get_args().next().is_some_and(|script| {
            Path::new(script).file_name() == Some(std::ffi::OsStr::new("ui-run.ts"))
        }) {
            "ui"
        } else {
            "run"
        };
        // The environment the command's script runs with: og's, with what
        // the command sets or clears (OG_ENGINE_BUILD, project::bun), as
        // the host that runs it was started with.
        let mut env = std::env::vars().collect::<BTreeMap<_, _>>();
        for (key, value) in command.get_envs() {
            let key = key.to_string_lossy().into_owned();
            match value {
                Some(value) => env.insert(key, value.to_string_lossy().into_owned()),
                None => env.remove(&key),
            };
        }
        let mut socket = connect(project)?;
        let call = serde_json::json!({
            "kind": kind,
            "build": build(package)?,
            "cwd": std::env::current_dir().map_err(|e| e.to_string())?,
            "env": env,
            "argv": argv,
        });
        writeln!(socket, "{call}").map_err(|e| {
            format!("session request interrupted; outcome unknown, not retried: {e}")
        })?;
        let mut accepted = false;
        for line in BufReader::new(socket).take(20 * 1024 * 1024).lines() {
            let line = line
                .map_err(|e| format!("session disconnected; outcome unknown, not retried: {e}"))?;
            let event: Event = serde_json::from_str(&line)
                .map_err(|e| format!("invalid session reply; not retried: {e}"))?;
            match event {
                Event::Accepted if !accepted => accepted = true,
                Event::Accepted => return Err("session accepted twice; not retried".into()),
                Event::Busy if !accepted => {}
                Event::Busy => return Err("session busy after accepting; not retried".into()),
                Event::Stdout { text } => std::io::stdout()
                    .write_all(text.as_bytes())
                    .map_err(|e| e.to_string())?,
                Event::Stderr { text } => std::io::stderr()
                    .write_all(text.as_bytes())
                    .map_err(|e| e.to_string())?,
                Event::Exit { code } => return Ok(Some(ExitCode::from(code))),
                Event::Rejected { .. } if accepted => {
                    return Err(
                        "session rejected after accepting; outcome unknown, not retried".into(),
                    );
                }
                Event::Rejected { reason } => {
                    eprintln!("og session: {reason}; running alone");
                    return Ok(None);
                }
            }
        }
        Err("session disconnected before its result; outcome unknown, not retried".into())
    }
}

pub fn try_run(
    project: &Path,
    package: &Path,
    command: &Command,
) -> Result<Option<ExitCode>, String> {
    #[cfg(unix)]
    return local::try_run(project, package, command);
    #[cfg(not(unix))]
    {
        let _ = (project, package, command);
        Ok(None)
    }
}

/// Give each playtest harness the same host without changing its environment.
pub fn playtest_args(project: &Path, package: &Path) -> Result<Vec<std::ffi::OsString>, String> {
    #[cfg(unix)]
    {
        if std::env::var("OG_SESSION").as_deref() != Ok("0")
            && package.join("src/node/session.ts").is_file()
        {
            let socket = local::directory(project)?.join("host.sock");
            drop(local::connect(project)?);
            return Ok(vec![
                "--session-socket".into(),
                socket.into_os_string(),
                "--session-build".into(),
                local::build(package)?.into(),
            ]);
        }
    }
    #[cfg(not(unix))]
    let _ = (project, package);
    Ok(Vec::new())
}

pub fn run(args: &[&str]) -> ExitCode {
    game_command(args, "warm")
}

/// Persistent game sessions use the same prepared bundle as `og run`.
/// Their single-process host owns its public listener and a bounded log.
pub fn start(args: &[&str]) -> ExitCode {
    game_command(args, "start")
}
pub fn status(args: &[&str]) -> ExitCode {
    game_command(args, "status")
}
pub fn logs(args: &[&str]) -> ExitCode {
    game_command(args, "logs")
}
pub fn stop(args: &[&str]) -> ExitCode {
    game_command(args, "stop")
}

fn game_command(args: &[&str], action: &str) -> ExitCode {
    match game(args, action) {
        Ok(value) => {
            println!("{value}");
            ExitCode::SUCCESS
        }
        Err(error) => {
            eprintln!("og session {action}: {error}");
            ExitCode::FAILURE
        }
    }
}

fn game(args: &[&str], action: &str) -> Result<serde_json::Value, String> {
    use crate::project::{self, Project};
    use serde_json::json;
    use std::{
        fs,
        io::{Read, Write},
        net::{SocketAddr, TcpStream},
        process::Stdio,
        time::{Duration, Instant},
    };

    // The random capability belongs to a live listener, not a saved PID or a
    // game answering hello on a recycled port. Never send quit to that probe.
    fn control(
        port: u16,
        saved: &serde_json::Value,
        action: &str,
    ) -> Result<serde_json::Value, String> {
        use std::io::BufRead;
        let token = saved["token"]
            .as_str()
            .ok_or("session has no owner identity")?;
        let timeout = Duration::from_millis(500);
        let mut socket =
            TcpStream::connect_timeout(&SocketAddr::from(([127, 0, 0, 1], port)), timeout)
                .map_err(|e| e.to_string())?;
        socket
            .set_read_timeout(Some(timeout))
            .map_err(|e| e.to_string())?;
        socket
            .set_write_timeout(Some(timeout))
            .map_err(|e| e.to_string())?;
        writeln!(socket, "{}", json!({"token":token,"action":action}))
            .map_err(|e| e.to_string())?;
        let mut reply = String::new();
        std::io::BufReader::new(socket)
            .take(8192)
            .read_line(&mut reply)
            .map_err(|e| e.to_string())?;
        let reply: serde_json::Value = serde_json::from_str(&reply).map_err(|e| e.to_string())?;
        if reply["token"] != token || reply["port"] != port {
            return Err("session owner identity changed".into());
        }
        Ok(reply)
    }

    let mut root = ".";
    let mut port = super::probe::DEFAULT_PORT;
    let mut workers: Option<String> = None;
    let mut it = args.iter().copied();
    while let Some(arg) = it.next() {
        match arg {
            "--project" => root = it.next().ok_or("--project needs a directory")?,
            "--port" => {
                port = it
                    .next()
                    .ok_or("--port needs a port")?
                    .parse::<u16>()
                    .map_err(|e| e.to_string())?
            }
            "--workers" => {
                let raw = it
                    .next()
                    .ok_or("--workers needs 'auto' or a positive integer")?;
                if raw != "auto"
                    && raw
                        .parse::<usize>()
                        .ok()
                        .filter(|n| (1..=16).contains(n))
                        .is_none()
                {
                    return Err(format!("--workers must be 'auto' or 1..16 (got '{raw}')"));
                }
                workers = Some(raw.to_string());
            }
            "--json" => {}
            _ => return Err(format!("unknown argument {arg}")),
        }
    }
    if port == 0 {
        return Err("--port must be between 1 and 65535".into());
    }
    // Lifecycle control must survive a broken author configuration: only a
    // fresh start needs to evaluate project.ts and prepare the game.
    let absolute = Path::new(root).canonicalize().map_err(|e| e.to_string())?;
    let root = absolute
        .ancestors()
        .find(|path| path.join("og-project.json").is_file())
        .ok_or("no og-project.json found for session")?;
    let dir = root.join(".og");
    fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    // Serialize prepare/start/stop in this project on every OS. Never unlink a
    // lock file: waiters must always lock the same file object. The host's TCP
    // bind is the lifetime lock, even if a starter dies holding this file lock.
    let lock = fs::OpenOptions::new()
        .create(true)
        .truncate(false)
        .read(true)
        .write(true)
        .open(dir.join(format!("session-{port}.lock")))
        .map_err(|e| e.to_string())?;
    let deadline = Instant::now() + Duration::from_secs(190);
    loop {
        match lock.try_lock() {
            Ok(()) => break,
            Err(fs::TryLockError::WouldBlock) => {}
            Err(fs::TryLockError::Error(error)) => {
                return Err(format!("cannot lock session: {error}"));
            }
        }
        if Instant::now() >= deadline {
            return Err("another session command is still in progress".into());
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    let state = dir.join(format!("session-{port}.json"));
    let log = dir.join(format!("session-{port}.log"));
    let read_log = || -> String {
        let mut text = Vec::new();
        if let Ok(file) = fs::File::open(&log) {
            let _ = file.take(64 * 1024).read_to_end(&mut text);
        }
        String::from_utf8_lossy(&text).into_owned()
    };
    let saved = fs::read(&state)
        .ok()
        .and_then(|s| serde_json::from_slice::<serde_json::Value>(&s).ok());
    let live = saved.as_ref().and_then(|s| control(port, s, "status").ok());
    let running = live.as_ref().is_some_and(|s| s["running"] == true);
    if action == "logs" {
        return Ok(
            json!({"port":port,"running":running,"session":live.or(saved),"stderr":read_log()}),
        );
    }
    if action == "status" {
        return Ok(json!({"port":port,"running":running,"session":live.or(saved)}));
    }
    if action == "stop" {
        if let Some(owner) = live {
            // A lost acknowledgement may still mean stop was accepted. Do not
            // resend it: verify this owner's disappearance instead.
            let _ = control(port, &owner, "stop");
            let deadline = Instant::now() + Duration::from_secs(10);
            while Instant::now() < deadline && control(port, &owner, "status").is_ok() {
                std::thread::sleep(Duration::from_millis(50));
            }
            if control(port, &owner, "status").is_ok() {
                return Err("game did not stop; no unrelated process was signalled".into());
            }
            // A silent or blocked listener is not proof of shutdown. Only the
            // OS releasing the exact public port proves this host has gone.
            if TcpStream::connect_timeout(
                &SocketAddr::from(([127, 0, 0, 1], port)),
                Duration::from_millis(500),
            )
            .is_ok()
            {
                return Err("session shutdown is unconfirmed; port is still occupied, no process was signalled".into());
            }
        } else if saved.as_ref().is_some_and(|s| s["running"] == true)
            && TcpStream::connect_timeout(
                &SocketAddr::from(([127, 0, 0, 1], port)),
                Duration::from_millis(500),
            )
            .is_ok()
        {
            return Err("session owner cannot be authenticated; shutdown is unconfirmed, no process was signalled".into());
        }
        return Ok(json!({"port":port,"running":false,"stopped":running}));
    }
    if action == "start" && running {
        if live.as_ref().is_some_and(|s| s["ready"] != true) {
            return Err("session is starting or stopping; inspect `og session status`".into());
        }
        return Ok(json!({"port":port,"running":true,"session":live}));
    }
    if action == "start"
        && TcpStream::connect_timeout(
            &SocketAddr::from(([127, 0, 0, 1], port)),
            Duration::from_millis(500),
        )
        .is_ok()
    {
        return Err(format!(
            "port {port} is occupied by an unresponsive or unrelated owner; no process was signalled"
        ));
    }
    let p = Project::open(root)?;
    let package = project::engine_package(Some(&p.root)).ok_or(project::NO_ENGINE)?;
    if let Some(ref w) = workers {
        // SAFETY: CLI session command is single-threaded when configuring pool size.
        unsafe { std::env::set_var("OG_SESSION_WORKERS", w) };
        #[cfg(unix)]
        if action == "start" {
            drop(local::connect(&p.root)?);
        }
    }
    let bundle = super::run::prepare(&p, &package, true, args.contains(&"--json"))?;
    if action == "warm" {
        #[cfg(unix)]
        {
            drop(local::connect(&p.root)?);
            return Ok(json!({"warmed":true,"port":port,"prepared":true}));
        }
        #[cfg(not(unix))]
        return Err("resident sessions are not available on this host".into());
    }
    let mut command = project::bun(&package, "src/node/session-game.ts");
    command
        .arg("--state")
        .arg(&state)
        .arg("--log")
        .arg(&log)
        .arg("--port")
        .arg(port.to_string())
        .arg("--entry")
        .arg(&bundle)
        .arg("--root")
        .arg(&p.root)
        .arg("--out")
        .arg(p.root.join("og-out"))
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    #[cfg(unix)]
    {
        use std::os::unix::process::CommandExt;
        command.process_group(0);
    }
    let mut child = command.spawn().map_err(|e| e.to_string())?;
    let deadline = Instant::now() + Duration::from_secs(180);
    let result = (|| {
        loop {
            if let Some(exit) = child.try_wait().map_err(|e| e.to_string())? {
                return Err(format!("game exited {exit}: {}", read_log()));
            }
            if let Ok(bytes) = fs::read(&state)
                && let Ok(owner) = serde_json::from_slice::<serde_json::Value>(&bytes)
                && owner["pid"] == child.id()
                && let Ok(answer) = control(port, &owner, "status")
                && answer["ready"] == true
                && let Ok(hello) = super::probe::call_with_timeout(
                    port,
                    "hello",
                    json!({}),
                    Duration::from_millis(500),
                )
                && let Some(hello) = hello.get("result")
            {
                writeln!(
                    child.stdin.as_mut().ok_or("session startup pipe closed")?,
                    "detach {}",
                    answer["token"].as_str().ok_or("missing owner token")?
                )
                .map_err(|e| e.to_string())?;
                return Ok(
                    json!({"port":port,"running":true,"session":answer,"hello":hello,"log":log}),
                );
            }
            if Instant::now() >= deadline {
                return Err("game probe did not become ready within 180 seconds".into());
            }
            std::thread::sleep(Duration::from_millis(100));
        }
    })();
    // Exactly one owned process contains the native host. All error paths
    // terminate and reap that process, not a supervisor leaving a child alive.
    if result.is_err() {
        let _ = child.kill();
        let _ = child.wait();
    } else {
        drop(child.stdin.take());
        std::thread::spawn(move || {
            let _ = child.wait();
        });
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    #[cfg(unix)]
    #[test]
    fn session_directory_is_deterministic_and_fits_sun_path() {
        let project = std::env::temp_dir().join("og-session-unit-test");
        let a = local::directory(&project).expect("session dir resolves");
        let b = local::directory(&project).expect("session dir is deterministic");
        assert_eq!(a, b);
        let sock = a.join("host.sock");
        // SAFETY: `sockaddr_un` is a C POD struct of integer fields/arrays, so all-zero is valid.
        let limit = unsafe { std::mem::zeroed::<libc::sockaddr_un>() }
            .sun_path
            .len();
        assert!(
            sock.as_os_str().len() < limit,
            "socket path {} >= {limit}",
            sock.display()
        );
    }

    #[test]
    fn try_run_returns_none_when_sessions_disabled() {
        // When OG_SESSION=0, session::try_run must immediately decline without spawning.
        let prev = std::env::var_os("OG_SESSION");
        // SAFETY: Test-scoped env toggle restored immediately before returning.
        unsafe { std::env::set_var("OG_SESSION", "0") };
        let cmd = Command::new("bun");
        let res = try_run(&std::env::temp_dir(), &std::env::temp_dir(), &cmd);
        match prev {
            // SAFETY: Restoring saved test env var.
            Some(v) => unsafe { std::env::set_var("OG_SESSION", v) },
            // SAFETY: Restoring saved test env var.
            None => unsafe { std::env::remove_var("OG_SESSION") },
        }
        assert!(matches!(res, Ok(None)));
    }

    #[test]
    fn rejected_session_flags_include_required_set_and_decline_resident_host() {
        for required in [
            "--handoff",
            "--port",
            "--project",
            "--realtime",
            "--restore",
            "--room",
            "--shared",
            "--shared-token-file",
            "--trace-append",
            "--watch",
            "--watch-refresh",
        ] {
            assert!(
                REJECTED_SESSION_FLAGS.contains(&required),
                "missing rejected session flag {required}"
            );
        }
        assert!(
            REJECTED_SESSION_FLAGS.windows(2).all(|w| w[0] < w[1]),
            "REJECTED_SESSION_FLAGS must stay sorted and deduplicated"
        );
        // Verify try_run declines every rejected flag even when OG_SESSION != 0
        // (using a fake package dir containing src/node/session.ts so the guard
        // runs before connect()).
        let dir = std::env::temp_dir().join(format!("og-session-flags-{}", std::process::id()));
        let script = dir.join("src/node/session.ts");
        std::fs::create_dir_all(script.parent().unwrap()).unwrap();
        std::fs::write(&script, "").unwrap();
        let prev = std::env::var_os("OG_SESSION");
        // SAFETY: Test-scoped env toggle restored immediately before returning.
        unsafe { std::env::remove_var("OG_SESSION") };
        for flag in REJECTED_SESSION_FLAGS {
            let mut cmd = Command::new("bun");
            cmd.arg("src/node/run.ts").arg(flag);
            let res = try_run(&dir, &dir, &cmd);
            assert!(
                matches!(res, Ok(None)),
                "expected try_run to decline {flag}, got {res:?}"
            );
        }
        match prev {
            // SAFETY: Restoring saved test env var.
            Some(v) => unsafe { std::env::set_var("OG_SESSION", v) },
            // SAFETY: Restoring saved test env var.
            None => unsafe { std::env::remove_var("OG_SESSION") },
        }
        let _ = std::fs::remove_dir_all(&dir);
    }
}
