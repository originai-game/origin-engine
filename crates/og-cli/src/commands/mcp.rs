//! MCP is a transport over CommandSpec, never a second command registry.
//!
//! Exposes the compact <=24 tool surface built by [`crate::spec::mcp_tools`],
//! rejects blocking daemon commands (`dev`, `serve`, `ui`, `mcp`), attaches up
//! to [`MAX_INLINE_IMAGES`] PNG blocks per call, and returns structured
//! [`crate::output::OgCliError`] errors on failure.

use crate::{
    output::{self, OgCliError},
    spec,
};
use serde_json::{Value, json};
use std::{
    io::{BufRead, Write},
    process::ExitCode,
};

/// Maximum PNG image blocks inlined per MCP `tools/call`; extra paths are listed in text.
pub const MAX_INLINE_IMAGES: usize = 8;

pub fn run(args: &[&str]) -> ExitCode {
    if !args.is_empty() {
        eprintln!("usage: og mcp");
        return ExitCode::from(2);
    }
    let stdin = std::io::stdin();
    for line in stdin.lock().lines() {
        let Ok(line) = line else {
            break;
        };
        if line.trim().is_empty() {
            continue;
        }
        let message: Value = match serde_json::from_str(&line) {
            Ok(v) => v,
            Err(e) => {
                println!(
                    "{}",
                    json!({"jsonrpc":"2.0","id":null,"error":{"code":-32700,"message":e.to_string()}})
                );
                continue;
            }
        };
        let Some(id) = message.get("id") else {
            continue;
        };
        let answer = handle(&message);
        let frame = match answer {
            Ok(value) => json!({"jsonrpc":"2.0","id":id,"result":value}),
            Err(error) => json!({"jsonrpc":"2.0","id":id,"error":{"code":-32602,"message":error}}),
        };
        println!("{frame}");
        let _ = std::io::stdout().flush();
    }
    ExitCode::SUCCESS
}

pub(crate) fn handle(message: &Value) -> Result<Value, String> {
    match message["method"].as_str().unwrap_or("") {
        "initialize" => Ok(json!({
            "protocolVersion": "2025-06-18",
            "capabilities": { "tools": {} },
            "serverInfo": { "name": "og", "version": env!("CARGO_PKG_VERSION") }
        })),
        "ping" => Ok(json!({})),
        "tools/list" => Ok(json!({ "tools": spec::mcp_tools() })),
        "tools/call" => {
            let name = message["params"]["name"]
                .as_str()
                .ok_or("tool name required")?;
            let empty = serde_json::Map::new();
            let raw_values = match message["params"].get("arguments") {
                None => &empty,
                Some(value) => value
                    .as_object()
                    .ok_or("tool arguments must be an object")?,
            };
            let (command, values) = spec::resolve_mcp_call(name, raw_values)?;
            let args = command.arguments(&values)?;
            let args = args.iter().map(String::as_str).collect::<Vec<_>>();
            let cwd = std::env::current_dir().map_err(|e| e.to_string())?;
            let result = output::capture(|| {
                crate::commands::model::source::with_confined_root(&cwd, || spec::dispatch(&args))
            })?;
            let terminal = result.events.last().cloned().unwrap_or_else(|| {
                json!({
                    "ok": false,
                    "error": OgCliError::from_stderr(&result.stderr).to_value(),
                })
            });
            let text = result
                .events
                .iter()
                .map(Value::to_string)
                .collect::<Vec<_>>()
                .join("\n");
            let mut blocks = vec![json!({"type": "text", "text": text})];
            if result.code != ExitCode::SUCCESS && !result.stderr.is_empty() {
                let (capped, _) = output::cap_stderr(&result.stderr, output::MAX_STDERR_BYTES);
                blocks.push(json!({"type": "text", "text": capped}));
            }
            if !command.image_outputs().is_empty() {
                let mut paths = Vec::new();
                let cwd = std::env::current_dir().map_err(|e| e.to_string())?;
                let selected = values
                    .get("project")
                    .and_then(Value::as_str)
                    .map_or(cwd.clone(), |p| cwd.join(p));
                let base = selected
                    .ancestors()
                    .find(|p| p.join("og-project.json").is_file())
                    .unwrap_or(&selected);
                for pointer in command.image_outputs() {
                    if let Some(value) = terminal.pointer(pointer) {
                        images(value, &mut paths, base);
                    }
                }
                let mut attached = 0usize;
                let mut overflow = Vec::new();
                for path in paths {
                    if attached < MAX_INLINE_IMAGES {
                        if let Ok(bytes) = std::fs::read(&path) {
                            blocks.push(json!({
                                "type": "image",
                                "mimeType": "image/png",
                                "data": base64(&bytes)
                            }));
                            attached += 1;
                        }
                    } else {
                        overflow.push(path);
                    }
                }
                if !overflow.is_empty() {
                    blocks.push(json!({
                        "type": "text",
                        "text": format!(
                            "Additional PNG outputs omitted (inline limit {MAX_INLINE_IMAGES}):\n{}",
                            overflow.join("\n")
                        )
                    }));
                }
            }
            Ok(json!({
                "content": blocks,
                "structuredContent": terminal,
                "isError": result.code != ExitCode::SUCCESS
            }))
        }
        method => Err(format!("unknown method {method}")),
    }
}

fn images(value: &Value, paths: &mut Vec<String>, base: &std::path::Path) {
    match value {
        Value::String(s) if s.ends_with(".png") => {
            if s.contains('\0') || s.contains('\\') {
                return;
            }
            if let Ok(canon_base) = base.canonicalize()
                && let Ok(path) = base.join(s).canonicalize()
                && path.starts_with(&canon_base)
                && path.is_file()
            {
                let path = path.to_string_lossy().into_owned();
                if !paths.contains(&path) {
                    paths.push(path);
                }
            }
        }
        Value::Array(a) => {
            for v in a {
                images(v, paths, base);
            }
        }
        Value::Object(o) => {
            for (key, v) in o {
                if key == "out"
                    && let Some(dir) = v.as_str()
                {
                    let sheet = base.join(dir).join("sheet.png");
                    images(&json!(sheet), paths, base);
                }
                images(v, paths, base);
            }
        }
        _ => {}
    }
}

fn base64(bytes: &[u8]) -> String {
    const A: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for chunk in bytes.chunks(3) {
        let n = (u32::from(chunk[0]) << 16)
            | (u32::from(*chunk.get(1).unwrap_or(&0)) << 8)
            | u32::from(*chunk.get(2).unwrap_or(&0));
        for k in 0..4 {
            out.push(if k <= chunk.len() {
                A[(n >> (18 - 6 * k) & 63) as usize] as char
            } else {
                '='
            });
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tools_list_obeys_count_byte_budget_and_blocks_daemons() {
        let resp = handle(&json!({ "method": "tools/list" })).expect("tools/list");
        let tools = resp["tools"].as_array().expect("tools array");
        assert!(tools.len() <= spec::MCP_TOOLS_MAX_COUNT);
        let bytes = serde_json::to_string(&resp).unwrap().len();
        assert!(
            bytes <= spec::MCP_TOOLS_LIST_MAX_BYTES,
            "tools/list size {bytes} > {}",
            spec::MCP_TOOLS_LIST_MAX_BYTES
        );
        for daemon in ["dev", "serve", "ui", "mcp"] {
            let err = handle(&json!({
                "method": "tools/call",
                "params": { "name": daemon, "arguments": {} }
            }))
            .expect_err("blocking daemon must be rejected over MCP");
            assert!(
                err.contains("blocking") || err.contains("unknown tool"),
                "{daemon}: {err}"
            );
        }
    }

    #[test]
    fn probe_mcp_call_accepts_structured_request_object() {
        let (cmd, mapped) = spec::resolve_mcp_call(
            "probe",
            json!({
                "request": { "method": "query", "params": { "with": ["og.Transform"], "limit": 32 } },
                "port": 47800
            })
            .as_object()
            .unwrap(),
        )
        .expect("probe resolves");
        assert_eq!(cmd.path, "probe");
        assert_eq!(mapped["method"], json!("query"));
        assert!(mapped["params"].as_str().unwrap().contains("og.Transform"));
    }

    #[test]
    fn routed_family_tools_dispatch_with_discriminator() {
        let (cmd, mapped) = spec::resolve_mcp_call(
            "inspect",
            json!({
                "target": "compare",
                "args": { "reference": "a.png", "render": "b.png", "sheet": "s.png" }
            })
            .as_object()
            .unwrap(),
        )
        .expect("inspect compare resolves");
        assert_eq!(cmd.path, "inspect compare");
        assert_eq!(mapped["reference"], json!("a.png"));
        assert_eq!(mapped["sheet"], json!("s.png"));
    }

    #[test]
    fn images_confines_png_paths_to_workspace_base() {
        let root = std::env::temp_dir().join(format!("og-mcp-img-{}", std::process::id()));
        let ws = root.join("workspace");
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&ws).unwrap();
        let inside = ws.join("frame.png");
        let outside = root.join("secret.png");
        std::fs::write(&inside, b"ok").unwrap();
        std::fs::write(&outside, b"secret").unwrap();
        let mut out = Vec::new();
        images(
            &json!({
                "ok": "frame.png",
                "trav": "../secret.png",
                "abs": outside.to_string_lossy()
            }),
            &mut out,
            &ws,
        );
        assert_eq!(out.len(), 1, "only inside PNG should be collected: {out:?}");
        assert!(out[0].ends_with("frame.png"));
        let _ = std::fs::remove_dir_all(&root);
    }
}
