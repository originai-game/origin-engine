//! Seam 5 read-only fact RPC parameter and result contracts for `og-probe`.
//!
//! Entire module is compiled out under `--features publish`.

use og_render_data::DebugView;
use serde::{Deserialize, Serialize};
use serde_json::Value;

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
pub struct SpatialFilter {
    pub point: [f32; 3],
    pub radius: f32,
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
pub struct ProjectParams {
    pub points: Vec<[f32; 3]>,
    #[serde(default)]
    pub camera: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProjectedPoint {
    pub world: [f32; 3],
    /// Reverse-Z NDC: `[-1, 1] x [-1, 1] x [0, 1]`.
    pub ndc: [f32; 3],
    pub screen_px: [f32; 2],
    /// Camera space: `+X` right, `+Y` up, `-Z` forward.
    pub camera_space: [f32; 3],
    pub in_frustum: bool,
    pub clip_flags: Vec<String>,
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
pub struct UnprojectParams {
    pub screen_px: [f32; 2],
    #[serde(default)]
    pub camera: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UnprojectResult {
    pub origin: [f32; 3],
    pub dir: [f32; 3],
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
pub struct RaycastParams {
    pub origin: [f32; 3],
    pub dir: [f32; 3],
    pub max_distance: f32,
    #[serde(default)]
    pub layer_mask: Option<u32>,
    #[serde(default)]
    pub include_sensors: Option<bool>,
    #[serde(default)]
    pub max_hits: Option<u32>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RaycastHit {
    pub entity: String,
    pub collider_index: u32,
    pub distance: f32,
    pub point: [f32; 3],
    pub normal: [f32; 3],
    pub sensor: bool,
    pub layer: u32,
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
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum OverlapShape {
    #[serde(rename_all = "camelCase")]
    Sphere { radius: f32 },
    #[serde(rename_all = "camelCase")]
    Box { half_extents: [f32; 3] },
    #[serde(rename_all = "camelCase")]
    Capsule { half_height: f32, radius: f32 },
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
pub struct OverlapParams {
    pub shape: OverlapShape,
    pub position: [f32; 3],
    #[serde(default)]
    pub rotation: Option<[f32; 4]>,
    #[serde(default)]
    pub layer_mask: Option<u32>,
    #[serde(default)]
    pub include_sensors: Option<bool>,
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
pub struct EcsQueryParams {
    #[serde(default)]
    pub with: Vec<String>,
    #[serde(default)]
    pub without: Vec<String>,
    #[serde(default)]
    pub ids: Vec<String>,
    #[serde(default)]
    pub near: Option<SpatialFilter>,
    #[serde(default)]
    pub fields: Vec<String>,
    #[serde(default)]
    pub cursor: Option<u64>,
    #[serde(default)]
    pub limit: Option<u32>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EntityRow {
    pub id: String,
    pub components: serde_json::Map<String, Value>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EcsQueryResult {
    pub tick: u64,
    pub total_matched: u64,
    pub next_cursor: Option<u64>,
    pub rows: Vec<EntityRow>,
}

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
pub struct EcsDiffParams {
    pub since_tick: u64,
    #[serde(default)]
    pub components: Vec<String>,
    #[serde(default)]
    pub limit: Option<u32>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ComponentDelta {
    pub entity: String,
    pub component: String,
    pub changed_fields: Vec<String>,
    pub current: Value,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EcsDiffResult {
    pub from_tick: u64,
    pub to_tick: u64,
    pub spawned: Vec<String>,
    pub despawned: Vec<String>,
    pub modified: Vec<ComponentDelta>,
    pub resources_modified: Vec<String>,
    pub truncated: bool,
}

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
pub struct TraceEventsParams {
    #[serde(default)]
    pub since_tick: Option<u64>,
    #[serde(default)]
    pub types: Option<Vec<String>>,
    #[serde(default)]
    pub entity: Option<String>,
    #[serde(default)]
    pub limit: Option<u32>,
    #[serde(default)]
    pub clear: Option<bool>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TraceEventEntry {
    pub tick: u64,
    pub seq: u32,
    pub event: String,
    pub entity: Option<String>,
    pub payload: Value,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TraceEventsResult {
    pub events: Vec<TraceEventEntry>,
    pub dropped: u64,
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
pub struct ClearanceParams {
    pub entity: String,
    #[serde(default)]
    pub max_probe_distance: Option<f32>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PenetrationFact {
    pub other_entity: String,
    pub depth_m: f32,
    pub point: [f32; 3],
    pub normal: [f32; 3],
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ClearanceResult {
    pub entity: String,
    pub collider_world_aabb: Option<[[f32; 3]; 2]>,
    pub visual_mesh_world_aabb: Option<[[f32; 3]; 2]>,
    pub ground_clearance_m: Option<f32>,
    pub ground_entity: Option<String>,
    pub collider_vs_mesh_bottom_delta_m: Option<f32>,
    pub penetrating_contacts: Vec<PenetrationFact>,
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
pub struct CaptureStripParams {
    pub every_ticks: u32,
    pub count: u32,
    #[serde(default)]
    pub cols: Option<u32>,
    #[serde(default)]
    pub width: Option<u32>,
    #[serde(default)]
    pub height: Option<u32>,
    #[serde(default)]
    pub debug_view: DebugView,
    #[serde(default)]
    pub out: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StripTile {
    pub index: u32,
    pub tick: u64,
    pub rect: [u32; 4],
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CaptureStripResult {
    pub width: u32,
    pub height: u32,
    pub png: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub sheet: Option<String>,
    pub tiles: Vec<StripTile>,
}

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
pub struct UiFactsParams {
    #[serde(default)]
    pub include_elements: Option<bool>,
    #[serde(default)]
    pub include_text_lines: Option<bool>,
    #[serde(default)]
    pub include_motion: Option<bool>,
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
pub struct WorldSemanticsParams {
    #[serde(default)]
    pub terrain_id: Option<String>,
    #[serde(default)]
    pub kind: Option<Vec<String>>,
    #[serde(default)]
    pub near: Option<SpatialFilter>,
    #[serde(default)]
    pub limit: Option<u32>,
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
#[serde(untagged)]
pub enum WaitCondition {
    /// Wait for a standard `expect` predicate string (e.g. `{ "expect": "entity:player.Health.hp<50" }`).
    Expect { expect: String },
    /// Wait for a matching causal ECS event in `trace_events`.
    Event {
        event: String,
        #[serde(default)]
        entity: Option<String>,
        #[serde(default, rename = "fieldEq")]
        field_eq: Option<serde_json::Map<String, Value>>,
    },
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
pub struct WaitUntilParams {
    pub condition: WaitCondition,
    pub max_ticks: u32,
    #[serde(default)]
    pub step: Option<u32>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WaitUntilResult {
    pub matched: bool,
    pub tick: u64,
    pub ticks_advanced: u32,
    pub evidence: Value,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TableFieldMeta {
    pub name: String,
    pub kind: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub min: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub max: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub step: Option<f64>,
    pub tunable: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub unit: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub variants: Vec<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub list: Option<u32>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TableSummary {
    pub path: String,
    pub schema: String,
    pub row_count: usize,
    pub rows: Vec<String>,
    pub fields: Vec<TableFieldMeta>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TablesResult {
    pub tables: Vec<TableSummary>,
}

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
pub struct TableGetParams {
    pub table: String,
    #[serde(default)]
    pub row: Option<String>,
    #[serde(default)]
    pub fields: Option<Vec<String>>,
    #[serde(default)]
    pub limit: Option<u32>,
    #[serde(default)]
    pub cursor: Option<u32>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TableRowEntry {
    pub id: String,
    pub handle: u64,
    pub values: Value,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TableGetResult {
    pub table: String,
    pub schema: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub row: Option<TableRowEntry>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub rows: Vec<TableRowEntry>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub next_cursor: Option<u32>,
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
pub struct TablePatchParams {
    pub table: String,
    pub row: String,
    pub values: serde_json::Map<String, Value>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TablePatchResult {
    pub ok: bool,
    pub table: String,
    pub row: String,
    pub handle: u64,
    pub values: Value,
}
