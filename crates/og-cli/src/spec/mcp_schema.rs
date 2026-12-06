//! Compact MCP `tools/list` builder and router (88 CLI commands -> 24 tools).
//!
//! Blocking daemon commands (`dev`, `serve`, `ui`, `mcp`) are excluded via
//! [`McpExposure::CliOnlyBlocking`]. The `probe` tool accepts a structured
//! `request: { method, params? }` JSON object directly without double-encoding.

use super::{CommandSpec, McpExposure, Scope, commands};
use serde_json::{Map, Value, json};
use std::collections::BTreeMap;

/// Hard budget on serialized `tools/list` JSON bytes (RFC-06 §3.3.5).
#[cfg(test)]
pub const MCP_TOOLS_LIST_MAX_BYTES: usize = 48 * 1024;
/// Hard ceiling on exposed MCP tools.
#[cfg(test)]
pub const MCP_TOOLS_MAX_COUNT: usize = 24;

/// Builds the compact `tools` array returned by MCP `tools/list`.
pub fn mcp_tools() -> Vec<Value> {
    let specs = commands();
    let mut direct: Vec<Value> = Vec::new();
    let mut families: BTreeMap<&'static str, (&'static str, Vec<&CommandSpec>)> = BTreeMap::new();

    for spec in &specs {
        if spec.scope != Scope::Author {
            continue;
        }
        match spec.mcp {
            McpExposure::Direct => direct.push(direct_tool_schema(spec)),
            McpExposure::Routed {
                tool,
                discriminator,
                ..
            } => {
                families
                    .entry(tool)
                    .or_insert_with(|| (discriminator, Vec::new()))
                    .1
                    .push(spec);
            }
            McpExposure::CliOnlyBlocking { .. } => {}
        }
    }

    let mut tools = Vec::with_capacity(direct.len() + families.len());
    tools.extend(direct);
    for (tool, (discriminator, members)) in families {
        tools.push(family_tool_schema(tool, discriminator, &members));
    }
    tools.sort_by(|a, b| a["name"].as_str().cmp(&b["name"].as_str()));
    tools
}

fn direct_tool_schema(spec: &CommandSpec) -> Value {
    let input_schema = if spec.path == "probe" {
        probe_mcp_input_schema()
    } else {
        compact_direct_input_schema(spec)
    };
    json!({
        "name": spec.name(),
        "description": spec.summary,
        "inputSchema": input_schema,
    })
}

fn probe_mcp_input_schema() -> Value {
    json!({
        "type": "object",
        "properties": {
            "request": {
                "type": "object",
                "description": "Typed og-probe request object `{ method, params? }` (zero double-JSON encoding).",
                "properties": {
                    "method": {
                        "type": "string",
                        "enum": og_probe::MEMBERS,
                        "description": "Probe RPC method name."
                    },
                    "params": {
                        "type": "object",
                        "description": "Structured JSON object parameters for the chosen probe method."
                    }
                },
                "required": ["method"],
                "additionalProperties": false
            },
            "port": {
                "type": "integer",
                "description": "Loopback TCP port of the running game's probe (default 47800)."
            },
            "out": {
                "type": "string",
                "description": "Output PNG/WAV path for binary probe results (`capture`, `capture_strip`, `listen`)."
            },
            "timeout": {
                "type": "integer",
                "description": "RPC timeout in seconds (default 30)."
            },
            "raw": {
                "type": "boolean",
                "description": "Return the raw JSON-RPC 2.0 frame."
            },
            "project": {
                "type": "string",
                "description": "Target project directory containing `og-project.json`."
            }
        },
        "required": ["request"],
        "additionalProperties": false
    })
}

fn compact_direct_input_schema(spec: &CommandSpec) -> Value {
    let mut properties = Map::new();
    let mut required = Vec::new();
    for arg in spec.arg_specs() {
        let mut prop = if arg.variadic {
            json!({"type": "array", "items": {"type": "string"}, "minItems": usize::from(arg.required)})
        } else {
            json!({"type": "string"})
        };
        if let Some(choices) = spec.positional_enum(arg.name) {
            prop["enum"] = json!(choices);
        }
        prop["description"] = json!(arg.doc);
        properties.insert(arg.name.to_string(), prop);
        if arg.required {
            required.push(arg.name.to_string());
        }
    }
    for opt in spec.option_specs() {
        if opt.name == "json" {
            continue;
        }
        // Blocking flags never enter MCP schemas.
        if (spec.path == "cook" && opt.name == "watch")
            || (spec.path == "run" && matches!(opt.name, "watch" | "realtime"))
        {
            continue;
        }
        let key = opt.name.replace('-', "_");
        let mut prop = value_type_schema(opt.ty);
        prop["description"] = json!(opt.doc);
        properties.insert(key.clone(), prop);
        if opt.required {
            required.push(key);
        }
    }
    json!({
        "type": "object",
        "properties": properties,
        "required": required,
        "additionalProperties": false,
    })
}

fn family_tool_schema(tool: &str, discriminator: &str, members: &[&CommandSpec]) -> Value {
    let values: Vec<&str> = members
        .iter()
        .filter_map(|m| match m.mcp {
            McpExposure::Routed { value, .. } => Some(value),
            _ => None,
        })
        .collect();
    let summary = match tool {
        "add" => {
            "Add project-owned source, UI recipes/components, screens, HUDs, looks, scenes, prefabs, assets, or content."
        }
        "inspect" => {
            "Inspect project metadata, assets, prefabs, flow, i18n, UI, art, frames, models, sprites, or video."
        }
        "preview" => {
            "Render non-blocking contact sheets and previews for UI, styles, VFX, terrain, or models."
        }
        "process" => {
            "Process deterministic model geometry, repair, decimate, unwrap, place, collide, rig, or run asset scripts."
        }
        "bake" => "Bake materials, textures, lightmaps, reflection probes, or projection views.",
        "export" => "Export cooked models or synthesize procedural SFX WAV files.",
        "session" => {
            "Manage the worktree-local warm OG_SESSION worker pool (`start`, `status`, `logs`, `stop`, `warm`)."
        }
        "verify" => {
            "Run automated exploration, deterministic replay recording/comparison, or feature frame-cost measurements."
        }
        "project_ops" => {
            "Run project lifecycle operations: web `build`, `upgrade`, `migrate_three`, or `cache_gc`."
        }
        _ => members
            .first()
            .map_or("Origin Engine tool family.", |m| m.summary),
    };
    let mut properties = Map::new();
    properties.insert(
        discriminator.to_string(),
        json!({
            "type": "string",
            "enum": values,
            "description": format!("Sub-operation selector for `{tool}` (call `og {tool} <subcommand> --help` or `api_show` for details)."),
        }),
    );
    properties.insert(
        "args".into(),
        json!({
            "type": "object",
            "description": "Named positional and option arguments for the selected sub-operation.",
        }),
    );
    properties.insert(
        "project".into(),
        json!({
            "type": "string",
            "description": "Optional project directory containing `og-project.json`.",
        }),
    );
    json!({
        "name": tool,
        "description": summary,
        "inputSchema": {
            "type": "object",
            "properties": properties,
            "required": [discriminator],
            "additionalProperties": true,
        },
    })
}

fn value_type_schema(ty: super::ValueType) -> Value {
    use super::ValueType;
    match ty {
        ValueType::Flag => json!({"type": "boolean"}),
        ValueType::String => json!({"type": "string"}),
        ValueType::Integer => json!({"type": "integer"}),
        ValueType::Number => json!({"type": "number"}),
        ValueType::JsonObject => json!({"type": "object"}),
        ValueType::OptionalString => json!({"oneOf": [{"type": "boolean"}, {"type": "string"}]}),
        ValueType::Enum(variants) => json!({"type": "string", "enum": variants}),
        ValueType::Repeated(inner) => {
            json!({"type": "array", "items": value_type_schema(*inner), "minItems": 1})
        }
    }
}

/// Resolves an incoming MCP `tools/call` into the concrete [`CommandSpec`] and
/// normalized argument map. Rejects blocking CLI-only commands explicitly.
pub fn resolve_mcp_call(
    tool_name: &str,
    arguments: &Map<String, Value>,
) -> Result<(CommandSpec, Map<String, Value>), String> {
    let specs = commands();
    if let Some(blocked) = specs.iter().find(|s| {
        s.scope == Scope::Author
            && s.name() == tool_name
            && matches!(s.mcp, McpExposure::CliOnlyBlocking { .. })
    }) && let McpExposure::CliOnlyBlocking { alternative } = blocked.mcp
    {
        return Err(format!(
            "tool '{tool_name}' is a blocking CLI daemon and is disabled over MCP; use {alternative} instead"
        ));
    }

    if let Some(spec) = specs
        .into_iter()
        .find(|s| s.scope == Scope::Author && s.mcp == McpExposure::Direct && s.name() == tool_name)
    {
        if spec.path == "cook" && arguments.get("watch") == Some(&Value::Bool(true)) {
            return Err("`cook --watch` is blocking and cannot run over MCP".into());
        }
        if spec.path == "probe" {
            return resolve_probe_call(spec, arguments);
        }
        return Ok((spec, arguments.clone()));
    }

    // Routed family tool lookup.
    let family_members: Vec<CommandSpec> = commands()
        .into_iter()
        .filter(|s| {
            s.scope == Scope::Author
                && matches!(s.mcp, McpExposure::Routed { tool, .. } if tool == tool_name)
        })
        .collect();
    if family_members.is_empty() {
        return Err(format!("unknown tool: {tool_name}"));
    }
    let McpExposure::Routed { discriminator, .. } = family_members[0].mcp else {
        unreachable!();
    };
    let selected = arguments
        .get(discriminator)
        .and_then(Value::as_str)
        .ok_or_else(|| format!("tool '{tool_name}' requires string `{discriminator}`"))?;

    let spec = family_members
        .into_iter()
        .find(|s| matches!(s.mcp, McpExposure::Routed { value, .. } if value == selected))
        .ok_or_else(|| format!("unknown {discriminator} '{selected}' for tool '{tool_name}'"))?;

    if spec.path == "preview ui"
        && (arguments.get("live") == Some(&Value::Bool(true))
            || arguments
                .get("args")
                .and_then(Value::as_object)
                .and_then(|a| a.get("live"))
                == Some(&Value::Bool(true)))
    {
        return Err("`preview ui --live` is blocking and cannot run over MCP".into());
    }

    let mut merged = Map::new();
    for (k, v) in arguments {
        if k == discriminator || k == "args" || k == "options" {
            continue;
        }
        merged.insert(k.clone(), v.clone());
    }
    for container in ["args", "options"] {
        if let Some(obj) = arguments.get(container).and_then(Value::as_object) {
            for (k, v) in obj {
                merged.insert(k.clone(), v.clone());
            }
        }
    }
    Ok((spec, merged))
}

fn resolve_probe_call(
    spec: CommandSpec,
    arguments: &Map<String, Value>,
) -> Result<(CommandSpec, Map<String, Value>), String> {
    let req = arguments
        .get("request")
        .and_then(Value::as_object)
        .ok_or("probe tool requires `request: { method, params? }` object")?;
    let method = req
        .get("method")
        .and_then(Value::as_str)
        .ok_or("probe `request.method` must be a string")?;
    let mut mapped = Map::new();
    mapped.insert("method".into(), Value::String(method.to_string()));
    if let Some(params) = req.get("params").filter(|p| !p.is_null()) {
        if !params.is_object() {
            return Err("probe `request.params` must be a JSON object".into());
        }
        mapped.insert("params".into(), Value::String(params.to_string()));
    }
    for key in ["port", "out", "timeout", "raw", "project"] {
        if let Some(v) = arguments.get(key) {
            mapped.insert(key.into(), v.clone());
        }
    }
    Ok((spec, mapped))
}
