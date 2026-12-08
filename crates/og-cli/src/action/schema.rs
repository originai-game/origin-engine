//! Machine-readable runtime schema introspection (`og schema [op]`),
//! Code Mode `og-tools.d.ts` generation via `og_core::reflect::source::typescript`,
//! and `packages/launcher/project-inputs.json` generation.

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
            let actions: Vec<Value> = registry::all_actions()
                .into_iter()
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
                .map(|&name| {
                    let (summary, _) = probe_member_info(name);
                    json!({
                        "name": format!("probe.{name}"),
                        "method": name,
                        "description": summary,
                    })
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
            if !og_probe::MEMBERS.contains(&method) {
                return Err(OgCliError::new(
                    "CLI_SCHEMA_NOT_FOUND",
                    format!("unknown probe method `{method}`; run `og schema` to list all methods"),
                ));
            }
            let (summary, params_schema) = probe_member_info(method);
            let payload = json!({
                "ok": true,
                "name": format!("probe.{method}"),
                "method": method,
                "summary": summary,
                "requestSchema": params_schema,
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

/// Concise summary and JSON Schema for each of the 54 `og_probe::MEMBERS` RPCs.
pub fn probe_member_info(method: &str) -> (&'static str, Value) {
    let empty = || json!({ "type": "object", "additionalProperties": false });
    match method {
        "hello" => (
            "Handshake returning engine version, build ID, capabilities, and served probe members.",
            json!({
                "type": "object",
                "properties": {
                    "hostBuildId": { "type": "string" },
                    "simAbiId": { "type": "string" }
                }
            }),
        ),
        "tick" => ("Return the current fixed-step simulation tick.", empty()),
        "state" => (
            "Return world tick, entity count, resources, and facts.",
            empty(),
        ),
        "advance" => (
            "Advance simulation by N fixed steps (deterministic).",
            json!({
                "type": "object",
                "properties": { "steps": { "type": "integer", "minimum": 1 } },
                "required": ["steps"]
            }),
        ),
        "pause" => ("Pause simulation ticking.", empty()),
        "resume" => ("Resume simulation ticking.", empty()),
        "input" => (
            "Inject keyboard, mouse, touch, gamepad, or intent input into the simulation.",
            json!({
                "type": "object",
                "properties": {
                    "kind": { "type": "string" },
                    "code": { "type": "string" },
                    "pressed": { "type": "boolean" },
                    "x": { "type": "number" },
                    "y": { "type": "number" },
                    "action": { "type": "string" },
                    "value": {}
                }
            }),
        ),
        "accepted" => (
            "Report which input events were accepted on the last tick.",
            empty(),
        ),
        "pick" => (
            "Pick world entity at viewport coordinates.",
            json!({
                "type": "object",
                "properties": {
                    "x": { "type": "number" },
                    "y": { "type": "number" }
                },
                "required": ["x", "y"]
            }),
        ),
        "entity" => (
            "Inspect one entity's components by name or `#index.gen` ID.",
            json!({
                "type": "object",
                "properties": { "id": { "type": "string" } },
                "required": ["id"]
            }),
        ),
        "bounds" => (
            "Return world-space and screen-space bounds of an entity.",
            json!({
                "type": "object",
                "properties": { "id": { "type": "string" } },
                "required": ["id"]
            }),
        ),
        "patch" => (
            "Patch an entity component or resource field in memory.",
            json!({
                "type": "object",
                "properties": {
                    "id": { "type": "string" },
                    "component": { "type": "string" },
                    "fields": { "type": "object" }
                },
                "required": ["id", "component", "fields"]
            }),
        ),
        "run" => (
            "Execute a bounded probe program sequence in one round-trip.",
            json!({
                "type": "object",
                "properties": { "ops": { "type": "array", "items": { "type": "object" } } },
                "required": ["ops"]
            }),
        ),
        "read" => (
            "Read a dotted world target (or full state when omitted).",
            json!({
                "type": "object",
                "properties": { "target": { "type": "string" } }
            }),
        ),
        "set" => (
            "Set a dotted world resource/component target.",
            json!({
                "type": "object",
                "properties": {
                    "target": { "type": "string" },
                    "value": {}
                },
                "required": ["target", "value"]
            }),
        ),
        "get" => (
            "Get a dotted world resource/component target.",
            json!({
                "type": "object",
                "properties": { "target": { "type": "string" } },
                "required": ["target"]
            }),
        ),
        "capture" => (
            "Capture the current rendered frame as PNG (with optional debug view).",
            json!({
                "type": "object",
                "properties": {
                    "width": { "type": "integer" },
                    "height": { "type": "integer" },
                    "view": { "type": "string" },
                    "scale": { "type": "number" }
                }
            }),
        ),
        "capture_views" => (
            "Capture multiple named viewpoints in one call.",
            json!({
                "type": "object",
                "properties": {
                    "views": { "type": "array", "items": { "type": "object" } },
                    "width": { "type": "integer" },
                    "height": { "type": "integer" }
                },
                "required": ["views"]
            }),
        ),
        "capture_strip" => (
            "Capture a timed strip of frames across fixed ticks.",
            json!({
                "type": "object",
                "properties": {
                    "frames": { "type": "integer" },
                    "every": { "type": "integer" },
                    "width": { "type": "integer" },
                    "height": { "type": "integer" }
                }
            }),
        ),
        "sweep" => (
            "Sweep a parameter over candidate values and capture frames.",
            json!({
                "type": "object",
                "properties": {
                    "path": { "type": "string" },
                    "values": { "type": "array" },
                    "steps": { "type": "integer" }
                },
                "required": ["path", "values"]
            }),
        ),
        "reload" => (
            "Trigger hot reload of modified game scripts and cooked assets.",
            empty(),
        ),
        "snapshot" => (
            "Save a deterministic simulation + table checkpoint (returns snapshot id).",
            json!({
                "type": "object",
                "properties": { "id": { "type": "string" } }
            }),
        ),
        "restore" => (
            "Restore a previously saved snapshot (including `file.table` runtime state).",
            json!({
                "type": "object",
                "properties": { "id": { "type": "string" } },
                "required": ["id"]
            }),
        ),
        "dump" => (
            "Run a named dump handler registered by the game.",
            json!({
                "type": "object",
                "properties": { "name": { "type": "string" } }
            }),
        ),
        "commands" => (
            "Run a command channel script string (e.g. `0.1:key:Space;1.0:quit`).",
            json!({
                "type": "object",
                "properties": { "script": { "type": "string" } },
                "required": ["script"]
            }),
        ),
        "listen" => (
            "Capture rendered audio output as WAV over N seconds.",
            json!({
                "type": "object",
                "properties": { "seconds": { "type": "number" } }
            }),
        ),
        "memory" => ("Report runtime memory counters.", empty()),
        "describe" => (
            "Describe registered components, resources, tables, and schemas.",
            json!({
                "type": "object",
                "properties": { "filter": { "type": "string" } }
            }),
        ),
        "expect" => (
            "Evaluate an expectation predicate against the current world.",
            json!({
                "type": "object",
                "properties": { "expr": { "type": "string" } },
                "required": ["expr"]
            }),
        ),
        "expectations" => ("Return accumulated expectation results.", empty()),
        "assertions" => (
            "Query registered runtime assertions and violation/coverage counts.",
            json!({
                "type": "object",
                "properties": { "reset": { "type": "boolean" } }
            }),
        ),
        "assertion_events" => ("Return recorded assertion event history.", empty()),
        "pick_ui" => (
            "Pick UI element at viewport coordinates.",
            json!({
                "type": "object",
                "properties": { "x": { "type": "number" }, "y": { "type": "number" } },
                "required": ["x", "y"]
            }),
        ),
        "ui" => (
            "Inspect semantic UI tree.",
            json!({
                "type": "object",
                "properties": { "root": { "type": "string" } }
            }),
        ),
        "ui_act" => (
            "Act on a semantic UI node (click, focus, setValue, submit).",
            json!({
                "type": "object",
                "properties": {
                    "id": { "type": "string" },
                    "text": { "type": "string" },
                    "action": { "type": "string" },
                    "value": {}
                }
            }),
        ),
        "marks" => (
            "Render annotated bounding/screen marks overlay.",
            json!({
                "type": "object",
                "properties": { "entities": { "type": "array", "items": { "type": "string" } } }
            }),
        ),
        "timeline" => (
            "Inspect or scrub active animation/cutscene timelines.",
            json!({
                "type": "object",
                "properties": { "id": { "type": "string" } }
            }),
        ),
        "visible" => (
            "Check frustum/occlusion visibility of entities.",
            json!({
                "type": "object",
                "properties": { "entities": { "type": "array", "items": { "type": "string" } } }
            }),
        ),
        "logs" => (
            "Read recent simulation log lines.",
            json!({
                "type": "object",
                "properties": { "since": { "type": "integer" }, "limit": { "type": "integer" } }
            }),
        ),
        "project" => (
            "Project world 3D coordinates to viewport pixel coordinates.",
            json!({
                "type": "object",
                "properties": { "points": { "type": "array" } },
                "required": ["points"]
            }),
        ),
        "unproject" => (
            "Unproject viewport pixel coordinates to world ray.",
            json!({
                "type": "object",
                "properties": { "x": { "type": "number" }, "y": { "type": "number" } },
                "required": ["x", "y"]
            }),
        ),
        "raycast" => (
            "Cast a read-only physics ray and return hit facts.",
            json!({
                "type": "object",
                "properties": {
                    "origin": { "type": "array", "items": { "type": "number" } },
                    "dir": { "type": "array", "items": { "type": "number" } },
                    "maxDist": { "type": "number" }
                },
                "required": ["origin", "dir"]
            }),
        ),
        "overlap" => (
            "Query read-only physics shape overlap.",
            json!({
                "type": "object",
                "properties": {
                    "center": { "type": "array", "items": { "type": "number" } },
                    "radius": { "type": "number" }
                },
                "required": ["center", "radius"]
            }),
        ),
        "query" => (
            "Query ECS entities filtered by component membership (`with`/`without`/`limit`).",
            json!({
                "type": "object",
                "properties": {
                    "with": { "type": "array", "items": { "type": "string" } },
                    "without": { "type": "array", "items": { "type": "string" } },
                    "limit": { "type": "integer" }
                }
            }),
        ),
        "diff" => (
            "Compute ECS component diff since a prior tick or snapshot.",
            json!({
                "type": "object",
                "properties": { "since": { "type": "integer" } }
            }),
        ),
        "trace_events" => (
            "Read emitted ECS events over recent ticks.",
            json!({
                "type": "object",
                "properties": {
                    "events": { "type": "array", "items": { "type": "string" } },
                    "limit": { "type": "integer" }
                }
            }),
        ),
        "clearance" => (
            "Measure spatial clearance around an entity or point.",
            json!({
                "type": "object",
                "properties": { "id": { "type": "string" }, "point": { "type": "array" } }
            }),
        ),
        "ui_facts" => (
            "Read measured UI layout rects, overlaps, clipping, and text facts.",
            json!({
                "type": "object",
                "properties": { "screen": { "type": "string" } }
            }),
        ),
        "frame_telemetry" => (
            "Read latest GPU/CPU frame timing and pass telemetry.",
            json!({
                "type": "object",
                "properties": { "passes": { "type": "boolean" } }
            }),
        ),
        "world_semantics" => (
            "Read high-level semantic world summary (regions, actors, goals).",
            json!({
                "type": "object",
                "properties": { "detail": { "type": "string" } }
            }),
        ),
        "wait_until" => (
            "Advance simulation until predicate matches or maxSteps reached.",
            json!({
                "type": "object",
                "properties": {
                    "expr": { "type": "string" },
                    "maxSteps": { "type": "integer" }
                },
                "required": ["expr"]
            }),
        ),
        "tables" => (
            "List loaded `file.table` handles, component schema names, row counts, and fields.",
            empty(),
        ),
        "table_get" => (
            "Read rows of a loaded `file.table` by path, optional row id, field mask, cursor, and limit.",
            json!({
                "type": "object",
                "properties": {
                    "table": { "type": "string" },
                    "row": { "type": "string" },
                    "fields": { "type": "array", "items": { "type": "string" } },
                    "cursor": { "type": "integer" },
                    "limit": { "type": "integer" }
                },
                "required": ["table"]
            }),
        ),
        "table_patch" => (
            "Memory-only hot patch of a loaded `file.table` row (rolled back by `restore`).",
            json!({
                "type": "object",
                "properties": {
                    "table": { "type": "string" },
                    "row": { "type": "string" },
                    "values": { "type": "object" }
                },
                "required": ["table", "row", "values"]
            }),
        ),
        _ => ("Typed og-probe RPC.", json!({ "type": "object" })),
    }
}

/// Generates TypeScript declarations (`og-tools.d.ts`) for the Code Mode `og` global
/// using `og_core::reflect::source::typescript` and `og_probe::MEMBERS`.
pub fn og_tools_dts() -> String {
    let mut out = String::from("// Generated from og-cli typed Actions and og-probe protocol.\n\n");
    if let Some(apply) = registry::find_by_name("apply")
        && let Ok(ts) = og_core::reflect::source::typescript(&apply.input_schema(), "ApplyRequest")
    {
        out.push_str(&ts);
        out.push('\n');
    }
    if let Some(exp) = registry::find_by_name("experiment")
        && let Ok(ts) =
            og_core::reflect::source::typescript(&exp.input_schema(), "ExperimentRequest")
    {
        out.push_str(&ts);
        out.push('\n');
    }

    out.push_str("export interface OgProbeClient {\n");
    out.push_str(
        "  call(method: string, params?: Record<string, unknown>, port?: number): unknown;\n",
    );
    for &member in og_probe::MEMBERS {
        let (summary, _) = probe_member_info(member);
        let camel = snake_to_camel(member);
        out.push_str(&format!(
            "  /** {} */\n  {camel}(params?: Record<string, unknown>): unknown;\n",
            summary.replace("*/", "* /")
        ));
    }
    out.push_str("}\n\n");

    out.push_str(
        r#"export interface OgGameClient {
  start(opts?: { port?: number; timeout?: number; headed?: boolean; noCheck?: boolean }): unknown;
  status(opts?: { port?: number }): unknown;
  logs(opts?: { port?: number; tail?: number }): unknown;
  stop(opts?: { port?: number }): unknown;
}

export interface OgCodeModeHost {
  /** Persistent WebSocket probe client bound to the session port (reuses one TCP/WS connection). */
  probe: OgProbeClient;
  /** Detached background game process lifecycle (start/status/logs/stop). */
  game: OgGameClient;
  /** Execute atomic authoring operations (write/patchTable/patchScene/patchLiteral/importAsset/installPack/syncStrings/move/remove). */
  apply(req: ApplyRequest): unknown;
  /** Query project/assets/prefab/vfx/flow/i18n/ui/art/frame/compare/model/sprite/video/doctor/brief facts. */
  inspect(target: string, args?: Record<string, unknown>): unknown;
  /** Run check/test/build/cook/explore/replay_record/replay_compare/cost/render/run. */
  verify(mode: string, args?: Record<string, unknown>): unknown;
  /** Run deterministic multi-seed headless variant experiments. */
  experiment(req: ExperimentRequest): unknown;
  /** Search engine API, catalogues, schemas, or probe docs. */
  search(query: string, opts?: { kind?: string; limit?: number; scope?: string }): unknown;
  /** Read JSON Schema for any action or `probe.<method>`. */
  schema(op?: string): unknown;
  /** Register an image file path (under project or cwd) to attach to the MCP/eval response. */
  attachImage(path: string): void;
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
