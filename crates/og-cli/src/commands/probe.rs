//! `og probe <method> [params-json] [--port P] [--out file.png] [--timeout S] [--raw]`: one
//! JSON-RPC 2.0 call to a running `og run --port P` (or `og dev`) over the
//! loopback WebSocket at `ws://127.0.0.1:<port>/probe`.
//!
//! Prints the result as JSON; `--raw` prints the whole answer frame. A
//! `capture` or `marks` result's PNG is written to `--out` (defaulting to a
//! unique file under `.og/tmp/`) and the printed result carries its path
//! instead of the base64; each frame of `capture_views` or `sweep` is written
//! beside it as `<stem>-<view>.png` and carries its path the same way; a
//! `listen` result's WAV is written to `--out` (defaulting under `.og/tmp/`).
//! Explicit business refusals (`false`, `null`, `{ ok: false }`) and JSON-RPC
//! errors exit non-zero (with a structured error envelope under `--json`).

use std::net::{SocketAddr, TcpStream};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;
use tungstenite::Message;

pub const DEFAULT_PORT: u16 = 47800;
pub const DEFAULT_TIMEOUT_SECS: u64 = 30;

/// Methods where `false` or `null` represents an explicit business refusal.
pub fn is_refusal(method: &str, result: &serde_json::Value) -> bool {
    match result {
        serde_json::Value::Bool(false) => {
            matches!(method, "patch" | "input" | "pause" | "resume" | "restore")
        }
        serde_json::Value::Null => matches!(
            method,
            "pick"
                | "pick_ui"
                | "entity"
                | "bounds"
                | "visible"
                | "capture"
                | "capture_views"
                | "capture_strip"
                | "marks"
                | "sweep"
                | "reload"
                | "snapshot"
                | "dump"
                | "commands"
                | "listen"
                | "memory"
        ),
        serde_json::Value::Object(map) => map.get("ok") == Some(&serde_json::Value::Bool(false)),
        _ => false,
    }
}

/// Generates a non-clobbering default capture path under `<root>/.og/tmp/`.
pub fn default_capture_path(root: Option<&Path>, method: &str, tick: Option<u64>) -> PathBuf {
    static SEQ: AtomicU64 = AtomicU64::new(1);
    let seq = SEQ.fetch_add(1, Ordering::Relaxed);
    let base = root
        .map(|r| r.join(".og/tmp"))
        .unwrap_or_else(|| PathBuf::from(".og/tmp"));
    let _ = std::fs::create_dir_all(&base);
    let ext = if method == "listen" { "wav" } else { "png" };
    let t = tick.unwrap_or(0);
    base.join(format!("{method}-{t}-{}-{seq}.{ext}", std::process::id()))
}

/// One call with an explicit connect/read/write timeout: the answer frame as JSON.
pub fn call_with_timeout(
    port: u16,
    method: &str,
    mut params: serde_json::Value,
    timeout: Duration,
) -> Result<serde_json::Value, String> {
    if method == "hello"
        && let Some(params) = params.as_object_mut()
    {
        params
            .entry("hostBuildId")
            .or_insert_with(|| og_core::build_identity::host_build().into());
        params
            .entry("simAbiId")
            .or_insert_with(|| og_core::build_identity::sim_abi().into());
    }
    let url = format!("ws://127.0.0.1:{port}/probe");
    let addr = SocketAddr::from(([127, 0, 0, 1], port));
    let stream = TcpStream::connect_timeout(&addr, timeout).map_err(|e| {
        format!("cannot reach the probe at {url} ({e}); start the game with `og run --port {port}` or `og dev`")
    })?;
    let _ = stream.set_read_timeout(Some(timeout));
    let _ = stream.set_write_timeout(Some(timeout));
    let (mut socket, _) = tungstenite::client(&url, stream).map_err(|e| {
        format!("cannot reach the probe at {url} ({e}); start the game with `og run --port {port}` or `og dev`")
    })?;
    let frame =
        serde_json::json!({ "jsonrpc": "2.0", "id": 1, "method": method, "params": params });
    socket
        .send(Message::text(frame.to_string()))
        .map_err(|e| format!("{url}: {e}"))?;
    loop {
        match socket.read().map_err(|e| format!("{url}: {e}"))? {
            Message::Text(t) => {
                let _ = socket.close(None);
                return serde_json::from_str(t.as_str())
                    .map_err(|e| format!("{url} answered something that is not JSON: {e}"));
            }
            Message::Close(_) => {
                return Err(format!("{url} closed the connection without an answer"));
            }
            _ => {}
        }
    }
}

/// Decodes and writes base64 PNG/WAV payloads (`capture`, `marks`,
/// `capture_views`, `sweep`, `listen`) to files and replaces the base64
/// strings in `result` with their file paths. Returns the paths of written
/// PNG files (in order) for `ActionOutput.images`.
pub(crate) fn extract_binaries(
    method: &str,
    result: &mut serde_json::Value,
    out: &Path,
) -> Result<Vec<PathBuf>, String> {
    let mut image_paths = Vec::new();
    let out_str = out.to_string_lossy().into_owned();
    if let Some(png) = result
        .get("png")
        .and_then(|p| p.as_str())
        .map(str::to_owned)
    {
        let bytes = og_core::base64::decode(&png)
            .ok_or_else(|| "the capture's PNG is not base64".to_string())?;
        if let Some(parent) = out.parent().filter(|p| !p.as_os_str().is_empty()) {
            let _ = std::fs::create_dir_all(parent);
        }
        std::fs::write(out, &bytes).map_err(|e| format!("cannot write {out_str}: {e}"))?;
        result["png"] = serde_json::json!(out_str);
        image_paths.push(out.to_path_buf());
    }
    if matches!(method, "capture_views" | "sweep")
        && let Some(frames) = result.get_mut("frames").and_then(|f| f.as_array_mut())
    {
        let stem = out
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("capture");
        if let Some(parent) = out.parent().filter(|p| !p.as_os_str().is_empty()) {
            let _ = std::fs::create_dir_all(parent);
        }
        for (i, frame) in frames.iter_mut().enumerate() {
            let Some(png) = frame.get("png").and_then(|p| p.as_str()).map(str::to_owned) else {
                continue;
            };
            let bytes = og_core::base64::decode(&png)
                .ok_or_else(|| format!("frame {i}'s PNG is not base64"))?;
            let view = frame
                .get("view")
                .and_then(|v| v.as_u64())
                .unwrap_or(i as u64);
            let file = out.with_file_name(format!("{stem}-{view}.png"));
            std::fs::write(&file, &bytes)
                .map_err(|e| format!("cannot write {}: {e}", file.display()))?;
            frame["png"] = serde_json::json!(file.to_string_lossy());
            image_paths.push(file);
        }
    }
    if let Some(wav) = result
        .get("wav")
        .and_then(|w| w.as_str())
        .map(str::to_owned)
    {
        let wav_path = if out_str.ends_with(".png") {
            out.with_extension("wav")
        } else {
            out.to_path_buf()
        };
        if let Some(parent) = wav_path.parent().filter(|p| !p.as_os_str().is_empty()) {
            let _ = std::fs::create_dir_all(parent);
        }
        let bytes = og_core::base64::decode(&wav)
            .ok_or_else(|| "the listen WAV is not base64".to_string())?;
        std::fs::write(&wav_path, &bytes)
            .map_err(|e| format!("cannot write {}: {e}", wav_path.display()))?;
        result["wav"] = serde_json::json!(wav_path.to_string_lossy());
    }
    Ok(image_paths)
}
