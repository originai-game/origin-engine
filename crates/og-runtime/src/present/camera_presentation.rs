//! Presentation-only camera state.
//!
//! Owns all viewport-dependent and visual-feel camera state strictly outside
//! ECS `StateScope::Sim` and `World::world_hash()`:
//! - Gameplay & UI `<Effect>` shakes (`trauma`), zoom `punch`, and `kick`
//! - `ViewportFit` aspect-dependent zoom scaling
//! - Orthographic `CameraZone` half-viewport clamping
//! - Perspective `FramingCamera` aspect-dependent eye solving
//! - Read-only `lens_status` derived during frame extraction

use crate::bind::motion::present::family::Subject;
use crate::host::codec::{Layout, RecordKind};
use crate::host::wire::{ViewportFit, record};
use glam::{Quat, Vec2, Vec3};
use og_core::hash::StableHasher;
use og_ecs::{QueryDesc, World};
use std::sync::{Arc, Mutex};

/// A camera feel op queued by `og.camera.{shake,punch,kick}`, `VfxCue::Shake`,
/// or UI `<Effect>` shakes. Strictly presentation-only (never enters ECS).
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum CameraOp {
    Shake(f32),
    Punch(f32),
    Kick(Vec3),
}

/// Checkpoint of presentation camera feel for probe snapshots / rewind.
/// Stored in `present/presentation.rs::Checkpoint`, never in `World`.
#[derive(Clone, Debug, Default)]
pub(crate) struct CameraPresentationCheckpoint {
    pending_ops: Vec<CameraOp>,
    trauma: f32,
    punch: f32,
    kick: Vec3,
}

impl CameraPresentationCheckpoint {
    pub(crate) fn hash(&self, h: &mut StableHasher) {
        h.write_u32(self.pending_ops.len() as u32);
        for op in &self.pending_ops {
            match *op {
                CameraOp::Shake(t) => {
                    h.write(&[0]);
                    h.write_u32(t.to_bits());
                }
                CameraOp::Punch(p) => {
                    h.write(&[1]);
                    h.write_u32(p.to_bits());
                }
                CameraOp::Kick(v) => {
                    h.write(&[2]);
                    for c in v.to_array() {
                        h.write_u32(c.to_bits());
                    }
                }
            }
        }
        h.write_u32(self.trauma.to_bits());
        h.write_u32(self.punch.to_bits());
        for c in self.kick.to_array() {
            h.write_u32(c.to_bits());
        }
    }
}

/// Shared handle to an engine's presentation-only camera state.
pub(crate) type SharedCameraPresentation = Arc<Mutex<CameraPresentation>>;

/// Presentation-side camera state updated on tick decay and frame extraction.
#[derive(Clone, Debug)]
pub(crate) struct CameraPresentation {
    pub pending_ops: Vec<CameraOp>,
    pub trauma: f32,
    pub punch: f32,
    pub kick: Vec3,
    prev_feel: Option<(u64, Vec3, f32, f32)>,
    curr_feel: Option<(u64, Vec3, f32, f32)>,
    pub last_aspect: f32,
    pub effective_zoom: f32,
    pub effective_position: Vec3,
    pub effective_rotation: Quat,
    pub lens_status: &'static str,
}

impl Default for CameraPresentation {
    fn default() -> Self {
        Self {
            pending_ops: Vec::new(),
            trauma: 0.0,
            punch: 0.0,
            kick: Vec3::ZERO,
            prev_feel: None,
            curr_feel: None,
            last_aspect: 16.0 / 9.0,
            effective_zoom: 1.0,
            effective_position: Vec3::ZERO,
            effective_rotation: Quat::IDENTITY,
            lens_status: "artistic",
        }
    }
}

impl CameraPresentation {
    pub(crate) fn shared() -> SharedCameraPresentation {
        Arc::new(Mutex::new(Self::default()))
    }

    pub(crate) fn push_op(&mut self, op: CameraOp) {
        self.pending_ops.push(op);
    }

    pub(crate) fn extend_ops(&mut self, ops: impl IntoIterator<Item = CameraOp>) {
        self.pending_ops.extend(ops);
    }

    /// Consumes queued ops and decays trauma, punch and kick using unscaled `dt`
    /// so hitstops still shake. Purely presentation-side; never writes ECS.
    pub(crate) fn step_tick(
        &mut self,
        dt: f32,
        trauma_decay: f32,
        punch_decay: f32,
        kick_decay: f32,
    ) {
        let ops = std::mem::take(&mut self.pending_ops);
        for op in &ops {
            match *op {
                CameraOp::Shake(t) => self.trauma = (self.trauma + t).min(1.0),
                CameraOp::Punch(p) => self.punch = (self.punch + p).clamp(-0.9, 4.0),
                CameraOp::Kick(k) => self.kick += k,
            }
        }
        // Decay begins the tick after an op so a shake shows at full strength once.
        if ops.is_empty() {
            self.trauma = (self.trauma - trauma_decay.max(0.0) * dt).max(0.0);
            self.punch *= og_core::math::exp(-punch_decay.max(0.0) * dt);
            self.kick *= og_core::math::exp(-kick_decay.max(0.0) * dt);
        }
        if self.punch.abs() < 1e-3 {
            self.punch = 0.0;
        }
        if self.kick.length_squared() < 1e-6 {
            self.kick = Vec3::ZERO;
        }
    }

    pub(crate) fn checkpoint(&self) -> CameraPresentationCheckpoint {
        CameraPresentationCheckpoint {
            pending_ops: self.pending_ops.clone(),
            trauma: self.trauma,
            punch: self.punch,
            kick: self.kick,
        }
    }

    pub(crate) fn restore(&mut self, cp: &CameraPresentationCheckpoint) {
        self.pending_ops = cp.pending_ops.clone();
        self.trauma = cp.trauma;
        self.punch = cp.punch;
        self.kick = cp.kick;
        self.prev_feel = None;
        self.curr_feel = None;
    }

    /// Applies presentation-only `ViewportFit`, `FramingCamera`, shake/punch/kick,
    /// and orthographic `CameraZone` clamping to `scene.frame.camera`.
    pub(crate) fn apply_to_frame(
        &mut self,
        world: &World,
        cam: &record::Camera,
        scene: &mut og_render::RenderScene,
        aspect: f32,
        interp_active: Option<(f32, f32, u64)>,
        subject: &dyn Fn(u64) -> Option<Subject>,
    ) {
        let aspect = if aspect.is_finite() && aspect > 0.0 {
            aspect
        } else {
            16.0 / 9.0
        };
        self.last_aspect = aspect;
        self.lens_status = crate::present::lens::status(cam, aspect);

        // Aspect-dependent FramingCamera eye pose (pure read-only from World).
        if !cam.orthographic
            && let Some((eye, rot)) = framing_view(world, cam, aspect, subject)
        {
            scene.frame.camera.position = eye;
            scene.frame.camera.target = eye + og_core::facing::camera_forward(rot);
            scene.frame.camera.up = og_core::facing::up(rot);
            self.effective_rotation = rot;
        } else {
            self.effective_rotation = cam.quaternion;
        }

        // Declarative ViewportFit zoom scaling (never mutates ECS Camera.zoom).
        let base_zoom = cam.zoom.max(0.01);
        let fit_zoom = viewport_fit_zoom(cam, aspect);
        self.effective_zoom = fit_zoom;
        let fit_scale = fit_zoom / base_zoom;
        if (fit_scale - 1.0).abs() > 1e-5 {
            scale_projection(&mut scene.frame.camera.projection, fit_scale);
        }

        // Track previous/current tick feel values for high-refresh interpolation.
        let tick = scene.frame.tick;
        let curr = (tick, self.kick, self.punch, cam.zone_scroll);
        match self.curr_feel {
            Some(c) if c.0 == tick => {
                self.curr_feel = Some(curr);
            }
            Some(c) if c.0 + 1 == tick => {
                self.prev_feel = Some(c);
                self.curr_feel = Some(curr);
            }
            _ => {
                self.prev_feel = None;
                self.curr_feel = Some(curr);
            }
        }
        let (kick, punch, zone_scroll) = match (interp_active, self.prev_feel) {
            (Some((alpha, _, started)), Some(p)) if started + 1 == tick && p.0 + 1 == tick => (
                p.1.lerp(self.kick, alpha),
                p.2 + (self.punch - p.2) * alpha,
                p.3 + (cam.zone_scroll - p.3) * alpha,
            ),
            _ => (self.kick, self.punch, cam.zone_scroll),
        };

        if self.trauma > 0.0 {
            scene.frame.shake = og_render::CameraShake::trauma_at(
                self.trauma,
                scene.frame.render_time_s(),
                0,
                cam.shake_offset,
                cam.shake_roll,
                cam.shake_frequency,
            );
        }
        if punch != 0.0 {
            let k = (1.0 + punch).max(0.1);
            scale_projection(&mut scene.frame.camera.projection, k);
        }

        let mut shift = kick;
        // Orthographic CameraZone half-viewport clamping (presentation-only).
        if let og_render::Projection::Orthographic { height } = scene.frame.camera.projection
            && cam.zone_active
        {
            let half = Vec2::new(height * 0.5 * aspect, height * 0.5);
            let c = scene.frame.camera.position.truncate() + shift.truncate();
            shift += (zone_centre(cam, c, half, zone_scroll) - c).extend(0.0);
        }
        if shift != Vec3::ZERO {
            scene.frame.camera.position += shift;
            scene.frame.camera.target += shift;
        }
        self.effective_position = scene.frame.camera.position;
    }
}

/// Where an orthographic og.CameraZone keeps the centre `c` of a view
/// `half` wide and high: inside the zone (at its middle on an axis the view
/// is wider than it), eased from inside the zone it scrolls from while
/// `scroll` is below 1. The frame's camera and og.camera's projections
/// (`worldToScreen`, the UI's world anchors) both keep to it.
pub(crate) fn zone_centre(cam: &record::Camera, c: Vec2, half: Vec2, scroll: f32) -> Vec2 {
    let clamp_axis = |v: f32, a: f32, b: f32, hf: f32| {
        if b - a <= 2.0 * hf {
            (a + b) * 0.5
        } else {
            v.clamp(a + hf, b - hf)
        }
    };
    let inside = |lo: Vec2, hi: Vec2| {
        Vec2::new(
            clamp_axis(c.x, lo.x, hi.x, half.x),
            clamp_axis(c.y, lo.y, hi.y, half.y),
        )
    };
    let finite = |v: Vec2| Vec2::select(v.is_finite_mask(), v, Vec2::ZERO);
    let n = inside(finite(cam.zone_min), finite(cam.zone_max));
    let k = scroll.clamp(0.0, 1.0);
    if k < 1.0 && cam.zone_from_active {
        let from = inside(finite(cam.zone_from_min), finite(cam.zone_from_max));
        let e = k * k * (3.0 - 2.0 * k);
        return from + (n - from) * e;
    }
    n
}

/// Scales a camera projection's zoom factor by `k` (>1 zooms in, <1 zooms out).
#[allow(clippy::disallowed_methods)]
fn scale_projection(projection: &mut og_render::Projection, k: f32) {
    let k = k.max(0.01);
    *projection = match *projection {
        og_render::Projection::Orthographic { height } => {
            og_render::Projection::Orthographic { height: height / k }
        }
        og_render::Projection::Perspective { fov_y_degrees } => {
            let half = (fov_y_degrees.to_radians() / 2.0).tan() / k;
            og_render::Projection::Perspective {
                fov_y_degrees: (2.0 * half.atan()).to_degrees(),
            }
        }
        og_render::Projection::PerspectiveShifted {
            fov_y_degrees,
            shift,
        } => {
            let half = (fov_y_degrees.to_radians() / 2.0).tan() / k;
            og_render::Projection::PerspectiveShifted {
                fov_y_degrees: (2.0 * half.atan()).to_degrees(),
                shift,
            }
        }
    };
}

/// Computes the presentation-only effective zoom for `Camera.viewport_fit`.
#[allow(clippy::disallowed_methods)]
pub(crate) fn viewport_fit_zoom(cam: &record::Camera, aspect: f32) -> f32 {
    const MAX_PERSP_VFOV_RAD: f32 = 75.0 * std::f32::consts::PI / 360.0;
    const MIN_PERSP_ZOOM: f32 = 0.72;
    const REF_ASPECT: f32 = 4.0 / 3.0;
    let base = cam.zoom.max(0.01);
    let ratio = aspect / REF_ASPECT;
    match cam.viewport_fit {
        ViewportFit::None => base,
        ViewportFit::Keep4By3 => {
            if cam.orthographic {
                base * ratio.min(1.0)
            } else if ratio >= 1.0 {
                base
            } else {
                let half_fov = cam.fov.clamp(10.0, 120.0).to_radians() * 0.5;
                let fov_floor = half_fov.tan() / MAX_PERSP_VFOV_RAD.tan();
                let min_zoom = fov_floor.clamp(MIN_PERSP_ZOOM, 1.0);
                base * ratio.clamp(min_zoom, 1.0)
            }
        }
        ViewportFit::ExpandWidth => {
            if ratio < 1.0 {
                base * ratio
            } else {
                base
            }
        }
        ViewportFit::ExpandHeight => {
            if ratio > 1.0 {
                base / ratio
            } else {
                base
            }
        }
    }
}

pub(crate) fn shot_blend(world: &World) -> (Option<record::CameraBrain>, f32) {
    let brain = (|| -> Option<record::CameraBrain> {
        let id = world.id_by_name("og.CameraBrain").ok()?;
        let layout = Layout::from_schema(world.schema(id).ok()?, RecordKind::Resource);
        layout.read(&world.resource_bytes(id).ok()?).ok()
    })()
    .filter(|b| b.enabled);
    let weight = brain.as_ref().map_or(1.0, |b| {
        let t = b.blend.clamp(0.0, 1.0);
        og_tween::Ease::from_text(&b.blend_curve).map_or(t, |e| e.apply(t))
    });
    (brain, weight)
}

/// Substitute aspect-dependent views at the endpoints, never over the
/// already blended camera (which includes the unused framing rig's pose).
fn framing_view(
    world: &World,
    cam: &record::Camera,
    aspect: f32,
    subject: &dyn Fn(u64) -> Option<Subject>,
) -> Option<(Vec3, Quat)> {
    let fid = world.id_by_name("og.FramingCamera").ok()?;
    let tid = world.id_by_name("og.Transform").ok()?;
    let fl = Layout::from_schema(world.schema(fid).ok()?, RecordKind::Component);
    let tl = Layout::from_schema(world.schema(tid).ok()?, RecordKind::Component);
    let q = QueryDesc {
        read: vec!["og.FramingCamera".into(), "og.Transform".into()],
        ..QueryDesc::default()
    };
    let (brain, weight) = shot_blend(world);
    let (mut from, mut live) = (None, None);
    for a in world.query(&q).ok()? {
        for &e in a.entities() {
            let Some(f) = world
                .get_bytes(e, fid)
                .ok()
                .and_then(|b| fl.read::<record::FramingCamera>(&b).ok())
            else {
                continue;
            };
            let solved = || {
                let tr: record::Transform = tl.read(&world.get_bytes(e, tid).ok()?).ok()?;
                solve_framing(&f, &tr, cam, aspect, subject(e.to_bits()))
            };
            if f.vcam == 0 {
                return solved();
            }
            let Some(b) = &brain else { continue };
            if f.vcam == b.live && live.is_none() {
                live = solved();
            } else if b.from != 0 && f.vcam == b.from && from.is_none() {
                from = solved();
            }
        }
    }
    if from.is_none() && live.is_none() {
        return None;
    }
    let brain = brain?;
    if brain.blend >= 1.0 {
        return live;
    }
    let resolved = |bits| {
        if bits == 0 {
            return Some((brain.from_position, brain.from_quaternion));
        }
        let id = world.id_by_name("og.VirtualCamera").ok()?;
        let layout = Layout::from_schema(world.schema(id).ok()?, RecordKind::Component);
        let shot: record::VirtualCamera = layout
            .read(&world.get_bytes(og_ecs::Entity::from_bits(bits), id).ok()?)
            .ok()?;
        Some((shot.resolved_position, shot.resolved_quaternion))
    };
    let (p, r) = from.or_else(|| resolved(brain.from))?;
    let (q, s) = live.or_else(|| resolved(brain.live))?;
    let w = weight.clamp(0.0, 1.0);
    Some((p.lerp(q, w), og_core::math::quat_slerp(r, s, w).normalize()))
}

/// One og.FramingCamera's eye and rotation for `aspect`, or `None` for one
/// that frames nothing. A motion family agent (`subject`) is framed where
/// it is drawn: its body's box, turned to its heading, fits the beat's
/// screen height both up the frame and across it.
#[allow(clippy::disallowed_methods)]
fn solve_framing(
    f: &record::FramingCamera,
    tr: &record::Transform,
    cam: &record::Camera,
    aspect: f32,
    subject: Option<Subject>,
) -> Option<(Vec3, Quat)> {
    const BEAT: usize = 6;
    const DEG: f32 = std::f32::consts::PI / 180.0;

    let area = f.area.x > 0.0 && f.area.y > 0.0;
    if !(area || f.height > 0.0 || subject.is_some()) || f.beats.len() < BEAT {
        return None;
    }
    for k in (1..f.beats.len()).step_by(BEAT) {
        if !f.beats[k].is_finite() || f.beats[k] <= 0.0 {
            return None;
        }
    }
    let b = eval_beats(&f.beats, f.time);
    let (sy, cy) = (b.yaw.sin(), b.yaw.cos());
    let (sp, cp) = (b.pitch.sin(), b.pitch.cos());
    let forward = Vec3::new(sy * cp, sp, cy * cp);
    let side = Vec3::new(-cy, 0.0, sy);
    let up = side.cross(forward);
    let ty = (cam.fov * DEG * 0.5).tan();
    let tx = ty * aspect;
    let nx = 2.0 * b.x - 1.0;
    let ny = 1.0 - 2.0 * b.y;
    let c = tr.position + f.centre;
    let eye = if let (Some(sb), false) = (subject, area) {
        let turn = Quat::from_rotation_y(sb.heading);
        let c = sb.root + turn * sb.offset;
        let axes = [
            turn * Vec3::X * sb.half.x,
            Vec3::Y * sb.half.y,
            turn * Vec3::Z * sb.half.z,
        ];
        let reach = |dir: Vec3| axes.iter().map(|a| a.dot(dir).abs()).sum::<f32>();
        // To the box's centre: what fits its face nearest the eye, plus its depth.
        let d = (reach(up) / (ty * b.h)).max(reach(side) / (tx * b.h)) + reach(forward);
        let ray = forward + side * (nx * tx) + up * (ny * ty);
        c - ray * d
    } else if area {
        frame_area(
            c, f.area.x, f.area.y, sy, cy, forward, side, up, tx, ty, b.h, nx, ny,
        )
    } else {
        let d = f.height / (2.0 * ty * b.h);
        let ray = forward + side * (nx * tx) + up * (ny * ty);
        c - ray * d
    };
    let rot = og_core::facing::camera_look(eye, eye + forward, og_core::facing::UP);
    Some((eye, rot))
}

struct FramingBeat {
    h: f32,
    x: f32,
    y: f32,
    yaw: f32,
    pitch: f32,
}

fn eval_beats(beats: &[f32], s: f32) -> FramingBeat {
    const BEAT: usize = 6;
    const DEG: f32 = std::f32::consts::PI / 180.0;
    let n = beats.len() / BEAT;
    let mut i = 0usize;
    while i + 2 < n && s >= beats[(i + 1) * BEAT] {
        i += 1;
    }
    let a = i * BEAT;
    let b = (i + 1).min(n - 1) * BEAT;
    let span = beats[b] - beats[a];
    let u = if b == a || !span.is_finite() || span <= 0.0 {
        if s >= beats[b] { 1.0 } else { 0.0 }
    } else {
        ((s - beats[a]) / span).clamp(0.0, 1.0)
    };
    let e = u * u * (3.0 - 2.0 * u);
    let mix = |k: usize| beats[a + k] + (beats[b + k] - beats[a + k]) * e;
    let inv = 1.0 / beats[a + 1] + (1.0 / beats[b + 1] - 1.0 / beats[a + 1]) * e;
    FramingBeat {
        h: 1.0 / inv,
        x: mix(2),
        y: mix(3),
        yaw: mix(4) * DEG,
        pitch: mix(5) * DEG,
    }
}

#[allow(clippy::too_many_arguments)]
fn frame_area(
    c: Vec3,
    width: f32,
    depth: f32,
    sy: f32,
    cy: f32,
    forward: Vec3,
    side: Vec3,
    up: Vec3,
    tx: f32,
    ty: f32,
    h: f32,
    nx: f32,
    ny: f32,
) -> Vec3 {
    let corners = [(-1.0f32, -1.0f32), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)];
    let mut k = [0.0f32; 4];
    let mut m = [0.0f32; 4];
    let mut z = [0.0f32; 4];
    for (idx, (i, j)) in corners.into_iter().enumerate() {
        let v = Vec3::new(
            (-cy * i * width + sy * j * depth) * 0.5,
            0.0,
            (sy * i * width + cy * j * depth) * 0.5,
        );
        k[idx] = v.dot(side);
        m[idx] = v.dot(up);
        z[idx] = v.dot(forward);
    }
    let near = z.iter().map(|&v| -v).fold(f32::NEG_INFINITY, f32::max) + 1e-3 * (width + depth);
    let mut shift_x = 0.0f32;
    let mut shift_y = 0.0f32;
    let mut fill = |l: f32| -> f32 {
        let mean = l + (z[0] + z[1] + z[2] + z[3]) * 0.25;
        let mut w = 0.0f32;
        let mut t = 0.0f32;
        for _ in 0..16 {
            let (mut x0, mut x1) = (f32::INFINITY, f32::NEG_INFINITY);
            let (mut y0, mut y1) = (f32::INFINITY, f32::NEG_INFINITY);
            for q in 0..4 {
                let d = l + z[q];
                let x = (k[q] - shift_x) / (d * tx);
                let y = (m[q] - shift_y) / (d * ty);
                x0 = x0.min(x);
                x1 = x1.max(x);
                y0 = y0.min(y);
                y1 = y1.max(y);
            }
            w = (x1 - x0) * 0.5;
            t = (y1 - y0) * 0.5;
            shift_x += ((x0 + x1) * 0.5 - nx) * mean * tx;
            shift_y += ((y0 + y1) * 0.5 - ny) * mean * ty;
        }
        w.max(t)
    };
    let mut lo = near;
    let mut hi = near + (width + depth) / ty.min(tx);
    for _ in 0..40 {
        if fill(hi) <= h {
            break;
        }
        hi = near + (hi - near) * 2.0;
    }
    for _ in 0..48 {
        let mid = (lo + hi) * 0.5;
        if fill(mid) > h {
            lo = mid;
        } else {
            hi = mid;
        }
    }
    fill(hi);
    c - forward * hi + side * shift_x + up * shift_y
}
