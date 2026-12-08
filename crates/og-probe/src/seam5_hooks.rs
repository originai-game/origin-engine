//! Host-injected read-only Seam 5 fact providers for `og-probe`.
//!
//! Keeps `og-probe` strictly decoupled from `og-render`, `og-physics`,
//! `og-ui`, `og-worldgen`, and `og-ai` (0 layer violations in `layers.rs`).
//! Entire trait is compiled out under `--features publish`.

#![cfg(not(feature = "publish"))]

use crate::protocol::{
    ClearanceParams, ClearanceResult, EcsDiffParams, EcsDiffResult, FrameTelemetry,
    FrameTelemetryParams, OverlapParams, ProjectParams, ProjectedPoint, RaycastHit, RaycastParams,
    TableGetParams, TableGetResult, TablePatchParams, TablePatchResult, TablesResult,
    TraceEventsParams, TraceEventsResult, UiFactsParams, UnprojectParams, UnprojectResult,
    WorldSemanticsParams,
};
use og_ecs::World;
use serde_json::Value;

/// Read-only Seam 5 fact provider wired by `og-runtime` (or test mocks).
///
/// Every method takes `&World` only and must never mutate simulation state.
pub trait Seam5Facts {
    fn project(
        &self,
        _world: &World,
        _params: &ProjectParams,
    ) -> Result<Vec<ProjectedPoint>, String> {
        Err("this host has no camera projection provider".into())
    }

    fn unproject(
        &self,
        _world: &World,
        _params: &UnprojectParams,
    ) -> Result<UnprojectResult, String> {
        Err("this host has no camera projection provider".into())
    }

    fn raycast(&self, _world: &World, _params: &RaycastParams) -> Result<Vec<RaycastHit>, String> {
        Err("this host has no physics raycast provider".into())
    }

    fn overlap(&self, _world: &World, _params: &OverlapParams) -> Result<Vec<String>, String> {
        Err("this host has no physics overlap provider".into())
    }

    fn clearance(
        &self,
        _world: &World,
        _params: &ClearanceParams,
    ) -> Result<ClearanceResult, String> {
        Err("this host has no physics clearance provider".into())
    }

    fn diff(&self, _world: &World, _params: &EcsDiffParams) -> Result<EcsDiffResult, String> {
        Err("this host has no ECS diff tracker".into())
    }

    fn trace_events(
        &self,
        _world: &World,
        _params: &TraceEventsParams,
    ) -> Result<TraceEventsResult, String> {
        Err("this host has no trace_events ring".into())
    }

    fn ui_facts(&self, _world: &World, _params: &UiFactsParams) -> Result<Value, String> {
        Err("this host has no ui_facts provider".into())
    }

    fn frame_telemetry(
        &self,
        _world: &World,
        _params: &FrameTelemetryParams,
    ) -> Result<FrameTelemetry, String> {
        Err("this host has no frame_telemetry provider".into())
    }

    fn world_semantics(
        &self,
        _world: &World,
        _params: &WorldSemanticsParams,
    ) -> Result<Value, String> {
        Err("this host has no world_semantics provider".into())
    }
}

/// Dev-only runtime data-table provider wired by `og-runtime` (never mutates source files).
pub trait TableProbe {
    fn tables(&self, _world: &World) -> Result<TablesResult, String> {
        Err("this host has no table provider".into())
    }

    fn table_get(
        &self,
        _world: &World,
        _params: &TableGetParams,
    ) -> Result<TableGetResult, String> {
        Err("this host has no table provider".into())
    }

    fn table_patch(
        &self,
        _world: &World,
        _params: &TablePatchParams,
    ) -> Result<TablePatchResult, String> {
        Err("this host has no table provider".into())
    }
}
