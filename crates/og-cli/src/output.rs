//! The CLI/MCP transport boundary for leaf commands and their child tools.
//! Anonymous pipes are drained while the command runs, on both Unix and Windows.
pub use crate::output_error::{MAX_STDERR_BYTES, OgCliError, cap_stderr};
use serde_json::{Value, json};
use std::{
    cell::Cell,
    fs::File,
    io::{self, PipeReader, PipeWriter, Read, Write},
    panic::{AssertUnwindSafe, catch_unwind, resume_unwind},
    process::ExitCode,
    sync::Mutex,
};

pub struct Output {
    pub code: ExitCode,
    /// Collected events for MCP; only unsent terminal output for `stream`.
    pub events: Vec<Value>,
    /// Captured diagnostics for MCP; empty when already forwarded by `stream`.
    pub stderr: String,
}

/// Collect without writing to the surrounding transport (in particular MCP).
pub fn capture(run: impl FnOnce() -> ExitCode) -> Result<Output, String> {
    transport(run, false)
}

/// Stream progress NDJSON and diagnostics to the original standard streams.
/// The caller prints `events` after this returns, exactly as with `capture`.
/// Objects declaring `event` or `ok` are forwarded immediately; an unmarked
/// result is held until the next value or completion so its terminal `ok` can
/// be attached without emitting the same ordinary result twice.
pub fn stream(run: impl FnOnce() -> ExitCode) -> Result<Output, String> {
    transport(run, true)
}

fn transport(run: impl FnOnce() -> ExitCode, live: bool) -> Result<Output, String> {
    // Redirection is process-wide, including subprocess stdio. Serialize calls
    // and fail explicitly on recursion instead of deadlocking a nested dispatch.
    static LOCK: Mutex<()> = Mutex::new(());
    thread_local! { static ACTIVE: Cell<bool> = const { Cell::new(false) }; }
    if ACTIVE.replace(true) {
        return Err("command output capture cannot be nested".into());
    }
    struct Active;
    impl Drop for Active {
        fn drop(&mut self) {
            ACTIVE.set(false);
        }
    }
    let _active = Active;
    let _lock = LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let (out_reader, out_writer) = io::pipe().map_err(|e| e.to_string())?;
    let (err_reader, err_writer) = io::pipe().map_err(|e| e.to_string())?;
    let redirect = Redirect::new(&out_writer, &err_writer).map_err(|e| e.to_string())?;
    let events = Events {
        live: live
            .then(|| redirect.out.file.try_clone())
            .transpose()
            .map_err(|e| e.to_string())?,
        pending: None,
        values: Vec::new(),
        error: None,
    };
    let diagnostics = Mutex::new(Diagnostics {
        live: live
            .then(|| redirect.err.file.try_clone())
            .transpose()
            .map_err(|e| e.to_string())?,
        bytes: Vec::new(),
        error: None,
    });
    let diagnostic_ref = &diagnostics;
    let (result, restored, stdout, stderr) = std::thread::scope(move |scope| {
        // Keep the restore guard inside the scope: even a failed thread spawn
        // must close the redirected writers before scope waits for its readers.
        let mut redirect = redirect;
        let stdout = scope.spawn(move || read_stdout(out_reader, events, diagnostic_ref));
        let stderr = scope.spawn(move || read_stderr(err_reader, diagnostic_ref));
        drop(out_writer);
        drop(err_writer);
        let result = catch_unwind(AssertUnwindSafe(run));
        let restored = redirect.restore();
        drop(redirect);
        (result, restored, stdout.join(), stderr.join())
    });
    let code = match result {
        Ok(code) => code,
        Err(panic) => resume_unwind(panic),
    };
    restored.map_err(|e| e.to_string())?;
    let events = stdout.map_err(|_| "command stdout reader panicked")??;
    stderr.map_err(|_| "command stderr reader panicked")??;
    let diagnostics = diagnostics.into_inner().unwrap_or_else(|e| e.into_inner());
    if let Some(error) = diagnostics.error {
        return Err(error);
    }
    let text = String::from_utf8_lossy(&diagnostics.bytes).into_owned();
    Ok(Output {
        code,
        events: events.finish(code, &text)?,
        stderr: if live { String::new() } else { text },
    })
}

struct Diagnostics {
    live: Option<File>,
    bytes: Vec<u8>,
    error: Option<String>,
}

impl Diagnostics {
    fn append(&mut self, bytes: &[u8]) {
        self.bytes.extend_from_slice(bytes);
        if let Some(file) = &mut self.live
            && let Err(error) = file.write_all(bytes).and_then(|()| file.flush())
        {
            self.error.get_or_insert_with(|| error.to_string());
        }
    }
}

struct Events {
    live: Option<File>,
    /// Whether the last value has already been streamed.
    pending: Option<(Value, bool)>,
    values: Vec<Value>,
    error: Option<String>,
}

impl Events {
    fn emit(&mut self, value: &Value) {
        if let Some(file) = &mut self.live {
            let mut bytes = value.to_string().into_bytes();
            bytes.push(b'\n');
            if let Err(error) = file.write_all(&bytes).and_then(|()| file.flush()) {
                // Keep draining the pipe even if the consumer closes its end.
                self.error.get_or_insert_with(|| error.to_string());
            }
        } else {
            self.values.push(value.clone());
        }
    }

    fn push(&mut self, value: Value) {
        if let Some((previous, false)) = self.pending.take() {
            self.emit(&previous);
        }
        let value = match value {
            Value::Object(_) => value,
            Value::Array(_) => json!({ "items": value }),
            _ => json!({ "value": value }),
        };
        let sent =
            self.live.is_some() && (value.get("event").is_some() || value.get("ok").is_some());
        if sent {
            self.emit(&value);
        }
        self.pending = Some((value, sent));
    }

    fn finish(mut self, code: ExitCode, diagnostics: &str) -> Result<Vec<Value>, String> {
        let (mut terminal, sent) = self.pending.take().unwrap_or((json!({}), false));
        let original = sent.then(|| terminal.clone());
        let reported = terminal.get("ok").is_some_and(Value::is_boolean);
        terminal["ok"] = json!(code == ExitCode::SUCCESS);
        if code != ExitCode::SUCCESS
            && !reported
            && terminal.get("error").is_none()
            && !diagnostics.trim().is_empty()
        {
            terminal["error"] = OgCliError::from_stderr(diagnostics).to_value();
        } else if code != ExitCode::SUCCESS
            && let Some(Value::String(msg)) = terminal.get("error").cloned()
        {
            terminal["error"] = OgCliError::new("CLI_COMMAND_FAILED", msg).to_value();
        }
        if original.as_ref() != Some(&terminal) {
            self.values.push(terminal);
        }
        self.error.map_or(Ok(self.values), Err)
    }
}

fn read_stdout(
    mut reader: PipeReader,
    mut events: Events,
    diagnostics: &Mutex<Diagnostics>,
) -> Result<Events, String> {
    let mut pending = Vec::new();
    let mut bytes = [0; 8192];
    loop {
        let count = match reader.read(&mut bytes) {
            Err(error) if error.kind() == io::ErrorKind::Interrupted => continue,
            result => result.map_err(|e| e.to_string())?,
        };
        pending.extend_from_slice(&bytes[..count]);
        decode(&mut pending, count == 0, &mut events, diagnostics);
        if count == 0 {
            return Ok(events);
        }
    }
}

fn decode(pending: &mut Vec<u8>, eof: bool, events: &mut Events, diagnostics: &Mutex<Diagnostics>) {
    loop {
        let start = pending
            .iter()
            .position(|b| !b.is_ascii_whitespace())
            .unwrap_or(pending.len());
        pending.drain(..start);
        if pending.is_empty() {
            return;
        }
        let mut values = serde_json::Deserializer::from_slice(pending).into_iter::<Value>();
        match values.next() {
            Some(Ok(value)) => {
                let consumed = values.byte_offset();
                // A number can end at a read boundary before its remaining
                // digits arrive. Wait for a delimiter (or EOF), not a chunk.
                if consumed == pending.len() && value.is_number() && !eof {
                    return;
                }
                events.push(value);
                pending.drain(..consumed);
                continue;
            }
            Some(Err(error)) if error.is_eof() && !eof => return,
            _ => {}
        }
        // Non-JSON output is a diagnostic, never a malformed wire event.
        let end = match pending.iter().position(|b| *b == b'\n') {
            Some(index) => index + 1,
            None if eof => pending.len(),
            None => return,
        };
        let mut diagnostics = diagnostics.lock().unwrap_or_else(|e| e.into_inner());
        diagnostics.append(&pending[..end]);
        if eof && pending[end - 1] != b'\n' {
            diagnostics.append(b"\n");
        }
        pending.drain(..end);
    }
}

fn read_stderr(mut reader: PipeReader, diagnostics: &Mutex<Diagnostics>) -> Result<(), String> {
    let mut bytes = [0; 8192];
    loop {
        let count = match reader.read(&mut bytes) {
            Err(error) if error.kind() == io::ErrorKind::Interrupted => continue,
            result => result.map_err(|e| e.to_string())?,
        };
        if count == 0 {
            return Ok(());
        }
        diagnostics
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .append(&bytes[..count]);
    }
}

fn flush() -> io::Result<()> {
    let out = io::stdout().flush();
    let err = io::stderr().flush();
    out.and(err)
}

struct Redirect {
    out: platform::Saved,
    err: platform::Saved,
}

impl Redirect {
    fn new(out: &PipeWriter, err: &PipeWriter) -> io::Result<Self> {
        flush()?;
        let mut saved = Self {
            out: platform::Saved::new(1)?,
            err: platform::Saved::new(2)?,
        };
        saved.out.redirect(out)?;
        saved.err.redirect(err)?;
        Ok(saved)
    }

    fn restore(&mut self) -> io::Result<()> {
        let flushed = flush();
        let out = self.out.restore();
        let err = self.err.restore();
        flushed.and(out).and(err)
    }
}

impl Drop for Redirect {
    fn drop(&mut self) {
        let _ = self.restore();
    }
}

#[cfg(unix)]
mod platform {
    use super::*;
    use std::os::fd::{AsRawFd, FromRawFd};

    pub struct Saved {
        pub file: File,
        number: i32,
        redirected: bool,
    }

    impl Saved {
        pub fn new(number: i32) -> io::Result<Self> {
            // SAFETY: `fcntl(F_DUPFD_CLOEXEC)` duplicates the valid stdio descriptor `number`.
            let fd = unsafe { libc::fcntl(number, libc::F_DUPFD_CLOEXEC, 3) };
            if fd < 0 {
                return Err(io::Error::last_os_error());
            }
            Ok(Self {
                // SAFETY: `fd` is a freshly duplicated, owned file descriptor (`>= 0`).
                file: unsafe { File::from_raw_fd(fd) },
                number,
                redirected: false,
            })
        }

        pub fn redirect(&mut self, pipe: &PipeWriter) -> io::Result<()> {
            // SAFETY: `pipe` holds a valid open fd and `self.number` is stdout/stderr.
            if unsafe { libc::dup2(pipe.as_raw_fd(), self.number) } < 0 {
                return Err(io::Error::last_os_error());
            }
            self.redirected = true;
            Ok(())
        }

        pub fn restore(&mut self) -> io::Result<()> {
            if self.redirected {
                // SAFETY: `self.file` holds the saved original fd for `self.number`.
                if unsafe { libc::dup2(self.file.as_raw_fd(), self.number) } < 0 {
                    return Err(io::Error::last_os_error());
                }
                self.redirected = false;
            }
            Ok(())
        }
    }
}

#[cfg(windows)]
mod platform {
    use super::*;
    use std::os::windows::io::{BorrowedHandle, FromRawHandle, IntoRawHandle, RawHandle};

    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GetStdHandle(which: u32) -> RawHandle;
        fn SetStdHandle(which: u32, handle: RawHandle) -> i32;
    }
    #[cfg_attr(target_env = "msvc", link(name = "ucrt"))]
    #[cfg_attr(target_env = "gnu", link(name = "msvcrt"))]
    unsafe extern "C" {
        fn _dup(fd: i32) -> i32;
        fn _dup2(from: i32, to: i32) -> i32;
        fn _close(fd: i32) -> i32;
        fn _open_osfhandle(handle: isize, flags: i32) -> i32;
        fn _get_osfhandle(fd: i32) -> isize;
    }

    pub struct Saved {
        pub file: File,
        number: i32,
        saved_fd: i32,
        original: RawHandle,
        original_fd_handle: RawHandle,
        redirected: bool,
    }

    impl Saved {
        fn which(&self) -> u32 {
            if self.number == 1 {
                -11i32 as u32
            } else {
                -12i32 as u32
            }
        }

        pub fn new(number: i32) -> io::Result<Self> {
            // SAFETY: `GetStdHandle` takes a standard Win32 handle constant (`STD_OUTPUT_HANDLE` / `STD_ERROR_HANDLE`).
            let original = unsafe {
                GetStdHandle(if number == 1 {
                    -11i32 as u32
                } else {
                    -12i32 as u32
                })
            };
            if original.is_null() || original as isize == -1 {
                return Err(io::Error::last_os_error());
            }
            // SAFETY: `original` was verified non-null and not `INVALID_HANDLE_VALUE`.
            let file =
                File::from(unsafe { BorrowedHandle::borrow_raw(original) }.try_clone_to_owned()?);
            // SAFETY: `number` is CRT fd 1 (stdout) or 2 (stderr).
            let original_fd_handle = unsafe { _get_osfhandle(number) } as RawHandle;
            // SAFETY: `_dup` duplicates the valid CRT stdio descriptor `number`.
            let saved_fd = unsafe { _dup(number) };
            if saved_fd < 0 {
                return Err(io::Error::other("could not save CRT standard descriptor"));
            }
            Ok(Self {
                file,
                number,
                saved_fd,
                original,
                original_fd_handle,
                redirected: false,
            })
        }

        pub fn redirect(&mut self, pipe: &PipeWriter) -> io::Result<()> {
            let handle = pipe.try_clone()?.into_raw_handle();
            // SAFETY: `handle` is an owned Win32 pipe handle transferred to CRT `_open_osfhandle`.
            let temporary = unsafe { _open_osfhandle(handle as isize, 0x8000 | 0x0080) };
            if temporary < 0 {
                // SAFETY: `_open_osfhandle` failed, so we retain ownership of `handle` and close it.
                drop(unsafe { std::os::windows::io::OwnedHandle::from_raw_handle(handle) });
                return Err(io::Error::other("could not open CRT pipe descriptor"));
            }
            // SAFETY: `temporary` is an open CRT fd and `self.number` is stdout/stderr.
            let result = unsafe { _dup2(temporary, self.number) };
            // SAFETY: `temporary` is closed once after `_dup2`.
            unsafe {
                _close(temporary);
            }
            if result != 0 {
                return Err(io::Error::other(
                    "could not redirect CRT standard descriptor",
                ));
            }
            self.redirected = true;
            // SAFETY: `self.number` is a valid CRT descriptor whose OS handle is passed to `SetStdHandle`.
            if unsafe { SetStdHandle(self.which(), _get_osfhandle(self.number) as RawHandle) } == 0
            {
                return Err(io::Error::last_os_error());
            }
            Ok(())
        }

        pub fn restore(&mut self) -> io::Result<()> {
            if self.redirected {
                // SAFETY: `self.saved_fd` is the saved original CRT descriptor for `self.number`.
                if unsafe { _dup2(self.saved_fd, self.number) } != 0 {
                    return Err(io::Error::other(
                        "could not restore CRT standard descriptor",
                    ));
                }
                // dup2 closed the old CRT handle. Restore its replacement if
                // it was also the OS standard handle; otherwise preserve the
                // independently configured original OS handle.
                let handle = if self.original == self.original_fd_handle {
                    // SAFETY: `self.number` was just restored by `_dup2`.
                    (unsafe { _get_osfhandle(self.number) }) as RawHandle
                } else {
                    self.original
                };
                // SAFETY: `handle` is the valid restored OS standard handle.
                if unsafe { SetStdHandle(self.which(), handle) } == 0 {
                    return Err(io::Error::last_os_error());
                }
                self.redirected = false;
            }
            Ok(())
        }
    }

    impl Drop for Saved {
        fn drop(&mut self) {
            let _ = self.restore();
            // SAFETY: `self.saved_fd` is owned by `Saved` and closed once on drop.
            unsafe {
                _close(self.saved_fd);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{
        io::BufRead,
        process::{Command, Stdio},
        sync::mpsc,
        time::Duration,
    };

    /// The same transport contract on every host: quiet MCP capture, scalar
    /// preservation, and CLI progress observable before the command completes.
    #[test]
    fn json_transports_preserve_values_and_stream_before_completion() {
        const CHILD: &str = "OG_OUTPUT_TRANSPORT_TEST";
        if std::env::var_os(CHILD).is_some() {
            let output = stream(|| {
                io::stdout()
                    .write_all(b"{\n\"event\":\"ready\"\n}\n")
                    .unwrap();
                io::stdout().flush().unwrap();
                // The parent sends this only after observing the event. A
                // buffered transport would deadlock; the parent times it out.
                io::stdin().read_exact(&mut [0]).unwrap();
                io::stderr().write_all(&vec![b'x'; 128 * 1024]).unwrap();
                io::stdout().write_all(b"false\n[1,2]\n\"done\"\n").unwrap();
                ExitCode::FAILURE
            })
            .unwrap();
            assert!(output.stderr.is_empty());
            for value in output.events {
                println!("{value}");
            }
            return;
        }

        let collected = capture(|| {
            io::stdout().write_all(b"diagnostic\n{\"event\":\"progress\"}\n42\nfalse\nnull\n\"text\"\n[1,2]\n{\n\"answer\":42\n}\n").unwrap();
            io::stderr().write_all(b"warning\n").unwrap();
            ExitCode::SUCCESS
        }).unwrap();
        assert_eq!(
            collected.events,
            vec![
                json!({"event":"progress"}),
                json!({"value":42}),
                json!({"value":false}),
                json!({"value":null}),
                json!({"value":"text"}),
                json!({"items":[1,2]}),
                json!({"answer":42,"ok":true}),
            ]
        );
        assert!(collected.stderr.contains("diagnostic\n"));
        assert!(collected.stderr.contains("warning\n"));

        // A fresh process also proves that inherited stdout remains capturable
        // and that restoring it lets the caller write the terminal result.
        let mut child = Command::new(std::env::current_exe().unwrap())
            .args([
                "--exact",
                "output::tests::json_transports_preserve_values_and_stream_before_completion",
                "--nocapture",
                "--quiet",
            ])
            .env(CHILD, "1")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        let stdout = child.stdout.take().unwrap();
        let (send, receive) = mpsc::channel();
        let reader = std::thread::spawn(move || {
            let mut values = Vec::new();
            for line in io::BufReader::new(stdout).lines() {
                if let Ok(value) = serde_json::from_str::<Value>(&line.unwrap()) {
                    send.send(value.clone()).unwrap();
                    values.push(value);
                }
            }
            values
        });
        let first = receive.recv_timeout(Duration::from_secs(10));
        if first.as_ref().ok() != Some(&json!({"event":"ready"})) {
            let _ = child.kill();
            let _ = child.wait();
            reader.join().unwrap();
            panic!("no ready event arrived while the command was waiting for input: {first:?}");
        }
        child.stdin.take().unwrap().write_all(b"\n").unwrap();
        let completed = child.wait_with_output().unwrap();
        assert!(
            completed.status.success(),
            "{}",
            String::from_utf8_lossy(&completed.stderr)
        );
        let values = reader.join().unwrap();
        assert_eq!(values[1], json!({"value":false}));
        assert_eq!(values[2], json!({"items":[1,2]}));
        let terminal = values.last().unwrap();
        assert_eq!(terminal["value"], "done");
        assert_eq!(terminal["ok"], false);
        assert_eq!(terminal["error"]["code"], "CLI_INTERNAL_STDERR");
        assert!(
            terminal["error"]["message"].as_str().unwrap().len() <= MAX_STDERR_BYTES,
            "fallback stderr envelope must be capped at 8 KiB"
        );
        assert_eq!(completed.stderr.len(), 128 * 1024);
    }
}
