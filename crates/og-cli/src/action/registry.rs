//! Single source of truth for all `og` actions and CLI commands.
//!
//! Every command in `og` is a typed [`Action`] with a `schemars::JsonSchema`
//! request struct, uniform CLI/MCP/Code Mode dispatch, and zero subprocess
//! forwarding shims.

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
use serde_json::{Value, json};
use std::path::PathBuf;
use std::time::Duration;

// ── Native Typed Actions: Probe ──────────────────────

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

// ── Static Instances ─────────────────────────────────────────────────────────

static SCHEMA_ACTION: TypedAction<SchemaAction> = TypedAction::new(SchemaAction);
static APPLY_ACTION: TypedAction<ApplyAction> = TypedAction::new(ApplyAction);
static SET_ACTION: TypedAction<SetAction> = TypedAction::new(SetAction);
static MV_ACTION: TypedAction<MvAction> = TypedAction::new(MvAction);
static RM_ACTION: TypedAction<RmAction> = TypedAction::new(RmAction);
static PROBE_ACTION: TypedAction<ProbeAction> = TypedAction::new(ProbeAction);
static PLAY_ACTION: TypedAction<play::PlayAction> = TypedAction::new(play::PlayAction);
static EVAL_ACTION: TypedAction<crate::codemode::EvalAction> =
    TypedAction::new(crate::codemode::EvalAction);
static EXPERIMENT_ACTION: TypedAction<crate::commands::experiment::ExperimentAction> =
    TypedAction::new(crate::commands::experiment::ExperimentAction);
static DOCTOR_ACTION: TypedAction<doctor::DoctorAction> = TypedAction::new(doctor::DoctorAction);
static API_LIST_ACTION: TypedAction<crate::api_lookup::ApiListAction> =
    TypedAction::new(crate::api_lookup::ApiListAction);
static API_FIND_ACTION: TypedAction<crate::api_lookup::ApiFindAction> =
    TypedAction::new(crate::api_lookup::ApiFindAction);
static API_SHOW_ACTION: TypedAction<crate::api_lookup::ApiShowAction> =
    TypedAction::new(crate::api_lookup::ApiShowAction);
static BRIEF_ACTION: TypedAction<brief::BriefAction> = TypedAction::new(brief::BriefAction);
static INSPECT_PROJECT_ACTION: TypedAction<project::InspectProjectAction> =
    TypedAction::new(project::InspectProjectAction);
static INSPECT_ASSETS_ACTION: TypedAction<assets::InspectAssetsAction> =
    TypedAction::new(assets::InspectAssetsAction);
static INSPECT_PREFAB_ACTION: TypedAction<prefab::InspectPrefabAction> =
    TypedAction::new(prefab::InspectPrefabAction);
static INSPECT_VFX_ACTION: TypedAction<vfx_inspect::InspectVfxAction> =
    TypedAction::new(vfx_inspect::InspectVfxAction);
static INSPECT_MOVE_ACTION: TypedAction<move_inspect::InspectMoveAction> =
    TypedAction::new(move_inspect::InspectMoveAction);
static INSPECT_FLOW_ACTION: TypedAction<flow::InspectFlowAction> =
    TypedAction::new(flow::InspectFlowAction);
static INSPECT_I18N_ACTION: TypedAction<i18n::InspectI18nAction> =
    TypedAction::new(i18n::InspectI18nAction);
static INSPECT_UI_ACTION: TypedAction<ui::InspectUiAction> = TypedAction::new(ui::InspectUiAction);
static INSPECT_ART_ACTION: TypedAction<crate::style_check::InspectArtAction> =
    TypedAction::new(crate::style_check::InspectArtAction);
static INSPECT_FRAME_ACTION: TypedAction<frame::InspectFrameAction> =
    TypedAction::new(frame::InspectFrameAction);
static INSPECT_COMPARE_ACTION: TypedAction<compare::InspectCompareAction> =
    TypedAction::new(compare::InspectCompareAction);
static INSPECT_MODEL_ACTION: TypedAction<model::actions::InspectModelAction> =
    TypedAction::new(model::actions::InspectModelAction);
static INSPECT_OPENINGS_ACTION: TypedAction<openings::InspectOpeningsAction> =
    TypedAction::new(openings::InspectOpeningsAction);
static INSPECT_SCENE_ACTION: TypedAction<scene::InspectSceneAction> =
    TypedAction::new(scene::InspectSceneAction);
static INSPECT_SPRITE_ACTION: TypedAction<sprite::InspectSpriteAction> =
    TypedAction::new(sprite::InspectSpriteAction);
static IMPORT_SPRITE_STACK_ACTION: TypedAction<sprite_stack::ImportSpriteStackAction> =
    TypedAction::new(sprite_stack::ImportSpriteStackAction);
static INSPECT_SVG_ACTION: TypedAction<svg::InspectSvgAction> =
    TypedAction::new(svg::InspectSvgAction);
static INSPECT_VIDEO_ACTION: TypedAction<video::InspectVideoAction> =
    TypedAction::new(video::InspectVideoAction);
static PREVIEW_UI_ACTION: TypedAction<ui::PreviewUiAction> = TypedAction::new(ui::PreviewUiAction);
static PREVIEW_LIVE_ACTION: TypedAction<live_preview::PreviewLiveAction> =
    TypedAction::new(live_preview::PreviewLiveAction);
static PREVIEW_VFX_ACTION: TypedAction<vfx_preview::PreviewVfxAction> =
    TypedAction::new(vfx_preview::PreviewVfxAction);
static PREVIEW_TERRAIN_ACTION: TypedAction<gen_preview::PreviewTerrainAction> =
    TypedAction::new(gen_preview::PreviewTerrainAction);
static PREVIEW_MODEL_ACTION: TypedAction<model::actions::PreviewModelAction> =
    TypedAction::new(model::actions::PreviewModelAction);
static CHECK_ACTION: TypedAction<check::CheckAction> = TypedAction::new(check::CheckAction);
static RUN_ACTION: TypedAction<run::RunAction> = TypedAction::new(run::RunAction);
static TEST_ACTION: TypedAction<test::TestAction> = TypedAction::new(test::TestAction);
static RENDER_ACTION: TypedAction<render::RenderAction> = TypedAction::new(render::RenderAction);
static COOK_ACTION: TypedAction<cook::CookAction> = TypedAction::new(cook::CookAction);
static EXPLORE_ACTION: TypedAction<explore::ExploreAction> =
    TypedAction::new(explore::ExploreAction);
static REPLAY_RECORD_ACTION: TypedAction<replay::ReplayRecordAction> =
    TypedAction::new(replay::ReplayRecordAction);
static REPLAY_COMPARE_ACTION: TypedAction<replay::ReplayCompareAction> =
    TypedAction::new(replay::ReplayCompareAction);
static COST_ACTION: TypedAction<cost::CostAction> = TypedAction::new(cost::CostAction);
static BUILD_ACTION: TypedAction<bundle::BuildAction> = TypedAction::new(bundle::BuildAction);
static CREATE_ACTION: TypedAction<create::CreateAction> = TypedAction::new(create::CreateAction);
static PROCESS_CUT_ACTION: TypedAction<cut::ProcessCutAction> =
    TypedAction::new(cut::ProcessCutAction);
static PROCESS_SCRIPT_ACTION: TypedAction<script::ProcessScriptAction> =
    TypedAction::new(script::ProcessScriptAction);
static PROCESS_MESH_ACTION: TypedAction<model::actions::ProcessMeshAction> =
    TypedAction::new(model::actions::ProcessMeshAction);
static PROCESS_REPAIR_ACTION: TypedAction<model::actions::ProcessRepairAction> =
    TypedAction::new(model::actions::ProcessRepairAction);
static PROCESS_DECIMATE_ACTION: TypedAction<model::actions::ProcessDecimateAction> =
    TypedAction::new(model::actions::ProcessDecimateAction);
static SMOOTH_NORMALS_ACTION: TypedAction<model::actions::SmoothNormalsAction> =
    TypedAction::new(model::actions::SmoothNormalsAction);
static SKELETON_ACTION: TypedAction<model::actions::SkeletonAction> =
    TypedAction::new(model::actions::SkeletonAction);
static RELAX_SKIN_ACTION: TypedAction<model::actions::RelaxSkinAction> =
    TypedAction::new(model::actions::RelaxSkinAction);
static FACE_ACTION: TypedAction<model::actions::FaceAction> =
    TypedAction::new(model::actions::FaceAction);
static WEAR_ACTION: TypedAction<model::actions::WearAction> =
    TypedAction::new(model::actions::WearAction);
static GARMENT_ACTION: TypedAction<model::actions::GarmentAction> =
    TypedAction::new(model::actions::GarmentAction);
static PROCESS_UNWRAP_ACTION: TypedAction<model::actions::ProcessUnwrapAction> =
    TypedAction::new(model::actions::ProcessUnwrapAction);
static PROCESS_PLACE_ACTION: TypedAction<model::actions::ProcessPlaceAction> =
    TypedAction::new(model::actions::ProcessPlaceAction);
static PROCESS_COLLIDE_ACTION: TypedAction<model::actions::ProcessCollideAction> =
    TypedAction::new(model::actions::ProcessCollideAction);
static BAKE_TEXTURES_ACTION: TypedAction<model::actions::BakeTexturesAction> =
    TypedAction::new(model::actions::BakeTexturesAction);
static BAKE_LIGHTMAPS_ACTION: TypedAction<bake_lightmaps::BakeLightmapsAction> =
    TypedAction::new(bake_lightmaps::BakeLightmapsAction);
static BAKE_PROBES_ACTION: TypedAction<bake_probes::BakeProbesAction> =
    TypedAction::new(bake_probes::BakeProbesAction);
static EXPORT_MODEL_ACTION: TypedAction<export::ExportModelAction> =
    TypedAction::new(export::ExportModelAction);
static EXPORT_SFX_ACTION: TypedAction<sfx::ExportSfxAction> =
    TypedAction::new(sfx::ExportSfxAction);
static UPGRADE_ACTION: TypedAction<upgrade::UpgradeAction> =
    TypedAction::new(upgrade::UpgradeAction);
static CACHE_GC_ACTION: TypedAction<cache::CacheGcAction> = TypedAction::new(cache::CacheGcAction);
static DEV_ACTION: TypedAction<dev::DevAction> = TypedAction::new(dev::DevAction);
static UI_ACTION: TypedAction<ui::UiAction> = TypedAction::new(ui::UiAction);
static SERVE_ACTION: TypedAction<serve::ServeAction> = TypedAction::new(serve::ServeAction);
static MCP_ACTION: TypedAction<mcp::McpAction> = TypedAction::new(mcp::McpAction);
static RELAY_ACTION: TypedAction<serve_relay::RelayAction> =
    TypedAction::new(serve_relay::RelayAction);
static WORLD_SERVER_ACTION: TypedAction<world_server::WorldServerAction> =
    TypedAction::new(world_server::WorldServerAction);
static WORLD_SERVER_LOAD_ACTION: TypedAction<world_server::WorldServerLoadAction> =
    TypedAction::new(world_server::WorldServerLoadAction);
static WORLD_SERVER_TOKEN_ACTION: TypedAction<world_server::WorldServerTokenAction> =
    TypedAction::new(world_server::WorldServerTokenAction);
static WORLD_SERVER_CERT_ACTION: TypedAction<world_server::WorldServerCertAction> =
    TypedAction::new(world_server::WorldServerCertAction);
static API_GEN_ACTION: TypedAction<api::ApiGenAction> = TypedAction::new(api::ApiGenAction);
static API_CHECK_ACTION: TypedAction<api::ApiCheckAction> = TypedAction::new(api::ApiCheckAction);

/// Every registered typed action in canonical order.
pub fn all_actions() -> Vec<&'static dyn ErasedAction> {
    vec![
        &SCHEMA_ACTION,
        &APPLY_ACTION,
        &SET_ACTION,
        &MV_ACTION,
        &RM_ACTION,
        &PROBE_ACTION,
        &PLAY_ACTION,
        &EVAL_ACTION,
        &EXPERIMENT_ACTION,
        &DOCTOR_ACTION,
        &API_LIST_ACTION,
        &API_FIND_ACTION,
        &API_SHOW_ACTION,
        &BRIEF_ACTION,
        &INSPECT_PROJECT_ACTION,
        &INSPECT_ASSETS_ACTION,
        &INSPECT_PREFAB_ACTION,
        &INSPECT_VFX_ACTION,
        &INSPECT_MOVE_ACTION,
        &INSPECT_FLOW_ACTION,
        &INSPECT_I18N_ACTION,
        &INSPECT_UI_ACTION,
        &INSPECT_ART_ACTION,
        &INSPECT_FRAME_ACTION,
        &INSPECT_COMPARE_ACTION,
        &INSPECT_MODEL_ACTION,
        &INSPECT_OPENINGS_ACTION,
        &INSPECT_SCENE_ACTION,
        &INSPECT_SPRITE_ACTION,
        &IMPORT_SPRITE_STACK_ACTION,
        &INSPECT_SVG_ACTION,
        &INSPECT_VIDEO_ACTION,
        &PREVIEW_UI_ACTION,
        &PREVIEW_LIVE_ACTION,
        &PREVIEW_VFX_ACTION,
        &PREVIEW_TERRAIN_ACTION,
        &PREVIEW_MODEL_ACTION,
        &CHECK_ACTION,
        &RUN_ACTION,
        &TEST_ACTION,
        &RENDER_ACTION,
        &COOK_ACTION,
        &EXPLORE_ACTION,
        &REPLAY_RECORD_ACTION,
        &REPLAY_COMPARE_ACTION,
        &COST_ACTION,
        &BUILD_ACTION,
        &CREATE_ACTION,
        &PROCESS_CUT_ACTION,
        &PROCESS_SCRIPT_ACTION,
        &PROCESS_MESH_ACTION,
        &PROCESS_REPAIR_ACTION,
        &PROCESS_DECIMATE_ACTION,
        &SMOOTH_NORMALS_ACTION,
        &SKELETON_ACTION,
        &RELAX_SKIN_ACTION,
        &FACE_ACTION,
        &WEAR_ACTION,
        &GARMENT_ACTION,
        &PROCESS_UNWRAP_ACTION,
        &PROCESS_PLACE_ACTION,
        &PROCESS_COLLIDE_ACTION,
        &BAKE_TEXTURES_ACTION,
        &BAKE_LIGHTMAPS_ACTION,
        &BAKE_PROBES_ACTION,
        &EXPORT_MODEL_ACTION,
        &EXPORT_SFX_ACTION,
        &UPGRADE_ACTION,
        &CACHE_GC_ACTION,
        &DEV_ACTION,
        &UI_ACTION,
        &SERVE_ACTION,
        &MCP_ACTION,
        &RELAY_ACTION,
        &WORLD_SERVER_ACTION,
        &WORLD_SERVER_LOAD_ACTION,
        &WORLD_SERVER_TOKEN_ACTION,
        &WORLD_SERVER_CERT_ACTION,
        &API_GEN_ACTION,
        &API_CHECK_ACTION,
    ]
}

/// Find a registered action by dot name (`"inspect.project"`), space CLI path (`"inspect project"`),
/// or underscore name (`"inspect_project"`).
pub fn find_by_name(query: &str) -> Option<&'static dyn ErasedAction> {
    let normalized = query.trim();
    all_actions().into_iter().find(|a| {
        a.name() == normalized
            || a.cli_path() == normalized
            || a.cli_path().replace(' ', "_") == normalized
    })
}

/// Longest-prefix CLI command matcher. Returns `(action, matched_token_count)`.
pub fn match_cli_path(args: &[&str]) -> Option<(&'static dyn ErasedAction, usize)> {
    let mut best: Option<(&'static dyn ErasedAction, usize)> = None;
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
pub fn children_of(prefix: &[&str]) -> Vec<&'static dyn ErasedAction> {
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
