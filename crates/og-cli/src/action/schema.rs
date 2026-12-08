//! Machine-readable runtime schema introspection (`og schema [op]`),
//! Code Mode `og-tools.d.ts` generation via `og_core::reflect::source::typescript`,
//! and `packages/launcher/project-inputs.json` generation.
//!
//! Probe RPC schemas come directly from `og_probe::member_schema` (derived from
//! the exact `serde::Deserialize` structs in `crates/og-probe/src/protocol/`).

use crate::action::dispatch::{CODEMODE_VERIFY_MODES, INSPECT_TARGETS};
use crate::action::registry::{self, RegisteredAction};
use crate::action::{Action, ActionOutput, PositionalArg, ProjectCtx, Scope};
use crate::output_error::OgCliError;
use og_core::reflect::source::schemars::{self, JsonSchema};
use serde::Deserialize;
use serde_json::{Value, json};
use std::collections::BTreeMap;

#[derive(Clone, Debug, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SchemaReq {
    /// Optional action name (e.g. `"apply"`, `"inspect.project"`, `"probe.table_patch"`) to inspect.
    #[serde(default)]
    pub op: Option<String>,
    /// Emit the TypeScript declarations (`og-tools.d.ts`) for the Code Mode `og` host SDK.
    #[serde(default)]
    pub dts: bool,
    /// Optional case-insensitive substring filter when listing actions and probe RPCs.
    #[serde(default)]
    pub filter: Option<String>,
}

pub struct SchemaAction;

impl Action for SchemaAction {
    type Req = SchemaReq;
    type Resp = Value;

    const NAME: &'static str = "schema";
    const CLI_PATH: &'static str = "schema";
    const SUMMARY: &'static str = "List actions and probe RPCs, inspect one JSON Schema, or emit Code Mode TypeScript declarations";
    const SCOPE: Scope = Scope::Author;
    const POSITIONALS: &'static [PositionalArg] = &[PositionalArg {
        field: "op",
        required: false,
        variadic: false,
    }];

    fn run(&self, _ctx: &ProjectCtx, req: SchemaReq) -> Result<ActionOutput<Value>, OgCliError> {
        if req.dts {
            let dts = og_tools_dts();
            return Ok(ActionOutput::new(json!({ "ok": true, "dts": dts })).with_human(dts));
        }
        let Some(op) = req.op.as_deref() else {
            let needle = req
                .filter
                .as_deref()
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(str::to_ascii_lowercase);
            let matches_filter = |name: &str, desc: &str| -> bool {
                let Some(ref f) = needle else {
                    return true;
                };
                name.to_ascii_lowercase().contains(f) || desc.to_ascii_lowercase().contains(f)
            };

            let actions: Vec<Value> = registry::all_actions()
                .into_iter()
                .filter(|a| matches_filter(a.name(), a.summary()))
                .map(|a| {
                    json!({
                        "name": a.name(),
                        "cliPath": a.cli_path(),
                        "summary": a.summary(),
                        "scope": scope_str(a.scope()),
                        "blocking": a.blocking(),
                    })
                })
                .collect();
            let probe_methods: Vec<Value> = og_probe::MEMBERS
                .iter()
                .filter_map(|&name| {
                    let info = og_probe::member_schema(name)?;
                    let full = format!("probe.{name}");
                    if !matches_filter(&full, info.summary) {
                        return None;
                    }
                    Some(json!({
                        "name": full,
                        "method": name,
                        "description": info.summary,
                    }))
                })
                .collect();
            let payload = json!({
                "ok": true,
                "actions": actions,
                "probeMethods": probe_methods,
            });
            let human = serde_json::to_string_pretty(&payload).unwrap_or_default();
            return Ok(ActionOutput::new(payload).with_human(human));
        };

        if let Some(method) = op.strip_prefix("probe.") {
            let Some(info) = og_probe::member_schema(method) else {
                return Err(OgCliError::new(
                    "CLI_SCHEMA_NOT_FOUND",
                    format!("unknown probe method `{method}`; run `og schema` to list all methods"),
                ));
            };
            let payload = json!({
                "ok": true,
                "name": format!("probe.{method}"),
                "method": method,
                "summary": info.summary,
                "requestSchema": info.params_schema,
                "responseSchema": { "type": ["object", "array", "number", "string", "boolean", "null"] },
            });
            let human = serde_json::to_string_pretty(&payload).unwrap_or_default();
            return Ok(ActionOutput::new(payload).with_human(human));
        }

        let Some(action) = registry::find_by_name(op) else {
            return Err(OgCliError::new(
                "CLI_SCHEMA_NOT_FOUND",
                format!("unknown action `{op}`; run `og schema` to list all actions"),
            ));
        };
        let positionals: Vec<Value> = action
            .positionals()
            .iter()
            .map(|p| {
                json!({
                    "field": p.field,
                    "required": p.required,
                    "variadic": p.variadic,
                })
            })
            .collect();
        let payload = json!({
            "ok": true,
            "name": action.name(),
            "cliPath": action.cli_path(),
            "summary": action.summary(),
            "scope": scope_str(action.scope()),
            "blocking": action.blocking(),
            "positionals": positionals,
            "requestSchema": action.input_schema(),
            "responseSchema": action.output_schema(),
        });
        let human = serde_json::to_string_pretty(&payload).unwrap_or_default();
        Ok(ActionOutput::new(payload).with_human(human))
    }
}

fn scope_str(scope: Scope) -> &'static str {
    match scope {
        Scope::Author => "author",
        Scope::Server => "server",
        Scope::EngineRepo => "engine_repo",
    }
}

/// Generates TypeScript declarations (`og-tools.d.ts`) for the Code Mode `og` global
/// directly from `og-cli` typed Actions, `og-probe::member_schema`, and `action::dispatch`.
pub fn og_tools_dts() -> String {
    let mut out = String::from("// Generated from og-cli typed Actions and og-probe protocol.\n\n");

    for (action_name, ts_name) in [
        ("apply", "ApplyRequest"),
        ("experiment", "ExperimentRequest"),
        ("game.start", "GameStartRequest"),
        ("game.status", "GamePortRequest"),
        ("game.logs", "GameLogsRequest"),
    ] {
        if let Some(action) = registry::find_by_name(action_name)
            && let Ok(ts) = og_core::reflect::source::typescript(&action.input_schema(), ts_name)
        {
            out.push_str(&ts);
            out.push('\n');
        }
    }

    let inspect_union = INSPECT_TARGETS
        .iter()
        .map(|t| format!("\"{t}\""))
        .collect::<Vec<_>>()
        .join(" | ");
    out.push_str(&format!("export type InspectTarget = {inspect_union};\n"));

    let verify_union = CODEMODE_VERIFY_MODES
        .iter()
        .map(|m| format!("\"{m}\""))
        .collect::<Vec<_>>()
        .join(" | ");
    out.push_str(&format!("export type VerifyMode = {verify_union};\n\n"));

    // Derived param types for every parameterized `og-probe` RPC.
    let mut probe_methods = String::new();
    for &member in og_probe::MEMBERS {
        let Some(info) = og_probe::member_schema(member) else {
            continue;
        };
        let camel = snake_to_camel(member);
        let summary = info.summary.replace("*/", "* /");
        if info.takes_no_params {
            probe_methods.push_str(&format!(
                "  /** {summary} */\n  {camel}(params?: Record<string, never>, port?: number): unknown;\n"
            ));
        } else {
            let type_name = format!("Probe{}Params", snake_to_pascal(member));
            if let Ok(ts) = og_core::reflect::source::typescript(&info.params_schema, &type_name) {
                out.push_str(&ts);
                out.push('\n');
                let opt = if info.params_optional { "?" } else { "" };
                probe_methods.push_str(&format!(
                    "  /** {summary} */\n  {camel}(params{opt}: {type_name}, port?: number): unknown;\n"
                ));
            } else {
                probe_methods.push_str(&format!(
                    "  /** {summary} */\n  {camel}(params?: Record<string, unknown>, port?: number): unknown;\n"
                ));
            }
        }
    }

    out.push_str("export interface OgProbeClient {\n");
    out.push_str(
        "  call(method: string, params?: Record<string, unknown>, port?: number): unknown;\n",
    );
    out.push_str(&probe_methods);
    out.push_str("}\n\n");

    out.push_str(
        r#"export interface OgGameClient {
  start(opts?: GameStartRequest): unknown;
  status(opts?: GamePortRequest): unknown;
  logs(opts?: GameLogsRequest): unknown;
  stop(opts?: GamePortRequest): unknown;
}

export interface OgSearchOptions {
  query?: string;
  kind?: string;
  entry?: string;
  limit?: number;
  all?: boolean;
}

export interface OgCodeModeHost {
  /** Persistent WebSocket probe client bound to the session port (reuses one TCP/WS connection). */
  probe: OgProbeClient;
  /** Detached background game process lifecycle (start/status/logs/stop). */
  game: OgGameClient;
  /** Execute atomic authoring operations with check+cook rollback and optional `dryRun`. */
  apply(req: ApplyRequest): unknown;
  /** Query read-only project, asset, UI, preview, doctor, brief, or background game facts. */
  inspect(target: InspectTarget, args?: Record<string, unknown>): unknown;
  /** Run check, test, build, cook, explore, replay, cost, render, or run. */
  verify(mode: VerifyMode, args?: Record<string, unknown>): unknown;
  /** Run deterministic multi-seed headless variant experiments. */
  experiment(req: ExperimentRequest): unknown;
  /** Search engine API docs and catalogues. */
  search(query?: string | OgSearchOptions, opts?: OgSearchOptions): unknown;
  /** Read JSON Schema for any action or `probe.<method>`, or emit `dts`. */
  schema(op?: string, opts?: { dts?: boolean; filter?: string }): unknown;
  /** Register an image file path (under project or cwd) to attach to the MCP/eval response. */
  attachImage(path: string): { attached: string };
}

declare global {
  const og: OgCodeModeHost;
}
"#,
    );
    out
}

pub fn snake_to_camel(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut upper = false;
    for ch in s.chars() {
        if ch == '_' {
            upper = true;
        } else if upper {
            out.extend(ch.to_uppercase());
            upper = false;
        } else {
            out.push(ch);
        }
    }
    out
}

fn snake_to_pascal(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut upper = true;
    for ch in s.chars() {
        if ch == '_' {
            upper = true;
        } else if upper {
            out.extend(ch.to_uppercase());
            upper = false;
        } else {
            out.push(ch);
        }
    }
    out
}

/// Generate `packages/launcher/project-inputs.json` from the typed action registry.
/// Preserves the exact platform contract consumed by `packages/launcher`.
pub fn launcher_project_inputs() -> og_idl::Generated {
    let mut inputs: BTreeMap<String, Value> = BTreeMap::new();
    for action in registry::all_actions() {
        let Some(input_index) = action.launcher_input_index() else {
            continue;
        };
        let mut flags: Vec<String> = match action {
            RegisteredAction::Typed(t) => crate::action::schema_boolean_flags(&t.input_schema()),
            RegisteredAction::Legacy(l) => {
                l.boolean_flags().into_iter().map(str::to_owned).collect()
            }
        };
        if !flags.iter().any(|f| f == "json") {
            flags.push("json".into());
        }
        inputs.insert(
            action.cli_path().to_string(),
            json!({ "input": input_index, "flags": flags }),
        );
    }
    og_idl::Generated {
        path: "packages/launcher/project-inputs.json".into(),
        contents: serde_json::to_string_pretty(&inputs).expect("launcher command metadata") + "\n",
    }
}
