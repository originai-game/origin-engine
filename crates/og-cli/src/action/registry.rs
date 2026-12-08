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
        let out_override = req.out.as_deref().map(|o| ctx.resolve_caller_path(o));
        let images = probe::extract_binaries_if_present(
            &req.method,
            &mut result,
            out_override.as_deref(),
            ctx.root.as_deref(),
        )
        .map_err(|e| OgCliError::new("PROBE_IO_ERROR", e))?;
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
static DOCTOR_ACTION: TypedAction<doctor::DoctorAction> = TypedAction(doctor::DoctorAction);
static API_LIST_ACTION: TypedAction<crate::api_lookup::ApiListAction> =
    TypedAction(crate::api_lookup::ApiListAction);
static API_FIND_ACTION: TypedAction<crate::api_lookup::ApiFindAction> =
    TypedAction(crate::api_lookup::ApiFindAction);
static API_SHOW_ACTION: TypedAction<crate::api_lookup::ApiShowAction> =
    TypedAction(crate::api_lookup::ApiShowAction);
static BRIEF_ACTION: TypedAction<brief::BriefAction> = TypedAction(brief::BriefAction);
static INSPECT_PROJECT_ACTION: TypedAction<project::InspectProjectAction> =
    TypedAction(project::InspectProjectAction);
static INSPECT_ASSETS_ACTION: TypedAction<assets::InspectAssetsAction> =
    TypedAction(assets::InspectAssetsAction);
static INSPECT_PREFAB_ACTION: TypedAction<prefab::InspectPrefabAction> =
    TypedAction(prefab::InspectPrefabAction);
static INSPECT_VFX_ACTION: TypedAction<vfx_inspect::InspectVfxAction> =
    TypedAction(vfx_inspect::InspectVfxAction);
static INSPECT_FLOW_ACTION: TypedAction<flow::InspectFlowAction> =
    TypedAction(flow::InspectFlowAction);
static INSPECT_I18N_ACTION: TypedAction<i18n::InspectI18nAction> =
    TypedAction(i18n::InspectI18nAction);
static INSPECT_UI_ACTION: TypedAction<ui::InspectUiAction> = TypedAction(ui::InspectUiAction);
static INSPECT_ART_ACTION: TypedAction<crate::style_check::InspectArtAction> =
    TypedAction(crate::style_check::InspectArtAction);
static INSPECT_FRAME_ACTION: TypedAction<frame::InspectFrameAction> =
    TypedAction(frame::InspectFrameAction);
static INSPECT_COMPARE_ACTION: TypedAction<compare::InspectCompareAction> =
    TypedAction(compare::InspectCompareAction);
static INSPECT_MODEL_ACTION: TypedAction<model::actions::InspectModelAction> =
    TypedAction(model::actions::InspectModelAction);
static INSPECT_SPRITE_ACTION: TypedAction<sprite::InspectSpriteAction> =
    TypedAction(sprite::InspectSpriteAction);
static INSPECT_VIDEO_ACTION: TypedAction<video::InspectVideoAction> =
    TypedAction(video::InspectVideoAction);
static PREVIEW_UI_ACTION: TypedAction<ui::PreviewUiAction> = TypedAction(ui::PreviewUiAction);
static PREVIEW_VFX_ACTION: TypedAction<vfx_preview::PreviewVfxAction> =
    TypedAction(vfx_preview::PreviewVfxAction);
static PREVIEW_TERRAIN_ACTION: TypedAction<gen_preview::PreviewTerrainAction> =
    TypedAction(gen_preview::PreviewTerrainAction);
static PREVIEW_MODEL_ACTION: TypedAction<model::actions::PreviewModelAction> =
    TypedAction(model::actions::PreviewModelAction);
static CHECK_ACTION: TypedAction<check::CheckAction> = TypedAction(check::CheckAction);
static RUN_ACTION: TypedAction<run::RunAction> = TypedAction(run::RunAction);
static TEST_ACTION: TypedAction<test::TestAction> = TypedAction(test::TestAction);
static RENDER_ACTION: TypedAction<render::RenderAction> = TypedAction(render::RenderAction);
static COOK_ACTION: TypedAction<cook::CookAction> = TypedAction(cook::CookAction);
static EXPLORE_ACTION: TypedAction<explore::ExploreAction> = TypedAction(explore::ExploreAction);
static REPLAY_RECORD_ACTION: TypedAction<replay::ReplayRecordAction> =
    TypedAction(replay::ReplayRecordAction);
static REPLAY_COMPARE_ACTION: TypedAction<replay::ReplayCompareAction> =
    TypedAction(replay::ReplayCompareAction);
static COST_ACTION: TypedAction<cost::CostAction> = TypedAction(cost::CostAction);
static BUILD_ACTION: TypedAction<bundle::BuildAction> = TypedAction(bundle::BuildAction);
static CREATE_ACTION: TypedAction<create::CreateAction> = TypedAction(create::CreateAction);
static PROCESS_SCRIPT_ACTION: TypedAction<script::ProcessScriptAction> =
    TypedAction(script::ProcessScriptAction);
static PROCESS_MESH_ACTION: TypedAction<model::actions::ProcessMeshAction> =
    TypedAction(model::actions::ProcessMeshAction);
static PROCESS_REPAIR_ACTION: TypedAction<model::actions::ProcessRepairAction> =
    TypedAction(model::actions::ProcessRepairAction);
static PROCESS_DECIMATE_ACTION: TypedAction<model::actions::ProcessDecimateAction> =
    TypedAction(model::actions::ProcessDecimateAction);
static PROCESS_UNWRAP_ACTION: TypedAction<model::actions::ProcessUnwrapAction> =
    TypedAction(model::actions::ProcessUnwrapAction);
static PROCESS_PLACE_ACTION: TypedAction<model::actions::ProcessPlaceAction> =
    TypedAction(model::actions::ProcessPlaceAction);
static PROCESS_COLLIDE_ACTION: TypedAction<model::actions::ProcessCollideAction> =
    TypedAction(model::actions::ProcessCollideAction);
static PROCESS_RIG_ACTION: TypedAction<model::actions::ProcessRigAction> =
    TypedAction(model::actions::ProcessRigAction);
static PROCESS_PROGRAM_ACTION: TypedAction<model::actions::ProcessProgramAction> =
    TypedAction(model::actions::ProcessProgramAction);
static BAKE_MATERIALS_ACTION: TypedAction<materials::BakeMaterialsAction> =
    TypedAction(materials::BakeMaterialsAction);
static BAKE_TEXTURES_ACTION: TypedAction<model::actions::BakeTexturesAction> =
    TypedAction(model::actions::BakeTexturesAction);
static BAKE_LIGHTMAPS_ACTION: TypedAction<bake_lightmaps::BakeLightmapsAction> =
    TypedAction(bake_lightmaps::BakeLightmapsAction);
static BAKE_PROBES_ACTION: TypedAction<bake_probes::BakeProbesAction> =
    TypedAction(bake_probes::BakeProbesAction);
static BAKE_PROJ_INIT_ACTION: TypedAction<bake_projection::BakeProjInitAction> =
    TypedAction(bake_projection::BakeProjInitAction);
static BAKE_PROJ_PLAN_ACTION: TypedAction<bake_projection::BakeProjPlanAction> =
    TypedAction(bake_projection::BakeProjPlanAction);
static BAKE_PROJ_PREPARE_ACTION: TypedAction<bake_projection::BakeProjPrepareAction> =
    TypedAction(bake_projection::BakeProjPrepareAction);
static BAKE_PROJ_PROJECT_ACTION: TypedAction<bake_projection::BakeProjProjectAction> =
    TypedAction(bake_projection::BakeProjProjectAction);
static BAKE_PROJ_HOLES_ACTION: TypedAction<bake_projection::BakeProjHolesAction> =
    TypedAction(bake_projection::BakeProjHolesAction);
static BAKE_PROJ_EXPORT_ACTION: TypedAction<bake_projection::BakeProjExportAction> =
    TypedAction(bake_projection::BakeProjExportAction);
static EXPORT_MODEL_ACTION: TypedAction<export::ExportModelAction> =
    TypedAction(export::ExportModelAction);
static EXPORT_SFX_ACTION: TypedAction<sfx::ExportSfxAction> =
    TypedAction(sfx::ExportSfxAction);
static UPGRADE_ACTION: TypedAction<upgrade::UpgradeAction> = TypedAction(upgrade::UpgradeAction);
static MIGRATE_THREE_ACTION: TypedAction<migrate::MigrateThreeAction> =
    TypedAction(migrate::MigrateThreeAction);
static CACHE_GC_ACTION: TypedAction<cache::CacheGcAction> = TypedAction(cache::CacheGcAction);

const POS_OPT_INPUT: &[PositionalArg] = &[PositionalArg {
    field: "input",
    required: false,
    variadic: false,
}];

fn prepend<'a>(head: &[&'a str], tail: &[&'a str]) -> Vec<&'a str> {
    head.iter().chain(tail).copied().collect()
}
fn api_gen(a: &[&str]) -> ExitCode {
    api::run(&prepend(&["gen"], a))
}
fn api_check(a: &[&str]) -> ExitCode {
    api::run(&prepend(&["check"], a))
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

static LEGACY_SPECS: &[LegacySpec] = &[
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
        RegisteredAction::Typed(&DOCTOR_ACTION),
        RegisteredAction::Typed(&API_LIST_ACTION),
        RegisteredAction::Typed(&API_FIND_ACTION),
        RegisteredAction::Typed(&API_SHOW_ACTION),
        RegisteredAction::Typed(&BRIEF_ACTION),
        RegisteredAction::Typed(&INSPECT_PROJECT_ACTION),
        RegisteredAction::Typed(&INSPECT_ASSETS_ACTION),
        RegisteredAction::Typed(&INSPECT_PREFAB_ACTION),
        RegisteredAction::Typed(&INSPECT_VFX_ACTION),
        RegisteredAction::Typed(&INSPECT_FLOW_ACTION),
        RegisteredAction::Typed(&INSPECT_I18N_ACTION),
        RegisteredAction::Typed(&INSPECT_UI_ACTION),
        RegisteredAction::Typed(&INSPECT_ART_ACTION),
        RegisteredAction::Typed(&INSPECT_FRAME_ACTION),
        RegisteredAction::Typed(&INSPECT_COMPARE_ACTION),
        RegisteredAction::Typed(&INSPECT_MODEL_ACTION),
        RegisteredAction::Typed(&INSPECT_SPRITE_ACTION),
        RegisteredAction::Typed(&INSPECT_VIDEO_ACTION),
        RegisteredAction::Typed(&PREVIEW_UI_ACTION),
        RegisteredAction::Typed(&PREVIEW_VFX_ACTION),
        RegisteredAction::Typed(&PREVIEW_TERRAIN_ACTION),
        RegisteredAction::Typed(&PREVIEW_MODEL_ACTION),
        RegisteredAction::Typed(&CHECK_ACTION),
        RegisteredAction::Typed(&RUN_ACTION),
        RegisteredAction::Typed(&TEST_ACTION),
        RegisteredAction::Typed(&RENDER_ACTION),
        RegisteredAction::Typed(&COOK_ACTION),
        RegisteredAction::Typed(&EXPLORE_ACTION),
        RegisteredAction::Typed(&REPLAY_RECORD_ACTION),
        RegisteredAction::Typed(&REPLAY_COMPARE_ACTION),
        RegisteredAction::Typed(&COST_ACTION),
        RegisteredAction::Typed(&BUILD_ACTION),
        RegisteredAction::Typed(&CREATE_ACTION),
        RegisteredAction::Typed(&PROCESS_SCRIPT_ACTION),
        RegisteredAction::Typed(&PROCESS_MESH_ACTION),
        RegisteredAction::Typed(&PROCESS_REPAIR_ACTION),
        RegisteredAction::Typed(&PROCESS_DECIMATE_ACTION),
        RegisteredAction::Typed(&PROCESS_UNWRAP_ACTION),
        RegisteredAction::Typed(&PROCESS_PLACE_ACTION),
        RegisteredAction::Typed(&PROCESS_COLLIDE_ACTION),
        RegisteredAction::Typed(&PROCESS_RIG_ACTION),
        RegisteredAction::Typed(&PROCESS_PROGRAM_ACTION),
        RegisteredAction::Typed(&BAKE_MATERIALS_ACTION),
        RegisteredAction::Typed(&BAKE_TEXTURES_ACTION),
        RegisteredAction::Typed(&BAKE_LIGHTMAPS_ACTION),
        RegisteredAction::Typed(&BAKE_PROBES_ACTION),
        RegisteredAction::Typed(&BAKE_PROJ_INIT_ACTION),
        RegisteredAction::Typed(&BAKE_PROJ_PLAN_ACTION),
        RegisteredAction::Typed(&BAKE_PROJ_PREPARE_ACTION),
        RegisteredAction::Typed(&BAKE_PROJ_PROJECT_ACTION),
        RegisteredAction::Typed(&BAKE_PROJ_HOLES_ACTION),
        RegisteredAction::Typed(&BAKE_PROJ_EXPORT_ACTION),
        RegisteredAction::Typed(&EXPORT_MODEL_ACTION),
        RegisteredAction::Typed(&EXPORT_SFX_ACTION),
        RegisteredAction::Typed(&UPGRADE_ACTION),
        RegisteredAction::Typed(&MIGRATE_THREE_ACTION),
        RegisteredAction::Typed(&CACHE_GC_ACTION),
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
