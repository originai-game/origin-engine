//! Thread-safe subprocess runner and NDJSON/JSON stream decoder for Bun-backed
//! and external-tool actions (zero `dup2`, zero global CWD mutation).

use crate::action::registry;
use crate::action::{ActionOutput, ProjectCtx};
use crate::output_error::OgCliError;
use crate::relay;
use serde_json::{Value, json};
use std::io::{self, Read, Write};
use std::process::{Command, Stdio};

/// Execute a Bun (or external JSON/NDJSON-emitting) child command directly
/// without spawning an intermediate wrapper process.
///
/// - In plain human CLI mode (`!ctx.json && ctx.fields.is_none() && ctx.stream_to_stdout`),
///   inherits stdio directly so interactive/colorized output streams untouched.
/// - In `--json`, MCP, Code Mode, or `--fields` mode, pipes stdout/stderr and
///   decodes JSON/NDJSON events + structured error fallback concurrently.
pub fn run_bun_action(
    cmd: &mut Command,
    ctx: &ProjectCtx,
    image_pointers: &[&str],
) -> Result<ActionOutput<Value>, OgCliError> {
    if !ctx.json && ctx.fields.is_none() && ctx.stream_to_stdout {
        let mut child = cmd
            .spawn()
            .map_err(|e| OgCliError::new("CLI_TRANSPORT_ERROR", e.to_string()))?;
        // A signal that stops og stops its bun process with it (crate::relay;
        // one child at a time, which the command line's one action is).
        relay::start(relay::Target::Process(child.id()));
        let status = child.wait();
        relay::stop();
        let status = status.map_err(|e| OgCliError::new("CLI_TRANSPORT_ERROR", e.to_string()))?;
        let code = status.code().unwrap_or(1) as u8;
        return Ok(ActionOutput::new(json!({ "ok": code == 0 }))
            .with_human("")
            .with_exit_code(code));
    }

    let mut child = cmd
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| OgCliError::new("CLI_TRANSPORT_ERROR", e.to_string()))?;
    let stdout = child.stdout.take().expect("piped stdout");
    let stderr = child.stderr.take().expect("piped stderr");

    let live_out = ctx.stream_to_stdout && ctx.fields.is_none();
    let live_err = ctx.stream_to_stdout;
    let (decoded, err_text, status) = std::thread::scope(|scope| {
        let out_h = scope.spawn(move || read_json_stream(stdout, live_out));
        let err_h = scope.spawn(move || read_stderr_stream(stderr, live_err));
        let status = child.wait();
        (out_h.join(), err_h.join(), status)
    });

    let status = status.map_err(|e| OgCliError::new("CLI_TRANSPORT_ERROR", e.to_string()))?;
    let exit_u8 = status.code().unwrap_or(1) as u8;
    let (mut events, extra_diag, last_sent) = decoded
        .map_err(|_| OgCliError::new("CLI_TRANSPORT_ERROR", "stdout reader panicked"))?
        .map_err(|e| OgCliError::new("CLI_TRANSPORT_ERROR", e))?;
    let mut stderr_text = err_text
        .map_err(|_| OgCliError::new("CLI_TRANSPORT_ERROR", "stderr reader panicked"))?
        .map_err(|e| OgCliError::new("CLI_TRANSPORT_ERROR", e))?;
    if !extra_diag.is_empty() {
        if live_err {
            let _ = io::stderr().write_all(extra_diag.as_bytes());
        } else {
            stderr_text.push_str(&extra_diag);
        }
    }

    let mut terminal = events.pop().unwrap_or_else(|| json!({}));
    let original_sent = last_sent.then(|| terminal.clone());
    let reported = terminal.get("ok").is_some_and(Value::is_boolean);
    if !terminal.is_object() {
        terminal = match terminal {
            Value::Array(items) => json!({ "items": items }),
            other => json!({ "value": other }),
        };
    }
    terminal["ok"] = json!(exit_u8 == 0);
    if exit_u8 != 0
        && !reported
        && terminal.get("error").is_none()
        && !stderr_text.trim().is_empty()
    {
        terminal["error"] = OgCliError::from_stderr(&stderr_text).to_value();
    } else if exit_u8 != 0
        && let Some(Value::String(msg)) = terminal.get("error").cloned()
    {
        terminal["error"] = OgCliError::new("CLI_COMMAND_FAILED", msg).to_value();
    }

    let mut base_dirs = Vec::new();
    if let Some(root) = ctx.root.as_ref() {
        base_dirs.push(root.clone());
    }
    if !base_dirs.contains(&ctx.caller_cwd) {
        base_dirs.push(ctx.caller_cwd.clone());
    }
    let images = registry::extract_image_paths(&terminal, image_pointers, &base_dirs);

    let already_emitted = original_sent.as_ref() == Some(&terminal) && live_out;
    Ok(ActionOutput::new(terminal)
        .with_events(if live_out { Vec::new() } else { events })
        .with_images(images)
        .with_terminal_emitted(already_emitted)
        .with_exit_code(exit_u8))
}

/// Stamp `"ok"` onto an object JSON payload (wrapping non-objects identically to
/// `read_json_stream`).
pub fn stamp_ok(val: Value, ok: bool) -> Value {
    let mut obj = match val {
        Value::Object(_) => val,
        Value::Array(items) => json!({ "items": items }),
        other => json!({ "value": other }),
    };
    obj["ok"] = json!(ok);
    obj
}

/// Decode concatenated JSON objects / NDJSON lines from `reader`.
pub(crate) fn read_json_stream(
    mut reader: impl Read,
    live: bool,
) -> Result<(Vec<Value>, String, bool), String> {
    let mut pending = Vec::new();
    let mut buf = [0u8; 8192];
    let mut values: Vec<Value> = Vec::new();
    let mut pending_last: Option<(Value, bool)> = None;
    let mut diag = String::new();

    let flush_pending =
        |pending_last: &mut Option<(Value, bool)>, values: &mut Vec<Value>| -> Result<(), String> {
            if let Some((prev, sent)) = pending_last.take() {
                if live && !sent {
                    let mut stdout = io::stdout();
                    writeln!(stdout, "{prev}").map_err(|e| e.to_string())?;
                    stdout.flush().map_err(|e| e.to_string())?;
                } else if !live {
                    values.push(prev);
                }
            }
            Ok(())
        };

    loop {
        let count = match reader.read(&mut buf) {
            Err(e) if e.kind() == io::ErrorKind::Interrupted => continue,
            res => res.map_err(|e| e.to_string())?,
        };
        let eof = count == 0;
        pending.extend_from_slice(&buf[..count]);

        loop {
            let start = pending
                .iter()
                .position(|b| !b.is_ascii_whitespace())
                .unwrap_or(pending.len());
            pending.drain(..start);
            if pending.is_empty() {
                break;
            }
            let mut de = serde_json::Deserializer::from_slice(&pending).into_iter::<Value>();
            match de.next() {
                Some(Ok(val)) => {
                    let consumed = de.byte_offset();
                    if consumed == pending.len() && val.is_number() && !eof {
                        break;
                    }
                    flush_pending(&mut pending_last, &mut values)?;
                    let wrapped = match val {
                        Value::Object(_) => val,
                        Value::Array(_) => json!({ "items": val }),
                        _ => json!({ "value": val }),
                    };
                    let sent =
                        live && (wrapped.get("event").is_some() || wrapped.get("ok").is_some());
                    if sent {
                        let mut stdout = io::stdout();
                        writeln!(stdout, "{wrapped}").map_err(|e| e.to_string())?;
                        stdout.flush().map_err(|e| e.to_string())?;
                    }
                    pending_last = Some((wrapped, sent));
                    pending.drain(..consumed);
                    continue;
                }
                Some(Err(e)) if e.is_eof() && !eof => break,
                _ => {}
            }
            let end = match pending.iter().position(|b| *b == b'\n') {
                Some(idx) => idx + 1,
                None if eof => pending.len(),
                None => break,
            };
            diag.push_str(&String::from_utf8_lossy(&pending[..end]));
            if eof && pending[end - 1] != b'\n' {
                diag.push('\n');
            }
            pending.drain(..end);
        }
        if eof {
            break;
        }
    }

    let mut last_sent = false;
    if let Some((last, sent)) = pending_last.take() {
        values.push(last);
        last_sent = sent;
    }
    Ok((values, diag, last_sent))
}

/// Drain stderr concurrently, optionally forwarding bytes live to process stderr.
pub(crate) fn read_stderr_stream(mut reader: impl Read, live: bool) -> Result<String, String> {
    let mut buf = [0u8; 8192];
    let mut out = Vec::new();
    loop {
        let count = match reader.read(&mut buf) {
            Err(e) if e.kind() == io::ErrorKind::Interrupted => continue,
            res => res.map_err(|e| e.to_string())?,
        };
        if count == 0 {
            break;
        }
        out.extend_from_slice(&buf[..count]);
        if live {
            let mut stderr = io::stderr();
            let _ = stderr.write_all(&buf[..count]);
            let _ = stderr.flush();
        }
    }
    Ok(String::from_utf8_lossy(&out).into_owned())
}
