//! Reading the physics components out of the world in a canonical order,
//! and writing the step's results back.
//!
//! Order is what makes the rebuilt rapier world identical from one run to
//! the next: bodies come in the order of query 0 (archetype creation order,
//! then row order, both captured by a snapshot), static colliders after
//! them in the order of query 3.

use crate::StepOut;
use crate::schema::{
    BODY_KINEMATIC, Buoyancy, CharacterController, Cloth, Collider, ContactHook, Fluid2D, Fluid3D,
    Garment, GroundTread, Joint, JointAxes, LocalFrame, Parent, PlatformerController, Ragdoll,
    RigidBody, Rope, SoftBody, Transform, Vehicle, VehicleWheel, Velocity, WaterLine, WaterSurface,
};
use og_core::glam::{Mat4, Quat, Vec3};
use og_core::{Layout, Reflect, Result};
use og_ecs::{
    ArchetypeView, Entity, FieldRef, QueryDesc, QueryIter, SchemaId, SystemContext, World,
};
use std::sync::{Mutex, MutexGuard};

mod kept;
mod queries;
pub(crate) use kept::*;
pub(crate) use queries::*;

/// A controller on a body: it moves the body after the step.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Control {
    Character(CharacterController),
    Platformer(PlatformerController),
}

/// One body as the step sees it.
pub(crate) struct Body {
    pub entity: Entity,
    pub position: Vec3,
    pub quaternion: Quat,
    pub scale: Vec3,
    pub body: RigidBody,
    pub collider: Option<Collider>,
    pub velocity: Option<Velocity>,
    /// Its controller (the body is then kinematic, moved by it).
    pub control: Option<Control>,
    /// Compound colliders: the colliders of child entities (no body of
    /// their own) whose `og.Parent` chain reaches this body, in entity-bits
    /// order, each placed relative to the body.
    pub children: Vec<Child>,
    /// Under a parent or a bone: the frame its og.Transform is in, and that
    /// transform's position and rotation (`position` and `quaternion` are
    /// the world pose they make).
    pub parent_frame: Option<Parented>,
}

/// A body's parent frame and its og.Transform in it, as gathered.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Parented {
    pub frame: Mat4,
    pub local: (Vec3, Quat),
}

impl Body {
    /// The og.Transform that puts this body at the world pose `(p, q)`:
    /// what physics writes back. `None` for a degenerate frame.
    pub(crate) fn local_of(&self, p: Vec3, q: Quat) -> Option<(Vec3, Quat)> {
        let Some(at) = self.parent_frame else {
            return Some((p, q));
        };
        if at.frame.determinant().abs() <= 1e-12 {
            return None;
        }
        let (_, rotation, _) = at.frame.to_scale_rotation_translation();
        let lp = at.frame.inverse().transform_point3(p);
        let lq = crate::unit(rotation.conjugate() * crate::unit(q));
        (lp.is_finite() && lq.is_finite()).then_some((lp, lq))
    }

    /// Whether game code or a moved parent placed the body away from the
    /// world pose `(p, q)` physics left it at. A parented body is compared
    /// in its og.Transform's frame too, so the transform physics wrote for
    /// `(p, q)`, which makes that pose only to a rounding, is not a move.
    pub(crate) fn placed_elsewhere(&self, p: Vec3, q: Quat) -> bool {
        (p != self.position || q != self.quaternion)
            && self
                .parent_frame
                .is_none_or(|at| self.local_of(p, q) != Some(at.local))
    }
}

/// A collider on a child entity, part of its ancestor body: its pose
/// relative to the body (the transforms between them composed, the body's
/// scale applied) and its scale.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Child {
    pub entity: Entity,
    pub position: Vec3,
    pub quaternion: Quat,
    pub scale: Vec3,
    pub collider: Collider,
}

/// A collider without a body: static at its transform.
pub(crate) struct Static {
    pub entity: Entity,
    pub position: Vec3,
    pub quaternion: Quat,
    pub scale: Vec3,
    pub collider: Collider,
}

/// The statics one archetype gave a scene, with what says whether they are
/// the ones it gave before.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct StaticRun {
    /// How many of [`Scene::statics`], after the runs before this one.
    pub len: usize,
    /// The write stamps of the archetype's og.Transform and og.Collider
    /// columns ([`ArchetypeView::written`]) when every row of it is in the
    /// run (none joined a body as a child collider): a run that has the
    /// stamps and the length of an earlier one is that run, static for
    /// static. `None` when nothing says so.
    pub written: Option<(u64, u64)>,
    /// The entities of a run with a row under a parent or a bone. Which of
    /// its rows are static, and where, no stamp of the archetype's own says:
    /// it is read every time. `None` for every other run.
    pub linked: Option<Vec<Entity>>,
    /// True when `gather` pushed `len` rows into `Scene::statics`; false when
    /// skipped because the previous sync already matched this clean run.
    pub present: bool,
}

impl StaticRun {
    #[inline]
    pub(crate) fn same_content(&self, other: &StaticRun) -> bool {
        self.len == other.len && self.written == other.written
    }

    /// Whether the run holds the entities `other` held: an archetype whose
    /// og.Collider columns have the stamp they had lost and gained no row.
    pub(crate) fn same_entities(&self, other: &StaticRun) -> bool {
        match (&self.linked, &other.linked) {
            (Some(a), Some(b)) => a == b,
            (None, None) => {
                matches!((self.written, other.written), (Some(a), Some(b)) if a.1 == b.1)
            }
            _ => false,
        }
    }
}

/// The scene: bodies (RigidBody entities in query order, then the
/// controllers without one), static colliders, and the components physics
/// steps beyond rigid bodies, each in query order.
#[derive(Default)]
pub(crate) struct Scene {
    pub bodies: Vec<Body>,
    pub statics: Vec<Static>,
    /// `statics` by the archetype they were read from, in order, for the
    /// step to pass over the runs it already brought rapier in line with
    /// (`sim::sync`). Only a gather inside a system makes runs a step may
    /// rely on (see [`Kept`]), and only those reach a step.
    pub static_runs: Vec<StaticRun>,
    pub joints: Vec<(Entity, Joint)>,
    /// The joints' og.JointAxes, by entity (ascending).
    pub joint_axes: og_core::IdMap<u64, JointAxes>,
    pub vehicles: Vec<(Entity, Vehicle)>,
    pub ropes: Vec<(Entity, Vec3, Rope)>,
    /// World positions of transform-only rope anchors.
    pub anchors: og_core::IdMap<u64, Vec3>,
    /// World rotations for fluid emitter and sink coordinates.
    pub fluid_rotations: og_core::IdMap<u64, Quat>,
    pub cloths: Vec<(Entity, Vec3, Quat, Cloth)>,
    pub fluids: Vec<(Entity, Vec3, Fluid2D)>,
    pub surfaces: Vec<(Entity, Vec3, WaterSurface)>,
    pub lines: Vec<(Entity, Vec3, WaterLine)>,
    pub ragdolls: Vec<(Entity, Vec3, Quat, Ragdoll)>,
    pub fluids3: Vec<(Entity, Vec3, Fluid3D)>,
    /// The contact hooks, by entity (ascending).
    pub hooks: og_core::IdMap<u64, ContactHook>,
    /// What movers print in soft ground, by entity (ascending).
    pub treads: og_core::IdMap<u64, GroundTread>,
    /// Each vehicle's og.VehicleWheel children, by vehicle entity, in
    /// entity order (at most [`MAX_WHEELS`]).
    pub wheels: og_core::IdMap<u64, Vec<WheelChild>>,
    /// The soft volumes, at their world pose, by entity (ascending).
    pub softs: Vec<(Entity, Vec3, Quat, SoftBody)>,
    /// The garments, by entity (ascending): their skin's pose comes
    /// from the host (`Shared::garment_poses`).
    pub garments: Vec<(Entity, Garment)>,
    /// The floating bodies (og.Buoyancy), by entity (ascending).
    pub floats: Vec<(Entity, Buoyancy)>,
    /// Inertial reference frame bindings (`og.LocalFrame`), sorted by entity bits.
    pub local_frames: Vec<(u64, LocalFrame)>,
    /// World poses of referenced frame entities (covers transform-only frames).
    pub frame_transforms: og_core::IdMap<u64, (Vec3, Quat)>,
    /// The world's clock in seconds (its tick over its rate) for the sea
    /// the floating bodies ride; set only with some.
    pub seconds: f64,
    /// The controllers whose strides their own feet tell.
    pub footed: Vec<Entity>,
}

impl Scene {
    /// The water height fields and lines with their world positions, in
    /// entity order: the places [`crate::water::at`] reads.
    pub(crate) fn water_places(&self) -> Vec<(u64, Vec3)> {
        let fields = self.surfaces.iter().map(|s| (s.0.to_bits(), s.1));
        let mut places: Vec<_> = fields
            .chain(self.lines.iter().map(|l| (l.0.to_bits(), l.1)))
            .collect();
        og_core::sort::sort_by_key(&mut places, |p| p.0);
        places.dedup_by_key(|p| p.0);
        places
    }

    /// Nothing for physics to step: no body, collider, joint, controller
    /// or any of the components it simulates beyond them.
    pub(crate) fn is_empty(&self) -> bool {
        self.bodies.is_empty()
            && self.statics.is_empty()
            && self.static_runs.is_empty()
            && self.joints.is_empty()
            && self.vehicles.is_empty()
            && self.ropes.is_empty()
            && self.cloths.is_empty()
            && self.fluids.is_empty()
            && self.surfaces.is_empty()
            && self.lines.is_empty()
            && self.ragdolls.is_empty()
            && self.fluids3.is_empty()
            && self.softs.is_empty()
            && self.garments.is_empty()
            && self.floats.is_empty()
    }
}

/// The most og.VehicleWheel children a vehicle takes.
pub(crate) const MAX_WHEELS: usize = 16;

/// An og.VehicleWheel child: its mount in chassis space (the transforms
/// between it and the chassis composed, the chassis's scale applied).
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct WheelChild {
    pub entity: Entity,
    pub mount: Vec3,
    pub wheel: VehicleWheel,
}

/// Packed bytes of one component of any entity (`SystemContext::get_bytes`
/// in the tick, `World::get_bytes` outside it).
pub(crate) type GetBytes<'a> = &'a dyn Fn(Entity, SchemaId) -> Result<Vec<u8>>;

/// Where soft bodies on child entities are in the world: their local
/// transform after their parents' down the `og.Parent` chain, as the
/// renderer composes `og.MatrixWorld` (#10 of kestrel-stair's findings: a
/// cape on a child of the body hung at the world origin). Built only when a
/// soft body has a parent.
struct Chains<'a> {
    parents: ByEntity<u64>,
    get: GetBytes<'a>,
    ids: &'a Ids,
    frames: &'a og_core::IdMap<u64, Mat4>,
}

impl Chains<'_> {
    fn place(&self, e: Entity, position: Vec3, quaternion: Quat) -> (Vec3, Quat) {
        let parent = |c| self.parents.get(c).map(Entity::from_bits);
        if og_ecs::transform::under_parent_frame(e, self.frames, parent) {
            let m = og_ecs::transform::world_matrix(e, self.frames, parent, |p| {
                self.ids
                    .transform_layout
                    .decode::<Transform>(&(self.get)(p, self.ids.transform).ok()?)
                    .ok()
            });
            let (_, q, p) = m.to_scale_rotation_translation();
            return (p, q);
        }
        world_pose(
            e,
            (position, quaternion),
            |c| self.parents.get(c).map(Entity::from_bits),
            |p| {
                let bytes = (self.get)(p, self.ids.transform).ok()?;
                self.ids.transform_layout.decode::<Transform>(&bytes).ok()
            },
        )
    }
}

/// The world position and rotation of `e`, whose own `og.Transform` is
/// `local` (position, quaternion): its parents' transforms applied down the
/// `og.Parent` chain (`parent_of`), as the renderer composes
/// `og.MatrixWorld` ([`og_core::math::world_pose`], which audio uses too).
/// A parent's scale scales the child's offset; a parent without
/// `og.Transform` (`transform_of` gives `None`) ends the chain there, and so
/// does a chain longer than 256 (a cycle).
pub fn world_pose(
    e: Entity,
    local: (Vec3, Quat),
    parent_of: impl Fn(Entity) -> Option<Entity>,
    transform_of: impl Fn(Entity) -> Option<Transform>,
) -> (Vec3, Quat) {
    let (p, q, _) =
        og_core::math::world_pose(e, (local.0, local.1, Vec3::ONE), parent_of, |parent| {
            transform_of(parent).map(|t| (t.position, t.quaternion, t.scale))
        });
    (p, q)
}

/// The body a child collider joins: the nearest ancestor down `e`'s
/// `og.Parent` chain that is in `bodies` (its index), with `e`'s pose
/// relative to it (position, rotation, scale: the transforms between them
/// composed, the body's own excluded). None when no ancestor within 256
/// links is a body; a parent without `og.Transform` counts as identity.
fn ancestor_body(
    e: Entity,
    own: (Vec3, Quat, Vec3),
    parents: &ByEntity<u64>,
    bodies: &ByEntity<usize>,
    get: GetBytes<'_>,
    ids: &Ids,
    frames: &og_core::IdMap<u64, Mat4>,
) -> Option<(usize, (Vec3, Quat, Vec3))> {
    if og_ecs::transform::under_parent_frame(e, frames, |c| parents.get(c).map(Entity::from_bits)) {
        let mut m = Mat4::from_scale_rotation_translation(own.2, crate::unit(own.1), own.0);
        let mut at = e;
        let mut visited: Vec<u64> = Vec::new();
        for _ in 0..256 {
            if let Some(frame) = frames.get(&at.to_bits()) {
                m = *frame * m;
            }
            let parent_bits = parents.get(at)?;
            if parent_bits == 0 || parent_bits == e.to_bits() || visited.contains(&parent_bits) {
                return None;
            }
            visited.push(parent_bits);
            let parent = Entity::from_bits(parent_bits);
            if let Some(i) = bodies.get(parent) {
                let (s, r, p) = m.to_scale_rotation_translation();
                return Some((i, (p, crate::unit(r), s)));
            }
            if let Some(t) = get(parent, ids.transform)
                .ok()
                .and_then(|b| ids.transform_layout.decode::<Transform>(&b).ok())
            {
                m = Mat4::from_scale_rotation_translation(
                    t.scale,
                    crate::unit(t.quaternion),
                    t.position,
                ) * m;
            }
            at = parent;
        }
        return None;
    }
    let (mut p, mut r, mut s) = (own.0, crate::unit(own.1), own.2);
    let mut at = e;
    let mut visited: Vec<u64> = Vec::new();
    for _ in 0..256 {
        let parent_bits = parents.get(at)?;
        if parent_bits == 0 || parent_bits == e.to_bits() || visited.contains(&parent_bits) {
            return None;
        }
        visited.push(parent_bits);
        let parent = Entity::from_bits(parent_bits);
        if let Some(i) = bodies.get(parent) {
            return Some((i, (p, r, s)));
        }
        if let Some(t) = (get)(parent, ids.transform)
            .ok()
            .and_then(|b| ids.transform_layout.decode::<Transform>(&b).ok())
        {
            let pq = crate::unit(t.quaternion);
            p = t.position + pq * (t.scale * p);
            r = crate::unit(pq * r);
            s *= t.scale;
        }
        at = parent;
    }
    None
}

// Queries visit archetypes in creation order, with identical row order in
// each. An optional component query may also see bodies without transforms.
fn matching<'w>(
    query: &mut std::iter::Peekable<QueryIter<'w>>,
    body: &ArchetypeView<'_>,
) -> Option<ArchetypeView<'w>> {
    let index = body.archetype_index();
    while query.next_if(|a| a.archetype_index() < index).is_some() {}
    query.next_if(|a| a.archetype_index() == index)
}

/// Reads the scene through the system's queries (`q(i)` is query `i` of
/// [`QUERIES`]); `get` reads the transforms of the parents soft bodies
/// hang from. `kept` is what the last gather decoded, reused where the
/// columns were not written since and renewed where they were.
pub(crate) fn gather<'w>(
    q: &dyn Fn(usize) -> Result<QueryIter<'w>>,
    get: GetBytes<'_>,
    ids: &Ids,
    kept: &mut Kept,
    frames: &og_core::IdMap<u64, Mat4>,
    synced_statics: Option<&[StaticRun]>,
) -> Result<Scene> {
    let mut colliders = q(Q_BODY_COLLIDERS)?.peekable();
    let mut velocities = q(Q_BODY_VELOCITIES)?.peekable();
    let mut characters = q(Q_BODY_CHARACTERS)?.peekable();
    let mut platformers = q(Q_BODY_PLATFORMERS)?.peekable();
    let mut scene = Scene::default();
    for (at, a) in q(Q_BODIES)?.enumerate() {
        scene.bodies.reserve(a.len());
        let position = a.read::<Vec3>(ids.t_position)?;
        let quaternion = a.read::<Quat>(ids.t_quaternion)?;
        let scale = a.read::<Vec3>(ids.t_scale)?;
        let bodies = Kept::rows(
            &mut kept.bodies,
            at,
            &a,
            ids.body,
            &ids.body_fields,
            &ids.body_layout,
        )?;
        let shapes = matching(&mut colliders, &a)
            .map(|view| ids.colliders(&mut kept.body_colliders, at, &view))
            .transpose()?;
        let motion = if let Some(view) = matching(&mut velocities, &a) {
            Some((
                view.read::<Vec3>(ids.v_linear)?,
                view.read::<Vec3>(ids.v_angular)?,
            ))
        } else {
            None
        };
        let walkers = matching(&mut characters, &a)
            .map(|view| ids.character.read(&view))
            .transpose()?;
        let jumpers = matching(&mut platformers, &a)
            .map(|view| ids.platformer.read(&view))
            .transpose()?;
        for (row, (e, body)) in a.entities().iter().zip(bodies.iter().copied()).enumerate() {
            let control = walkers
                .as_ref()
                .map(|rows| Control::Character(rows[row]))
                .or_else(|| jumpers.as_ref().map(|rows| Control::Platformer(rows[row])));
            scene.bodies.push(Body {
                entity: *e,
                position: position[row],
                quaternion: quaternion[row],
                scale: scale[row],
                body: if control.is_some() {
                    RigidBody {
                        kind: BODY_KINEMATIC,
                        ..body
                    }
                } else {
                    body
                },
                collider: shapes.map(|rows| rows[row]),
                velocity: if control.is_some() {
                    None
                } else {
                    motion.as_ref().map(|(linear, angular)| Velocity {
                        linear: linear[row],
                        angular: angular[row],
                    })
                },
                control,
                children: Vec::new(),
                parent_frame: None,
            });
        }
    }
    let mut controllers = 0;
    for (index, character) in [(Q_CHARACTERS, true), (Q_PLATFORMERS, false)] {
        for a in q(index)? {
            let position = a.read::<Vec3>(ids.t_position)?;
            let quaternion = a.read::<Quat>(ids.t_quaternion)?;
            let scale = a.read::<Vec3>(ids.t_scale)?;
            let colliders = ids.colliders(&mut kept.controller_colliders, controllers, &a)?;
            controllers += 1;
            let control: Vec<Control> = if character {
                ids.character
                    .read::<CharacterController>(&a)?
                    .into_iter()
                    .map(Control::Character)
                    .collect()
            } else {
                ids.platformer
                    .read::<PlatformerController>(&a)?
                    .into_iter()
                    .map(Control::Platformer)
                    .collect()
            };
            for (row, e) in a.entities().iter().enumerate() {
                scene.bodies.push(Body {
                    entity: *e,
                    position: position[row],
                    quaternion: quaternion[row],
                    scale: scale[row],
                    body: RigidBody::kinematic(),
                    collider: Some(colliders[row]),
                    velocity: None,
                    control: Some(control[row]),
                    children: Vec::new(),
                    parent_frame: None,
                });
            }
        }
    }
    let mut parents = ByEntity::new();
    let mut any_parent = false;
    for a in q(Q_PARENTS)? {
        let p = a.read::<u64>(ids.parent)?;
        for (e, parent) in a.entities().iter().zip(p.iter()) {
            if *parent == 0 {
                continue;
            }
            parents.insert(*e, *parent);
            any_parent = true;
        }
    }
    // The bodies a child collider can join: rigid bodies a controller
    // does not move (a controller moves its own shape alone).
    let mut joinable = ByEntity::new();
    let mut body_scales = ByEntity::new();
    let parent_of = |c| parents.get(c).map(Entity::from_bits);
    let transform_of = |p| {
        get(p, ids.transform)
            .ok()
            .and_then(|b| ids.transform_layout.decode::<Transform>(&b).ok())
    };
    for b in &mut scene.bodies {
        let under_bone = og_ecs::transform::under_parent_frame(b.entity, frames, parent_of);
        if under_bone || (any_parent && parent_of(b.entity).is_some()) {
            if under_bone && b.body.kind == crate::BODY_DYNAMIC {
                return Err(og_core::Error::new(
                    og_core::ErrorKind::Invalid,
                    "a bone-attached transform cannot have a dynamic og.RigidBody; use kinematic",
                ));
            }
            let mut prefix = parent_of(b.entity)
                .map(|p| og_ecs::transform::world_matrix(p, frames, parent_of, transform_of))
                .unwrap_or(Mat4::IDENTITY);
            if let Some(frame) = frames.get(&b.entity.to_bits()) {
                prefix *= *frame;
            }
            let local = (b.position, b.quaternion);
            // The frame's scale and rotation composed with the transform's,
            // as [`Body::local_of`] takes them apart: the body's own rotation
            // never changes its scale (a changed scale rebuilds the body).
            let (scale, rotation, _) = prefix.to_scale_rotation_translation();
            b.scale *= scale;
            b.quaternion = crate::unit(rotation * crate::unit(b.quaternion));
            b.position = prefix.transform_point3(b.position);
            b.parent_frame = Some(Parented {
                frame: prefix,
                local,
            });
        }
    }
    if any_parent {
        for (i, b) in scene.bodies.iter().enumerate() {
            body_scales.insert(b.entity, b.scale);
            if b.control.is_none() {
                joinable.insert(b.entity, i);
            }
        }
    }
    let static_archs: Vec<ArchetypeView<'_>> = q(Q_STATIC_COLLIDERS)?.collect();
    // The archetypes with a row that a parent or a bone may place or join to a body.
    let linked: Vec<bool> = static_archs
        .iter()
        .map(|a| {
            let framed = |e: &Entity| frames.contains_key(&e.to_bits());
            (any_parent && a.has(ids.parent.component))
                || (!frames.is_empty() && a.entities().iter().any(framed))
        })
        .collect();
    // A clean archetype is passed over only while no static is gone (`sync`
    // then looks for none): every other one holds the entities it did.
    let mut skip = synced_statics.filter(|synced| {
        static_archs.len() == synced.len()
            && static_archs
                .iter()
                .zip(&linked)
                .zip(*synced)
                .all(|((a, linked), prev)| {
                    if *linked {
                        prev.linked.is_some()
                    } else {
                        prev.written.is_some()
                            && a.len() == prev.len
                            && a.written(ids.collider) == prev.written.map(|w| w.1)
                    }
                })
    });
    let mut joined = false;
    let mut at = 0;
    while at < static_archs.len() {
        let a = &static_archs[at];
        let stamps = a.written(ids.transform).zip(a.written(ids.collider));
        if !linked[at]
            && let Some(synced) = skip
            && stamps.is_some()
            && stamps == synced[at].written
        {
            scene.static_runs.push(StaticRun {
                len: a.len(),
                written: stamps,
                ..StaticRun::default()
            });
            at += 1;
            continue;
        }
        let position = a.read::<Vec3>(ids.t_position)?;
        let quaternion = a.read::<Quat>(ids.t_quaternion)?;
        let scale = a.read::<Vec3>(ids.t_scale)?;
        let rows = ids.colliders(&mut kept.static_colliders, at, a)?;
        let first = scene.statics.len();
        scene.statics.reserve(a.len());
        for (row, (e, collider)) in a.entities().iter().zip(rows.iter().copied()).enumerate() {
            let mut own = (position[row], quaternion[row], scale[row]);
            if linked[at] {
                if any_parent
                    && let Some((i, (p, r, s))) =
                        ancestor_body(*e, own, &parents, &joinable, get, ids, frames)
                {
                    let body = &mut scene.bodies[i];
                    body.children.push(Child {
                        entity: *e,
                        position: p * body.scale,
                        quaternion: r,
                        scale: s * body.scale,
                        collider,
                    });
                    joined = true;
                    continue;
                }
                if parent_of(*e).is_some()
                    || og_ecs::transform::under_parent_frame(*e, frames, parent_of)
                {
                    let (s, r, p) =
                        og_ecs::transform::world_matrix(*e, frames, parent_of, transform_of)
                            .to_scale_rotation_translation();
                    own = (p, crate::unit(r), s);
                }
            }
            scene.statics.push(Static {
                entity: *e,
                position: own.0,
                quaternion: own.1,
                scale: own.2,
                collider,
            });
        }
        let statics = &scene.statics[first..];
        let run = StaticRun {
            len: statics.len(),
            written: stamps.filter(|_| !linked[at]),
            linked: linked[at].then(|| statics.iter().map(|s| s.entity).collect()),
            present: true,
        };
        if linked[at] && skip.is_some_and(|synced| !run.same_entities(&synced[at])) {
            // One left or joined: from the start, with every static.
            skip = None;
            scene.statics.clear();
            scene.static_runs.clear();
            scene.bodies.iter_mut().for_each(|b| b.children.clear());
            at = 0;
            continue;
        }
        scene.static_runs.push(run);
        at += 1;
    }
    if joined {
        for b in &mut scene.bodies {
            if b.children.len() > 1 {
                b.children.sort_unstable_by_key(|c| c.entity.to_bits());
            }
        }
    }
    for a in q(Q_TREADS)? {
        let rows: Vec<GroundTread> = ids.tread.read(&a)?;
        for (e, tread) in a.entities().iter().zip(rows) {
            scene.treads.insert(e.to_bits(), tread);
        }
    }
    // og.ContactHook: read directly from its pre-declared query.
    for a in q(Q_HOOKS)? {
        let rows: Vec<ContactHook> = ids.hook.read(&a)?;
        for (e, hook) in a.entities().iter().zip(rows) {
            scene.hooks.insert(e.to_bits(), hook);
        }
    }
    for a in q(Q_JOINTS)? {
        let rows: Vec<Joint> = ids.joint.read(&a)?;
        scene.joints.extend(a.entities().iter().copied().zip(rows));
    }
    for a in q(Q_JOINT_AXES)? {
        let rows: Vec<JointAxes> = ids.joint_axes.read(&a)?;
        for (e, axes) in a.entities().iter().zip(rows) {
            scene.joint_axes.insert(e.to_bits(), axes);
        }
    }
    for a in q(Q_VEHICLES)? {
        let rows: Vec<Vehicle> = ids.vehicle.read(&a)?;
        scene
            .vehicles
            .extend(a.entities().iter().copied().zip(rows));
    }
    // og.VehicleWheel children: joined to the nearest vehicle up their parent chain.
    if !scene.vehicles.is_empty() {
        let mut cars = ByEntity::new();
        for (i, (e, _)) in scene.vehicles.iter().enumerate() {
            cars.insert(*e, i);
        }
        let mut found: Vec<(u64, WheelChild)> = Vec::new();
        for a in q(Q_WHEELS)? {
            let rows: Vec<VehicleWheel> = ids.wheel.read(&a)?;
            for (&e, wheel) in a.entities().iter().zip(rows) {
                let own = (get)(e, ids.transform)
                    .ok()
                    .and_then(|b| ids.transform_layout.decode::<Transform>(&b).ok())
                    .map_or((Vec3::ZERO, Quat::IDENTITY, Vec3::ONE), |t| {
                        (t.position, t.quaternion, t.scale)
                    });
                if let Some((i, (p, _, _))) =
                    ancestor_body(e, own, &parents, &cars, get, ids, frames)
                {
                    let car = scene.vehicles[i].0;
                    let car_scale = body_scales.get(car).unwrap_or(Vec3::ONE);
                    found.push((
                        car.to_bits(),
                        WheelChild {
                            entity: e,
                            mount: if wheel.mount == Vec3::ZERO {
                                p
                            } else {
                                wheel.mount
                            } * car_scale,
                            wheel,
                        },
                    ));
                }
            }
        }
        for (car, w) in found {
            scene.wheels.entry(car).or_default().push(w);
        }
        for list in scene.wheels.values_mut() {
            list.sort_unstable_by_key(|w| w.entity.to_bits());
            list.truncate(MAX_WHEELS);
        }
    }
    let chains = any_parent.then_some(Chains {
        parents,
        get,
        ids,
        frames,
    });
    macro_rules! placed {
        ($index:expr, $rows:expr, $list:expr, $make:expr) => {
            for a in q($index)? {
                let position = a.read::<Vec3>(ids.t_position)?;
                let quaternion = a.read::<Quat>(ids.t_quaternion)?;
                let rows = $rows.read(&a)?;
                for (row, (e, c)) in a.entities().iter().zip(rows).enumerate() {
                    let (p, r) = match &chains {
                        Some(chains) => chains.place(*e, position[row], quaternion[row]),
                        None => (position[row], quaternion[row]),
                    };
                    $list.push($make(*e, p, r, c));
                }
            }
        };
    }
    placed!(Q_ROPES, ids.rope, scene.ropes, |e, p, _q, c| (e, p, c));
    placed!(Q_CLOTHS, ids.cloth, scene.cloths, |e, p, q, c| (e, p, q, c));
    placed!(Q_FLUIDS, ids.fluid, scene.fluids, |e, p, _q, c| (e, p, c));
    placed!(Q_SURFACES, ids.surface, scene.surfaces, |e, p, _q, c| (
        e, p, c
    ));
    placed!(Q_LINES, ids.line, scene.lines, |e, p, _q, c| (e, p, c));
    placed!(Q_RAGDOLLS, ids.ragdoll, scene.ragdolls, |e, p, q, c| (
        e, p, q, c
    ));
    placed!(Q_FLUIDS3, ids.fluid3, scene.fluids3, |e, p, _q, c| (
        e, p, c
    ));
    placed!(Q_SOFTS, ids.soft, scene.softs, |e, p, q, c| (e, p, q, c));
    og_core::sort::sort_by_key(&mut scene.softs, |s| s.0.to_bits());
    for a in q(Q_GARMENTS)? {
        let rows: Vec<Garment> = ids.garment.read(&a)?;
        scene
            .garments
            .extend(a.entities().iter().copied().zip(rows));
    }
    og_core::sort::sort_by_key(&mut scene.garments, |s| s.0.to_bits());
    for a in q(Q_FLOATS)? {
        let rows: Vec<Buoyancy> = ids.buoyancy.read(&a)?;
        scene.floats.extend(a.entities().iter().copied().zip(rows));
    }
    og_core::sort::sort_by_key(&mut scene.floats, |s| s.0.to_bits());
    for a in q(Q_LOCAL_FRAMES)? {
        let rows: Vec<LocalFrame> = ids.local_frame.read(&a)?;
        for (e, lf) in a.entities().iter().zip(rows) {
            scene.local_frames.push((e.to_bits(), lf));
        }
    }
    og_core::sort::sort_by_key(&mut scene.local_frames, |s| s.0);
    for &(_, lf) in &scene.local_frames {
        if lf.frame == 0 || scene.frame_transforms.contains_key(&lf.frame) {
            continue;
        }
        let fe = Entity::from_bits(lf.frame);
        if let Ok(bytes) = get(fe, ids.transform)
            && let Ok(t) = ids.transform_layout.decode::<Transform>(&bytes)
        {
            let pose = chains
                .as_ref()
                .map_or((t.position, crate::unit(t.quaternion)), |c| {
                    let (p, q) = c.place(fe, t.position, crate::unit(t.quaternion));
                    (p, crate::unit(q))
                });
            scene.frame_transforms.insert(lf.frame, pose);
        }
    }
    for (_, _, rope) in &scene.ropes {
        let e = Entity::from_bits(rope.end);
        if rope.end == 0 {
            continue;
        }
        if let Ok(bytes) = get(e, ids.transform)
            && let Ok(t) = ids.transform_layout.decode::<Transform>(&bytes)
        {
            let (p, _) = chains.as_ref().map_or((t.position, t.quaternion), |c| {
                c.place(e, t.position, t.quaternion)
            });
            scene.anchors.insert(rope.end, p);
        }
    }
    for (e, _, _) in &scene.fluids3 {
        if let Ok(bytes) = get(*e, ids.transform)
            && let Ok(t) = ids.transform_layout.decode::<Transform>(&bytes)
        {
            let (_, r) = chains.as_ref().map_or((t.position, t.quaternion), |c| {
                c.place(*e, t.position, t.quaternion)
            });
            scene.fluid_rotations.insert(e.to_bits(), r);
        }
    }
    Ok(scene)
}

/// Writes the moved bodies' poses back (dynamic bodies and controllers)
/// and the dynamic bodies' velocities; a dynamic body without an
/// `og.Velocity` gets one (applied when the system returns).
pub(crate) fn write_back(
    ctx: &mut SystemContext<'_>,
    ids: &Ids,
    scene: &Scene,
    out: &StepOut,
) -> Result<()> {
    let mut k = 0;
    for index in [Q_BODIES, Q_CHARACTERS, Q_PLATFORMERS] {
        for a in ctx.query(index)? {
            let n = a.len();
            let moved = &out.moved[k..k + n];
            if !moved.iter().any(Option::is_some) {
                k += n;
                continue;
            }
            if index == Q_BODIES
                && a.has(ids.v_linear.component)
                && moved.iter().any(|m| matches!(m, Some((_, _, Some(_)))))
            {
                let view = ctx.archetype_at(Q_BODY_VELOCITIES, a.archetype_index())?;
                let mut linear = view.write::<Vec3>(ids.v_linear)?;
                let mut angular = view.write::<Vec3>(ids.v_angular)?;
                for (row, m) in moved.iter().enumerate() {
                    if let Some((_, _, Some(v))) = m {
                        linear[row] = v.linear;
                        angular[row] = v.angular;
                    }
                }
            }
            let mut position = a.write::<Vec3>(ids.t_position)?;
            let mut quaternion = a.write::<Quat>(ids.t_quaternion)?;
            for row in 0..n {
                debug_assert_eq!(scene.bodies[k].entity, a.entities()[row]);
                if let Some((p, q, _)) = out.moved[k] {
                    let (p, q) = scene.bodies[k]
                        .local_of(p, q)
                        .unwrap_or((position[row], quaternion[row]));
                    position[row] = p;
                    quaternion[row] = q;
                }
                k += 1;
            }
        }
    }
    for (body, moved) in scene.bodies.iter().zip(&out.moved) {
        if let (None, Some((_, _, Some(v)))) = (body.velocity, moved)
            && body.control.is_none()
        {
            ctx.insert(body.entity, *v)?;
        }
    }
    Ok(())
}
