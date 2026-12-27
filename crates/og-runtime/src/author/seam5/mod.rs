//! Seam 5 dev-only diagnostic providers and non-sim observation rings for
//! `og-probe`:
//!
//! - [`WorldSemanticsProvider`] -> `crate::bind::terrain::semantics::world_semantics_facts`
//! - [`ui_facts`] -> `crate::ui_frame::ui_facts`
//! - [`frame_telemetry`] -> `og_render_data::FrameTelemetry`
//! - [`ai_agent_fact`], [`nav_mesh_facts`]
//! - [`EcsDiffTracker`] / [`ecs_diff`] (`ecs_diff.rs`)
//! - [`TraceEventRing`] / [`trace_events`] (`trace_events.rs`)
//!
//! Pure objective facts only (zero taste judgments or fix hints). Entire module
//! is compiled out under `--features publish`.

#![allow(dead_code)]

mod ecs_diff;
mod probe_impl;
mod trace_events;

pub(crate) use ecs_diff::{EcsDiffParams, EcsDiffResult, EcsDiffTracker};
pub(crate) use probe_impl::RuntimeSeam5Facts;
pub(crate) use trace_events::{TraceEventRing, TraceEventsParams, TraceEventsResult};

use crate::engine::engine;
use crate::ui_frame::{UiFacts, UiFactsParams};
use og_ai::{AiAgentFact, NavMeshFact};
use og_bundle::format::{WorldSemanticsFact, WorldSemanticsParams};
use og_core::IdMap;
use og_ecs::World;
use og_render::{FrameTelemetry, FrameTelemetryParams, LumaPercentiles, PassTimingFact};
use std::cell::RefCell;

/// Seam 5 provider bridging `og-probe`'s `world_semantics` RPC to the loaded
/// terrain's persisted `og.WorldSemantics` (`<terrain_id>#semantics`).
#[derive(Clone, Copy, Debug)]
pub(crate) struct WorldSemanticsProvider {
    pub engine: u32,
}

impl WorldSemanticsProvider {
    pub(crate) fn query(
        &self,
        terrain_id: Option<&str>,
        params: &WorldSemanticsParams,
    ) -> Result<WorldSemanticsFact, String> {
        let eng = engine(self.engine)?;
        crate::bind::terrain::semantics::world_semantics_facts(&eng, terrain_id, params).ok_or_else(
            || match terrain_id {
                Some(id) => format!("no WorldSemantics loaded for terrain '{id}'"),
                None => "no terrain with WorldSemantics is loaded".to_string(),
            },
        )
    }
}

/// Real-time Seam 5 `ui_facts` hook delegating to [`crate::ui_frame::ui_facts`].
pub(crate) fn ui_facts(engine_id: u32, params: &UiFactsParams) -> Result<UiFacts, String> {
    crate::ui_frame::ui_facts(engine_id, params)
}

/// Real-time Seam 5 `frame_telemetry` hook returning canonical
/// [`og_render_data::FrameTelemetry`]. Uses GPU counts/timings already read on
/// the backend; once the host backend forwards `Renderer::frame_telemetry`,
/// histogram fields merge directly into the same struct.
pub(crate) fn frame_telemetry(
    engine_id: u32,
    world: &World,
    params: &FrameTelemetryParams,
) -> Result<FrameTelemetry, String> {
    let eng = engine(engine_id)?;
    crate::author::probe::read_counts(&eng);
    let include_passes = params.include_passes.unwrap_or(false);
    let st = eng.state.borrow();
    let mut rs = eng.render.borrow_mut();
    let exposure_ev100 = match rs.scene.frame.camera.exposure {
        og_render::Exposure::Manual { ev } => ev,
        og_render::Exposure::Auto { compensation, .. } => compensation,
    };
    if let Some(backend) = rs.backend.as_mut() {
        backend.request_frame_telemetry();
        if let Some(telemetry) =
            backend.frame_telemetry(world.time().tick, &st.frame, exposure_ev100, include_passes)
        {
            return Ok(telemetry);
        }
    }
    let (width, height) = rs.backend.as_ref().map_or((0, 0), |b| b.size());
    let total_pixels = u32::try_from(u64::from(width) * u64::from(height)).unwrap_or(u32::MAX);
    let passes = if include_passes {
        let mut out = Vec::with_capacity(st.pass_ms.len().max(st.gpu_ms.len()));
        if !st.pass_ms.is_empty() {
            for p in &st.pass_ms {
                let gpu_ms = st
                    .gpu_ms
                    .iter()
                    .find(|(n, _)| n == &p.name)
                    .map(|(_, ms)| *ms as f32);
                out.push(PassTimingFact {
                    name: p.name.clone(),
                    cpu_ms: p.ms as f32,
                    gpu_ms,
                });
            }
        } else {
            for (name, ms) in &st.gpu_ms {
                out.push(PassTimingFact {
                    name: name.clone(),
                    cpu_ms: 0.0,
                    gpu_ms: Some(*ms as f32),
                });
            }
        }
        Some(out)
    } else {
        None
    };
    let gpu_time_ms = st.gpu_frame_ms.map(|v| v as f32).or_else(|| {
        (!st.gpu_ms.is_empty()).then(|| st.gpu_ms.iter().map(|(_, ms)| *ms as f32).sum())
    });
    let oit_overflow_pixels = st.frame.transparency().fallback_pixels;
    Ok(FrameTelemetry {
        tick: world.time().tick,
        width,
        height,
        total_pixels,
        nan_count: 0,
        inf_count: 0,
        clipped_white_pct: 0.0,
        crushed_black_pct: 0.0,
        luma_percentiles: LumaPercentiles::default(),
        mean_log2_luma: 0.0,
        exposure_ev100: match rs.scene.frame.camera.exposure {
            og_render::Exposure::Manual { ev } => ev,
            og_render::Exposure::Auto { compensation, .. } => compensation,
        },
        draw_calls: st.frame.draw_calls,
        triangles: st.frame.triangles,
        main_pass_splits: 0,
        bindless_draws: st.frame.bindless_draws,
        bindless_fallback_draws: st.frame.bindless_fallback_draws,
        oit_overflow_pixels,
        upload_truncations: st.frame.upload_truncations,
        pipelines_pending: 0,
        gpu_time_ms,
        passes,
    })
}

/// Seam 5 read-only snapshot of one AI agent (`dump_ai`).
pub(crate) fn ai_agent_fact(
    engine_id: u32,
    world: &World,
    entity_str: &str,
) -> Result<AiAgentFact, String> {
    let e = og_probe::Names
        .resolve(world, entity_str)
        .ok_or_else(|| format!("no live entity '{entity_str}'"))?;
    let ai = crate::bind::agents::with(engine_id, |m| m.ai.clone())
        .flatten()
        .ok_or_else(|| "og.ai is not installed".to_string())?;
    let target = world
        .get::<og_ai::nav::NavAgent>(e)
        .ok()
        .filter(|n| n.seeking)
        .map(|n| n.target.to_array());
    let stuck_ticks = crate::bind::agents::with(engine_id, |m| {
        m.nav.as_ref().map_or(0, |n| n.stuck_ticks(e))
    })
    .unwrap_or(0);
    ai.agent_fact(e, target, stuck_ticks).ok_or_else(|| {
        format!("{entity_str} has not thought: it needs an og.AiAgent with a loaded behaviour")
    })
}

/// Seam 5 read-only summaries of every registered navmesh (`dump_nav`).
pub(crate) fn nav_mesh_facts(engine_id: u32) -> Result<Vec<NavMeshFact>, String> {
    let navs = crate::bind::nav::navs(engine_id)?;
    let guard = navs.lock().unwrap_or_else(|e| e.into_inner());
    Ok(guard.mesh_facts())
}

// ── Per-engine thread-local registry (strictly dev-only, outside Sim) ───────

#[derive(Default)]
struct EngineSeam5 {
    diff: EcsDiffTracker,
    events: TraceEventRing,
}

thread_local! {
    static SEAM5: RefCell<IdMap<u32, EngineSeam5>> = const { RefCell::new(IdMap::new()) };
}

/// Starts recording `engine_id`'s events and changes, from its world as it
/// is now. A host calls it for whoever may ask for them (a probe's socket, a
/// JSON-RPC call): a run nobody can ask records nothing.
pub fn watch(engine_id: u32) {
    if SEAM5.with(|cell| cell.borrow().contains_key(&engine_id)) {
        return;
    }
    let mut st = EngineSeam5::default();
    if let Ok(eng) = engine(engine_id)
        && let Ok(world) = eng.world_ref()
    {
        st.diff.record(&world);
    }
    SEAM5.with(|cell| cell.borrow_mut().insert(engine_id, st));
}

/// Called from `author::probe`'s `after_tick` hook in dev builds only.
pub(crate) fn after_tick(engine_id: u32, world: &World) {
    SEAM5.with(|cell| {
        if let Some(st) = cell.borrow_mut().get_mut(&engine_id) {
            st.events.mirror_world_events(world);
            st.diff.record(world);
        }
    });
}

/// Clears per-engine Seam 5 diagnostic rings on engine teardown.
pub(crate) fn clear_engine(engine_id: u32) {
    SEAM5.with(|cell| {
        cell.borrow_mut().remove(&engine_id);
    });
}

/// Queries the incremental `ChangeTick`-backed ECS diff for `engine_id`.
pub(crate) fn ecs_diff(engine_id: u32, world: &World, params: &EcsDiffParams) -> EcsDiffResult {
    SEAM5.with(|cell| {
        let map = cell.borrow();
        match map.get(&engine_id) {
            Some(st) => st.diff.diff(world, params),
            None => EcsDiffTracker::default().diff(world, params),
        }
    })
}

/// Queries (and optionally clears) the 4,096-entry causal event ring buffer.
pub(crate) fn trace_events(engine_id: u32, params: &TraceEventsParams) -> TraceEventsResult {
    SEAM5.with(|cell| {
        let mut map = cell.borrow_mut();
        map.entry(engine_id).or_default().events.query(params)
    })
}
