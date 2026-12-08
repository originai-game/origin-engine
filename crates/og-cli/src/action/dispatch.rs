//! Unified action routing shared by MCP (`commands/mcp.rs`), Code Mode
//! (`codemode/sandbox.rs`), and `og-tools.d.ts` (`action/schema.rs`).
//!
//! Single source of truth for `INSPECT_TARGETS`, `VERIFY_MODES`, `search`,
//! `inspect`, `verify`, and typed/legacy JSON dispatch (uniform `ctx.fields`
//! projection and blocking-command enforcement).

use crate::action::cli::invoke_legacy;
use crate::action::registry::{self, RegisteredAction};
use crate::action::{ActionOutput, ProjectCtx};
use crate::output_error::OgCliError;
use serde_json::{Map, Value, json};
use std::path::Path;

/// Canonical read-only targets accepted by MCP `inspect` and Code Mode `og.inspect(target, args)`.
pub const INSPECT_TARGETS: &[&str] = &[
    "project",
    "assets",
    "prefab",
    "vfx",
    "flow",
    "i18n",
    "ui",
    "art",
    "frame",
    "compare",
    "model",
    "sprite",
    "video",
    "doctor",
    "brief",
    "preview_ui",
    "preview_vfx",
    "preview_terrain",
    "preview_model",
    "game_status",
    "game_logs",
];

/// Canonical verification modes accepted by MCP `verify` (includes `"experiment"`).
pub const VERIFY_MODES: &[&str] = &[
    "check",
    "test",
    "build",
    "cook",
    "explore",
    "replay_record",
    "replay_compare",
    "cost",
    "render",
    "run",
    "experiment",
];

/// Verification modes accepted by Code Mode `og.verify(mode, args)`
/// (experiments use `og.experiment(req)` directly to avoid duplicate entrypoints).
pub const CODEMODE_VERIFY_MODES: &[&str] = &[
    "check",
    "test",
    "build",
    "cook",
    "explore",
    "replay_record",
    "replay_compare",
    "cost",
    "render",
    "run",
];

/// Dispatch any registered action (typed or legacy) by canonical name with uniform
/// schema validation, `ctx.fields` projection, and blocking-command rejection.
pub fn dispatch_action_json(
    name: &str,
    ctx: &ProjectCtx,
    args: Value,
    confine: Option<&Path>,
) -> Result<ActionOutput<Value>, OgCliError> {
    let Some(action) = registry::find_by_name(name) else {
        return Err(OgCliError::new(
            "CLI_INVALID_ARGS",
            format!("unknown action `{name}`"),
        ));
    };
    if action.blocking() {
        return Err(OgCliError::new(
            "MCP_BLOCKING_COMMAND",
            format!(
                "blocking command `{}` is not allowed here",
                action.cli_path()
            ),
        ));
    }
    match action {
        RegisteredAction::Typed(typed) => {
            if let Some(root) = confine {
                let mut confined = ctx.clone();
                confined.confine_root = Some(root.to_path_buf());
                typed.run_json(&confined, args)
            } else {
                typed.run_json(ctx, args)
            }
        }
        RegisteredAction::Legacy(spec) => invoke_legacy(spec, ctx, args, false, confine),
    }
}

/// Dispatch API documentation lookup (`api.show` / `api.find` / `api.list`).
pub fn dispatch_api_search(
    ctx: &ProjectCtx,
    args: &Map<String, Value>,
    confine: Option<&Path>,
) -> Result<ActionOutput<Value>, OgCliError> {
    if let Some(entry) = args.get("entry").and_then(Value::as_str) {
        let mut m = Map::new();
        m.insert("entry".into(), json!(entry));
        if let Some(k) = args.get("kind") {
            m.insert("kind".into(), k.clone());
        }
        if let Some(all) = args.get("all") {
            m.insert("all".into(), all.clone());
        }
        dispatch_action_json("api.show", ctx, Value::Object(m), confine)
    } else if let Some(query) = args.get("query").and_then(Value::as_str)
        && !query.trim().is_empty()
    {
        let words: Vec<Value> = query
            .split_whitespace()
            .map(|w| Value::String(w.to_owned()))
            .collect();
        let mut m = Map::new();
        m.insert("words".into(), Value::Array(words));
        if let Some(k) = args.get("kind") {
            m.insert("kind".into(), k.clone());
        }
        if let Some(lim) = args.get("limit") {
            m.insert("limit".into(), lim.clone());
        }
        dispatch_action_json("api.find", ctx, Value::Object(m), confine)
    } else {
        let mut m = Map::new();
        if let Some(k) = args.get("kind") {
            m.insert("kind".into(), k.clone());
        }
        dispatch_action_json("api.list", ctx, Value::Object(m), confine)
    }
}

/// Dispatch MCP `search` (`scope: "api" | "schema" | "probe" | "dts"`).
pub fn dispatch_search(
    ctx: &ProjectCtx,
    args: &Map<String, Value>,
    confine: Option<&Path>,
) -> Result<ActionOutput<Value>, OgCliError> {
    let scope = args.get("scope").and_then(Value::as_str).unwrap_or("api");
    match scope {
        "dts" => dispatch_action_json("schema", ctx, json!({ "dts": true }), confine),
        "schema" | "probe" => {
            let mut req = Map::new();
            if let Some(op) = args
                .get("op")
                .or_else(|| args.get("query"))
                .and_then(Value::as_str)
            {
                let full = if scope == "probe" && !op.starts_with("probe.") {
                    format!("probe.{op}")
                } else {
                    op.to_owned()
                };
                req.insert("op".into(), json!(full));
            }
            if let Some(filter) = args.get("filter").and_then(Value::as_str) {
                req.insert("filter".into(), json!(filter));
            }
            dispatch_action_json("schema", ctx, Value::Object(req), confine)
        }
        "api" => dispatch_api_search(ctx, args, confine),
        other => Err(OgCliError::new(
            "CLI_INVALID_ARGS",
            format!("unknown search scope `{other}`; expected one of: api, schema, probe, dts"),
        )),
    }
}

/// Dispatch `verify` (MCP allows `"experiment"`; Code Mode uses `og.experiment(req)` directly).
pub fn dispatch_verify(
    ctx: &ProjectCtx,
    mode: &str,
    inner: Value,
    confine: Option<&Path>,
    allow_experiment: bool,
) -> Result<ActionOutput<Value>, OgCliError> {
    if mode == "experiment" {
        if !allow_experiment {
            return Err(OgCliError::new(
                "CLI_INVALID_ARGS",
                "use `og.experiment(req)` directly instead of `og.verify(\"experiment\", ...)`",
            ));
        }
        return dispatch_action_json("experiment", ctx, inner, confine);
    }
    if !CODEMODE_VERIFY_MODES.contains(&mode) {
        let valid = if allow_experiment {
            VERIFY_MODES
        } else {
            CODEMODE_VERIFY_MODES
        };
        return Err(OgCliError::new(
            "CLI_INVALID_ARGS",
            format!(
                "unknown verify mode `{mode}`; expected one of: {}",
                valid.join(", ")
            ),
        ));
    }
    let action_name = match mode {
        "replay_record" => "replay.record",
        "replay_compare" => "replay.compare",
        other => other,
    };
    dispatch_action_json(action_name, ctx, inner, confine)
}

/// Dispatch `inspect` across all canonical read-only targets (including `game_status` & `game_logs`).
pub fn dispatch_inspect(
    ctx: &ProjectCtx,
    target: &str,
    inner: Value,
    confine: Option<&Path>,
) -> Result<ActionOutput<Value>, OgCliError> {
    if !INSPECT_TARGETS.contains(&target) {
        return Err(OgCliError::new(
            "CLI_INVALID_ARGS",
            format!(
                "unknown inspect target `{target}`; expected one of: {}",
                INSPECT_TARGETS.join(", ")
            ),
        ));
    }
    let action_name = match target {
        "game_status" => "game.status".to_string(),
        "game_logs" => "game.logs".to_string(),
        "doctor" => "doctor".to_string(),
        "brief" => "brief".to_string(),
        t if t.starts_with("preview_") => format!("preview.{}", &t["preview_".len()..]),
        other => format!("inspect.{other}"),
    };
    dispatch_action_json(&action_name, ctx, inner, confine)
}
