//! Concurrent 5-tool agent-native MCP server over stdio.
//!
//! - Exposes exactly 5 orthogonal tools (`search`, `execute`, `apply`, `verify`, `inspect`)
//!   with total `tools/list` payload `< 5 KiB`.
//! - Dispatches every `tools/call` concurrently via `tokio::task::spawn_blocking` with a
//!   serialized stdout writer channel (zero `dup2`, zero `set_current_dir`).
//! - Delegates routing to [`crate::action::dispatch`] so MCP and Code Mode share one
//!   canonical implementation with uniform `ctx.fields` projection.
//! - Inlines up to [`MAX_INLINE_IMAGES`] PNG blocks strictly from [`ActionOutput::images`],
//!   validated beneath canonical `project_root` OR canonical `caller_cwd`.

use crate::action::dispatch::{
    INSPECT_TARGETS, VERIFY_MODES, dispatch_action_json, dispatch_inspect, dispatch_search,
    dispatch_verify,
};
use crate::action::{Action, ActionOutput, FieldMask, ProjectCtx, Scope};
use crate::codemode::{EvalReq, run_codemode};
use crate::output_error::OgCliError;
use og_core::reflect::source::schemars::{self, JsonSchema};
use serde::Deserialize;
use serde_json::{Map, Value, json};
use std::io::{BufRead, Write};
use std::path::PathBuf;
use std::process::ExitCode;

#[derive(Clone, Debug, Default, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct McpReq {}

pub struct McpAction;

impl Action for McpAction {
    type Req = McpReq;
    type Resp = Value;

    const NAME: &'static str = "mcp";
    const CLI_PATH: &'static str = "mcp";
    const SUMMARY: &'static str = "Serve the 5-tool agent-native MCP server over stdio";
    const SCOPE: Scope = Scope::Author;
    const BLOCKING: bool = true;

    fn run(&self, _ctx: &ProjectCtx, _req: McpReq) -> Result<ActionOutput<Value>, OgCliError> {
        let code = run(&[]);
        let ok = code == ExitCode::SUCCESS;
        Ok(ActionOutput::new(json!({ "ok": ok }))
            .with_human("")
            .with_terminal_emitted(true)
            .with_exit_code(if ok { 0 } else { 1 }))
    }
}

/// Maximum PNG image blocks inlined per MCP `tools/call`.
pub const MAX_INLINE_IMAGES: usize = 8;
/// Strict budget for the entire `tools/list` response (< 5 KiB).
#[cfg(test)]
pub const MCP_TOOLS_LIST_MAX_BYTES: usize = 5 * 1024;
/// Exact number of exposed MCP tools.
#[cfg(test)]
pub const MCP_TOOL_COUNT: usize = 5;

/// Serve MCP over stdio with concurrent `tools/call` execution.
pub fn run(args: &[&str]) -> ExitCode {
    if !args.is_empty() {
        eprintln!("usage: og mcp");
        return ExitCode::from(2);
    }
    let rt = match tokio::runtime::Builder::new_multi_thread()
        .enable_time()
        .build()
    {
        Ok(rt) => rt,
        Err(e) => {
            eprintln!("og mcp: failed to start runtime: {e}");
            return ExitCode::FAILURE;
        }
    };
    rt.block_on(serve_stdio());
    ExitCode::SUCCESS
}

async fn serve_stdio() {
    let (in_tx, mut in_rx) = tokio::sync::mpsc::unbounded_channel::<String>();
    let (out_tx, mut out_rx) = tokio::sync::mpsc::unbounded_channel::<String>();

    // Dedicated stdin reader thread (keeps tokio worker pool unblocked).
    std::thread::spawn(move || {
        let stdin = std::io::stdin();
        for line in stdin.lock().lines() {
            let Ok(line) = line else {
                break;
            };
            if line.trim().is_empty() {
                continue;
            }
            if in_tx.send(line).is_err() {
                break;
            }
        }
    });

    // Dedicated serialized stdout writer task so concurrent JSON-RPC frames never interleave.
    let writer = tokio::spawn(async move {
        let mut stdout = std::io::stdout();
        while let Some(frame) = out_rx.recv().await {
            if writeln!(stdout, "{frame}").is_err() || stdout.flush().is_err() {
                break;
            }
        }
    });

    let mut handles = Vec::new();
    while let Some(line) = in_rx.recv().await {
        let message: Value = match serde_json::from_str(&line) {
            Ok(v) => v,
            Err(e) => {
                let _ = out_tx.send(
                    json!({"jsonrpc":"2.0","id":null,"error":{"code":-32700,"message":e.to_string()}})
                        .to_string(),
                );
                continue;
            }
        };
        let Some(id) = message.get("id").cloned() else {
            // JSON-RPC notifications (e.g. `notifications/initialized`) receive no response.
            continue;
        };

        let method = message["method"].as_str().unwrap_or("").to_owned();
        if matches!(method.as_str(), "initialize" | "ping" | "tools/list") {
            let frame = match handle_sync_control(&method) {
                Ok(val) => json!({"jsonrpc":"2.0","id":id,"result":val}),
                Err(err) => json!({"jsonrpc":"2.0","id":id,"error":{"code":-32602,"message":err}}),
            };
            let _ = out_tx.send(frame.to_string());
            continue;
        }

        let tx = out_tx.clone();
        let h = tokio::task::spawn_blocking(move || {
            let frame = match handle(&message) {
                Ok(val) => json!({"jsonrpc":"2.0","id":id,"result":val}),
                Err(err) => json!({"jsonrpc":"2.0","id":id,"error":{"code":-32602,"message":err}}),
            };
            let _ = tx.send(frame.to_string());
        });
        handles.push(h);
    }

    // The input may end before the answers are read (`og mcp < requests`), so
    // calls still running finish, unless the client is gone altogether.
    let finish = async {
        for h in handles {
            let _ = h.await;
        }
    };
    tokio::select! {
        () = finish => {}
        () = client_gone() => std::process::exit(0),
    }
    drop(out_tx);
    let _ = writer.await;
}

/// Resolves once nothing can read stdout any more. What the calls were
/// running ends with og (`project::bun`).
#[cfg(unix)]
async fn client_gone() {
    let mut out = libc::pollfd {
        fd: libc::STDOUT_FILENO,
        events: libc::POLLOUT,
        revents: 0,
    };
    // SAFETY: one valid pollfd, and no wait.
    while unsafe { libc::poll(&raw mut out, 1, 0) } < 1
        || out.revents & (libc::POLLERR | libc::POLLHUP) == 0
    {
        tokio::time::sleep(std::time::Duration::from_millis(200)).await;
    }
}

#[cfg(not(unix))]
async fn client_gone() {
    std::future::pending().await
}

fn handle_sync_control(method: &str) -> Result<Value, String> {
    match method {
        "initialize" => Ok(json!({
            "protocolVersion": "2025-06-18",
            "capabilities": { "tools": {} },
            "serverInfo": { "name": "og", "version": env!("CARGO_PKG_VERSION") }
        })),
        "ping" => Ok(json!({})),
        "tools/list" => Ok(json!({ "tools": mcp_tools() })),
        other => Err(format!("unknown method {other}")),
    }
}

/// The exact 5 orthogonal MCP tools (`< 5 KiB` total serialized payload).
pub fn mcp_tools() -> Vec<Value> {
    vec![
        json!({
            "name": "search",
            "description": "Search Origin Engine API docs, catalogues, action/probe schemas, or Code Mode TypeScript SDK (`scope:'dts'`).",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "query": { "type": "string" },
                    "scope": { "type": "string", "enum": ["api", "schema", "probe", "dts"] },
                    "kind": { "type": "string" },
                    "entry": { "type": "string" },
                    "op": { "type": "string" },
                    "filter": { "type": "string" },
                    "limit": { "type": "integer" },
                    "all": { "type": "boolean" },
                    "fields": { "type": "string" },
                    "project": { "type": "string" }
                },
                "additionalProperties": false
            }
        }),
        json!({
            "name": "execute",
            "description": "Run TypeScript/JS in an isolated Rust sandbox with persistent `og.probe` WS, `og.play`, `og.apply`, `og.inspect`, `og.verify`, `og.experiment`, `og.search`, `og.schema`, and `og.attachImage`. Call `search({scope:'dts'})` for exact types.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "code": { "type": "string" },
                    "timeoutMs": { "type": "integer" },
                    "port": { "type": "integer" },
                    "allowWrite": { "type": "boolean" },
                    "fields": { "type": "string" },
                    "project": { "type": "string" }
                },
                "required": ["code"],
                "additionalProperties": false
            }
        }),
        json!({
            "name": "apply",
            "description": "Atomically apply authoring ops (`write`, `patchTable`, `patchScene`, `patchLiteral`, `pinScatter`, `importAsset`, `installPack`, `syncStrings`, `move`, `remove`) with check+cook rollback and optional `dryRun`. `importAsset` takes any asset file (`{op, paths, to?, name?, kind?, role?, credit?}`): model, texture, sky, heightmap, sound, video or font; with `maps: {color, normal?, roughness?, metalness?, occlusion?, height?}` in place of `paths`, one material.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "ops": { "type": "array", "items": { "type": "object" }, "minItems": 1 },
                    "dryRun": { "type": "boolean" },
                    "cook": { "type": "boolean" },
                    "fields": { "type": "string" },
                    "project": { "type": "string" }
                },
                "required": ["ops"],
                "additionalProperties": false
            }
        }),
        json!({
            "name": "verify",
            "description": "Run check, test, build, cook, explore, replay, cost, render, run, or multi-seed headless experiment.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "mode": {
                        "type": "string",
                        "enum": VERIFY_MODES
                    },
                    "args": { "type": "object" },
                    "fields": { "type": "string" },
                    "project": { "type": "string" }
                },
                "required": ["mode"],
                "additionalProperties": false
            }
        }),
        json!({
            "name": "inspect",
            "description": "Read-only project, asset, prefab, vfx, flow, i18n, UI, art, frame, compare, model, sprite, video, doctor, brief, or preview.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "target": {
                        "type": "string",
                        "enum": INSPECT_TARGETS
                    },
                    "args": { "type": "object" },
                    "fields": { "type": "string" },
                    "project": { "type": "string" }
                },
                "required": ["target"],
                "additionalProperties": false
            }
        }),
    ]
}

/// Handle one JSON-RPC message synchronously (called on blocking workers or tests).
pub(crate) fn handle(message: &Value) -> Result<Value, String> {
    let method = message["method"].as_str().unwrap_or("");
    match method {
        "initialize" | "ping" | "tools/list" => handle_sync_control(method),
        "tools/call" => {
            let name = message["params"]["name"]
                .as_str()
                .ok_or("tool name required")?;
            if matches!(
                name,
                "dev" | "serve" | "ui" | "mcp" | "relay" | "world-server"
            ) {
                return Err(format!(
                    "blocking daemon `{name}` is CLI-only and rejected over MCP; use `execute` with `og.play(\"<steps>\")` or `verify`"
                ));
            }
            let empty = Map::new();
            let raw_args = match message["params"].get("arguments") {
                None | Some(Value::Null) => &empty,
                Some(Value::Object(map)) => map,
                Some(_) => return Err("tool arguments must be an object".into()),
            };
            let result = dispatch_tool(name, raw_args);
            Ok(format_tool_result(result))
        }
        other => Err(format!("unknown method {other}")),
    }
}

fn build_ctx(args: &Map<String, Value>) -> Result<ProjectCtx, OgCliError> {
    let project = args
        .get("project")
        .or_else(|| args.get("args").and_then(|a| a.get("project")))
        .and_then(Value::as_str)
        .map(PathBuf::from);
    let fields = match args.get("fields").and_then(Value::as_str) {
        Some(spec) => {
            Some(FieldMask::parse(spec).map_err(|e| OgCliError::new("CLI_INVALID_ARGS", e))?)
        }
        None => None,
    };
    let dry_run = args.get("dryRun").and_then(Value::as_bool).unwrap_or(false);
    ProjectCtx::from_env(project.as_deref(), dry_run, fields, true)
}

struct ToolExec {
    ctx: ProjectCtx,
    output: ActionOutput<Value>,
}

fn strip_envelope_keys(args: &Map<String, Value>) -> Value {
    let mut stripped = args.clone();
    stripped.remove("project");
    stripped.remove("fields");
    Value::Object(stripped)
}

fn dispatch_tool(name: &str, args: &Map<String, Value>) -> Result<ToolExec, OgCliError> {
    let ctx = build_ctx(args)?;
    let confine = ctx.caller_cwd.clone();
    let output = match name {
        "search" => dispatch_search(&ctx, args, Some(&confine))?,
        "execute" => {
            let req: EvalReq = serde_json::from_value(strip_envelope_keys(args))
                .map_err(|e| OgCliError::new("CLI_INVALID_ARGS", e.to_string()))?;
            let out = run_codemode(&ctx, req, Some(confine))?;
            let mut data = serde_json::to_value(out.data)
                .map_err(|e| OgCliError::new("CLI_SERIALIZE_ERROR", e.to_string()))?;
            if let Some(mask) = &ctx.fields {
                data = mask.apply(data);
            }
            ActionOutput {
                data,
                images: out.images,
                warnings: out.warnings,
                events: out.events,
                human: out.human,
                terminal_emitted: out.terminal_emitted,
                exit_code: out.exit_code,
            }
        }
        "apply" => dispatch_action_json("apply", &ctx, strip_envelope_keys(args), Some(&confine))?,
        "verify" => {
            let mode = args
                .get("mode")
                .and_then(Value::as_str)
                .ok_or_else(|| OgCliError::new("CLI_INVALID_ARGS", "verify requires `mode`"))?;
            let inner = args.get("args").cloned().unwrap_or_else(|| json!({}));
            dispatch_verify(&ctx, mode, inner, Some(&confine), true)?
        }
        "inspect" => {
            let target = args
                .get("target")
                .and_then(Value::as_str)
                .ok_or_else(|| OgCliError::new("CLI_INVALID_ARGS", "inspect requires `target`"))?;
            let inner = args.get("args").cloned().unwrap_or_else(|| json!({}));
            dispatch_inspect(&ctx, target, inner, Some(&confine))?
        }
        other => {
            return Err(OgCliError::new(
                "MCP_UNKNOWN_TOOL",
                format!(
                    "unknown tool `{other}`; available tools: search, execute, apply, verify, inspect"
                ),
            ));
        }
    };
    Ok(ToolExec { ctx, output })
}

fn format_tool_result(exec: Result<ToolExec, OgCliError>) -> Value {
    match exec {
        Ok(ToolExec { ctx, output }) => {
            let is_error =
                output.exit_code != 0 || output.data.get("ok") == Some(&Value::Bool(false));
            let mut lines: Vec<String> = output.events.iter().map(Value::to_string).collect();
            lines.push(output.data.to_string());
            let mut blocks = vec![json!({ "type": "text", "text": lines.join("\n") })];

            let mut allowed_bases = Vec::new();
            if let Some(root) = ctx.root.as_ref()
                && let Ok(canon) = root.canonicalize()
            {
                allowed_bases.push(canon);
            }
            if let Ok(canon) = ctx.caller_cwd.canonicalize()
                && !allowed_bases.contains(&canon)
            {
                allowed_bases.push(canon);
            }

            let mut attached = 0usize;
            let mut overflow = Vec::new();
            let mut seen = Vec::new();
            for img in output.images {
                let Ok(canon) = img.canonicalize() else {
                    continue;
                };
                if !canon.is_file() || !allowed_bases.iter().any(|b| canon.starts_with(b)) {
                    continue;
                }
                if seen.contains(&canon) {
                    continue;
                }
                seen.push(canon.clone());
                if attached < MAX_INLINE_IMAGES {
                    if let Ok(bytes) = std::fs::read(&canon) {
                        blocks.push(json!({
                            "type": "image",
                            "mimeType": "image/png",
                            "data": og_core::base64::encode(&bytes)
                        }));
                        attached += 1;
                    }
                } else {
                    overflow.push(canon.to_string_lossy().into_owned());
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
            json!({
                "content": blocks,
                "structuredContent": output.data,
                "isError": is_error
            })
        }
        Err(err) => {
            let payload = json!({ "ok": false, "error": err.to_value() });
            json!({
                "content": [{ "type": "text", "text": payload.to_string() }],
                "structuredContent": payload,
                "isError": true
            })
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tools_list_has_exact_5_tools_under_5kib_and_blocks_daemons() {
        let resp = handle(&json!({ "method": "tools/list" })).expect("tools/list");
        let tools = resp["tools"].as_array().expect("tools array");
        assert_eq!(tools.len(), MCP_TOOL_COUNT);
        let names: Vec<&str> = tools.iter().map(|t| t["name"].as_str().unwrap()).collect();
        assert_eq!(
            names,
            vec!["search", "execute", "apply", "verify", "inspect"]
        );

        let bytes = serde_json::to_string(&resp).unwrap().len();
        assert!(
            bytes < MCP_TOOLS_LIST_MAX_BYTES,
            "tools/list size {bytes} >= {MCP_TOOLS_LIST_MAX_BYTES}"
        );

        for daemon in ["dev", "serve", "ui", "mcp"] {
            let err = handle(&json!({
                "method": "tools/call",
                "params": { "name": daemon, "arguments": {} }
            }))
            .expect_err("blocking daemon must be rejected over MCP");
            assert!(err.contains("blocking"), "{daemon}: {err}");
        }
    }

    #[test]
    fn search_dts_and_schema_run_in_process() {
        let dts_resp = handle(&json!({
            "method": "tools/call",
            "params": { "name": "search", "arguments": { "scope": "dts" } }
        }))
        .expect("search dts");
        assert_eq!(dts_resp["isError"], false);
        let dts = dts_resp["structuredContent"]["dts"].as_str().unwrap();
        assert!(dts.contains("OgProbeClient"));
        assert!(dts.contains("ProbeTablePatchParams"));
        assert!(dts.contains("tablePatch"));

        let schema_resp = handle(&json!({
            "method": "tools/call",
            "params": {
                "name": "search",
                "arguments": { "scope": "probe", "op": "table_patch", "fields": "method,summary" }
            }
        }))
        .expect("search probe schema");
        assert_eq!(schema_resp["isError"], false);
        assert_eq!(schema_resp["structuredContent"]["method"], "table_patch");
        assert!(
            schema_resp["structuredContent"]
                .get("requestSchema")
                .is_none()
        );
    }
}
