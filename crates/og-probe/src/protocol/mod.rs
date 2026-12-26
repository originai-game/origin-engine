//! Strongly typed `og-probe` discriminated protocol (`Seam 5`).
//!
//! Single canonical definition for JSON-RPC 2.0 deserialization, `og-cli` MCP
//! schema generation, and compile-time `--features publish` stripping to the
//! 7 player-facing methods (`hello`, `tick`, `state`, `pick`, `entity`, `input`,
//! `capture`).

#[cfg(not(feature = "publish"))]
pub mod facts;
pub mod params;
#[cfg(feature = "schema")]
pub mod schema;

#[cfg(not(feature = "publish"))]
pub use facts::*;
pub use og_render_data::{DebugView, FrameTelemetry, FrameTelemetryParams};
pub use params::*;
#[cfg(feature = "schema")]
pub use schema::{ProbeMemberSchema, member_schema};

use serde::{Deserialize, Serialize};
use serde_json::Value;

/// Wire protocol version reported by `hello`.
pub const PROTOCOL_VERSION: u32 = 2;

/// Canonical discriminated request union for `og-probe`.
///
/// Under `--features publish`, only the 7 player-facing variants exist in the
/// compiled binary.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "method", content = "params", rename_all = "snake_case")]
pub enum ProbeRequest {
    // ── 7 player-facing methods (sole variants kept in `publish` builds) ────
    Hello(HelloParams),
    Tick {},
    State {},
    Pick(PickParams),
    Entity(EntityParams),
    Input(InputParams),
    Capture(CaptureParams),

    // ── Development-only methods (compiled out under `--features publish`) ──
    #[cfg(not(feature = "publish"))]
    Pause {},
    #[cfg(not(feature = "publish"))]
    Resume {},
    #[cfg(not(feature = "publish"))]
    Advance(AdvanceParams),
    #[cfg(not(feature = "publish"))]
    Accepted {},
    #[cfg(not(feature = "publish"))]
    Run(RunProgramParams),
    #[cfg(not(feature = "publish"))]
    Read(ReadParams),
    #[cfg(not(feature = "publish"))]
    Set(SetParams),
    #[cfg(not(feature = "publish"))]
    Patch(PatchParams),
    #[cfg(not(feature = "publish"))]
    Get(GetParams),
    #[cfg(not(feature = "publish"))]
    Bounds(EntityParams),
    #[cfg(not(feature = "publish"))]
    Expect(ExpectParams),
    #[cfg(not(feature = "publish"))]
    Expectations {},
    #[cfg(not(feature = "publish"))]
    Assertions(AssertionsParams),
    #[cfg(not(feature = "publish"))]
    AssertionEvents {},
    #[cfg(not(feature = "publish"))]
    Logs(LogsParams),
    #[cfg(not(feature = "publish"))]
    Describe(DescribeParams),
    #[cfg(not(feature = "publish"))]
    Marks(MarksParams),
    #[cfg(not(feature = "publish"))]
    Visible(VisibleParams),
    #[cfg(not(feature = "publish"))]
    PickUi(PickParams),
    #[cfg(not(feature = "publish"))]
    Ui(UiTreeParams),
    #[cfg(not(feature = "publish"))]
    UiAct(UiActParams),
    #[cfg(not(feature = "publish"))]
    Listen(ListenParams),
    #[cfg(not(feature = "publish"))]
    Memory {},
    #[cfg(not(feature = "publish"))]
    Commands(CommandsParams),
    #[cfg(not(feature = "publish"))]
    Steps(StepsParams),
    #[cfg(not(feature = "publish"))]
    Reload(ReloadParams),
    #[cfg(not(feature = "publish"))]
    CaptureViews(CaptureViewsParams),
    #[cfg(not(feature = "publish"))]
    Sweep(SweepParams),
    #[cfg(not(feature = "publish"))]
    Snapshot(SnapshotParams),
    #[cfg(not(feature = "publish"))]
    Restore(RestoreParams),
    #[cfg(not(feature = "publish"))]
    Timeline(TimelineParams),
    #[cfg(not(feature = "publish"))]
    Dump(DumpParams),

    // ── 13 read-only Seam 5 fact primitives (zero simulation side effects) ──
    #[cfg(not(feature = "publish"))]
    Project(ProjectParams),
    #[cfg(not(feature = "publish"))]
    Unproject(UnprojectParams),
    #[cfg(not(feature = "publish"))]
    Raycast(RaycastParams),
    #[cfg(not(feature = "publish"))]
    Overlap(OverlapParams),
    #[cfg(not(feature = "publish"))]
    Query(EcsQueryParams),
    #[cfg(not(feature = "publish"))]
    Diff(EcsDiffParams),
    #[cfg(not(feature = "publish"))]
    TraceEvents(TraceEventsParams),
    #[cfg(not(feature = "publish"))]
    Clearance(ClearanceParams),
    #[cfg(not(feature = "publish"))]
    CaptureStrip(CaptureStripParams),
    #[cfg(not(feature = "publish"))]
    UiFacts(UiFactsParams),
    #[cfg(not(feature = "publish"))]
    FrameTelemetry(FrameTelemetryParams),
    #[cfg(not(feature = "publish"))]
    WorldSemantics(WorldSemanticsParams),
    #[cfg(not(feature = "publish"))]
    WaitUntil(WaitUntilParams),
    #[cfg(not(feature = "publish"))]
    Tables {},
    #[cfg(not(feature = "publish"))]
    TableGet(TableGetParams),
    #[cfg(not(feature = "publish"))]
    TablePatch(TablePatchParams),
}

impl ProbeRequest {
    /// Returns the wire method name of this request.
    pub fn method_name(&self) -> &'static str {
        match self {
            Self::Hello(_) => "hello",
            Self::Tick {} => "tick",
            Self::State {} => "state",
            Self::Pick(_) => "pick",
            Self::Entity(_) => "entity",
            Self::Input(_) => "input",
            Self::Capture(_) => "capture",
            #[cfg(not(feature = "publish"))]
            Self::Pause {} => "pause",
            #[cfg(not(feature = "publish"))]
            Self::Resume {} => "resume",
            #[cfg(not(feature = "publish"))]
            Self::Advance(_) => "advance",
            #[cfg(not(feature = "publish"))]
            Self::Accepted {} => "accepted",
            #[cfg(not(feature = "publish"))]
            Self::Run(_) => "run",
            #[cfg(not(feature = "publish"))]
            Self::Read(_) => "read",
            #[cfg(not(feature = "publish"))]
            Self::Set(_) => "set",
            #[cfg(not(feature = "publish"))]
            Self::Patch(_) => "patch",
            #[cfg(not(feature = "publish"))]
            Self::Get(_) => "get",
            #[cfg(not(feature = "publish"))]
            Self::Bounds(_) => "bounds",
            #[cfg(not(feature = "publish"))]
            Self::Expect(_) => "expect",
            #[cfg(not(feature = "publish"))]
            Self::Expectations {} => "expectations",
            #[cfg(not(feature = "publish"))]
            Self::Assertions(_) => "assertions",
            #[cfg(not(feature = "publish"))]
            Self::AssertionEvents {} => "assertion_events",
            #[cfg(not(feature = "publish"))]
            Self::Logs(_) => "logs",
            #[cfg(not(feature = "publish"))]
            Self::Describe(_) => "describe",
            #[cfg(not(feature = "publish"))]
            Self::Marks(_) => "marks",
            #[cfg(not(feature = "publish"))]
            Self::Visible(_) => "visible",
            #[cfg(not(feature = "publish"))]
            Self::PickUi(_) => "pick_ui",
            #[cfg(not(feature = "publish"))]
            Self::Ui(_) => "ui",
            #[cfg(not(feature = "publish"))]
            Self::UiAct(_) => "ui_act",
            #[cfg(not(feature = "publish"))]
            Self::Listen(_) => "listen",
            #[cfg(not(feature = "publish"))]
            Self::Memory {} => "memory",
            #[cfg(not(feature = "publish"))]
            Self::Commands(_) => "commands",
            #[cfg(not(feature = "publish"))]
            Self::Steps(_) => "steps",
            #[cfg(not(feature = "publish"))]
            Self::Reload(_) => "reload",
            #[cfg(not(feature = "publish"))]
            Self::CaptureViews(_) => "capture_views",
            #[cfg(not(feature = "publish"))]
            Self::Sweep(_) => "sweep",
            #[cfg(not(feature = "publish"))]
            Self::Snapshot(_) => "snapshot",
            #[cfg(not(feature = "publish"))]
            Self::Restore(_) => "restore",
            #[cfg(not(feature = "publish"))]
            Self::Timeline(_) => "timeline",
            #[cfg(not(feature = "publish"))]
            Self::Dump(_) => "dump",
            #[cfg(not(feature = "publish"))]
            Self::Project(_) => "project",
            #[cfg(not(feature = "publish"))]
            Self::Unproject(_) => "unproject",
            #[cfg(not(feature = "publish"))]
            Self::Raycast(_) => "raycast",
            #[cfg(not(feature = "publish"))]
            Self::Overlap(_) => "overlap",
            #[cfg(not(feature = "publish"))]
            Self::Query(_) => "query",
            #[cfg(not(feature = "publish"))]
            Self::Diff(_) => "diff",
            #[cfg(not(feature = "publish"))]
            Self::TraceEvents(_) => "trace_events",
            #[cfg(not(feature = "publish"))]
            Self::Clearance(_) => "clearance",
            #[cfg(not(feature = "publish"))]
            Self::CaptureStrip(_) => "capture_strip",
            #[cfg(not(feature = "publish"))]
            Self::UiFacts(_) => "ui_facts",
            #[cfg(not(feature = "publish"))]
            Self::FrameTelemetry(_) => "frame_telemetry",
            #[cfg(not(feature = "publish"))]
            Self::WorldSemantics(_) => "world_semantics",
            #[cfg(not(feature = "publish"))]
            Self::WaitUntil(_) => "wait_until",
            #[cfg(not(feature = "publish"))]
            Self::Tables {} => "tables",
            #[cfg(not(feature = "publish"))]
            Self::TableGet(_) => "table_get",
            #[cfg(not(feature = "publish"))]
            Self::TablePatch(_) => "table_patch",
        }
    }

    /// Parses a `(method, params)` pair into a typed [`ProbeRequest`].
    pub fn from_method_params(method: &str, params: Value) -> Result<Self, String> {
        let obj = serde_json::json!({
            "method": method,
            "params": params,
        });
        serde_json::from_value(obj).map_err(|e| e.to_string())
    }
}

/// Typed response envelope for `og-probe`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum ProbeResponse {
    Hello(HelloResult),
    #[cfg(not(feature = "publish"))]
    Query(EcsQueryResult),
    #[cfg(not(feature = "publish"))]
    Diff(EcsDiffResult),
    #[cfg(not(feature = "publish"))]
    TraceEvents(TraceEventsResult),
    #[cfg(not(feature = "publish"))]
    Clearance(ClearanceResult),
    #[cfg(not(feature = "publish"))]
    CaptureStrip(CaptureStripResult),
    #[cfg(not(feature = "publish"))]
    FrameTelemetry(FrameTelemetry),
    #[cfg(not(feature = "publish"))]
    WaitUntil(WaitUntilResult),
    #[cfg(not(feature = "publish"))]
    Tables(TablesResult),
    #[cfg(not(feature = "publish"))]
    TableGet(TableGetResult),
    #[cfg(not(feature = "publish"))]
    TablePatch(TablePatchResult),
    Value(Value),
}

impl ProbeResponse {
    pub fn into_value(self) -> Value {
        match self {
            Self::Value(v) => v,
            other => serde_json::to_value(other).unwrap_or(Value::Null),
        }
    }
}
