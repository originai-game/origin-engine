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
//! Under `--json`, explicit business refusals (`false`, `null`, `{ ok: false }`)
//! return exit 0 with `{ "ok": true, "refused": true, ... }`, while transport
//! and JSON-RPC errors exit non-zero with a structured error envelope.
//!
//! Also exports [`ProbeClient`]: the shared persistent WebSocket client used by
//! Code Mode (`og eval` / MCP `execute`) and `og experiment`.

use serde_json::{Value, json};
use std::net::{SocketAddr, TcpStream};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;
use tungstenite::{Message, WebSocket};

pub const DEFAULT_PORT: u16 = 47800;
pub const DEFAULT_TIMEOUT_SECS: u64 = 30;

/// Methods where `false` or `null` represents an explicit business refusal.
pub fn is_refusal(method: &str, result: &Value) -> bool {
    match result {
        Value::Bool(false) => {
            matches!(method, "patch" | "input" | "pause" | "resume" | "restore")
        }
        Value::Null => matches!(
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
        Value::Object(map) => map.get("ok") == Some(&Value::Bool(false)),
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

fn inject_hello_build_id(method: &str, params: &mut Value) {
    if method == "hello"
        && let Some(obj) = params.as_object_mut()
    {
        obj.entry("hostBuildId")
            .or_insert_with(|| og_core::build_identity::host_build().into());
        obj.entry("simAbiId")
            .or_insert_with(|| og_core::build_identity::sim_abi().into());
    }
}

fn connect_ws(port: u16, timeout: Duration) -> Result<WebSocket<TcpStream>, String> {
    let url = format!("ws://127.0.0.1:{port}/probe");
    let addr = SocketAddr::from(([127, 0, 0, 1], port));
    let stream = TcpStream::connect_timeout(&addr, timeout).map_err(|e| {
        format!("cannot reach the probe at {url} ({e}); start the game with `og game start --port {port}` or `og run --port {port}`")
    })?;
    let _ = stream.set_read_timeout(Some(timeout));
    let _ = stream.set_write_timeout(Some(timeout));
    let (socket, _) = tungstenite::client(&url, stream).map_err(|e| {
        format!("cannot reach the probe at {url} ({e}); start the game with `og game start --port {port}` or `og run --port {port}`")
    })?;
    Ok(socket)
}

fn send_and_recv(ws: &mut WebSocket<TcpStream>, port: u16, frame: &str) -> Result<Value, String> {
    let url = format!("ws://127.0.0.1:{port}/probe");
    ws.send(Message::text(frame.to_owned()))
        .map_err(|e| format!("{url}: {e}"))?;
    loop {
        match ws.read().map_err(|e| format!("{url}: {e}"))? {
            Message::Text(t) => {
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

/// One-shot JSON-RPC 2.0 call with an explicit connect/read/write timeout; returns the full answer frame.
pub fn call_with_timeout(
    port: u16,
    method: &str,
    mut params: Value,
    timeout: Duration,
) -> Result<Value, String> {
    inject_hello_build_id(method, &mut params);
    let mut socket = connect_ws(port, timeout)?;
    let frame =
        json!({ "jsonrpc": "2.0", "id": 1, "method": method, "params": params }).to_string();
    let answer = send_and_recv(&mut socket, port, &frame)?;
    let _ = socket.close(None);
    Ok(answer)
}

/// Persistent loopback WebSocket client for `og-probe`.
///
/// Reuses one TCP + WebSocket connection across multiple calls, automatically
/// reconnects once if the server closed the socket, extracts binary PNG/WAV
/// payloads to `<project>/.og/tmp/`, and records written PNG paths.
pub struct ProbeClient {
    port: u16,
    timeout: Duration,
    root: Option<PathBuf>,
    socket: Option<WebSocket<TcpStream>>,
    next_id: u64,
    images: Vec<PathBuf>,
}

impl ProbeClient {
    pub fn new(port: u16, timeout: Duration, root: Option<PathBuf>) -> Self {
        Self {
            port,
            timeout,
            root,
            socket: None,
            next_id: 1,
            images: Vec::new(),
        }
    }

    pub fn take_images(&mut self) -> Vec<PathBuf> {
        std::mem::take(&mut self.images)
    }

    pub fn call(
        &mut self,
        method: &str,
        mut params: Value,
        port_override: Option<u16>,
    ) -> Result<Value, String> {
        inject_hello_build_id(method, &mut params);
        let target_port = port_override.unwrap_or(self.port);
        if target_port != self.port {
            let answer = call_with_timeout(target_port, method, params, self.timeout)?;
            return self.process_answer(method, answer);
        }

        let id = self.next_id;
        self.next_id += 1;
        let frame = json!({
            "jsonrpc": "2.0",
            "id": id,
            "method": method,
            "params": params,
        })
        .to_string();

        let mut attempts = 0;
        loop {
            attempts += 1;
            if self.socket.is_none() {
                self.socket = Some(connect_ws(self.port, self.timeout)?);
            }
            let ws = self.socket.as_mut().expect("connected websocket");
            match send_and_recv(ws, self.port, &frame) {
                Ok(answer) => return self.process_answer(method, answer),
                Err(err) => {
                    self.socket = None;
                    if attempts >= 2 {
                        return Err(err);
                    }
                }
            }
        }
    }

    fn process_answer(&mut self, method: &str, answer: Value) -> Result<Value, String> {
        if let Some(err) = answer.get("error") {
            return Err(format!(
                "probe {method}: error {}: {}",
                err["code"],
                err["message"].as_str().unwrap_or("")
            ));
        }
        let mut result = answer.get("result").cloned().unwrap_or(Value::Null);
        let written = extract_binaries_if_present(method, &mut result, None, self.root.as_deref())?;
        for path in written {
            if !self.images.contains(&path) {
                self.images.push(path);
            }
        }
        Ok(result)
    }

    pub fn close(&mut self) {
        if let Some(mut ws) = self.socket.take() {
            let _ = ws.close(None);
        }
    }
}

impl Drop for ProbeClient {
    fn drop(&mut self) {
        self.close();
    }
}

/// Checks whether `result` contains base64 PNG/WAV payloads and writes them out,
/// replacing the base64 strings with file paths and returning written PNG paths.
pub(crate) fn extract_binaries_if_present(
    method: &str,
    result: &mut Value,
    out_override: Option<&Path>,
    root: Option<&Path>,
) -> Result<Vec<PathBuf>, String> {
    let has_binary = result.get("png").is_some()
        || result.get("wav").is_some()
        || (matches!(method, "capture_views" | "sweep") && result.get("frames").is_some());
    if !has_binary {
        return Ok(Vec::new());
    }
    let dest = match out_override {
        Some(path) => path.to_path_buf(),
        None => {
            let tick = result.get("tick").and_then(Value::as_u64);
            default_capture_path(root, method, tick)
        }
    };
    extract_binaries(method, result, &dest)
}

/// Decodes and writes base64 PNG/WAV payloads (`capture`, `marks`,
/// `capture_views`, `sweep`, `listen`) to files and replaces the base64
/// strings in `result` with their file paths. Returns the paths of written
/// PNG files (in order) for `ActionOutput.images`.
pub(crate) fn extract_binaries(
    method: &str,
    result: &mut Value,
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
        result["png"] = json!(out_str);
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
            frame["png"] = json!(file.to_string_lossy());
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
        result["wav"] = json!(wav_path.to_string_lossy());
    }
    Ok(image_paths)
}
