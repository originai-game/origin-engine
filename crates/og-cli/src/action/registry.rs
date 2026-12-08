//! Single source of truth for all `og` actions and CLI commands.
//!
//! Replaces the string-DSL `spec/catalogue.rs`, `spec/schema.rs`, `spec/docs.rs`,
//! and `spec/mcp_schema.rs` with typed [`Action`] implementations and typed
//! [`LegacySpec`] descriptors (`OptionDef` + `PositionalArg`).

use crate::action::apply::{ApplyAction, MvAction, RmAction, SetAction};
use crate::action::schema::SchemaAction;
use crate::action::{
    Action, ActionOutput, ErasedAction, PositionalArg, ProjectCtx, Scope, TypedAction,
};
use crate::commands::*;
use crate::output_error::OgCliError;
use crate::project;
use og_core::reflect::source::schemars::{self, JsonSchema};
use serde::Deserialize;
use serde_json::{Map, Value, json};
use std::path::PathBuf;
use std::process::ExitCode;
use std::time::Duration;

// ── Native Typed Actions: Probe, Game, Eval, Experiment ──────────────────────

#[derive(Clone, Debug, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ProbeReq {
    /// Typed probe RPC method name (see `og schema` for all 54 methods).
    pub method: String,
    /// Optional JSON parameters (object or JSON string).
    #[serde(default)]
    pub params: Option<Value>,
    /// Loopback probe WebSocket port (default 47800 or `$OG_PROBE_PORT`).
    #[serde(default)]
    pub port: Option<u16>,
    /// Output file path for binary capture/marks/listen payloads.
    #[serde(default)]
    pub out: Option<String>,
    /// Timeout in seconds (default 30 or `$OG_PROBE_TIMEOUT`).
    #[serde(default)]
    pub timeout: Option<u64>,
    /// Return raw JSON-RPC answer frame without unwrapping `result`.
    #[serde(default)]
    pub raw: bool,
}

pub struct ProbeAction;

impl Action for ProbeAction {
    type Req = ProbeReq;
    type Resp = Value;

    const NAME: &'static str = "probe";
    const CLI_PATH: &'static str = "probe";
    const SUMMARY: &'static str = "Call the running game's typed probe RPC";
    const SCOPE: Scope = Scope::Author;
    const POSITIONALS: &'static [PositionalArg] = &[
        PositionalArg {
            field: "method",
            required: true,
            variadic: false,
        },
        PositionalArg {
            field: "params",
            required: false,
            variadic: false,
        },
    ];

    fn run(&self, ctx: &ProjectCtx, req: ProbeReq) -> Result<ActionOutput<Value>, OgCliError> {
        let port = req.port.unwrap_or_else(|| {
            std::env::var("OG_PROBE_PORT")
                .ok()
                .and_then(|p| p.parse().ok())
                .unwrap_or(probe::DEFAULT_PORT)
        });
        let timeout_secs = req.timeout.unwrap_or_else(|| {
            std::env::var("OG_PROBE_TIMEOUT")
                .ok()
                .and_then(|t| t.parse::<u64>().ok())
                .filter(|&s| s > 0)
                .unwrap_or(probe::DEFAULT_TIMEOUT_SECS)
        });
        if timeout_secs == 0 {
            return Err(OgCliError::new(
                "CLI_INVALID_ARGS",
                "--timeout takes positive seconds",
            ));
        }
        let params = match req.params {
            None => json!({}),
            Some(Value::String(s)) => serde_json::from_str(&s).map_err(|e| {
                OgCliError::new(
                    "CLI_INVALID_ARGS",
                    format!(
                        "the params are not JSON ({e}); write them as one argument, such as '{{\"steps\": 60}}'"
                    ),
                )
            })?,
            Some(v) => v,
        };
        let answer =
            probe::call_with_timeout(port, &req.method, params, Duration::from_secs(timeout_secs))
                .map_err(|e| OgCliError::new("PROBE_UNREACHABLE", e))?;

        if req.raw {
            let exit = if answer.get("error").is_some() { 1 } else { 0 };
            let human = answer.to_string();
            return Ok(ActionOutput::new(answer)
                .with_human(human)
                .with_exit_code(exit));
        }
        if let Some(err) = answer.get("error") {
            let msg = format!(
                "{}: error {}: {}",
                req.method,
                err["code"],
                err["message"].as_str().unwrap_or("")
            );
            return Err(OgCliError::new("PROBE_RPC_ERROR", msg).with_context(err.clone()));
        }
        let mut result = answer.get("result").cloned().unwrap_or(Value::Null);
        let has_binary = result.get("png").is_some()
            || result.get("wav").is_some()
            || (matches!(req.method.as_str(), "capture_views" | "sweep")
                && result.get("frames").is_some());
        let mut images = Vec::new();
        if has_binary {
            let dest = match req.out.as_deref() {
                Some(o) => ctx.resolve_caller_path(o),
                None => {
                    let tick = result.get("tick").and_then(|v| v.as_u64());
                    probe::default_capture_path(ctx.root.as_deref(), &req.method, tick)
                }
            };
            images = probe::extract_binaries(&req.method, &mut result, &dest)
                .map_err(|e| OgCliError::new("PROBE_IO_ERROR", e))?;
        }
        let human = serde_json::to_string_pretty(&result).unwrap_or_default();
        let data = if ctx.json {
            let refused = probe::is_refusal(&req.method, &result);
            if refused {
                match result {
                    Value::Object(mut map) => {
                        map.entry("ok".to_string()).or_insert(Value::Bool(true));
                        map.insert("refused".to_string(), Value::Bool(true));
                        Value::Object(map)
                    }
                    other => json!({ "ok": true, "refused": true, "value": other }),
                }
            } else {
                match result {
                    Value::Object(mut map) => {
                        map.entry("ok".to_string()).or_insert(Value::Bool(true));
                        Value::Object(map)
                    }
                    Value::Array(items) => json!({ "ok": true, "items": items }),
                    other => json!({ "ok": true, "value": other }),
                }
            }
        } else {
            result
        };
        Ok(ActionOutput::new(data)
            .with_images(images)
            .with_human(human))
    }
}

#[derive(Clone, Debug, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct GameStartReq {
    #[serde(default)]
    pub port: Option<u16>,
    #[serde(default)]
    pub timeout: Option<u64>,
    #[serde(default)]
    pub headed: bool,
    #[serde(default)]
    pub no_check: bool,
}

#[derive(Clone, Debug, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct GamePortReq {
    #[serde(default)]
    pub port: Option<u16>,
}

#[derive(Clone, Debug, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct GameLogsReq {
    #[serde(default)]
    pub port: Option<u16>,
    #[serde(default)]
    pub tail: Option<usize>,
}

pub struct GameStartAction;
impl Action for GameStartAction {
    type Req = GameStartReq;
    type Resp = game::GameStatus;
    const NAME: &'static str = "game.start";
    const CLI_PATH: &'static str = "game start";
    const SUMMARY: &'static str = "Start a detached probe-enabled game process";
    fn run(
        &self,
        ctx: &ProjectCtx,
        req: GameStartReq,
    ) -> Result<ActionOutput<game::GameStatus>, OgCliError> {
        let root = ctx.require_root()?;
        let status = game::start(
            root,
            req.port.unwrap_or(probe::DEFAULT_PORT),
            req.timeout.unwrap_or(game::DEFAULT_START_TIMEOUT_SECS),
            !req.headed,
            req.no_check,
        )
        .map_err(|e| OgCliError::new("GAME_START_FAILED", e))?;
        Ok(ActionOutput::new(status))
    }
}

pub struct GameStatusAction;
impl Action for GameStatusAction {
    type Req = GamePortReq;
    type Resp = game::GameStatus;
    const NAME: &'static str = "game.status";
    const CLI_PATH: &'static str = "game status";
    const SUMMARY: &'static str = "Check status and probe readiness of a managed background game";
    fn run(
        &self,
        ctx: &ProjectCtx,
        req: GamePortReq,
    ) -> Result<ActionOutput<game::GameStatus>, OgCliError> {
        let root = ctx.require_root()?;
        let status = game::status(root, req.port.unwrap_or(probe::DEFAULT_PORT))
            .map_err(|e| OgCliError::new("GAME_STATUS_FAILED", e))?;
        Ok(ActionOutput::new(status))
    }
}

pub struct GameLogsAction;
impl Action for GameLogsAction {
    type Req = GameLogsReq;
    type Resp = game::GameLogs;
    const NAME: &'static str = "game.logs";
    const CLI_PATH: &'static str = "game logs";
    const SUMMARY: &'static str =
        "Read bounded log tail (up to 64 KiB) of a managed background game";
    fn run(
        &self,
        ctx: &ProjectCtx,
        req: GameLogsReq,
    ) -> Result<ActionOutput<game::GameLogs>, OgCliError> {
        let root = ctx.require_root()?;
        let logs = game::logs(root, req.port.unwrap_or(probe::DEFAULT_PORT), req.tail)
            .map_err(|e| OgCliError::new("GAME_LOGS_FAILED", e))?;
        Ok(ActionOutput::new(logs))
    }
}

pub struct GameStopAction;
impl Action for GameStopAction {
    type Req = GamePortReq;
    type Resp = game::GameStop;
    const NAME: &'static str = "game.stop";
    const CLI_PATH: &'static str = "game stop";
    const SUMMARY: &'static str = "Stop a managed background game owned by `og game start`";
    fn run(
        &self,
        ctx: &ProjectCtx,
        req: GamePortReq,
    ) -> Result<ActionOutput<game::GameStop>, OgCliError> {
        let root = ctx.require_root()?;
        let stopped = game::stop(root, req.port.unwrap_or(probe::DEFAULT_PORT))
            .map_err(|e| OgCliError::new("GAME_STOP_FAILED", e))?;
        Ok(ActionOutput::new(stopped))
    }
}

// ── Typed OptionDef for Legacy CLI Commands ──────────────────────────────────

#[derive(Clone, Copy, Debug)]
pub enum OptionKind {
    Flag,
    String,
    OptionalString,
    Integer,
    Number,
    Json,
    Enum(&'static [&'static str]),
}

#[derive(Clone, Copy, Debug)]
pub struct OptionDef {
    pub name: &'static str,
    pub kind: OptionKind,
    pub required: bool,
    pub repeated: bool,
}

impl OptionDef {
    pub const fn flag(name: &'static str) -> Self {
        Self {
            name,
            kind: OptionKind::Flag,
            required: false,
            repeated: false,
        }
    }
    pub const fn str(name: &'static str) -> Self {
        Self {
            name,
            kind: OptionKind::String,
            required: false,
            repeated: false,
        }
    }
    pub const fn req_str(name: &'static str) -> Self {
        Self {
            name,
            kind: OptionKind::String,
            required: true,
            repeated: false,
        }
    }
    pub const fn opt_str(name: &'static str) -> Self {
        Self {
            name,
            kind: OptionKind::OptionalString,
            required: false,
            repeated: false,
        }
    }
    pub const fn rep_str(name: &'static str) -> Self {
        Self {
            name,
            kind: OptionKind::String,
            required: false,
            repeated: true,
        }
    }
    pub const fn int(name: &'static str) -> Self {
        Self {
            name,
            kind: OptionKind::Integer,
            required: false,
            repeated: false,
        }
    }
    pub const fn req_int(name: &'static str) -> Self {
        Self {
            name,
            kind: OptionKind::Integer,
            required: true,
            repeated: false,
        }
    }
    pub const fn num(name: &'static str) -> Self {
        Self {
            name,
            kind: OptionKind::Number,
            required: false,
            repeated: false,
        }
    }
    pub const fn json(name: &'static str) -> Self {
        Self {
            name,
            kind: OptionKind::Json,
            required: false,
            repeated: false,
        }
    }
    pub const fn choice(name: &'static str, values: &'static [&'static str]) -> Self {
        Self {
            name,
            kind: OptionKind::Enum(values),
            required: false,
            repeated: false,
        }
    }

    pub fn schema(&self) -> Value {
        let base = match self.kind {
            OptionKind::Flag => json!({ "type": "boolean" }),
            OptionKind::String => json!({ "type": "string" }),
            OptionKind::OptionalString => {
                json!({ "oneOf": [{ "type": "boolean" }, { "type": "string" }] })
            }
            OptionKind::Integer => json!({ "type": "integer" }),
            OptionKind::Number => json!({ "type": "number" }),
            OptionKind::Json => json!({ "type": "object" }),
            OptionKind::Enum(values) => json!({ "type": "string", "enum": values }),
        };
        if self.repeated {
            json!({ "type": "array", "items": base, "minItems": 1 })
        } else {
            base
        }
    }
}

pub struct LegacySpec {
    pub name: &'static str,
    pub cli_path: &'static str,
    pub summary: &'static str,
    pub scope: Scope,
    pub blocking: bool,
    pub positionals: &'static [PositionalArg],
    pub options: &'static [OptionDef],
    pub image_pointers: &'static [&'static str],
    pub launcher_input_index: Option<usize>,
    pub execute: fn(&[&str]) -> ExitCode,
}

impl LegacySpec {
    pub fn input_schema(&self) -> Value {
        let mut properties = Map::new();
        let mut required = Vec::new();
        for pos in self.positionals {
            let prop = if pos.variadic {
                json!({
                    "type": "array",
                    "items": { "type": "string" },
                    "minItems": usize::from(pos.required)
                })
            } else {
                json!({ "type": "string" })
            };
            properties.insert(pos.field.into(), prop);
            if pos.required {
                required.push(pos.field.to_string());
            }
        }
        for opt in self.options {
            let key = opt.name.replace('-', "_");
            properties.insert(key.clone(), opt.schema());
            if opt.required {
                required.push(key);
            }
        }
        if self.cli_path != "bake textures" {
            properties.insert("project".into(), json!({ "type": "string" }));
        }
        json!({
            "type": "object",
            "properties": properties,
            "required": required,
            "additionalProperties": false
        })
    }

    pub fn boolean_flags(&self) -> Vec<&'static str> {
        self.options
            .iter()
            .filter(|o| matches!(o.kind, OptionKind::Flag))
            .map(|o| o.name)
            .collect()
    }
}

#[derive(Clone, Copy)]
pub enum RegisteredAction {
    Typed(&'static dyn ErasedAction),
    Legacy(&'static LegacySpec),
}

impl RegisteredAction {
    pub fn name(&self) -> &'static str {
        match self {
            Self::Typed(a) => a.name(),
            Self::Legacy(l) => l.name,
        }
    }
    pub fn cli_path(&self) -> &'static str {
        match self {
            Self::Typed(a) => a.cli_path(),
            Self::Legacy(l) => l.cli_path,
        }
    }
    pub fn summary(&self) -> &'static str {
        match self {
            Self::Typed(a) => a.summary(),
            Self::Legacy(l) => l.summary,
        }
    }
    pub fn scope(&self) -> Scope {
        match self {
            Self::Typed(a) => a.scope(),
            Self::Legacy(l) => l.scope,
        }
    }
    pub fn blocking(&self) -> bool {
        match self {
            Self::Typed(a) => a.blocking(),
            Self::Legacy(l) => l.blocking,
        }
    }
    pub fn positionals(&self) -> &'static [PositionalArg] {
        match self {
            Self::Typed(a) => a.positionals(),
            Self::Legacy(l) => l.positionals,
        }
    }
    pub fn input_schema(&self) -> Value {
        match self {
            Self::Typed(a) => a.input_schema(),
            Self::Legacy(l) => l.input_schema(),
        }
    }
    pub fn output_schema(&self) -> Value {
        match self {
            Self::Typed(a) => a.output_schema(),
            Self::Legacy(_) => json!({ "type": "object" }),
        }
    }
    pub fn launcher_input_index(&self) -> Option<usize> {
        match self {
            Self::Typed(a) => a.launcher_input_index(),
            Self::Legacy(l) => l.launcher_input_index,
        }
    }
}

// ── Static Instances ─────────────────────────────────────────────────────────

static SCHEMA_ACTION: TypedAction<SchemaAction> = TypedAction(SchemaAction);
static APPLY_ACTION: TypedAction<ApplyAction> = TypedAction(ApplyAction);
static SET_ACTION: TypedAction<SetAction> = TypedAction(SetAction);
static MV_ACTION: TypedAction<MvAction> = TypedAction(MvAction);
static RM_ACTION: TypedAction<RmAction> = TypedAction(RmAction);
static PROBE_ACTION: TypedAction<ProbeAction> = TypedAction(ProbeAction);
static GAME_START_ACTION: TypedAction<GameStartAction> = TypedAction(GameStartAction);
static GAME_STATUS_ACTION: TypedAction<GameStatusAction> = TypedAction(GameStatusAction);
static GAME_LOGS_ACTION: TypedAction<GameLogsAction> = TypedAction(GameLogsAction);
static GAME_STOP_ACTION: TypedAction<GameStopAction> = TypedAction(GameStopAction);
static EVAL_ACTION: TypedAction<crate::codemode::EvalAction> =
    TypedAction(crate::codemode::EvalAction);
static EXPERIMENT_ACTION: TypedAction<crate::commands::experiment::ExperimentAction> =
    TypedAction(crate::commands::experiment::ExperimentAction);

const POS_OPT_INPUT: &[PositionalArg] = &[PositionalArg {
    field: "input",
    required: false,
    variadic: false,
}];
const POS_REQ_INPUT: &[PositionalArg] = &[PositionalArg {
    field: "input",
    required: true,
    variadic: false,
}];
const POS_REQ_ID: &[PositionalArg] = &[PositionalArg {
    field: "id",
    required: true,
    variadic: false,
}];
const POS_REQ_FILE: &[PositionalArg] = &[PositionalArg {
    field: "file",
    required: true,
    variadic: false,
}];

const API_KINDS: &[&str] = &[
    "module",
    "fn",
    "record",
    "type",
    "member",
    "const",
    "value",
    "column",
    "component",
    "behavior",
    "ui",
    "file",
    "screen",
    "control",
    "system",
    "genre",
    "look",
    "vfx",
    "font",
    "sfx",
    "commands",
    "creation",
];

fn prepend<'a>(head: &[&'a str], tail: &[&'a str]) -> Vec<&'a str> {
    head.iter().chain(tail).copied().collect()
}
fn api_list(a: &[&str]) -> ExitCode {
    api::run(&prepend(&["list"], a))
}
fn api_find(a: &[&str]) -> ExitCode {
    api::run(&prepend(&["find"], a))
}
fn api_show(a: &[&str]) -> ExitCode {
    api::run(&prepend(&["show"], a))
}
fn api_gen(a: &[&str]) -> ExitCode {
    api::run(&prepend(&["gen"], a))
}
fn api_check(a: &[&str]) -> ExitCode {
    api::run(&prepend(&["check"], a))
}
fn replay_record(a: &[&str]) -> ExitCode {
    replay::run(&prepend(&["record"], a))
}
fn replay_compare(a: &[&str]) -> ExitCode {
    replay::run(&prepend(&["compare"], a))
}
fn migrate_three(a: &[&str]) -> ExitCode {
    migrate::run(&prepend(&["three"], a))
}
fn cache_gc(a: &[&str]) -> ExitCode {
    cache::run(&prepend(&["gc"], a))
}
fn ws_load(a: &[&str]) -> ExitCode {
    world_server::run(&prepend(&["load"], a))
}
fn ws_token(a: &[&str]) -> ExitCode {
    world_server::run(&prepend(&["token"], a))
}
fn ws_cert(a: &[&str]) -> ExitCode {
    world_server::run(&prepend(&["cert"], a))
}
fn preview_model_fn(a: &[&str]) -> ExitCode {
    model::execute(a, model::preview::run)
}
fn bake_textures_fn(a: &[&str]) -> ExitCode {
    model::execute(a, model::bake::run)
}
fn process_mesh_fn(a: &[&str]) -> ExitCode {
    model::execute(a, model::process::run)
}
fn process_repair_fn(a: &[&str]) -> ExitCode {
    model::execute(a, model::repair::run)
}
fn process_decimate_fn(a: &[&str]) -> ExitCode {
    model::execute(a, model::decimate::run)
}
fn process_unwrap_fn(a: &[&str]) -> ExitCode {
    model::execute(a, model::unwrap::run)
}
fn process_place_fn(a: &[&str]) -> ExitCode {
    model::execute(a, model::place::run)
}
fn process_collide_fn(a: &[&str]) -> ExitCode {
    model::execute(a, model::collide::run)
}
fn process_rig_fn(a: &[&str]) -> ExitCode {
    model::execute(a, model::rig::run)
}
fn process_program_fn(a: &[&str]) -> ExitCode {
    model::execute(a, model::build::run)
}
fn bake_proj_init(a: &[&str]) -> ExitCode {
    bake_projection::run(&prepend(&["init"], a))
}
fn bake_proj_plan(a: &[&str]) -> ExitCode {
    bake_projection::run(&prepend(&["plan"], a))
}
fn bake_proj_prepare(a: &[&str]) -> ExitCode {
    bake_projection::run(&prepend(&["prepare"], a))
}
fn bake_proj_project(a: &[&str]) -> ExitCode {
    bake_projection::run(&prepend(&["project"], a))
}
fn bake_proj_holes(a: &[&str]) -> ExitCode {
    bake_projection::run(&prepend(&["holes"], a))
}
fn bake_proj_export(a: &[&str]) -> ExitCode {
    bake_projection::run(&prepend(&["export"], a))
}

static LEGACY_SPECS: &[LegacySpec] = &[
    // ── Project bootstrap & core author commands ─────────────────────────────
    LegacySpec {
        name: "create",
        cli_path: "create",
        summary: "Create a project with a connected menu shell",
        scope: Scope::Author,
        blocking: false,
        positionals: &[PositionalArg {
            field: "dir",
            required: false,
            variadic: false,
        }],
        options: &[
            OptionDef::str("name"),
            OptionDef::str("id"),
            OptionDef::str("premise"),
            OptionDef::choice("form", &["2d", "2.5d", "3d"]),
            OptionDef::str("genre"),
            OptionDef::str("view"),
            OptionDef::str("look"),
            OptionDef::str("variant"),
            OptionDef::str("platform"),
            OptionDef::str("input"),
            OptionDef::str("players"),
            OptionDef::str("lang"),
            OptionDef::str("music"),
            OptionDef::str("engine"),
            OptionDef::flag("force"),
            OptionDef::flag("no-prompt"),
        ],
        image_pointers: &[],
        launcher_input_index: None,
        execute: create::run,
    },
    LegacySpec {
        name: "check",
        cli_path: "check",
        summary: "Check types, content, tables, localization, flow, styles, and system access",
        scope: Scope::Author,
        blocking: false,
        positionals: POS_OPT_INPUT,
        options: &[
            OptionDef::choice("tool", &["tsrs", "tsgo"]),
            OptionDef::int("checkers"),
            OptionDef::flag("require-checked"),
        ],
        image_pointers: &[],
        launcher_input_index: Some(0),
        execute: check::run,
    },
    LegacySpec {
        name: "doctor",
        cli_path: "doctor",
        summary: "Inspect host tools and engine pin compatibility",
        scope: Scope::Author,
        blocking: false,
        positionals: &[],
        options: &[OptionDef::flag("require-checked")],
        image_pointers: &[],
        launcher_input_index: None,
        execute: doctor::run,
    },
    LegacySpec {
        name: "api.list",
        cli_path: "api list",
        summary: "List API entries and built-in catalogues",
        scope: Scope::Author,
        blocking: false,
        positionals: &[],
        options: &[OptionDef::choice("kind", API_KINDS)],
        image_pointers: &[],
        launcher_input_index: None,
        execute: api_list,
    },
    LegacySpec {
        name: "api.find",
        cli_path: "api find",
        summary: "Find API entries and built-in assets",
        scope: Scope::Author,
        blocking: false,
        positionals: &[PositionalArg {
            field: "words",
            required: true,
            variadic: true,
        }],
        options: &[
            OptionDef::choice("kind", API_KINDS),
            OptionDef::int("limit"),
        ],
        image_pointers: &[],
        launcher_input_index: None,
        execute: api_find,
    },
    LegacySpec {
        name: "api.show",
        cli_path: "api show",
        summary: "Read an API entry, catalogue, creation matrix or command vocabulary",
        scope: Scope::Author,
        blocking: false,
        positionals: &[PositionalArg {
            field: "entry",
            required: true,
            variadic: false,
        }],
        options: &[OptionDef::choice("kind", API_KINDS), OptionDef::flag("all")],
        image_pointers: &[],
        launcher_input_index: None,
        execute: api_show,
    },
    LegacySpec {
        name: "brief",
        cli_path: "brief",
        summary: "Produce an art, audio or material creation brief from the project look",
        scope: Scope::Author,
        blocking: false,
        positionals: &[
            PositionalArg {
                field: "target",
                required: true,
                variadic: false,
            },
            PositionalArg {
                field: "subject",
                required: false,
                variadic: false,
            },
        ],
        options: &[
            OptionDef::rep_str("reference"),
            OptionDef::num("metres"),
            OptionDef::str("aspect"),
            OptionDef::str("role"),
            OptionDef::str("premise"),
        ],
        image_pointers: &[],
        launcher_input_index: None,
        execute: brief::run,
    },
    LegacySpec {
        name: "run",
        cli_path: "run",
        summary: "Cook, check and run a game with its probe",
        scope: Scope::Author,
        blocking: false,
        positionals: POS_OPT_INPUT,
        options: &[
            OptionDef::flag("headless"),
            OptionDef::str("commands"),
            OptionDef::str("commands-file"),
            OptionDef::int("seed"),
            OptionDef::int("port"),
            OptionDef::int("ticks"),
            OptionDef::str("out"),
            OptionDef::str("size"),
            OptionDef::rep_str("setup"),
            OptionDef::str("audio"),
            OptionDef::str("content"),
            OptionDef::str("platform-store"),
            OptionDef::str("platform-fake"),
            OptionDef::str("server"),
            OptionDef::str("player"),
            OptionDef::int("clock"),
            OptionDef::str("locale"),
            OptionDef::str("trace"),
            OptionDef::str("perf"),
            OptionDef::rep_str("budget"),
            OptionDef::flag("gpu-serial"),
            OptionDef::str("profile"),
            OptionDef::str("room"),
            OptionDef::str("shared"),
            OptionDef::str("shared-token-file"),
            OptionDef::str("shared-cert-hash"),
            OptionDef::flag("no-render"),
            OptionDef::flag("capture-only"),
            OptionDef::int("forks"),
            OptionDef::num("restart-at"),
            OptionDef::rep_str("restart-keep"),
            OptionDef::flag("no-check"),
            OptionDef::flag("require-checked"),
            OptionDef::str("device"),
            OptionDef::num("seconds"),
            OptionDef::flag("headed"),
            OptionDef::str("chrome"),
            OptionDef::str("cert"),
            OptionDef::str("key"),
            OptionDef::str("host"),
        ],
        image_pointers: &["/outputs", "/screenshots"],
        launcher_input_index: Some(0),
        execute: run::run,
    },
    LegacySpec {
        name: "test",
        cli_path: "test",
        summary: "Run project tests in parallel or validate the web host",
        scope: Scope::Author,
        blocking: false,
        positionals: POS_OPT_INPUT,
        options: &[
            OptionDef::str("filter"),
            OptionDef::rep_str("skip"),
            OptionDef::str("affected"),
            OptionDef::str("jobs"),
            OptionDef::flag("no-check"),
            OptionDef::flag("require-checked"),
            OptionDef::choice("host", &["web"]),
            OptionDef::int("ticks"),
            OptionDef::int("seed"),
            OptionDef::str("inputs"),
            OptionDef::str("capture"),
            OptionDef::str("size"),
            OptionDef::int("frames"),
            OptionDef::rep_str("setup"),
        ],
        image_pointers: &["/capture", "/shots"],
        launcher_input_index: Some(0),
        execute: test::run,
    },
    LegacySpec {
        name: "render",
        cli_path: "render",
        summary: "Render a scripted run to frames, video and a contact sheet",
        scope: Scope::Author,
        blocking: false,
        positionals: POS_OPT_INPUT,
        options: &[
            OptionDef::str("commands"),
            OptionDef::str("commands-file"),
            OptionDef::str("timeline"),
            OptionDef::int("fps"),
            OptionDef::num("from"),
            OptionDef::num("to"),
            OptionDef::str("size"),
            OptionDef::str("out"),
            OptionDef::choice("frames", &["png", "jpg"]),
            OptionDef::flag("audio"),
            OptionDef::int("contact-sheet"),
            OptionDef::flag("keyframes"),
            OptionDef::num("keyframe-change"),
            OptionDef::num("keyframe-gap"),
            OptionDef::int("jobs"),
            OptionDef::int("seed"),
            OptionDef::flag("no-check"),
        ],
        image_pointers: &["/contactSheet", "/frames", "/keyframes"],
        launcher_input_index: Some(0),
        execute: render::run,
    },
    LegacySpec {
        name: "cook",
        cli_path: "cook",
        summary: "Incrementally prepare project content",
        scope: Scope::Author,
        blocking: false,
        positionals: POS_OPT_INPUT,
        options: &[
            OptionDef::str("pack"),
            OptionDef::int("threads"),
            OptionDef::opt_str("report"),
            OptionDef::flag("watch"),
            OptionDef::int("exit-after"),
            OptionDef::flag("ui-only"),
            OptionDef::flag("fast"),
        ],
        image_pointers: &[],
        launcher_input_index: Some(0),
        execute: cook::run,
    },
    // ── Inspect family ───────────────────────────────────────────────────────
    LegacySpec {
        name: "inspect.project",
        cli_path: "inspect project",
        summary: "Read checked author configuration and host startup facts",
        scope: Scope::Author,
        blocking: false,
        positionals: &[],
        options: &[],
        image_pointers: &[],
        launcher_input_index: None,
        execute: project::run,
    },
    LegacySpec {
        name: "inspect.assets",
        cli_path: "inspect assets",
        summary: "Query declarations or cooked assets and their references",
        scope: Scope::Author,
        blocking: false,
        positionals: &[PositionalArg {
            field: "query",
            required: false,
            variadic: false,
        }],
        options: &[
            OptionDef::str("kind"),
            OptionDef::str("group"),
            OptionDef::flag("unused"),
            OptionDef::flag("refs"),
            OptionDef::flag("by"),
            OptionDef::flag("dupes"),
            OptionDef::int("near"),
            OptionDef::flag("no-cook"),
        ],
        image_pointers: &[],
        launcher_input_index: None,
        execute: assets::run,
    },
    LegacySpec {
        name: "inspect.prefab",
        cli_path: "inspect prefab",
        summary: "Read a flattened prefab and value provenance",
        scope: Scope::Author,
        blocking: false,
        positionals: POS_REQ_ID,
        options: &[OptionDef::str("scene"), OptionDef::str("instance")],
        image_pointers: &[],
        launcher_input_index: None,
        execute: prefab::inspect,
    },
    LegacySpec {
        name: "inspect.vfx",
        cli_path: "inspect vfx",
        summary: "Read deterministic VFX composition, budget, and compatibility facts",
        scope: Scope::Author,
        blocking: false,
        positionals: POS_REQ_ID,
        options: &[OptionDef::flag("no-cook")],
        image_pointers: &[],
        launcher_input_index: None,
        execute: vfx_inspect::inspect,
    },
    LegacySpec {
        name: "inspect.flow",
        cli_path: "inspect flow",
        summary: "Read story segments and reachable routes",
        scope: Scope::Author,
        blocking: false,
        positionals: &[],
        options: &[OptionDef::flag("routes")],
        image_pointers: &[],
        launcher_input_index: None,
        execute: flow::inspect,
    },
    LegacySpec {
        name: "inspect.i18n",
        cli_path: "inspect i18n",
        summary: "Read string usage or checked string tables",
        scope: Scope::Author,
        blocking: false,
        positionals: &[],
        options: &[
            OptionDef::flag("tables"),
            OptionDef::flag("builtins"),
            OptionDef::flag("index"),
        ],
        image_pointers: &[],
        launcher_input_index: None,
        execute: i18n::inspect,
    },
    LegacySpec {
        name: "inspect.ui",
        cli_path: "inspect ui",
        summary: "Measure UI layout across screens, locales and breakpoints",
        scope: Scope::Author,
        blocking: false,
        positionals: &[],
        options: &[
            OptionDef::rep_str("screen"),
            OptionDef::str("show"),
            OptionDef::str("breakpoints"),
            OptionDef::str("locales"),
            OptionDef::str("scales"),
            OptionDef::flag("high-contrast"),
            OptionDef::num("settle"),
            OptionDef::str("out"),
            OptionDef::flag("require-checked"),
        ],
        image_pointers: &["/frames", "/sheets", "/film"],
        launcher_input_index: None,
        execute: ui::inspect,
    },
    LegacySpec {
        name: "inspect.art",
        cli_path: "inspect art",
        summary: "Measure art against the project's authored look contract",
        scope: Scope::Author,
        blocking: false,
        positionals: &[],
        options: &[
            OptionDef::str("title"),
            OptionDef::str("play"),
            OptionDef::str("results"),
            OptionDef::str("sizes"),
            OptionDef::str("size"),
            OptionDef::flag("no-frames"),
            OptionDef::str("builtin-style"),
        ],
        image_pointers: &["/frames"],
        launcher_input_index: None,
        execute: inspect::art,
    },
    LegacySpec {
        name: "inspect.frame",
        cli_path: "inspect frame",
        summary: "Measure objective frame facts",
        scope: Scope::Author,
        blocking: false,
        positionals: &[PositionalArg {
            field: "png",
            required: true,
            variadic: false,
        }],
        options: &[
            OptionDef::str("region"),
            OptionDef::str("against"),
            OptionDef::choice("units", &["px", "fraction"]),
            OptionDef::str("metric"),
            OptionDef::int("rows"),
            OptionDef::flag("require-checked"),
        ],
        image_pointers: &["/image"],
        launcher_input_index: None,
        execute: frame::run,
    },
    LegacySpec {
        name: "inspect.compare",
        cli_path: "inspect compare",
        summary: "Compare silhouettes, colour and perceptual error",
        scope: Scope::Author,
        blocking: false,
        positionals: &[
            PositionalArg {
                field: "reference",
                required: true,
                variadic: false,
            },
            PositionalArg {
                field: "render",
                required: true,
                variadic: false,
            },
        ],
        options: &[
            OptionDef::str("mask"),
            OptionDef::flag("align"),
            OptionDef::num("key"),
            OptionDef::str("sheet"),
            OptionDef::str("flip"),
            OptionDef::num("ppd"),
            OptionDef::int("regions"),
        ],
        image_pointers: &["/sheet", "/flip/heatMap"],
        launcher_input_index: None,
        execute: compare::run,
    },
    LegacySpec {
        name: "inspect.model",
        cli_path: "inspect model",
        summary: "Measure a model and compare requested views",
        scope: Scope::Author,
        blocking: false,
        positionals: POS_REQ_INPUT,
        options: &[
            OptionDef::flag("posed"),
            OptionDef::flag("axes"),
            OptionDef::rep_str("compare"),
            OptionDef::str("view"),
            OptionDef::flag("intersections"),
            OptionDef::num("unit-mm"),
            OptionDef::str("up"),
            OptionDef::str("front"),
            OptionDef::flag("z-up"),
            OptionDef::flag("uvs"),
        ],
        image_pointers: &["/views"],
        launcher_input_index: None,
        execute: inspect::model,
    },
    LegacySpec {
        name: "inspect.sprite",
        cli_path: "inspect sprite",
        summary: "Measure sprite frames, alpha and loop seams",
        scope: Scope::Author,
        blocking: false,
        positionals: POS_REQ_INPUT,
        options: &[
            OptionDef::str("key"),
            OptionDef::num("tolerance"),
            OptionDef::flag("holes"),
            OptionDef::str("out"),
        ],
        image_pointers: &["/out"],
        launcher_input_index: None,
        execute: sprite::inspect,
    },
    LegacySpec {
        name: "inspect.video",
        cli_path: "inspect video",
        summary: "Study video frames or extract its edges",
        scope: Scope::Author,
        blocking: false,
        positionals: POS_REQ_INPUT,
        options: &[
            OptionDef::flag("edges"),
            OptionDef::num("interval"),
            OptionDef::str("at"),
            OptionDef::num("window"),
            OptionDef::num("cut-change"),
            OptionDef::str("out"),
        ],
        image_pointers: &["/first", "/last", "/sheet"],
        launcher_input_index: None,
        execute: video::inspect,
    },
    // ── Preview family ───────────────────────────────────────────────────────
    LegacySpec {
        name: "preview.ui",
        cli_path: "preview ui",
        summary: "Render UI contact sheets or a timed filmstrip",
        scope: Scope::Author,
        blocking: false,
        positionals: &[],
        options: &[
            OptionDef::rep_str("screen"),
            OptionDef::str("show"),
            OptionDef::str("breakpoints"),
            OptionDef::str("locales"),
            OptionDef::str("scales"),
            OptionDef::flag("high-contrast"),
            OptionDef::num("settle"),
            OptionDef::str("film"),
            OptionDef::str("at"),
            OptionDef::str("out"),
            OptionDef::flag("require-checked"),
            OptionDef::flag("live"),
            OptionDef::flag("list"),
            OptionDef::flag("builtin"),
            OptionDef::int("port"),
            OptionDef::str("host"),
        ],
        image_pointers: &["/frames", "/sheets", "/film"],
        launcher_input_index: None,
        execute: ui::preview,
    },
    LegacySpec {
        name: "preview.vfx",
        cli_path: "preview vfx",
        summary: "Render effects and report their measured extent and cost",
        scope: Scope::Author,
        blocking: false,
        positionals: &[PositionalArg {
            field: "effects",
            required: true,
            variadic: true,
        }],
        options: &[
            OptionDef::str("out"),
            OptionDef::str("size"),
            OptionDef::choice("stage", &["dusk", "day"]),
            OptionDef::flag("project-look"),
            OptionDef::str("look"),
            OptionDef::str("scene"),
            OptionDef::str("position"),
            OptionDef::str("camera"),
            OptionDef::choice("quality", &["low", "medium", "high"]),
            OptionDef::flag("no-cost"),
            OptionDef::flag("cost-only"),
            OptionDef::flag("together"),
            OptionDef::flag("keep"),
        ],
        image_pointers: &["/items"],
        launcher_input_index: None,
        execute: vfx_preview::run,
    },
    LegacySpec {
        name: "preview.terrain",
        cli_path: "preview terrain",
        summary: "Render terrain generation stages and measurements",
        scope: Scope::Author,
        blocking: false,
        positionals: POS_REQ_ID,
        options: &[OptionDef::str("stage"), OptionDef::str("out")],
        image_pointers: &["/images", "/out", "/sheet"],
        launcher_input_index: None,
        execute: gen_preview::preview,
    },
    LegacySpec {
        name: "preview.model",
        cli_path: "preview model",
        summary: "Render model turntables, views or UV layouts",
        scope: Scope::Author,
        blocking: false,
        positionals: POS_REQ_INPUT,
        options: &[
            OptionDef::req_str("out"),
            OptionDef::str("views"),
            OptionDef::int("width"),
            OptionDef::int("height"),
            OptionDef::int("columns"),
            OptionDef::num("elevation"),
            OptionDef::num("azimuth"),
            OptionDef::flag("no-edges"),
            OptionDef::flag("no-ground"),
            OptionDef::num("fov"),
            OptionDef::flag("unlit"),
            OptionDef::flag("each"),
            OptionDef::flag("uv"),
            OptionDef::int("uv-size"),
            OptionDef::str("clip"),
            OptionDef::str("morph"),
            OptionDef::num("time"),
            OptionDef::int("frames"),
            OptionDef::str("env"),
            OptionDef::flag("axes"),
            OptionDef::num("unit-mm"),
            OptionDef::str("up"),
            OptionDef::str("front"),
            OptionDef::flag("z-up"),
            OptionDef::flag("uvs"),
        ],
        image_pointers: &["/images"],
        launcher_input_index: None,
        execute: preview_model_fn,
    },
    // ── Process family ───────────────────────────────────────────────────────
    LegacySpec {
        name: "process.script",
        cli_path: "process script",
        summary: "Run a deterministic TypeScript asset generator",
        scope: Scope::Author,
        blocking: false,
        positionals: POS_REQ_FILE,
        options: &[
            OptionDef::json("params"),
            OptionDef::int("seed"),
            OptionDef::rep_str("input"),
            OptionDef::str("out"),
        ],
        image_pointers: &[],
        launcher_input_index: None,
        execute: script::run,
    },
    LegacySpec {
        name: "process.mesh",
        cli_path: "process mesh",
        summary: "Process deterministic model geometry",
        scope: Scope::Author,
        blocking: false,
        positionals: POS_REQ_INPUT,
        options: &[
            OptionDef::str("out"),
            OptionDef::int("budget"),
            OptionDef::num("ratio"),
            OptionDef::num("merge-charts"),
            OptionDef::flag("cross-color-borders"),
            OptionDef::flag("intersections"),
            OptionDef::flag("unwrap"),
            OptionDef::int("max-texture"),
            OptionDef::flag("ktx2"),
            OptionDef::flag("etc1s"),
            OptionDef::flag("webp"),
            OptionDef::num("ktx2-rdo"),
            OptionDef::int("bake"),
            OptionDef::num("bake-distance"),
            OptionDef::num("unit-mm"),
            OptionDef::str("up"),
            OptionDef::str("front"),
            OptionDef::flag("z-up"),
            OptionDef::flag("holes-through"),
            OptionDef::num("weld"),
            OptionDef::flag("weld-all"),
            OptionDef::num("floaters"),
            OptionDef::num("floater-size"),
            OptionDef::flag("non-manifold"),
            OptionDef::int("holes"),
            OptionDef::num("thicken"),
            OptionDef::flag("fuse"),
            OptionDef::num("min-edge"),
            OptionDef::num("angle"),
            OptionDef::int("resolution"),
            OptionDef::int("padding"),
            OptionDef::flag("shared"),
            OptionDef::flag("conformal"),
            OptionDef::flag("seams"),
            OptionDef::num("turn"),
            OptionDef::str("size"),
            OptionDef::str("pivot"),
            OptionDef::str("longest"),
            OptionDef::str("height"),
            OptionDef::str("width"),
            OptionDef::str("depth"),
            OptionDef::num("scale"),
        ],
        image_pointers: &[],
        launcher_input_index: None,
        execute: process_mesh_fn,
    },
    LegacySpec {
        name: "process.repair",
        cli_path: "process repair",
        summary: "Repair model mesh topology",
        scope: Scope::Author,
        blocking: false,
        positionals: POS_REQ_INPUT,
        options: &[
            OptionDef::str("out"),
            OptionDef::flag("intersections"),
            OptionDef::num("unit-mm"),
            OptionDef::str("up"),
            OptionDef::str("front"),
            OptionDef::flag("z-up"),
            OptionDef::flag("holes-through"),
            OptionDef::num("weld"),
            OptionDef::flag("weld-all"),
            OptionDef::num("floaters"),
            OptionDef::num("floater-size"),
            OptionDef::flag("non-manifold"),
            OptionDef::int("holes"),
            OptionDef::num("thicken"),
            OptionDef::flag("fuse"),
            OptionDef::num("min-edge"),
        ],
        image_pointers: &[],
        launcher_input_index: None,
        execute: process_repair_fn,
    },
    LegacySpec {
        name: "process.decimate",
        cli_path: "process decimate",
        summary: "Decimate model geometry and generate LODs",
        scope: Scope::Author,
        blocking: false,
        positionals: POS_REQ_INPUT,
        options: &[
            OptionDef::str("out"),
            OptionDef::num("ratio"),
            OptionDef::int("target"),
            OptionDef::num("max-error"),
            OptionDef::flag("lock-border"),
            OptionDef::num("merge-charts"),
            OptionDef::flag("cross-color-borders"),
            OptionDef::int("lods"),
            OptionDef::str("lod-ratios"),
            OptionDef::str("backend"),
            OptionDef::num("unit-mm"),
            OptionDef::str("up"),
            OptionDef::str("front"),
            OptionDef::flag("z-up"),
        ],
        image_pointers: &[],
        launcher_input_index: None,
        execute: process_decimate_fn,
    },
    LegacySpec {
        name: "process.unwrap",
        cli_path: "process unwrap",
        summary: "Unwrap model UV charts",
        scope: Scope::Author,
        blocking: false,
        positionals: POS_REQ_INPUT,
        options: &[
            OptionDef::str("out"),
            OptionDef::num("angle"),
            OptionDef::int("resolution"),
            OptionDef::int("padding"),
            OptionDef::flag("shared"),
            OptionDef::flag("conformal"),
            OptionDef::flag("seams"),
            OptionDef::str("backend"),
            OptionDef::num("unit-mm"),
            OptionDef::str("up"),
            OptionDef::str("front"),
            OptionDef::flag("z-up"),
        ],
        image_pointers: &[],
        launcher_input_index: None,
        execute: process_unwrap_fn,
    },
    LegacySpec {
        name: "process.place",
        cli_path: "process place",
        summary: "Normalize model scale, pivot and orientation",
        scope: Scope::Author,
        blocking: false,
        positionals: POS_REQ_INPUT,
        options: &[
            OptionDef::str("out"),
            OptionDef::num("turn"),
            OptionDef::str("size"),
            OptionDef::str("pivot"),
            OptionDef::str("longest"),
            OptionDef::str("height"),
            OptionDef::str("width"),
            OptionDef::str("depth"),
            OptionDef::num("scale"),
            OptionDef::num("unit-mm"),
            OptionDef::str("up"),
            OptionDef::str("front"),
            OptionDef::flag("z-up"),
        ],
        image_pointers: &[],
        launcher_input_index: None,
        execute: process_place_fn,
    },
    LegacySpec {
        name: "process.collide",
        cli_path: "process collide",
        summary: "Generate convex collision hulls for a model",
        scope: Scope::Author,
        blocking: false,
        positionals: POS_REQ_INPUT,
        options: &[
            OptionDef::str("out"),
            OptionDef::int("hulls"),
            OptionDef::num("concavity"),
            OptionDef::int("max-vertices"),
            OptionDef::flag("no-merge"),
            OptionDef::num("unit-mm"),
            OptionDef::str("up"),
            OptionDef::str("front"),
            OptionDef::flag("z-up"),
        ],
        image_pointers: &[],
        launcher_input_index: None,
        execute: process_collide_fn,
    },
    LegacySpec {
        name: "process.rig",
        cli_path: "process rig",
        summary: "Bind or verify a model skeleton rig",
        scope: Scope::Author,
        blocking: false,
        positionals: POS_REQ_INPUT,
        options: &[
            OptionDef::str("out"),
            OptionDef::str("skeleton"),
            OptionDef::flag("check-clip"),
            OptionDef::num("unit-mm"),
            OptionDef::str("up"),
            OptionDef::str("front"),
            OptionDef::flag("z-up"),
        ],
        image_pointers: &[],
        launcher_input_index: None,
        execute: process_rig_fn,
    },
    LegacySpec {
        name: "process.program",
        cli_path: "process program",
        summary: "Evaluate a procedural model program",
        scope: Scope::Author,
        blocking: false,
        positionals: POS_REQ_INPUT,
        options: &[OptionDef::flag("uvs")],
        image_pointers: &[],
        launcher_input_index: None,
        execute: process_program_fn,
    },
    // ── Bake family ──────────────────────────────────────────────────────────
    LegacySpec {
        name: "bake.materials",
        cli_path: "bake materials",
        summary: "Bake periodic material maps from authored source images",
        scope: Scope::Author,
        blocking: false,
        positionals: POS_REQ_FILE,
        options: &[],
        image_pointers: &[],
        launcher_input_index: None,
        execute: materials::bake,
    },
    LegacySpec {
        name: "bake.textures",
        cli_path: "bake textures",
        summary: "Bake concept views into model UVs",
        scope: Scope::Author,
        blocking: false,
        positionals: POS_REQ_INPUT,
        options: &[
            OptionDef::rep_str("project"),
            OptionDef::str("from"),
            OptionDef::int("size"),
            OptionDef::int("view-size"),
            OptionDef::str("out"),
        ],
        image_pointers: &[],
        launcher_input_index: None,
        execute: bake_textures_fn,
    },
    LegacySpec {
        name: "bake.lightmaps",
        cli_path: "bake lightmaps",
        summary: "Bake authored static lighting",
        scope: Scope::Author,
        blocking: false,
        positionals: POS_OPT_INPUT,
        options: &[
            OptionDef::str("scene"),
            OptionDef::int("samples"),
            OptionDef::int("bounces"),
            OptionDef::num("texels-per-metre"),
            OptionDef::int("max-size"),
            OptionDef::num("seconds"),
            OptionDef::int("threads"),
            OptionDef::str("sky"),
            OptionDef::flag("preview"),
        ],
        image_pointers: &[],
        launcher_input_index: Some(0),
        execute: bake_lightmaps::run,
    },
    LegacySpec {
        name: "bake.probes",
        cli_path: "bake probes",
        summary: "Bake reflection probe captures",
        scope: Scope::Author,
        blocking: false,
        positionals: POS_OPT_INPUT,
        options: &[
            OptionDef::str("commands"),
            OptionDef::num("at"),
            OptionDef::str("size"),
        ],
        image_pointers: &[],
        launcher_input_index: Some(0),
        execute: bake_probes::run,
    },
    LegacySpec {
        name: "bake.projection.init",
        cli_path: "bake projection init",
        summary: "Initialize a projection texture bake run",
        scope: Scope::Author,
        blocking: false,
        positionals: &[PositionalArg {
            field: "level",
            required: true,
            variadic: false,
        }],
        options: &[
            OptionDef::req_str("run"),
            OptionDef::int("threads"),
            OptionDef::int("size"),
            OptionDef::int("view-size"),
            OptionDef::num("ratio"),
        ],
        image_pointers: &[],
        launcher_input_index: None,
        execute: bake_proj_init,
    },
    LegacySpec {
        name: "bake.projection.plan",
        cli_path: "bake projection plan",
        summary: "Plan projection bake camera views",
        scope: Scope::Author,
        blocking: false,
        positionals: &[],
        options: &[
            OptionDef::req_str("run"),
            OptionDef::int("threads"),
            OptionDef::int("views"),
            OptionDef::num("spacing"),
            OptionDef::int("aerial"),
            OptionDef::int("roofs"),
            OptionDef::int("seed"),
        ],
        image_pointers: &[],
        launcher_input_index: None,
        execute: bake_proj_plan,
    },
    LegacySpec {
        name: "bake.projection.prepare",
        cli_path: "bake projection prepare",
        summary: "Prepare a projection view guide render",
        scope: Scope::Author,
        blocking: false,
        positionals: &[],
        options: &[
            OptionDef::req_str("run"),
            OptionDef::int("threads"),
            OptionDef::req_int("view"),
        ],
        image_pointers: &[],
        launcher_input_index: None,
        execute: bake_proj_prepare,
    },
    LegacySpec {
        name: "bake.projection.project",
        cli_path: "bake projection project",
        summary: "Project an authored image into the bake atlas",
        scope: Scope::Author,
        blocking: false,
        positionals: &[],
        options: &[
            OptionDef::req_str("run"),
            OptionDef::int("threads"),
            OptionDef::req_int("view"),
            OptionDef::req_str("image"),
        ],
        image_pointers: &[],
        launcher_input_index: None,
        execute: bake_proj_project,
    },
    LegacySpec {
        name: "bake.projection.holes",
        cli_path: "bake projection holes",
        summary: "Find remaining unpainted projection texels",
        scope: Scope::Author,
        blocking: false,
        positionals: &[],
        options: &[
            OptionDef::req_str("run"),
            OptionDef::int("threads"),
            OptionDef::int("max"),
        ],
        image_pointers: &[],
        launcher_input_index: None,
        execute: bake_proj_holes,
    },
    LegacySpec {
        name: "bake.projection.export",
        cli_path: "bake projection export",
        summary: "Export the finished projection atlas and mesh",
        scope: Scope::Author,
        blocking: false,
        positionals: &[],
        options: &[
            OptionDef::req_str("run"),
            OptionDef::int("threads"),
            OptionDef::str("out"),
            OptionDef::int("padding"),
        ],
        image_pointers: &[],
        launcher_input_index: None,
        execute: bake_proj_export,
    },
    // ── Export, verify & project maintenance ─────────────────────────────────
    LegacySpec {
        name: "export.model",
        cli_path: "export model",
        summary: "Export a cooked asset or raw model to an interchange file",
        scope: Scope::Author,
        blocking: false,
        positionals: POS_REQ_INPUT,
        options: &[
            OptionDef::req_str("out"),
            OptionDef::int("lod"),
            OptionDef::num("density"),
            OptionDef::num("effort"),
            OptionDef::num("velocity"),
            OptionDef::int("atlas"),
            OptionDef::flag("uvs"),
            OptionDef::num("unit-mm"),
            OptionDef::str("up"),
            OptionDef::str("front"),
            OptionDef::flag("z-up"),
        ],
        image_pointers: &[],
        launcher_input_index: None,
        execute: export::run,
    },
    LegacySpec {
        name: "export.sfx",
        cli_path: "export sfx",
        summary: "Synthesize a procedural sound to WAV",
        scope: Scope::Author,
        blocking: false,
        positionals: &[PositionalArg {
            field: "preset",
            required: true,
            variadic: false,
        }],
        options: &[
            OptionDef::req_str("out"),
            OptionDef::int("seed"),
            OptionDef::num("pitch"),
            OptionDef::num("length"),
            OptionDef::num("volume"),
        ],
        image_pointers: &[],
        launcher_input_index: None,
        execute: sfx::run,
    },
    LegacySpec {
        name: "explore",
        cli_path: "explore",
        summary: "Explore game state and minimize reproducible failures",
        scope: Scope::Author,
        blocking: false,
        positionals: POS_OPT_INPUT,
        options: &[
            OptionDef::num("seconds"),
            OptionDef::int("ticks"),
            OptionDef::int("memory"),
            OptionDef::int("jobs"),
            OptionDef::int("seed"),
            OptionDef::int("horizon"),
            OptionDef::str("out"),
            OptionDef::choice("web", &["auto", "on", "off"]),
            OptionDef::flag("first"),
            OptionDef::flag("no-shrink"),
        ],
        image_pointers: &[],
        launcher_input_index: Some(0),
        execute: explore::run,
    },
    LegacySpec {
        name: "replay.record",
        cli_path: "replay record",
        summary: "Record a deterministic replay",
        scope: Scope::Author,
        blocking: false,
        positionals: POS_OPT_INPUT,
        options: &[
            OptionDef::str("commands"),
            OptionDef::str("commands-file"),
            OptionDef::int("ticks"),
            OptionDef::int("seed"),
            OptionDef::int("clock"),
            OptionDef::str("locale"),
            OptionDef::str("platform-fake"),
            OptionDef::str("platform-journal"),
            OptionDef::int("keyframe-every"),
            OptionDef::str("loads"),
            OptionDef::str("content"),
            OptionDef::req_str("out"),
        ],
        image_pointers: &[],
        launcher_input_index: Some(0),
        execute: replay_record,
    },
    LegacySpec {
        name: "replay.compare",
        cli_path: "replay compare",
        summary: "Replay a trace and report its first divergent tick",
        scope: Scope::Author,
        blocking: false,
        positionals: &[
            PositionalArg {
                field: "trace",
                required: true,
                variadic: false,
            },
            PositionalArg {
                field: "input",
                required: false,
                variadic: false,
            },
        ],
        options: &[OptionDef::str("content")],
        image_pointers: &[],
        launcher_input_index: Some(1),
        execute: replay_compare,
    },
    LegacySpec {
        name: "cost",
        cli_path: "cost",
        summary: "Measure the frame cost of an authored feature",
        scope: Scope::Author,
        blocking: false,
        positionals: POS_OPT_INPUT,
        options: &[
            OptionDef::str("off"),
            OptionDef::str("on"),
            OptionDef::int("runs"),
            OptionDef::str("ticks"),
        ],
        image_pointers: &[],
        launcher_input_index: Some(0),
        execute: cost::run,
    },
    LegacySpec {
        name: "build",
        cli_path: "build",
        summary: "Cook, check and build a web distribution",
        scope: Scope::Author,
        blocking: false,
        positionals: POS_OPT_INPUT,
        options: &[
            OptionDef::flag("publish"),
            OptionDef::str("out"),
            OptionDef::str("assets"),
            OptionDef::str("content"),
            OptionDef::choice("modules", &["cdn", "local"]),
            OptionDef::flag("no-check"),
        ],
        image_pointers: &[],
        launcher_input_index: Some(0),
        execute: bundle::run,
    },
    LegacySpec {
        name: "upgrade",
        cli_path: "upgrade",
        summary: "Update the engine pin and apply current changelog edits",
        scope: Scope::Author,
        blocking: false,
        positionals: POS_OPT_INPUT,
        options: &[OptionDef::str("to"), OptionDef::flag("dry-run")],
        image_pointers: &[],
        launcher_input_index: Some(0),
        execute: upgrade::run,
    },
    LegacySpec {
        name: "migrate.three",
        cli_path: "migrate three",
        summary: "Rewrite supported three.js constructs to engine APIs",
        scope: Scope::Author,
        blocking: false,
        positionals: POS_REQ_FILE,
        options: &[OptionDef::str("out"), OptionDef::flag("write")],
        image_pointers: &[],
        launcher_input_index: None,
        execute: migrate_three,
    },
    LegacySpec {
        name: "cache.gc",
        cli_path: "cache gc",
        summary: "Trim the shared content cache",
        scope: Scope::Author,
        blocking: false,
        positionals: &[],
        options: &[OptionDef::int("max-bytes")],
        image_pointers: &[],
        launcher_input_index: None,
        execute: cache_gc,
    },
    // ── CLI-only blocking daemons ────────────────────────────────────────────
    LegacySpec {
        name: "dev",
        cli_path: "dev",
        summary: "Watch, rebuild and hot-reload the project",
        scope: Scope::Author,
        blocking: true,
        positionals: POS_OPT_INPUT,
        options: &[
            OptionDef::flag("web"),
            OptionDef::int("port"),
            OptionDef::str("host"),
            OptionDef::str("host-origin"),
            OptionDef::int("exit-after"),
            OptionDef::flag("engine"),
            OptionDef::flag("reset-db"),
            OptionDef::flag("allow-data-loss"),
        ],
        image_pointers: &[],
        launcher_input_index: Some(0),
        execute: dev::run,
    },
    LegacySpec {
        name: "ui",
        cli_path: "ui",
        summary: "Develop isolated UI fixtures and mocks in a live workbench",
        scope: Scope::Author,
        blocking: true,
        positionals: POS_OPT_INPUT,
        options: &[
            OptionDef::flag("list"),
            OptionDef::flag("builtin"),
            OptionDef::int("port"),
            OptionDef::str("host"),
        ],
        image_pointers: &[],
        launcher_input_index: Some(0),
        execute: ui::live,
    },
    LegacySpec {
        name: "serve",
        cli_path: "serve",
        summary: "Serve a built game and its standalone backend on one origin",
        scope: Scope::Author,
        blocking: true,
        positionals: POS_OPT_INPUT,
        options: &[
            OptionDef::int("port"),
            OptionDef::str("host"),
            OptionDef::str("db"),
            OptionDef::str("database-url"),
            OptionDef::choice("auth", &["standalone", "hs256", "jwks"]),
            OptionDef::str("secret-file"),
            OptionDef::str("jwks"),
            OptionDef::str("audience"),
            OptionDef::str("issuer"),
            OptionDef::str("world-secret-file"),
            OptionDef::str("server"),
            OptionDef::flag("allow-data-loss"),
            OptionDef::flag("dev"),
        ],
        image_pointers: &[],
        launcher_input_index: Some(0),
        execute: serve::run,
    },
    LegacySpec {
        name: "mcp",
        cli_path: "mcp",
        summary: "Serve the 5-tool agent-native MCP server over stdio",
        scope: Scope::Author,
        blocking: true,
        positionals: &[],
        options: &[],
        image_pointers: &[],
        launcher_input_index: None,
        execute: mcp::run,
    },
    // ── Server scope ─────────────────────────────────────────────────────────
    LegacySpec {
        name: "relay",
        cli_path: "relay",
        summary: "Run a standalone multiplayer relay service",
        scope: Scope::Server,
        blocking: true,
        positionals: &[],
        options: &[
            OptionDef::int("port"),
            OptionDef::str("host"),
            OptionDef::int("latency"),
            OptionDef::int("jitter"),
            OptionDef::int("loss"),
            OptionDef::int("seed"),
        ],
        image_pointers: &[],
        launcher_input_index: None,
        execute: serve_relay::run,
    },
    LegacySpec {
        name: "world-server",
        cli_path: "world-server",
        summary: "Run a standalone authoritative world server",
        scope: Scope::Server,
        blocking: true,
        positionals: &[],
        options: &[
            OptionDef::str("listen"),
            OptionDef::str("wt-listen"),
            OptionDef::str("cert"),
            OptionDef::str("key"),
            OptionDef::str("config"),
            OptionDef::choice("auth", &["hs256", "jwks", "none"]),
            OptionDef::flag("dev"),
            OptionDef::str("secret-file"),
            OptionDef::str("jwks"),
            OptionDef::str("audience"),
            OptionDef::str("issuer"),
            OptionDef::int("max-lifetime"),
            OptionDef::int("max-players"),
            OptionDef::str("metrics"),
            OptionDef::str("store"),
            OptionDef::flag("quiet"),
        ],
        image_pointers: &[],
        launcher_input_index: None,
        execute: world_server::run,
    },
    LegacySpec {
        name: "world-server.load",
        cli_path: "world-server load",
        summary: "Load-test a world server with simulated bots",
        scope: Scope::Server,
        blocking: true,
        positionals: &[],
        options: &[
            OptionDef::str("url"),
            OptionDef::str("cert-hash"),
            OptionDef::int("bots"),
            OptionDef::num("area"),
            OptionDef::str("centre"),
            OptionDef::int("areas"),
            OptionDef::num("spacing"),
            OptionDef::num("speed"),
            OptionDef::num("warmup"),
            OptionDef::num("seconds"),
            OptionDef::str("secret-file"),
            OptionDef::str("audience"),
            OptionDef::str("world"),
            OptionDef::int("batch"),
            OptionDef::int("latency"),
            OptionDef::num("loss"),
            OptionDef::str("metrics"),
            OptionDef::flag("gate"),
        ],
        image_pointers: &[],
        launcher_input_index: None,
        execute: ws_load,
    },
    LegacySpec {
        name: "world-server.token",
        cli_path: "world-server token",
        summary: "Mint a signed world-server auth token",
        scope: Scope::Server,
        blocking: true,
        positionals: &[],
        options: &[
            OptionDef::req_str("secret-file"),
            OptionDef::req_str("audience"),
            OptionDef::req_str("sub"),
            OptionDef::str("name"),
            OptionDef::str("world"),
            OptionDef::int("ttl"),
        ],
        image_pointers: &[],
        launcher_input_index: None,
        execute: ws_token,
    },
    LegacySpec {
        name: "world-server.cert",
        cli_path: "world-server cert",
        summary: "Generate a self-signed TLS certificate for world-server",
        scope: Scope::Server,
        blocking: true,
        positionals: &[],
        options: &[
            OptionDef::req_str("out-cert"),
            OptionDef::req_str("out-key"),
            OptionDef::rep_str("name"),
            OptionDef::int("days"),
        ],
        image_pointers: &[],
        launcher_input_index: None,
        execute: ws_cert,
    },
    // ── EngineRepo scope ─────────────────────────────────────────────────────
    LegacySpec {
        name: "api.gen",
        cli_path: "api gen",
        summary: "Regenerate IDL, author schemas, wiki and launcher project inputs",
        scope: Scope::EngineRepo,
        blocking: true,
        positionals: &[],
        options: &[OptionDef::flag("wiki"), OptionDef::str("root")],
        image_pointers: &[],
        launcher_input_index: None,
        execute: api_gen,
    },
    LegacySpec {
        name: "api.check",
        cli_path: "api check",
        summary: "Validate IDL, author schemas, UI declarations and worked examples",
        scope: Scope::EngineRepo,
        blocking: true,
        positionals: &[],
        options: &[OptionDef::str("root"), OptionDef::flag("no-examples")],
        image_pointers: &[],
        launcher_input_index: None,
        execute: api_check,
    },
];

/// Every registered action in canonical order (typed actions + legacy commands).
pub fn all_actions() -> Vec<RegisteredAction> {
    let mut out: Vec<RegisteredAction> = vec![
        RegisteredAction::Typed(&SCHEMA_ACTION),
        RegisteredAction::Typed(&APPLY_ACTION),
        RegisteredAction::Typed(&SET_ACTION),
        RegisteredAction::Typed(&MV_ACTION),
        RegisteredAction::Typed(&RM_ACTION),
        RegisteredAction::Typed(&PROBE_ACTION),
        RegisteredAction::Typed(&GAME_START_ACTION),
        RegisteredAction::Typed(&GAME_STATUS_ACTION),
        RegisteredAction::Typed(&GAME_LOGS_ACTION),
        RegisteredAction::Typed(&GAME_STOP_ACTION),
        RegisteredAction::Typed(&EVAL_ACTION),
        RegisteredAction::Typed(&EXPERIMENT_ACTION),
    ];
    for spec in LEGACY_SPECS {
        out.push(RegisteredAction::Legacy(spec));
    }
    out
}

/// Find a registered action by dot name (`"inspect.project"`), space CLI path (`"inspect project"`),
/// or underscore name (`"inspect_project"`).
pub fn find_by_name(query: &str) -> Option<RegisteredAction> {
    let normalized = query.trim();
    all_actions().into_iter().find(|a| {
        a.name() == normalized
            || a.cli_path() == normalized
            || a.cli_path().replace(' ', "_") == normalized
    })
}

/// Longest-prefix CLI command matcher. Returns `(action, matched_token_count)`.
pub fn match_cli_path(args: &[&str]) -> Option<(RegisteredAction, usize)> {
    let mut best: Option<(RegisteredAction, usize)> = None;
    for action in all_actions() {
        let tokens: Vec<&str> = action.cli_path().split_whitespace().collect();
        if args.len() >= tokens.len()
            && args[..tokens.len()] == tokens[..]
            && best.is_none_or(|(_, len)| tokens.len() > len)
        {
            best = Some((action, tokens.len()));
        }
    }
    best
}

/// All registered actions whose CLI path starts with `prefix`.
pub fn children_of(prefix: &[&str]) -> Vec<RegisteredAction> {
    all_actions()
        .into_iter()
        .filter(|a| {
            let tokens: Vec<&str> = a.cli_path().split_whitespace().collect();
            tokens.len() >= prefix.len() && tokens[..prefix.len()] == *prefix
        })
        .collect()
}

/// Build an explicit list of PNG image paths extracted from `terminal` using `pointers`,
/// validated beneath `base_dirs` (e.g. `[project_root, caller_cwd]`).
pub fn extract_image_paths(
    terminal: &Value,
    pointers: &[&str],
    base_dirs: &[PathBuf],
) -> Vec<PathBuf> {
    fn walk(value: &Value, bases: &[PathBuf], out: &mut Vec<PathBuf>) {
        match value {
            Value::String(s) if s.ends_with(".png") => {
                if s.contains('\0') || s.contains('\\') {
                    return;
                }
                for base in bases {
                    let candidate = if std::path::Path::new(s).is_absolute() {
                        PathBuf::from(s)
                    } else {
                        base.join(s)
                    };
                    if let (Ok(canon_base), Ok(canon_path)) =
                        (base.canonicalize(), candidate.canonicalize())
                        && canon_path.starts_with(&canon_base)
                        && canon_path.is_file()
                    {
                        if !out.contains(&canon_path) {
                            out.push(canon_path);
                        }
                        break;
                    }
                }
            }
            Value::Array(items) => {
                for item in items {
                    walk(item, bases, out);
                }
            }
            Value::Object(map) => {
                for (k, v) in map {
                    if k == "out"
                        && let Some(dir) = v.as_str()
                    {
                        for base in bases {
                            let sheet = base.join(dir).join("sheet.png");
                            if sheet.is_file() {
                                walk(&json!(sheet.to_string_lossy()), bases, out);
                            }
                        }
                    }
                    walk(v, bases, out);
                }
            }
            _ => {}
        }
    }
    let mut out = Vec::new();
    for pointer in pointers {
        if let Some(val) = terminal.pointer(pointer) {
            walk(val, base_dirs, &mut out);
        }
    }
    out
}
