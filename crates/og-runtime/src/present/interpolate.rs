//! Render interpolation between ticks (docs/design.md §2.4: "render
//! interpolates between the last two ticks"; IDL RenderSettings.interpolate).
//!
//! A display frame (`og_engine_frame`) whose accumulator holds part of a
//! tick draws the world between the last two ticks, by alpha = the
//! accumulator over the tick's length (0 the tick before the last, 1 the
//! last): every world matrix extraction asks the frame's hierarchy for
//! (models and skinned models' roots, meshes, lights, sprites, particle
//! emitters, decals, secondary cameras, everything placed on an entity)
//! and og.Camera's position and rotation. The tick before's transforms are
//! the raycast record's hierarchy, which `crate::present::geometry::before_tick`
//! reads as every tick starts; og.Camera's pose is read here then
//! ([`before_tick`]).
//!
//! Presentation only: nothing here writes the world, and the blend is set
//! only while `engine::tick`'s render extracts a display frame
//! ([`InterpState::alpha`]), so the probe's screenshots and captures,
//! `describe` and `pick` extract the tick. A frame on a tick boundary (the
//! accumulator empty before and after it: a host stepping whole ticks, as
//! og run, og render and og test do) has no alpha and draws the tick, so
//! reference frames are the ticks'.

use crate::present::extract::{Blend, Hierarchy, RenderState, read_resource, read_rows};
use glam::{Mat4, Quat, Vec3};
use og_core::IdMap;
use og_ecs::World;

/// RenderSettings.snapDistance's default.
const SNAP_DISTANCE: f32 = 10.0;

/// The renderer's interpolation state (in `RenderState`, never the world).
#[derive(Default)]
pub(crate) struct InterpState {
    /// The display frame being extracted: its alpha, `None` for the tick
    /// (every other extraction, and a frame on a tick boundary).
    pub alpha: Option<f32>,
    /// og.Camera's position and rotation as the last tick started, with
    /// that tick.
    camera: Option<(u64, Vec3, Quat)>,
    /// The same tick's complete optical view and world origin. Captures
    /// reproject from this fixed sample, never an intervening display draw.
    tick_view: Option<(u64, og_render::Camera, glam::DVec3)>,
    /// og.render.snap: entity bits → the tick it was asked at.
    snaps: IdMap<u64, u64>,
    /// og.render.snapCamera's tick.
    camera_snap: Option<u64>,
    /// The blend of the frame being extracted: alpha, the squared snap
    /// distance and the tick the blend starts from.
    pub(crate) active: Option<(f32, f32, u64)>,
    /// The alpha the last display frame was drawn at, `None` at its tick
    /// (dump_render's `interpolation`).
    pub drawn: Option<f32>,
    /// The world was replaced since the last tick started (a restore, a
    /// reload): until the next tick, nothing to blend from.
    stale: bool,
    /// og-anim's output as the last tick started, by entity bits: each
    /// skeleton's joint palette and blendshape weights.
    poses: IdMap<u64, Pose>,
    /// Previous-tick ragdoll bone world poses, by entity bits, for smooth
    /// display-frame interpolation.
    ragdolls: IdMap<u64, Vec<(Vec3, Quat)>>,
    /// Set while `engine::tick`'s render extracts a display frame (with
    /// or without an alpha): what per-object motion blur moves from.
    pub display: bool,
}

/// A skeleton's pose as a tick left it.
#[derive(Clone, Default)]
struct Pose {
    palette: Vec<Mat4>,
    nodes: Vec<Mat4>,
    weights: Vec<f32>,
}

/// Collects og-anim's outputs into `new`, reusing `old`'s allocations.
struct Poses<'a> {
    old: &'a mut IdMap<u64, Pose>,
    new: &'a mut IdMap<u64, Pose>,
}

impl og_anim::PaletteSink for Poses<'_> {
    fn joint_palette(&mut self, entity: og_ecs::Entity, _skin: u32, joints: &[Mat4]) {
        let bits = entity.to_bits();
        let mut p = self.old.remove(&bits).unwrap_or_default();
        p.palette.clear();
        p.palette.extend_from_slice(joints);
        p.weights.clear();
        self.new.insert(bits, p);
    }

    fn node_pose(&mut self, entity: og_ecs::Entity, nodes: &[Mat4]) {
        if let Some(p) = self.new.get_mut(&entity.to_bits()) {
            p.nodes.clear();
            p.nodes.extend_from_slice(nodes);
        }
    }

    fn morph_weights(
        &mut self,
        entity: og_ecs::Entity,
        _mesh: u32,
        weights: &[f32; og_anim::BLENDSHAPES],
    ) {
        if let Some(p) = self.new.get_mut(&entity.to_bits()) {
            p.weights.clear();
            p.weights.extend_from_slice(weights);
        }
    }
}

impl InterpState {
    pub(crate) fn tick_view(&self, tick: u64) -> Option<(og_render::Camera, glam::DVec3)> {
        self.tick_view
            .filter(|(t, _, _)| !self.stale && Some(*t) == tick.checked_sub(1))
            .map(|(_, camera, zero)| (camera, zero))
    }

    /// Explicit snaps also suppress motion at tick boundaries and in captures,
    /// where no interpolation blend is active.
    pub(crate) fn snapped(&self, entity: u64, tick: u64) -> bool {
        self.snaps
            .get(&entity)
            .is_some_and(|t| *t >= tick.saturating_sub(1))
    }

    pub(crate) fn camera_snapped(&self, tick: u64) -> bool {
        self.camera_snap
            .is_some_and(|t| t >= tick.saturating_sub(1))
    }

    /// og.render.snap of `entity` (bits) at `tick`.
    pub(crate) fn snap(&mut self, entity: u64, tick: u64) {
        self.snaps.insert(entity, tick);
    }

    /// og.render.snapCamera at `tick`.
    pub(crate) fn snap_camera(&mut self, tick: u64) {
        self.camera_snap = Some(tick);
    }

    /// The world was restored or reloaded: frames draw the tick until the
    /// next tick starts from it.
    pub(crate) fn forget(&mut self) {
        self.stale = true;
    }

    pub(crate) fn snap_sq(&self) -> f32 {
        self.active.map_or(f32::INFINITY, |(_, snap_sq, _)| snap_sq)
    }

    pub(crate) fn ragdoll_prev(&self, entity: u64) -> Option<&[(Vec3, Quat)]> {
        self.ragdolls.get(&entity).map(Vec::as_slice)
    }

    /// What a display frame after the snapshot's tick blends with, for a
    /// presentation checkpoint (the transforms are the raycast record's,
    /// kept beside it).
    pub(crate) fn checkpoint(&self) -> InterpCheckpoint {
        InterpCheckpoint {
            camera: self.camera,
            tick_view: self.tick_view,
            snaps: self.snaps.clone(),
            camera_snap: self.camera_snap,
            stale: self.stale,
            poses: self.poses.clone(),
            ragdolls: self.ragdolls.clone(),
        }
    }

    pub(crate) fn restore(&mut self, c: &InterpCheckpoint) {
        self.camera = c.camera;
        self.tick_view = c.tick_view;
        self.snaps = c.snaps.clone();
        self.camera_snap = c.camera_snap;
        self.stale = c.stale;
        self.poses = c.poses.clone();
        self.ragdolls = c.ragdolls.clone();
        self.active = None;
        self.drawn = None;
    }
}

/// [`InterpState::checkpoint`].
#[derive(Clone, Default)]
pub(crate) struct InterpCheckpoint {
    camera: Option<(u64, Vec3, Quat)>,
    tick_view: Option<(u64, og_render::Camera, glam::DVec3)>,
    snaps: IdMap<u64, u64>,
    camera_snap: Option<u64>,
    stale: bool,
    poses: IdMap<u64, Pose>,
    ragdolls: IdMap<u64, Vec<(Vec3, Quat)>>,
}

/// og.Camera's position and unit rotation.
pub(crate) fn camera_pose(c: &crate::host::wire::record::Camera) -> (Vec3, Quat) {
    (c.position, c.quaternion.normalize())
}

/// The probe's tick start: og.Camera's pose, and the snaps of earlier
/// ticks dropped.
pub(crate) fn before_tick(rs: &mut RenderState, world: &World) {
    let tick = world.time().tick;
    let camera = read_resource::<crate::host::wire::record::Camera>(world, rs.camera.as_ref());
    let size = rs.backend.as_ref().map_or((1, 1), |b| b.size());
    let zero = crate::world::origin::zero(world, rs.draw.origin.as_ref());
    let s = &mut rs.interp;
    s.camera = camera.as_ref().map(|c| {
        let (p, q) = camera_pose(c);
        (tick, p, q)
    });
    s.tick_view = camera.as_ref().map(|c| {
        (
            tick,
            super::lens::view(c, size.0 as f32 / size.1.max(1) as f32),
            zero,
        )
    });
    s.snaps.retain(|_, t| *t >= tick);
    s.camera_snap = s.camera_snap.filter(|t| *t >= tick);
    s.stale = false;
    let mut old = std::mem::take(&mut s.poses);
    if let Some(anim) = rs.fx.anim.as_ref() {
        anim.write_outputs(&mut Poses {
            old: &mut old,
            new: &mut rs.interp.poses,
        });
    }
    rs.interp.ragdolls.clear();
    if let Some(physics) = rs.draw.atmo.physics.as_ref() {
        for &e in rs.atmo.rigs.keys() {
            if let Some(pose) = physics.ragdoll_pose(og_ecs::Entity::from_bits(e)) {
                rs.interp.ragdolls.insert(e, pose);
            }
        }
    }
}

/// The joint palette and blendshape weights a skinned model is drawn with
/// (og-anim's `palette` and `weights` of the last tick): per joint blended
/// with the tick before's at `alpha` (translation and scale lerped, rotation
/// slerped, weights lerped) when the entity is blended
/// ([`Hierarchy::blend_alpha`]) and its skeleton had the same joints then.
/// Presentation only: og-anim's output, root motion and everything the
/// simulation reads stay at the tick.
pub(crate) fn pose(
    s: &InterpState,
    entity: u64,
    alpha: Option<f32>,
    output: &mut og_anim::AnimOutput,
    skeleton: Option<&og_anim::SkeletonAsset>,
) -> Vec<Mat4> {
    let palette = &output.palette;
    // A loaded rig can exist before its first animation tick. The
    // hierarchy's socket frame is the rest pose then, so skinning must
    // blend from that same pose, not jump straight to the first output.
    let rest = if alpha.is_some() && !s.poses.contains_key(&entity) {
        skeleton.map(|skeleton| {
            let nodes = skeleton.model_matrices(&skeleton.rest_pose());
            let mut palette = Vec::new();
            skeleton.palette_from_model(output.skin, &nodes, &mut palette);
            Pose {
                palette,
                nodes,
                weights: output.weights.to_vec(),
            }
        })
    } else {
        None
    };
    let prev = alpha.zip(s.poses.get(&entity).or(rest.as_ref()));
    let Some((a, p)) = prev.filter(|(_, p)| p.palette.len() == palette.len()) else {
        return palette.to_vec();
    };
    for (w, &w0) in output.weights.iter_mut().zip(&p.weights) {
        *w = w0 + (*w - w0) * a;
    }
    if let Some(skeleton) = skeleton.filter(|_| p.nodes.len() == output.nodes.len()) {
        // Pose before inverse bind, just as sockets do. Interpolating
        // palette matrices instead moves an off-origin bind frame along
        // a different arc from an attached object on that same bone.
        let nodes: Vec<_> = p
            .nodes
            .iter()
            .zip(&output.nodes)
            .map(|(&a0, &a1)| crate::present::extract::blend(a0, a1, a, f32::INFINITY))
            .collect();
        let mut palette = Vec::new();
        skeleton.palette_from_model(output.skin, &nodes, &mut palette);
        output.nodes = nodes;
        return palette;
    }
    p.palette
        .iter()
        .zip(palette)
        .map(|(&m0, &m1)| crate::present::extract::blend(m0, m1, a, f32::INFINITY))
        .collect()
}

/// Starts the frame's blend on `h` (the tick's hierarchy, just read) when
/// the frame is a display frame between ticks, RenderSettings.interpolate
/// is on and the last tick started from the transforms the raycast record
/// read: anything else (no tick yet, a restore or a reload since,
/// [`InterpState::forget`]) draws the tick.
pub(crate) fn begin(
    world: &World,
    rs: &mut RenderState,
    settings: Option<&crate::host::wire::record::RenderSettings>,
    h: &mut Hierarchy,
) {
    rs.interp.drawn = None;
    rs.interp.active = None;
    let Some(alpha) = rs.interp.alpha.filter(|_| !rs.interp.stale) else {
        return;
    };
    if !settings.is_none_or(|s| s.interpolate) {
        return;
    }
    let Some(started) = world.time().tick.checked_sub(1) else {
        return;
    };
    if rs.geo.record_tick() != Some(started) {
        return;
    }
    let snap = settings.map_or(SNAP_DISTANCE, |s| s.snap_distance);
    let snap_sq = if snap > 0.0 {
        snap * snap
    } else {
        f32::INFINITY
    };
    let mut snapped = IdMap::new();
    for (&e, &t) in rs.interp.snaps.iter() {
        if t >= started {
            snapped.insert(e, ());
        }
    }
    let mut held = snapped.clone();
    if let Some(layout) = &rs.draw.interpolation {
        for (e, v) in read_rows::<crate::host::wire::record::Interpolation>(world, Some(layout)) {
            if v.off {
                held.insert(e, ());
            }
        }
    }
    h.set_blend(Blend {
        prev: rs.geo.take_hierarchy(),
        alpha,
        snap_sq,
        held,
        snapped,
        drawn_cache: IdMap::new(),
    });
    rs.interp.active = Some((alpha, snap_sq, started));
    rs.interp.drawn = Some(alpha);
}

/// Ends [`begin`]: the raycast record's hierarchy back.
pub(crate) fn end(rs: &mut RenderState, h: &mut Hierarchy) {
    if let Some(prev) = h.take_blend() {
        rs.geo.put_hierarchy(prev);
    }
    rs.interp.active = None;
}

/// og.Camera's drawn pose, whose tick pose is `position` and `rot`, and
/// whether the camera cut into this frame between ticks
/// (og.render.snapCamera, or a jump past snapDistance): motion blur then
/// takes no camera motion (`RenderScene::camera_cut`).
pub(crate) fn camera(s: &InterpState, position: Vec3, rot: Quat) -> (Vec3, Quat, bool) {
    let Some((alpha, snap_sq, started)) = s.active else {
        return (position, rot, false);
    };
    let Some((tick, p0, r0)) = s.camera else {
        return (position, rot, false);
    };
    if tick != started {
        return (position, rot, false);
    }
    if s.camera_snap.is_some_and(|t| t >= started) || p0.distance_squared(position) > snap_sq {
        return (position, rot, true);
    }
    let r = if r0 == rot {
        rot
    } else {
        og_core::math::quat_slerp(r0, rot, alpha).normalize()
    };
    (p0.lerp(position, alpha), r, false)
}

/// The alpha of a display frame: `None` (the tick) on a synchronous tick
/// boundary when we were not already interpolating, and when the probe took
/// fewer ticks than were due (a lockstep gate or a screenshot held them:
/// going on blending would draw the same two ticks again from 0); otherwise
/// `after` over `tick_ms`. Keeping `Some(0.0)` when `prev_interp` was true
/// prevents a 2-tick forward jump when a 120 Hz stream briefly lands on an
/// exact tick boundary (`before > 0 -> after == 0`) followed by a `0 -> 0` frame.
pub(crate) fn frame_alpha(
    before: f64,
    after: f64,
    tick_ms: f64,
    held: bool,
    prev_interp: bool,
) -> Option<f32> {
    if held || (!prev_interp && before == 0.0 && after == 0.0) || tick_ms <= 0.0 {
        return None;
    }
    Some((after / tick_ms).clamp(0.0, 1.0) as f32)
}

/// The camera a frame between ticks draws with on a `w`×`h` surface:
/// og.Camera blended with the tick before; `None`
/// without one.
fn drawn_view(
    s: &InterpState,
    camera: Option<&crate::host::wire::record::Camera>,
    w: f32,
    h: f32,
) -> Option<og_ui_next::view::WorldView> {
    let c = camera?;
    let (p, q) = camera_pose(c);
    let (p, q, _) = self::camera(s, p, q);
    let mut c = c.clone();
    c.position = p;
    c.quaternion = q;
    Some(crate::host::api::camera_of(&c, w, h))
}

/// The TSX tree's anchored nodes on a frame between ticks
/// (`Next::follow_anchors`): where the drawn camera sees their entities'
/// drawn places, so a nameplate stays on the entity it names. Nothing on a
/// frame at the tick, which the tick's end placed.
pub(crate) fn ui_anchors(
    rs: &mut RenderState,
    h: &mut Hierarchy,
    camera: Option<&crate::host::wire::record::Camera>,
) {
    if rs.interp.active.is_none() {
        return;
    }
    let Some((w, ht)) = rs.ui_next.as_ref().and_then(|n| n.surface()) else {
        return;
    };
    let Some(view) = drawn_view(&rs.interp, camera, w, ht) else {
        return;
    };
    let RenderState {
        ui_next: Some(next),
        ui_faces,
        ui_icons,
        scene,
        ..
    } = rs
    else {
        return;
    };
    let glyphs = scene.ui.glyphs.clone();
    let mut atlas = glyphs.lock().unwrap_or_else(|e| e.into_inner());
    next.follow_anchors((ui_faces, &mut atlas, ui_icons), |target, lift, _| {
        let p = match target {
            og_ui_next::tree::AnchorTarget::Entity(bits) => h.world_of(bits).w_axis.truncate(),
            og_ui_next::tree::AnchorTarget::Point(p) => p.into(),
            og_ui_next::tree::AnchorTarget::Node(_) => return None,
        };
        Some(super::ui_next::sighting(&view, p + Vec3::from(lift), w, ht))
    });
}
