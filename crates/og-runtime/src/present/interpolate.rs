//! Render interpolation between the last two ticks (IDL
//! RenderSettings.interpolate).
//!
//! A display frame (`og_engine_frame`) whose accumulator holds part of a
//! tick draws the world between the last two ticks, by alpha = the
//! accumulator over the tick's length (0 the tick before the last, 1 the
//! last): every world matrix extraction asks the frame's hierarchy for
//! (models and skinned models' roots, meshes, lights, sprites, particle
//! emitters, decals, secondary cameras, everything placed on an entity)
//! and og.Camera's position, rotation and optics (zoom, field of view,
//! orthographic height). The tick before's transforms are
//! the raycast record's hierarchy, which `crate::present::geometry::before_tick`
//! reads as every tick starts; og.Camera's pose and optics are read here
//! then ([`before_tick`]). What a tick simulates stays at the tick and is
//! drawn at the frame's instant: particles are drawn where they were then
//! (`og_render::ParticleSystem::behind`), from their emitter's drawn place,
//! and a trail's head where its entity is drawn, ahead of its history; a
//! stepped pose (`stepFps`) and what its sockets carry hold the tick's.
//!
//! Presentation only: nothing here writes the world, and the blend is set
//! only while `engine::tick`'s render extracts a display frame
//! ([`InterpState::alpha`]), so the probe's screenshots and captures,
//! `describe` and `pick` extract the tick. A frame on a tick boundary (the
//! accumulator empty before and after it: a host stepping whole ticks, as
//! og run, og render and og test do) has no alpha and draws the tick, so
//! reference frames are the ticks'.

use crate::present::extract::{
    Blend, Hierarchy, PacedFrame, RenderState, read_resource, read_rows,
};
use glam::{Mat4, Quat, Vec3};
use og_core::IdMap;
use og_ecs::World;

/// RenderSettings.snapDistance's default.
pub(crate) const SNAP_DISTANCE: f32 = 10.0;

/// The renderer's interpolation state (in `RenderState`, never the world).
#[derive(Default)]
pub(crate) struct InterpState {
    /// The display frame being extracted: its alpha, `None` for the tick
    /// (every other extraction, and a frame on a tick boundary).
    pub alpha: Option<f32>,
    /// og.Camera's position, rotation and optics as the last tick
    /// started, with that tick.
    camera: Option<(u64, Vec3, Quat, Optics)>,
    /// The same tick's complete optical view and world origin. Captures
    /// reproject from this fixed sample, never an intervening display draw.
    tick_view: Option<(u64, og_render::Camera, glam::DVec3)>,
    /// og.render.snap: entity bits → the tick it was asked at.
    snaps: IdMap<u64, u64>,
    /// The snaps since a frame last took its trails' cuts, kept however many
    /// ticks that frame is late.
    pub(crate) cuts: IdMap<u64, u64>,
    /// RenderSettings.snapDistance as the last tick started.
    snap_distance: Option<f32>,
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
    /// For a skeleton on an update period (og.Skeleton.updateEvery above
    /// 1), the output before the one it holds, by entity bits: its pose is
    /// drawn from that one to the held one over the period's ticks.
    paced: IdMap<u64, Pose>,
    /// Previous-tick ragdoll bone world poses, by entity bits, for smooth
    /// display-frame interpolation.
    ragdolls: IdMap<u64, Vec<(Vec3, Quat)>>,
    /// Set while `engine::tick`'s render extracts a display frame (with
    /// or without an alpha): what per-object motion blur moves from.
    pub display: bool,
    /// Where the last frame saw the world from, and at what tick.
    shown: Option<(u64, Vec3)>,
    /// The last tick og.Camera cut at that no frame has drawn: a frame that
    /// catches up runs several, and the cut may be in any of them.
    undrawn: Option<u64>,
    /// The tick of a cut the display has not shown yet, and whether the frames
    /// here are still drawn out of its sight ([`InterpState::cut_waits`]).
    unshown: Option<u64>,
    pub unseen: bool,
    /// Since when it waits, in wall ms.
    waits_since: f64,
    /// The last cut's tick and the last one whose frame draws whole all that
    /// has come there ([`InterpState::arriving`]).
    arrival: Option<(u64, u64)>,
    /// Counts the starts of ticks (re-simulated ones included), restores
    /// and reloads: what the world presented may have changed since a
    /// frame drawn at another count ([`InterpState::generation`]).
    generation: u64,
}

/// og.Camera's optics a frame between ticks blends like its pose: its
/// zoom, field of view, orthographic height, focal length, resolved lens
/// projection and clip planes, and the projection they belong to.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Optics {
    orthographic: bool,
    physical: bool,
    blending: bool,
    zoom: f32,
    fov: f32,
    height: f32,
    focal_length: f32,
    projection: Vec3,
    near: f32,
    far: f32,
}

impl Optics {
    fn of(c: &crate::host::wire::record::Camera) -> Optics {
        Optics {
            orthographic: c.orthographic,
            physical: c.lens_mode == crate::host::wire::CameraLensMode::Physical,
            blending: c.lens_blending,
            zoom: c.zoom,
            fov: c.fov,
            height: c.height,
            focal_length: c.focal_length,
            projection: c.lens_projection,
            near: c.near,
            far: c.far,
        }
    }

    /// `c`'s optics blended from these at `alpha`, when both are the same
    /// kind of projection (a switch between kinds is drawn at the tick).
    fn blend(&self, c: &mut crate::host::wire::record::Camera, alpha: f32) {
        let now = Optics::of(c);
        if now == *self
            || now.orthographic != self.orthographic
            || now.physical != self.physical
            || now.blending != self.blending
        {
            return;
        }
        let l = |a: f32, b: f32| a + (b - a) * alpha;
        c.zoom = l(self.zoom, c.zoom);
        c.fov = l(self.fov, c.fov);
        c.height = l(self.height, c.height);
        c.focal_length = l(self.focal_length, c.focal_length);
        c.lens_projection = self.projection.lerp(c.lens_projection, alpha);
        c.near = l(self.near, c.near);
        c.far = l(self.far, c.far);
    }
}

/// A skeleton's pose as a tick left it.
#[derive(Clone, Default)]
struct Pose {
    palette: Vec<Mat4>,
    nodes: Vec<Mat4>,
    mesh: u32,
    weights: Vec<f32>,
    driven: Vec<og_anim::DrivenMorph>,
}

/// Collects og-anim's outputs into `new`, reusing `old`'s allocations.
struct Poses<'a> {
    old: &'a mut IdMap<u64, Pose>,
    new: &'a mut IdMap<u64, Pose>,
    paced: &'a mut IdMap<u64, Pose>,
}

impl og_anim::PaletteSink for Poses<'_> {
    /// A newly evaluated pose of a skeleton on an update period: the one
    /// before it (still `old`'s here) is what it is drawn from.
    fn pace(&mut self, entity: og_ecs::Entity, every: u32, held: u32) {
        let bits = entity.to_bits();
        if every <= 1 {
            self.paced.remove(&bits);
        } else if held == 0
            && let Some(before) = self.old.get(&bits)
        {
            self.paced.entry(bits).or_default().clone_from(before);
        }
    }

    fn joint_palette(&mut self, entity: og_ecs::Entity, _skin: u32, joints: &[Mat4]) {
        let bits = entity.to_bits();
        let mut p = self.old.remove(&bits).unwrap_or_default();
        p.palette.clear();
        p.palette.extend_from_slice(joints);
        p.weights.clear();
        p.driven.clear();
        self.new.insert(bits, p);
    }

    fn node_pose(&mut self, entity: og_ecs::Entity, nodes: &[Mat4]) {
        if let Some(p) = self.new.get_mut(&entity.to_bits()) {
            p.nodes.clear();
            p.nodes.extend_from_slice(nodes);
        }
    }

    fn driven_morphs(&mut self, entity: og_ecs::Entity, driven: &[og_anim::DrivenMorph]) {
        if let Some(p) = self.new.get_mut(&entity.to_bits()) {
            p.driven.extend_from_slice(driven);
        }
    }

    fn morph_weights(
        &mut self,
        entity: og_ecs::Entity,
        mesh: u32,
        weights: &[f32; og_anim::BLENDSHAPES],
    ) {
        if let Some(p) = self.new.get_mut(&entity.to_bits()) {
            p.mesh = mesh;
            p.weights.clear();
            p.weights.extend_from_slice(weights);
        }
    }
}

impl InterpState {
    /// What the world presented may have changed since a frame drawn at
    /// another generation: every tick start, restore and reload moves it.
    pub(crate) fn generation(&self) -> u64 {
        self.generation
    }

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

    /// The tick `entity` (bits) was last snapped at, this one or the one before.
    pub(crate) fn snap_of(&self, entity: u64) -> Option<u64> {
        self.snaps.get(&entity).copied()
    }

    /// Whether something that went this far in a tick is taken to have jumped.
    pub(crate) fn jumps(&self, went: Vec3) -> bool {
        let most = self.snap_distance.unwrap_or(SNAP_DISTANCE);
        most > 0.0 && went.length_squared() > most * most
    }

    pub(crate) fn camera_snapped(&self, tick: u64) -> bool {
        self.camera_snap
            .is_some_and(|t| t >= tick.saturating_sub(1))
    }

    /// Whether og.Camera, now at `position`, cut there in the tick that left
    /// the world at `tick`.
    pub(crate) fn camera_jumped(&self, tick: u64, position: Vec3) -> bool {
        !self.stale
            && self.camera.is_some_and(|(started, from, ..)| {
                started + 1 == tick
                    && (self.camera_snap.is_some_and(|t| t >= started)
                        || self.jumps(position - from))
            })
    }

    /// The tick og.Camera, now at `position`, cut at, where no frame has shown
    /// it there yet.
    pub(crate) fn cut_to_show(&self, tick: u64, position: Vec3) -> Option<u64> {
        (self.unshown.or(self.undrawn))
            .or_else(|| self.camera_jumped(tick, position).then_some(tick))
    }

    /// The last picture stands past the cut of tick `at`: this frame is drawn
    /// unseen, and a later one shows the cut. `held`: none of the wait has
    /// passed yet.
    pub(crate) fn cut_waits(&mut self, at: u64, now_ms: f64, held: bool) {
        if held || self.unshown.is_none() {
            self.waits_since = now_ms;
        }
        (self.unshown, self.unseen) = (Some(at), true);
    }

    /// How long the last picture has stood for a cut, in wall ms.
    pub(crate) fn waited(&self, now_ms: f64) -> f64 {
        self.unshown.map_or(0.0, |_| now_ms - self.waits_since)
    }

    /// A frame draws the world from `position` at `tick`: whether it cut
    /// there since the last one, however many ticks that frame is late. A
    /// frame on a tick has no two poses to blend, and cuts all the same.
    pub(crate) fn draws(&mut self, tick: u64, position: Vec3) -> bool {
        let jumped = self.undrawn.take().is_some()
            || self.shown.is_some_and(|(at, from)| {
                let ticks = tick.saturating_sub(at).max(1) as f32;
                self.jumps((position - from) / ticks)
            });
        self.shown = Some((tick, position));
        // Each frame till the first on show: none is to adapt from another
        // that had less of the place.
        let waited = self.unshown.is_some();
        if !self.unseen {
            self.unshown = None;
        }
        waited || jumped
    }

    /// The tick of the cut whose view is still to be whole at `tick`: what
    /// comes there meanwhile is there at once, as no player saw the place
    /// without it.
    pub(crate) fn arriving(&self, tick: u64) -> Option<u64> {
        (self.arrival)
            .filter(|&(at, until)| (at..=until).contains(&tick))
            .map(|(at, _)| at)
    }

    /// A frame shows the cut of tick `at`: what comes there `until` that tick
    /// is there at once.
    pub(crate) fn arrives(&mut self, at: u64, until: u64) {
        self.unseen = false;
        self.arrival = Some((at, until));
    }

    /// og.render.snap of `entity` (bits) at `tick`.
    pub(crate) fn snap(&mut self, entity: u64, tick: u64) {
        self.snaps.insert(entity, tick);
        self.cuts.insert(entity, tick);
    }

    /// The tick `entity` or what it is under was last snapped at, since the
    /// frame before.
    pub(crate) fn cut_of(&self, world: &World, entity: u64) -> Option<u64> {
        if self.cuts.is_empty() {
            return None;
        }
        let e = og_ecs::Entity::from_bits(entity);
        std::iter::successors(Some(e), |e| world.parent_of(*e))
            .take(256)
            .filter_map(|e| self.cuts.get(&e.to_bits()).copied())
            .max()
    }

    /// og.render.snapCamera at `tick`.
    pub(crate) fn snap_camera(&mut self, tick: u64) {
        self.camera_snap = Some(tick);
    }

    /// The world was restored or reloaded: frames draw the tick until the
    /// next tick starts from it.
    pub(crate) fn forget(&mut self) {
        self.stale = true;
        self.generation += 1;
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
            paced: self.paced.clone(),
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
        self.paced = c.paced.clone();
        self.ragdolls = c.ragdolls.clone();
        self.active = None;
        self.drawn = None;
        self.generation += 1;
    }
}

/// [`InterpState::checkpoint`].
#[derive(Clone, Default)]
pub(crate) struct InterpCheckpoint {
    camera: Option<(u64, Vec3, Quat, Optics)>,
    tick_view: Option<(u64, og_render::Camera, glam::DVec3)>,
    snaps: IdMap<u64, u64>,
    camera_snap: Option<u64>,
    stale: bool,
    poses: IdMap<u64, Pose>,
    paced: IdMap<u64, Pose>,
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
    let settings =
        read_resource::<crate::host::wire::record::RenderSettings>(world, rs.settings.as_ref());
    let camera = read_resource::<crate::host::wire::record::Camera>(world, rs.camera.as_ref());
    let size = rs.submitted_frame().map_or_else(
        || rs.backend.as_ref().map_or((1, 1), |b| b.size()),
        |f| f.size,
    );
    let zero = crate::world::origin::zero(world, rs.draw.origin.as_ref());
    let s = &mut rs.interp;
    if let Some(c) = &camera
        && s.camera_jumped(tick, c.position)
        && (s.shown).is_none_or(|(at, from)| at < tick || at == tick && from != c.position)
    {
        s.undrawn = Some(tick);
    }
    s.camera = camera.as_ref().map(|c| {
        let (p, q) = camera_pose(c);
        (tick, p, q, Optics::of(c))
    });
    s.tick_view = camera.as_ref().map(|c| {
        (
            tick,
            super::lens::view(c, size.0 as f32 / size.1.max(1) as f32),
            zero,
        )
    });
    s.snap_distance = settings.map(|s| s.snap_distance);
    // Those of the tick before too, for what is moved after a coat was stepped.
    s.snaps.retain(|_, t| *t + 1 >= tick);
    // Without a picture no frame takes them.
    if rs.backend.is_none() {
        s.cuts.clear();
    }
    s.camera_snap = s.camera_snap.filter(|t| *t >= tick);
    s.stale = false;
    s.generation += 1;
    let mut old = std::mem::take(&mut s.poses);
    if let Some(anim) = rs.fx.anim.as_ref() {
        anim.write_outputs(&mut Poses {
            old: &mut old,
            new: &mut rs.interp.poses,
            paced: &mut rs.interp.paced,
        });
        let poses = &rs.interp.poses;
        rs.interp.paced.retain(|e, _| poses.contains_key(e));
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
/// A stepped pose (`stepFps`, [`og_anim::AnimOutput::stepped`]) is held, not
/// blended: the frames between its steps are the look it asked for.
/// A skeleton on an update period (og.Skeleton.updateEvery, `every` ticks)
/// is blended from the output before the one it holds to that one over the
/// period: at `(held + alpha) / every`, not over the one tick it arrived in.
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
    if output.stepped {
        return palette.to_vec();
    }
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
                mesh: output.mesh,
                driven: Vec::new(),
                weights: output.weights.to_vec(),
            }
        })
    } else {
        None
    };
    let paced = output.every > 1;
    let before = if paced && output.held > 0 {
        s.paced.get(&entity)
    } else {
        s.poses.get(&entity)
    };
    let prev = alpha.zip(before.or(rest.as_ref()));
    let Some((a, p)) = prev.filter(|(_, p)| p.palette.len() == palette.len()) else {
        return palette.to_vec();
    };
    let a = if paced {
        (output.held as f32 + a) / output.every as f32
    } else {
        a
    };
    if p.mesh == output.mesh {
        for (w, &w0) in output.weights.iter_mut().zip(&p.weights) {
            *w = w0 + (*w - w0) * a;
        }
    }
    for m in &mut output.driven {
        if let Some(old) = p.driven.iter().find(|d| d.same(m)) {
            m.weight = old.weight + (m.weight - old.weight) * a;
        }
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
        stepped: stepped_sockets(world, rs),
        paced: paced_sockets(world, rs),
        drawn_cache: IdMap::new(),
    });
    rs.interp.active = Some((alpha, snap_sq, started));
    rs.interp.drawn = Some(alpha);
}

/// The skeletons something is attached to (a posed parent frame: a
/// socket) whose pose holds stepped playback: those attachments hold the
/// tick's frame as the skin holds the tick's pose ([`pose`]).
fn stepped_sockets(world: &World, rs: &RenderState) -> IdMap<u64, ()> {
    let mut out = IdMap::new();
    let Some(anim) = rs.fx.anim.as_ref() else {
        return out;
    };
    let Ok(frames) = world.parent_frames_arc() else {
        return out;
    };
    let mut seen = IdMap::new();
    for &child in frames.keys() {
        let Ok(parent) = world.get::<og_ecs::transform::Parent>(og_ecs::Entity::from_bits(child))
        else {
            continue;
        };
        if seen.insert(parent.entity, ()).is_some() {
            continue;
        }
        if anim
            .output(og_ecs::Entity::from_bits(parent.entity))
            .is_some_and(|o| o.stepped)
        {
            out.insert(parent.entity, ());
        }
    }
    out
}

/// What is attached to a skeleton on an update period, with the frame it
/// is drawn from ([`pose`]'s blend, for a socket's node).
fn paced_sockets(world: &World, rs: &RenderState) -> IdMap<u64, PacedFrame> {
    let mut out = IdMap::new();
    let Some(anim) = rs.fx.anim.as_ref() else {
        return out;
    };
    if rs.interp.paced.is_empty() {
        return out;
    }
    let Ok(frames) = world.parent_frames_arc() else {
        return out;
    };
    for &child in frames.keys() {
        let child_entity = og_ecs::Entity::from_bits(child);
        let Ok(parent) = world.get::<og_ecs::transform::Parent>(child_entity) else {
            continue;
        };
        let Some((every, held)) = anim
            .pace(og_ecs::Entity::from_bits(parent.entity))
            .filter(|(every, _)| *every > 1)
        else {
            continue;
        };
        let before = if held == 0 {
            None
        } else {
            let skeleton = og_ecs::Entity::from_bits(parent.entity);
            let (Ok(socket), Ok(skeleton)) = (
                world.get::<og_anim::BoneAttachment>(child_entity),
                world.get::<og_anim::Skeleton>(skeleton),
            ) else {
                continue;
            };
            let before = rs.interp.paced.get(&parent.entity);
            let Some((asset, before)) = anim.skeleton(skeleton.asset).zip(before) else {
                continue;
            };
            if before.nodes.len() != asset.nodes.len() {
                continue;
            }
            let Ok(frame) = asset.socket(skeleton.skin, &socket, &before.nodes) else {
                continue;
            };
            Some(frame)
        };
        out.insert(
            child,
            PacedFrame {
                before,
                held: held as f32,
                every: every as f32,
            },
        );
    }
    out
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
    let Some((tick, p0, r0, _)) = s.camera else {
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

/// og.Camera as a frame between ticks draws it: its pose blended with the
/// tick before's ([`camera`]) and its optics with it ([`Optics::blend`]:
/// zoom, field of view, orthographic height and the rest, as the camera's
/// kick and punch are), and whether it cut into the frame (drawn at the
/// tick, optics and all). `None` draws `c` as it is: a frame at the tick, a
/// cut, or nothing moved.
pub(crate) fn drawn_camera(
    s: &InterpState,
    c: &crate::host::wire::record::Camera,
) -> (Option<crate::host::wire::record::Camera>, bool) {
    let (position, rot) = camera_pose(c);
    let (p, q, cut) = camera(s, position, rot);
    let (Some((alpha, _, started)), Some((tick, _, _, optics))) = (s.active, s.camera) else {
        return (None, cut);
    };
    if cut || tick != started || (p == position && q == rot && optics == Optics::of(c)) {
        return (None, cut);
    }
    let mut drawn = c.clone();
    drawn.position = p;
    drawn.quaternion = q;
    optics.blend(&mut drawn, alpha);
    (Some(drawn), false)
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
/// og.Camera blended with the tick before ([`drawn_camera`]); `None`
/// without one.
fn drawn_view(
    s: &InterpState,
    camera: Option<&crate::host::wire::record::Camera>,
    w: f32,
    h: f32,
) -> Option<og_ui::view::WorldView> {
    let c = camera?;
    let (drawn, _) = drawn_camera(s, c);
    Some(crate::host::api::camera_of(
        drawn.as_ref().unwrap_or(c),
        w,
        h,
    ))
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
    let Some((w, ht)) = rs.ui.as_ref().and_then(|n| n.surface()) else {
        return;
    };
    let Some(view) = drawn_view(&rs.interp, camera, w, ht) else {
        return;
    };
    let RenderState {
        ui: Some(next),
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
    next.follow_anchors(
        Some(view),
        (ui_faces, &mut atlas, ui_icons),
        |target, lift, _| {
            let p = match target {
                og_ui::tree::AnchorTarget::Entity(bits) => h.world_of(bits).w_axis.truncate(),
                og_ui::tree::AnchorTarget::Point(p) => p.into(),
                og_ui::tree::AnchorTarget::Node(_) => return None,
            };
            let mut s = super::ui::sighting(&view, p + Vec3::from(lift), w, ht);
            s.world = p.to_array();
            Some(s)
        },
    );
}
