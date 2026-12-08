//! Persistent loopback WebSocket client for Code Mode (`og.probe.*`).
//!
//! Reuses one TCP + WebSocket connection across an entire Code Mode execution,
//! automatically reconnects once if the server closed the socket, extracts
//! binary PNG/WAV payloads to `<project>/.og/tmp/`, and records written PNG
//! paths for `ActionOutput.images`.

use crate::commands::probe;
use serde_json::{Value, json};
use std::net::{SocketAddr, TcpStream};
use std::path::PathBuf;
use std::time::Duration;
use tungstenite::{Message, WebSocket};

pub struct PersistentProbeClient {
    port: u16,
    timeout: Duration,
    root: Option<PathBuf>,
    socket: Option<WebSocket<TcpStream>>,
    next_id: u64,
    images: Vec<PathBuf>,
}

impl PersistentProbeClient {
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

    fn connect(port: u16, timeout: Duration) -> Result<WebSocket<TcpStream>, String> {
        let url = format!("ws://127.0.0.1:{port}/probe");
        let addr = SocketAddr::from(([127, 0, 0, 1], port));
        let stream = TcpStream::connect_timeout(&addr, timeout).map_err(|e| {
            format!("cannot reach the probe at {url} ({e}); start the game with `og game start --port {port}`")
        })?;
        let _ = stream.set_read_timeout(Some(timeout));
        let _ = stream.set_write_timeout(Some(timeout));
        let (socket, _) = tungstenite::client(&url, stream).map_err(|e| {
            format!("cannot reach the probe at {url} ({e}); start the game with `og game start --port {port}`")
        })?;
        Ok(socket)
    }

    pub fn call(
        &mut self,
        method: &str,
        mut params: Value,
        port_override: Option<u16>,
    ) -> Result<Value, String> {
        if method == "hello"
            && let Some(obj) = params.as_object_mut()
        {
            obj.entry("hostBuildId")
                .or_insert_with(|| og_core::build_identity::host_build().into());
            obj.entry("simAbiId")
                .or_insert_with(|| og_core::build_identity::sim_abi().into());
        }
        let target_port = port_override.unwrap_or(self.port);
        if target_port != self.port {
            // Ad-hoc call to a different port uses a one-shot connection without disturbing the primary socket.
            let answer = probe::call_with_timeout(target_port, method, params, self.timeout)?;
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

        // Try reusing the active socket; on transport error, reconnect once.
        let mut attempts = 0;
        loop {
            attempts += 1;
            if self.socket.is_none() {
                self.socket = Some(Self::connect(self.port, self.timeout)?);
            }
            let result = self.send_and_recv(&frame);
            match result {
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

    fn send_and_recv(&mut self, frame: &str) -> Result<Value, String> {
        let ws = self.socket.as_mut().expect("connected websocket");
        let url = format!("ws://127.0.0.1:{}/probe", self.port);
        ws.send(Message::text(frame.to_owned()))
            .map_err(|e| format!("{url}: {e}"))?;
        loop {
            match ws.read().map_err(|e| format!("{url}: {e}"))? {
                Message::Text(t) => {
                    return serde_json::from_str(t.as_str())
                        .map_err(|e| format!("{url} answered non-JSON: {e}"));
                }
                Message::Close(_) => {
                    return Err(format!("{url} closed the connection without an answer"));
                }
                _ => {}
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
        let has_binary = result.get("png").is_some()
            || result.get("wav").is_some()
            || (matches!(method, "capture_views" | "sweep") && result.get("frames").is_some());
        if has_binary {
            let tick = result.get("tick").and_then(|v| v.as_u64());
            let dest = probe::default_capture_path(self.root.as_deref(), method, tick);
            let written = probe::extract_binaries(method, &mut result, &dest)?;
            for path in written {
                if !self.images.contains(&path) {
                    self.images.push(path);
                }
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

impl Drop for PersistentProbeClient {
    fn drop(&mut self) {
        self.close();
    }
}
