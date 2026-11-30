//! MCP is a transport over CommandSpec, never a second command registry.
use crate::{
    output,
    spec::{self, Scope},
};
use serde_json::{Value, json};
use std::{
    io::{BufRead, Write},
    process::ExitCode,
};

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

fn handle(message: &Value) -> Result<Value, String> {
    match message["method"].as_str().unwrap_or("") {
        "initialize" => Ok(
            json!({"protocolVersion":"2025-06-18","capabilities":{"tools":{}},"serverInfo":{"name":"og","version":env!("CARGO_PKG_VERSION")}}),
        ),
        "ping" => Ok(json!({})),
        "tools/list" => Ok(
            json!({"tools":spec::commands().iter().filter(|s|s.scope==Scope::Author && s.path!="mcp").map(|s|json!({"name":s.name(),"description":s.summary,"inputSchema":s.schema(),"outputSchema":s.output_schema()})).collect::<Vec<_>>()}),
        ),
        "tools/call" => {
            let name = message["params"]["name"]
                .as_str()
                .ok_or("tool name required")?;
            let specs = spec::commands();
            let command = specs
                .iter()
                .find(|s| s.scope == Scope::Author && s.path != "mcp" && s.name() == name)
                .ok_or("unknown tool")?;
            let empty = serde_json::Map::new();
            let values = match message["params"].get("arguments") {
                None => &empty,
                Some(value) => value
                    .as_object()
                    .ok_or("tool arguments must be an object")?,
            };
            let args = command.arguments(values)?;
            let args = args.iter().map(String::as_str).collect::<Vec<_>>();
            let result = output::capture(|| spec::dispatch(&args))?;
            let terminal = result.events.last().cloned().unwrap_or(json!({"ok":false}));
            let text = result
                .events
                .iter()
                .map(Value::to_string)
                .collect::<Vec<_>>()
                .join("\n");
            let mut blocks = vec![json!({"type":"text","text":text})];
            if result.code != ExitCode::SUCCESS && !result.stderr.is_empty() {
                blocks.push(json!({"type":"text","text":result.stderr}));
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
                for path in paths {
                    if let Ok(bytes) = std::fs::read(path) {
                        blocks.push(
                            json!({"type":"image","mimeType":"image/png","data":base64(&bytes)}),
                        );
                    }
                }
            }
            Ok(
                json!({"content":blocks,"structuredContent":terminal,"isError":result.code!=ExitCode::SUCCESS}),
            )
        }
        method => Err(format!("unknown method {method}")),
    }
}

fn images(value: &Value, paths: &mut Vec<String>, base: &std::path::Path) {
    match value {
        Value::String(s) if s.ends_with(".png") => {
            let path = base.join(s);
            if let Ok(path) = path.canonicalize()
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
