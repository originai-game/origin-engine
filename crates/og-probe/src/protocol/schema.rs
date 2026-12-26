//! Generated JSON Schemas for every `og-probe` wire RPC, derived directly from
//! the exact `serde::Deserialize` structs in [`crate::protocol`].
//!
//! Gated behind `--features schema` (enabled by `og-cli`; zero footprint in
//! runtime / WASM / `--features publish` builds).

use super::*;
use og_core::reflect::source::schemars::{JsonSchema, generate::SchemaSettings};
use serde_json::{Value, json};

/// Machine-readable schema metadata for one `og-probe` JSON-RPC 2.0 method.
#[derive(Clone, Debug)]
pub struct ProbeMemberSchema {
    pub method: &'static str,
    pub summary: &'static str,
    /// `true` when the method accepts no parameters (`{}` / omitted).
    pub takes_no_params: bool,
    /// `true` when `params` may be omitted (empty or all-optional fields).
    pub params_optional: bool,
    pub params_schema: Value,
}

fn schema_of<T: JsonSchema>() -> Value {
    SchemaSettings::draft2020_12()
        .for_deserialize()
        .into_generator()
        .into_root_schema_for::<T>()
        .to_value()
}

fn empty_params(method: &'static str, summary: &'static str) -> ProbeMemberSchema {
    ProbeMemberSchema {
        method,
        summary,
        takes_no_params: true,
        params_optional: true,
        params_schema: json!({
            "type": "object",
            "additionalProperties": false
        }),
    }
}

fn typed_params<T: JsonSchema>(method: &'static str, summary: &'static str) -> ProbeMemberSchema {
    let params_schema = schema_of::<T>();
    let params_optional = params_schema
        .get("required")
        .and_then(Value::as_array)
        .is_none_or(Vec::is_empty);
    ProbeMemberSchema {
        method,
        summary,
        takes_no_params: false,
        params_optional,
        params_schema,
    }
}

/// Returns the derived [`ProbeMemberSchema`] for a canonical `og-probe` method name.
pub fn member_schema(method: &str) -> Option<ProbeMemberSchema> {
    Some(match method {
        // ── 7 player-facing methods ─────────────────────────────────────────
        "hello" => typed_params::<HelloParams>(
            "hello",
            "Handshake returning engine version, build ID, capabilities, and served probe members.",
        ),
        "tick" => empty_params("tick", "Return the current fixed-step simulation tick."),
        "state" => empty_params(
            "state",
            "Return world tick, entity count, resources, and facts.",
        ),
        "pick" => typed_params::<PickParams>("pick", "Pick world entity at viewport coordinates."),
        "entity" => typed_params::<EntityParams>(
            "entity",
            "Inspect one entity's components by name or `#index.gen` ID.",
        ),
        "input" => typed_params::<InputParams>(
            "input",
            "Inject keyboard, mouse, touch, gamepad, or intent input into the simulation.",
        ),
        "capture" => typed_params::<CaptureParams>(
            "capture",
            "Capture the current rendered frame as PNG (with optional region or debug view).",
        ),

        // ── Development-only methods ────────────────────────────────────────
        #[cfg(not(feature = "publish"))]
        "pause" => empty_params("pause", "Pause simulation ticking."),
        #[cfg(not(feature = "publish"))]
        "resume" => empty_params("resume", "Resume simulation ticking."),
        #[cfg(not(feature = "publish"))]
        "advance" => typed_params::<AdvanceParams>(
            "advance",
            "Advance simulation by N fixed steps (deterministic).",
        ),
        #[cfg(not(feature = "publish"))]
        "accepted" => empty_params(
            "accepted",
            "Report which input events were accepted on the last tick.",
        ),
        #[cfg(not(feature = "publish"))]
        "run" => typed_params::<RunProgramParams>(
            "run",
            "Execute a bounded probe program sequence in one round-trip.",
        ),
        #[cfg(not(feature = "publish"))]
        "read" => typed_params::<ReadParams>(
            "read",
            "Read a dotted world target (or full state when omitted).",
        ),
        #[cfg(not(feature = "publish"))]
        "set" => typed_params::<SetParams>("set", "Set a dotted world resource/component target."),
        #[cfg(not(feature = "publish"))]
        "patch" => typed_params::<PatchParams>(
            "patch",
            "Patch an entity component or resource parameter in memory.",
        ),
        #[cfg(not(feature = "publish"))]
        "get" => typed_params::<GetParams>("get", "Get a dotted world resource/component target."),
        #[cfg(not(feature = "publish"))]
        "bounds" => typed_params::<EntityParams>(
            "bounds",
            "Return world-space and screen-space bounds of an entity.",
        ),
        #[cfg(not(feature = "publish"))]
        "expect" => typed_params::<ExpectParams>(
            "expect",
            "Evaluate an expectation predicate against the current world.",
        ),
        #[cfg(not(feature = "publish"))]
        "expectations" => empty_params("expectations", "Return accumulated expectation results."),
        #[cfg(not(feature = "publish"))]
        "assertions" => typed_params::<AssertionsParams>(
            "assertions",
            "Query registered runtime assertions and violation/coverage counts.",
        ),
        #[cfg(not(feature = "publish"))]
        "assertion_events" => empty_params(
            "assertion_events",
            "Return recorded assertion event history.",
        ),
        #[cfg(not(feature = "publish"))]
        "logs" => typed_params::<LogsParams>("logs", "Read recent simulation log lines."),
        #[cfg(not(feature = "publish"))]
        "describe" => typed_params::<DescribeParams>(
            "describe",
            "Describe registered components, resources, tables, and schemas.",
        ),
        #[cfg(not(feature = "publish"))]
        "marks" => {
            typed_params::<MarksParams>("marks", "Render annotated bounding/screen marks overlay.")
        }
        #[cfg(not(feature = "publish"))]
        "visible" => typed_params::<VisibleParams>(
            "visible",
            "Check frustum/occlusion visibility of an entity.",
        ),
        #[cfg(not(feature = "publish"))]
        "pick_ui" => {
            typed_params::<PickParams>("pick_ui", "Pick UI element at viewport coordinates.")
        }
        #[cfg(not(feature = "publish"))]
        "ui" => typed_params::<UiTreeParams>("ui", "Inspect semantic UI tree."),
        #[cfg(not(feature = "publish"))]
        "ui_act" => typed_params::<UiActParams>(
            "ui_act",
            "Act on a semantic UI node (focus, activate, set, type, select, scroll, drag, act).",
        ),
        #[cfg(not(feature = "publish"))]
        "listen" => typed_params::<ListenParams>(
            "listen",
            "Capture rendered audio output as WAV over N seconds.",
        ),
        #[cfg(not(feature = "publish"))]
        "memory" => empty_params("memory", "Report runtime memory counters."),
        #[cfg(not(feature = "publish"))]
        "commands" => typed_params::<CommandsParams>(
            "commands",
            "Run a command channel script string (e.g. `wait:0.5;key_down:Space;wait:0.1;key_up:Space`).",
        ),
        #[cfg(not(feature = "publish"))]
        "steps" => typed_params::<StepsParams>(
            "steps",
            "Schedule a script whose first failing step drops the rest, or refuse it with the reason, and read what its steps did since the last call.",
        ),
        #[cfg(not(feature = "publish"))]
        "reload" => typed_params::<ReloadParams>(
            "reload",
            "Trigger hot reload of modified game scripts and cooked assets.",
        ),
        #[cfg(not(feature = "publish"))]
        "capture_views" => typed_params::<CaptureViewsParams>(
            "capture_views",
            "Capture viewpoints at one tick. Set hideUi: true on a view to omit screen-space UI and overlays.",
        ),
        #[cfg(not(feature = "publish"))]
        "sweep" => typed_params::<SweepParams>(
            "sweep",
            "Sweep a parameter over candidate values and capture frames.",
        ),
        #[cfg(not(feature = "publish"))]
        "snapshot" => empty_params(
            "snapshot",
            "Save a deterministic simulation + table checkpoint (returns snapshot id).",
        ),
        #[cfg(not(feature = "publish"))]
        "restore" => typed_params::<RestoreParams>(
            "restore",
            "Restore a previously saved snapshot (including `file.table` runtime state).",
        ),
        #[cfg(not(feature = "publish"))]
        "timeline" => empty_params("timeline", "Return recorded timeline snapshots and events."),
        #[cfg(not(feature = "publish"))]
        "dump" => typed_params::<DumpParams>(
            "dump",
            "Run a named `dump_<what>` handler registered by the game.",
        ),

        // ── Read-only Seam 5 fact primitives + table RPCs ───────────────────
        #[cfg(not(feature = "publish"))]
        "project" => typed_params::<ProjectParams>(
            "project",
            "Project world 3D coordinates to viewport pixel coordinates.",
        ),
        #[cfg(not(feature = "publish"))]
        "unproject" => typed_params::<UnprojectParams>(
            "unproject",
            "Unproject viewport pixel coordinates to a world ray.",
        ),
        #[cfg(not(feature = "publish"))]
        "raycast" => typed_params::<RaycastParams>(
            "raycast",
            "Cast a read-only physics ray and return hit facts.",
        ),
        #[cfg(not(feature = "publish"))]
        "overlap" => {
            typed_params::<OverlapParams>("overlap", "Query read-only physics shape overlap.")
        }
        #[cfg(not(feature = "publish"))]
        "query" => typed_params::<EcsQueryParams>(
            "query",
            "Query ECS entities filtered by component membership (`with`/`without`/`ids`/`near`/`limit`).",
        ),
        #[cfg(not(feature = "publish"))]
        "diff" => {
            typed_params::<EcsDiffParams>("diff", "Compute ECS component diff since a prior tick.")
        }
        #[cfg(not(feature = "publish"))]
        "trace_events" => typed_params::<TraceEventsParams>(
            "trace_events",
            "Read emitted ECS events over recent ticks.",
        ),
        #[cfg(not(feature = "publish"))]
        "clearance" => typed_params::<ClearanceParams>(
            "clearance",
            "Measure ground clearance and contact penetration facts for an entity, a static one standing in another included.",
        ),
        #[cfg(not(feature = "publish"))]
        "capture_strip" => typed_params::<CaptureStripParams>(
            "capture_strip",
            "Capture a timed contact-sheet strip of frames across fixed ticks.",
        ),
        #[cfg(not(feature = "publish"))]
        "ui_facts" => typed_params::<UiFactsParams>(
            "ui_facts",
            "Read measured UI layout rects, overlaps, clipping, and text facts.",
        ),
        #[cfg(not(feature = "publish"))]
        "frame_telemetry" => typed_params::<FrameTelemetryParams>(
            "frame_telemetry",
            "Read latest GPU/CPU frame timing, luminance histogram, and pass telemetry.",
        ),
        #[cfg(not(feature = "publish"))]
        "world_semantics" => typed_params::<WorldSemanticsParams>(
            "world_semantics",
            "Read semantic terrain/world landmarks and spatial annotations.",
        ),
        #[cfg(not(feature = "publish"))]
        "wait_until" => typed_params::<WaitUntilParams>(
            "wait_until",
            "Advance simulation until an expect predicate or ECS event matches or maxTicks is reached.",
        ),
        #[cfg(not(feature = "publish"))]
        "tables" => empty_params(
            "tables",
            "List loaded `file.table` handles, component schema names, row counts, and fields.",
        ),
        #[cfg(not(feature = "publish"))]
        "table_get" => typed_params::<TableGetParams>(
            "table_get",
            "Read rows of a loaded `file.table` by path, optional row id, field mask, cursor, and limit.",
        ),
        #[cfg(not(feature = "publish"))]
        "table_patch" => typed_params::<TablePatchParams>(
            "table_patch",
            "Memory-only hot patch of a loaded `file.table` row (rolled back by `restore`).",
        ),
        _ => return None,
    })
}
