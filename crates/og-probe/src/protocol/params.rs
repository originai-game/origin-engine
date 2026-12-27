//! Typed request parameter and result structures for `og-probe`.
//!
//! All field names serialize as `camelCase` on the wire to match the TypeScript
//! and MCP contracts. Development-only types are stripped under `--features publish`.

use serde::{Deserialize, Serialize};
use serde_json::Value;

#[cfg(not(feature = "publish"))]
use og_render_data::DebugView;

/// Handshake request aligned with `og-build-id` (`HOST_BUILD_ID` + optional `SIM_ABI_ID`).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(
    feature = "schema",
    derive(og_core::reflect::source::schemars::JsonSchema)
)]
#[cfg_attr(
    feature = "schema",
    schemars(crate = "og_core::reflect::source::schemars")
)]
#[serde(rename_all = "camelCase")]
pub struct HelloParams {
    pub host_build_id: String,
    #[serde(default)]
    pub sim_abi_id: Option<String>,
}

/// Handshake response for `og-probe`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HelloResult {
    pub protocol_version: u32,
    pub substrate: String,
    pub engine: String,
    pub host_build_id: String,
    pub sim_abi_id: String,
    pub ticks_per_second: u32,
    pub tier: String,
    pub build: String,
    pub members: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(
    feature = "schema",
    derive(og_core::reflect::source::schemars::JsonSchema)
)]
#[cfg_attr(
    feature = "schema",
    schemars(crate = "og_core::reflect::source::schemars")
)]
#[serde(rename_all = "camelCase")]
pub struct PickParams {
    pub x: f32,
    pub y: f32,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(
    feature = "schema",
    derive(og_core::reflect::source::schemars::JsonSchema)
)]
#[cfg_attr(
    feature = "schema",
    schemars(crate = "og_core::reflect::source::schemars")
)]
#[serde(rename_all = "camelCase")]
pub struct EntityParams {
    pub id: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(
    feature = "schema",
    derive(og_core::reflect::source::schemars::JsonSchema)
)]
#[cfg_attr(
    feature = "schema",
    schemars(crate = "og_core::reflect::source::schemars")
)]
#[serde(rename_all = "camelCase")]
pub struct InputParams {
    pub event: Value,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(
    feature = "schema",
    derive(og_core::reflect::source::schemars::JsonSchema)
)]
#[cfg_attr(
    feature = "schema",
    schemars(crate = "og_core::reflect::source::schemars")
)]
#[serde(rename_all = "camelCase")]
pub struct ScreenRegion {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(
    feature = "schema",
    derive(og_core::reflect::source::schemars::JsonSchema)
)]
#[cfg_attr(
    feature = "schema",
    schemars(crate = "og_core::reflect::source::schemars")
)]
#[serde(rename_all = "camelCase")]
pub struct CaptureParams {
    #[serde(default)]
    pub width: Option<u32>,
    #[serde(default)]
    pub height: Option<u32>,
    #[serde(default)]
    pub fit: Option<u32>,
    #[serde(default)]
    pub region: Option<ScreenRegion>,
    #[cfg(not(feature = "publish"))]
    #[serde(default)]
    pub debug_view: DebugView,
}

// ── Development-only parameter and result types ─────────────────────────────

#[cfg(not(feature = "publish"))]
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(
    feature = "schema",
    derive(og_core::reflect::source::schemars::JsonSchema)
)]
#[cfg_attr(
    feature = "schema",
    schemars(crate = "og_core::reflect::source::schemars")
)]
#[serde(rename_all = "camelCase")]
pub struct AdvanceParams {
    pub steps: u64,
}

#[cfg(not(feature = "publish"))]
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(
    feature = "schema",
    derive(og_core::reflect::source::schemars::JsonSchema)
)]
#[cfg_attr(
    feature = "schema",
    schemars(crate = "og_core::reflect::source::schemars")
)]
#[serde(rename_all = "camelCase")]
pub struct RunProgramParams {
    /// Steps in `{ method, params }` or `{ op, ... }` form.
    #[serde(alias = "program")]
    pub steps: Vec<Value>,
    /// Stop execution at the first failed or refused step (default `true`).
    #[serde(default = "default_true")]
    pub stop_on_fail: bool,
}

#[cfg(not(feature = "publish"))]
fn default_true() -> bool {
    true
}

#[cfg(not(feature = "publish"))]
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(
    feature = "schema",
    derive(og_core::reflect::source::schemars::JsonSchema)
)]
#[cfg_attr(
    feature = "schema",
    schemars(crate = "og_core::reflect::source::schemars")
)]
#[serde(rename_all = "camelCase")]
pub struct ReadParams {
    #[serde(default)]
    pub target: Option<String>,
}

#[cfg(not(feature = "publish"))]
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(
    feature = "schema",
    derive(og_core::reflect::source::schemars::JsonSchema)
)]
#[cfg_attr(
    feature = "schema",
    schemars(crate = "og_core::reflect::source::schemars")
)]
#[serde(rename_all = "camelCase")]
pub struct SetParams {
    pub target: String,
    pub value: Value,
}

#[cfg(not(feature = "publish"))]
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(
    feature = "schema",
    derive(og_core::reflect::source::schemars::JsonSchema)
)]
#[cfg_attr(
    feature = "schema",
    schemars(crate = "og_core::reflect::source::schemars")
)]
#[serde(rename_all = "camelCase")]
pub struct PatchParams {
    pub id: String,
    pub parameter: String,
    pub value: Value,
}

#[cfg(not(feature = "publish"))]
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(
    feature = "schema",
    derive(og_core::reflect::source::schemars::JsonSchema)
)]
#[cfg_attr(
    feature = "schema",
    schemars(crate = "og_core::reflect::source::schemars")
)]
#[serde(rename_all = "camelCase")]
pub struct GetParams {
    pub target: String,
}

#[cfg(not(feature = "publish"))]
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(
    feature = "schema",
    derive(og_core::reflect::source::schemars::JsonSchema)
)]
#[cfg_attr(
    feature = "schema",
    schemars(crate = "og_core::reflect::source::schemars")
)]
#[serde(rename_all = "camelCase")]
pub struct ExpectParams {
    pub what: String,
}

#[cfg(not(feature = "publish"))]
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(
    feature = "schema",
    derive(og_core::reflect::source::schemars::JsonSchema)
)]
#[cfg_attr(
    feature = "schema",
    schemars(crate = "og_core::reflect::source::schemars")
)]
#[serde(rename_all = "camelCase")]
pub struct AssertionsParams {
    #[serde(default)]
    pub take: bool,
}

#[cfg(not(feature = "publish"))]
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(
    feature = "schema",
    derive(og_core::reflect::source::schemars::JsonSchema)
)]
#[cfg_attr(
    feature = "schema",
    schemars(crate = "og_core::reflect::source::schemars")
)]
#[serde(rename_all = "camelCase")]
pub struct LogsParams {
    #[serde(default)]
    pub take: bool,
}

#[cfg(not(feature = "publish"))]
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(
    feature = "schema",
    derive(og_core::reflect::source::schemars::JsonSchema)
)]
#[cfg_attr(
    feature = "schema",
    schemars(crate = "og_core::reflect::source::schemars")
)]
#[serde(rename_all = "camelCase")]
pub struct DescribeParams {
    #[serde(default)]
    pub joints: Option<String>,
}

#[cfg(not(feature = "publish"))]
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(
    feature = "schema",
    derive(og_core::reflect::source::schemars::JsonSchema)
)]
#[cfg_attr(
    feature = "schema",
    schemars(crate = "og_core::reflect::source::schemars")
)]
#[serde(rename_all = "camelCase")]
pub struct MarksParams {
    #[serde(default)]
    pub width: Option<u32>,
    #[serde(default)]
    pub height: Option<u32>,
    #[serde(default)]
    pub fit: Option<u32>,
    #[serde(default)]
    pub ui: Option<bool>,
    #[serde(default)]
    pub entities: Option<bool>,
    #[serde(default)]
    pub max: Option<u32>,
}

#[cfg(not(feature = "publish"))]
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(
    feature = "schema",
    derive(og_core::reflect::source::schemars::JsonSchema)
)]
#[cfg_attr(
    feature = "schema",
    schemars(crate = "og_core::reflect::source::schemars")
)]
#[serde(rename_all = "camelCase")]
pub struct VisibleParams {
    pub id: String,
}

#[cfg(not(feature = "publish"))]
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(
    feature = "schema",
    derive(og_core::reflect::source::schemars::JsonSchema)
)]
#[cfg_attr(
    feature = "schema",
    schemars(crate = "og_core::reflect::source::schemars")
)]
#[serde(rename_all = "camelCase")]
pub struct UiTreeParams {
    #[serde(default)]
    pub within: Option<String>,
}

#[cfg(not(feature = "publish"))]
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(
    feature = "schema",
    derive(og_core::reflect::source::schemars::JsonSchema)
)]
#[cfg_attr(
    feature = "schema",
    schemars(crate = "og_core::reflect::source::schemars")
)]
#[serde(rename_all = "camelCase")]
pub struct UiActParams {
    pub target: String,
    #[serde(default)]
    pub action: Option<String>,
    #[serde(default)]
    pub value: Option<Value>,
    #[serde(default)]
    pub name: Option<String>,
    #[serde(default)]
    pub to: Option<String>,
}

#[cfg(not(feature = "publish"))]
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(
    feature = "schema",
    derive(og_core::reflect::source::schemars::JsonSchema)
)]
#[cfg_attr(
    feature = "schema",
    schemars(crate = "og_core::reflect::source::schemars")
)]
#[serde(rename_all = "camelCase")]
pub struct ListenParams {
    #[serde(default)]
    pub seconds: Option<f32>,
}

#[cfg(not(feature = "publish"))]
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(
    feature = "schema",
    derive(og_core::reflect::source::schemars::JsonSchema)
)]
#[cfg_attr(
    feature = "schema",
    schemars(crate = "og_core::reflect::source::schemars")
)]
#[serde(rename_all = "camelCase")]
pub struct CaptureViewsParams {
    pub views: Vec<Value>,
    #[serde(default)]
    pub width: Option<u32>,
    #[serde(default)]
    pub height: Option<u32>,
    #[serde(default)]
    pub fit: Option<u32>,
}

#[cfg(not(feature = "publish"))]
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(
    feature = "schema",
    derive(og_core::reflect::source::schemars::JsonSchema)
)]
#[cfg_attr(
    feature = "schema",
    schemars(crate = "og_core::reflect::source::schemars")
)]
#[serde(rename_all = "camelCase")]
pub struct SweepParams {
    pub id: String,
    pub parameter: String,
    pub values: Vec<Value>,
    pub steps: u64,
    #[serde(default)]
    pub width: Option<u32>,
    #[serde(default)]
    pub height: Option<u32>,
}

#[cfg(not(feature = "publish"))]
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(
    feature = "schema",
    derive(og_core::reflect::source::schemars::JsonSchema)
)]
#[cfg_attr(
    feature = "schema",
    schemars(crate = "og_core::reflect::source::schemars")
)]
#[serde(rename_all = "camelCase")]
pub struct SnapshotParams {}

#[cfg(not(feature = "publish"))]
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(
    feature = "schema",
    derive(og_core::reflect::source::schemars::JsonSchema)
)]
#[cfg_attr(
    feature = "schema",
    schemars(crate = "og_core::reflect::source::schemars")
)]
#[serde(rename_all = "camelCase")]
pub struct RestoreParams {
    pub id: String,
}

#[cfg(not(feature = "publish"))]
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(
    feature = "schema",
    derive(og_core::reflect::source::schemars::JsonSchema)
)]
#[cfg_attr(
    feature = "schema",
    schemars(crate = "og_core::reflect::source::schemars")
)]
#[serde(rename_all = "camelCase")]
pub struct TimelineParams {}

#[cfg(not(feature = "publish"))]
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(
    feature = "schema",
    derive(og_core::reflect::source::schemars::JsonSchema)
)]
#[cfg_attr(
    feature = "schema",
    schemars(crate = "og_core::reflect::source::schemars")
)]
#[serde(rename_all = "camelCase")]
pub struct CommandsParams {
    pub script: String,
}

#[cfg(not(feature = "publish"))]
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(
    feature = "schema",
    derive(og_core::reflect::source::schemars::JsonSchema)
)]
#[cfg_attr(
    feature = "schema",
    schemars(crate = "og_core::reflect::source::schemars")
)]
#[serde(rename_all = "camelCase")]
pub struct StepsParams {
    /// The script to schedule; left out, the call only reads.
    #[serde(default)]
    pub script: Option<String>,
    /// From this call on the clock stands whenever no step is left, so no
    /// time passes between two calls.
    #[serde(default)]
    pub hold: bool,
}

#[cfg(not(feature = "publish"))]
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(
    feature = "schema",
    derive(og_core::reflect::source::schemars::JsonSchema)
)]
#[cfg_attr(
    feature = "schema",
    schemars(crate = "og_core::reflect::source::schemars")
)]
#[serde(rename_all = "camelCase")]
pub struct ReloadParams {
    /// Keep the running world if a registered type or field would be lost.
    /// Added fields still start at their defaults.
    #[serde(default)]
    pub preserve_fields: bool,
}

/// Uniform dump request forwarding `id` and `args` to all registered `dump_<what>` handlers.
#[cfg(not(feature = "publish"))]
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(
    feature = "schema",
    derive(og_core::reflect::source::schemars::JsonSchema)
)]
#[cfg_attr(
    feature = "schema",
    schemars(crate = "og_core::reflect::source::schemars")
)]
#[serde(rename_all = "camelCase")]
pub struct DumpParams {
    pub what: String,
    #[serde(default)]
    pub id: Option<String>,
    #[serde(default)]
    pub args: Vec<String>,
    #[serde(default)]
    pub path: Option<String>,
}
