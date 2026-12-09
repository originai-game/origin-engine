//! `og_probe::Seam5Facts` implementation wired into `og-runtime`.
//!
//! Bridges all read-only Seam 5 fact RPCs (`project`, `unproject`, `raycast`,
//! `overlap`, `clearance`, `diff`, `trace_events`, `ui_facts`, `frame_telemetry`,
//! `world_semantics`) to the Track 3B runtime providers without introducing any
//! crate-layer cycle.

use super::{WorldSemanticsProvider, ecs_diff, frame_telemetry, trace_events, ui_facts};
use crate::author::physics_probe::{clearance, overlap_probe, raycast_probe};
use crate::engine::engine;
use crate::present::extract::extract;
use crate::ui_frame::UiFactsParams as RtUiFactsParams;
use glam::{Mat4, Vec3, Vec4};
use og_bundle::format::{WorldSemanticsNear, WorldSemanticsParams as RtWorldSemanticsParams};
use og_ecs::World;
use og_probe::Seam5Facts;
use og_probe::protocol::{
    ClearanceParams, ClearanceResult, EcsDiffParams, EcsDiffResult, FrameTelemetry,
    FrameTelemetryParams, OverlapParams, ProjectParams, ProjectedPoint, RaycastHit, RaycastParams,
    TraceEventsParams, TraceEventsResult, UiFactsParams, UnprojectParams, UnprojectResult,
    WorldSemanticsParams,
};
use serde_json::Value;

/// Runtime implementation of [`og_probe::Seam5Facts`].
#[derive(Clone, Copy, Debug)]
pub(crate) struct RuntimeSeam5Facts {
    pub engine: u32,
}

impl RuntimeSeam5Facts {
    fn camera_matrices(&self, world: &World) -> Result<(Mat4, Mat4, Vec3, (f32, f32)), String> {
        let eng = engine(self.engine)?;
        let mut rs = eng
            .render
            .try_borrow_mut()
            .map_err(|_| "render state is busy".to_string())?;
        extract(world, &mut rs);
        let cam = rs.scene.frame.camera;
        let origin_shift = rs.scene.frame.origin - rs.zero;
        let (w, h) = rs
            .backend
            .as_ref()
            .map(|b| b.size())
            .filter(|&(w, h)| w > 0 && h > 0)
            .unwrap_or((1280, 720));
        let vp = (w as f32, h as f32);
        let view = glam::camera::rh::view::look_at_mat4(cam.position, cam.target, cam.up);
        let aspect = (vp.0 / vp.1.max(1.0)).max(1e-6);
        let proj = cam.projection.matrix(aspect, cam.near, cam.far);
        Ok((view, proj, origin_shift, vp))
    }
}

impl Seam5Facts for RuntimeSeam5Facts {
    fn project(
        &self,
        world: &World,
        params: &ProjectParams,
    ) -> Result<Vec<ProjectedPoint>, String> {
        let (view, proj, origin_shift, vp) = self.camera_matrices(world)?;
        let mut out = Vec::with_capacity(params.points.len());
        for &p in &params.points {
            let local = Vec3::from_array(p) - origin_shift;
            let cam_space = view.transform_point3(local);
            let clip = proj * Vec4::new(cam_space.x, cam_space.y, cam_space.z, 1.0);
            let behind = clip.w <= 1e-6;
            let ndc = if behind {
                let w = clip.w.abs().max(1e-6);
                [clip.x / w, clip.y / w, clip.z / w]
            } else {
                [clip.x / clip.w, clip.y / clip.w, clip.z / clip.w]
            };
            let screen_px = [(ndc[0] * 0.5 + 0.5) * vp.0, (0.5 - ndc[1] * 0.5) * vp.1];
            let mut clip_flags = Vec::new();
            if behind {
                clip_flags.push("behind".to_string());
            }
            if ndc[0] < -1.0 {
                clip_flags.push("left".to_string());
            }
            if ndc[0] > 1.0 {
                clip_flags.push("right".to_string());
            }
            if ndc[1] > 1.0 {
                clip_flags.push("top".to_string());
            }
            if ndc[1] < -1.0 {
                clip_flags.push("bottom".to_string());
            }
            if !behind && (ndc[2] < 0.0 || ndc[2] > 1.0) {
                clip_flags.push("far".to_string());
            }
            let in_frustum = clip_flags.is_empty();
            out.push(ProjectedPoint {
                world: p,
                ndc,
                screen_px,
                camera_space: cam_space.to_array(),
                in_frustum,
                clip_flags,
            });
        }
        Ok(out)
    }

    fn unproject(
        &self,
        world: &World,
        params: &UnprojectParams,
    ) -> Result<UnprojectResult, String> {
        let (view, proj, origin_shift, vp) = self.camera_matrices(world)?;
        let inv_vp = (proj * view).inverse();
        let ndc_x = (params.screen_px[0] / vp.0.max(1.0)) * 2.0 - 1.0;
        let ndc_y = 1.0 - (params.screen_px[1] / vp.1.max(1.0)) * 2.0;

        let near_clip = inv_vp * Vec4::new(ndc_x, ndc_y, 0.0, 1.0);
        let far_clip = inv_vp * Vec4::new(ndc_x, ndc_y, 1.0, 1.0);
        if near_clip.w.abs() <= 1e-6 || far_clip.w.abs() <= 1e-6 {
            return Err("degenerate camera matrix during unproject".into());
        }
        let near_p = near_clip.truncate() / near_clip.w + origin_shift;
        let far_p = far_clip.truncate() / far_clip.w + origin_shift;
        // Standard or Reverse-Z: ensure ray points away from the near plane along camera forward.
        let cam_pos = view.inverse().transform_point3(Vec3::ZERO) + origin_shift;
        let (origin, target) =
            if near_p.distance_squared(cam_pos) <= far_p.distance_squared(cam_pos) {
                (near_p, far_p)
            } else {
                (far_p, near_p)
            };
        let dir = (target - origin)
            .try_normalize()
            .ok_or_else(|| "degenerate unproject ray direction".to_string())?;
        Ok(UnprojectResult {
            origin: origin.to_array(),
            dir: dir.to_array(),
        })
    }

    fn raycast(&self, world: &World, params: &RaycastParams) -> Result<Vec<RaycastHit>, String> {
        raycast_probe(self.engine, world, params)
    }

    fn overlap(&self, world: &World, params: &OverlapParams) -> Result<Vec<String>, String> {
        overlap_probe(self.engine, world, params)
    }

    fn clearance(
        &self,
        world: &World,
        params: &ClearanceParams,
    ) -> Result<ClearanceResult, String> {
        clearance(self.engine, world, params)
    }

    fn diff(&self, world: &World, params: &EcsDiffParams) -> Result<EcsDiffResult, String> {
        Ok(ecs_diff(self.engine, world, params))
    }

    fn trace_events(
        &self,
        _world: &World,
        params: &TraceEventsParams,
    ) -> Result<TraceEventsResult, String> {
        Ok(trace_events(self.engine, params))
    }

    fn ui_facts(&self, world: &World, params: &UiFactsParams) -> Result<Value, String> {
        let rt = RtUiFactsParams {
            include_elements: params.include_elements.unwrap_or(true),
            include_text_lines: params.include_text_lines.unwrap_or(true),
            include_motion: params.include_motion.unwrap_or(false),
        };
        // The probe holds the world: the facts read it as lent.
        let eng = crate::engine::engine(self.engine)?;
        let facts = eng.with_world_ref(world, || ui_facts(self.engine, &rt))?;
        serde_json::to_value(facts).map_err(|e| e.to_string())
    }

    fn frame_telemetry(
        &self,
        world: &World,
        params: &FrameTelemetryParams,
    ) -> Result<FrameTelemetry, String> {
        frame_telemetry(self.engine, world, params)
    }

    fn world_semantics(
        &self,
        _world: &World,
        params: &WorldSemanticsParams,
    ) -> Result<Value, String> {
        let rt = RtWorldSemanticsParams {
            kind: params.kind.clone(),
            near: params.near.as_ref().map(|n| WorldSemanticsNear {
                center: n.point,
                radius: n.radius,
            }),
            limit: params.limit,
        };
        let facts = WorldSemanticsProvider {
            engine: self.engine,
        }
        .query(params.terrain_id.as_deref(), &rt)?;
        serde_json::to_value(facts).map_err(|e| e.to_string())
    }
}
