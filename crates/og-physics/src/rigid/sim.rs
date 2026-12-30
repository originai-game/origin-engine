//! The step and the scene queries, written once and compiled for each
//! profile: `dim3.rs` and `dim2.rs` include this file as their `sim` module,
//! with `rp` naming rapier3d's or rapier2d's prelude and the conversions
//! (`v`, `pose`, `unpose`, `angvel`, ...) defined beside it.

use super::{
    DIM, PROFILE_NAME, ShapeCastOptions, angvel, baked, cache, chunk_cache, field_chunk,
    field_stamps, flat, friction, from_heightfield, from_mesh, from_polyline, gyroscopic_builder,
    pose, primitive, principal_inertia, rp, set_gyroscopic, shape_fact, unangvel, unpose, unv, v,
    voxels,
};
use super::{
    VehicleState, ext, platformers, ragdoll_readout, ragdolls, vehicle_grounds, vehicle_readback,
    vehicles,
};
use crate::gather::{Body, Scene, Static, StaticRun};
use crate::schema::*;
use crate::stats::{Laps, Phase};
use crate::{ContactHook, MassProperties, OverlapDesc, PointOverlapDesc, ShapeDesc, Touch};
use crate::{
    QUERY_DYNAMIC, QUERY_FIXED, QUERY_KINEMATIC, QueryFilter, RaycastHit, SHAPE_CACHE_LIMIT,
    ShapeCastDesc, ShapeCastHit, ShapeKey, Shared, StepOut,
};
use og_core::glam::{Quat, Vec3};
use og_core::{Error, ErrorKind, IdMap, Result};
use og_ecs::Entity;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

#[path = "sleep.rs"]
mod sleep;

#[path = "sim/bodies.rs"]
mod bodies;
#[path = "sim/colliders.rs"]
mod colliders;
#[path = "sim/dump.rs"]
mod dump;
#[path = "sim/form.rs"]
mod form;
#[path = "sim/loads.rs"]
mod loads;
#[path = "sim/passed.rs"]
mod passed;
#[path = "sim/persist.rs"]
mod persist;
#[path = "sim/queries.rs"]
mod queries;
#[path = "sim/readback.rs"]
mod readback;
#[path = "sim/stepping.rs"]
mod stepping;

pub(crate) use bodies::*;
pub(crate) use colliders::*;
pub(crate) use form::*;
pub(crate) use loads::Loads;
use passed::Mover;
pub(crate) use persist::*;
pub(crate) use queries::*;
use readback::*;
pub(crate) use stepping::*;

fn invalid(what: &str, value: f32) -> Error {
    Error::new(
        ErrorKind::Invalid,
        format!("og.Collider.{what} must be finite and at least 0, got {value}"),
    )
}

/// The overlap (m) below which a slow, supported body counts as resting;
/// deeper, it keeps moving so the solver can push it out.
const REST_PENETRATION: f32 = 0.002;

/// `v` without the components its body's `lock` bits forbid.
fn unlocked(v: Velocity, lock: u32) -> Velocity {
    let keep = |bit: u32, x: f32| if lock & bit != 0 { 0.0 } else { x };
    Velocity {
        linear: Vec3::new(
            keep(LOCK_TRANSLATION_X, v.linear.x),
            keep(LOCK_TRANSLATION_Y, v.linear.y),
            keep(LOCK_TRANSLATION_Z, v.linear.z),
        ),
        angular: Vec3::new(
            keep(LOCK_ROTATION_X, v.angular.x),
            keep(LOCK_ROTATION_Y, v.angular.y),
            keep(LOCK_ROTATION_Z, v.angular.z),
        ),
    }
}

fn slow(v: &Velocity, limit: f32) -> bool {
    v.linear.length_squared() < limit * limit && v.angular.length_squared() < limit * limit
}

/// High bit in `Collider::user_data` tagging height-field chunk/stamp colliders
/// for O(1) filtering in `QueryPipeline` predicates (standalone static colliders
/// never carry a compound body entity in the upper 64 bits).
pub(crate) const USER_DATA_HEIGHTFIELD_BIT: u128 = 1u128 << 127;

fn entity_of(c: &rp::Collider) -> Entity {
    Entity::from_bits(c.user_data as u64)
}

/// Where point `p` of `manifold` is on the pair's first collider, `first`. A
/// part of a compound (one of a collider's instances) has a pose of its own.
pub(crate) fn contact_point(
    first: &rp::Collider,
    manifold: &rp::ContactManifold,
    p: &rp::TrackedContact<rp::ContactData>,
) -> Vec3 {
    let part = manifold.subshape_pos1();
    let on_first = part.map_or(p.local_p1, |part| part.transform_point(p.local_p1));
    unv(first.position().transform_point(on_first))
}

impl Sim {
    /// The collider component the collider of entity `e` on body `body` was
    /// built from and where its entity stands: position, rotation and scale.
    pub(super) fn placed(&self, e: u64, body: u64) -> Option<(&Collider, Vec3, Quat, Vec3)> {
        if let Some(s) = self.statics.get(&e) {
            return Some((&s.collider, s.position, s.quaternion, s.scale));
        }
        if let Some(t) = self.bodies.get(&e)
            && let Some(col) = &t.collider
        {
            return Some((col, t.position, t.quaternion, t.scale));
        }
        let kid = self.ext.compounds.get(&body)?;
        let kid = kid.iter().find(|k| k.entity == e)?;
        let (at, turn) = self
            .bodies
            .get(&body)
            .map_or((Vec3::ZERO, Quat::IDENTITY), |b| (b.position, b.quaternion));
        Some((
            &kid.collider,
            at + turn * kid.position,
            turn * kid.quaternion,
            kid.scale,
        ))
    }

    /// What the height field of `e` on `body` is made of at a world point of
    /// it, `normal` out of it ([`crate::PhysicsSystem::set_ground`]).
    pub(crate) fn ground_at(
        &self,
        e: u64,
        body: u64,
        point: Vec3,
        normal: Vec3,
    ) -> Option<crate::Ground> {
        let (col, at, turn, scale) = self.placed(e, body)?;
        if col.shape != SHAPE_HEIGHTFIELD {
            return None;
        }
        let kind = self.grounds.fields.get(&col.mesh)?;
        let rotation = turn * col.quaternion;
        let local = rotation.conjugate() * (point - at - turn * (col.offset * scale));
        Some((kind.at)(&crate::GroundPoint {
            at: local / scale,
            normal,
            rotation,
            scale,
        }))
    }

    /// The surface tag of the collider of `e` on `body` at a world point of
    /// it, `normal` out of it: its ground's there, else its own.
    fn tag(&self, e: u64, body: u64, point: Vec3, normal: Vec3) -> u32 {
        let Some((col, at, turn, scale)) = self.placed(e, body) else {
            return 0;
        };
        if matches!(col.shape, SHAPE_HEIGHTFIELD | SHAPE_VOXELS) {
            let rotation = turn * col.quaternion;
            let local = rotation.conjugate() * (point - at - turn * (col.offset * scale));
            let tag = if let Some(ground) = self.ground_at(e, body, point, normal) {
                ground.tag
            } else if let Ok(grid) = self.grounds.voxels.get(col.mesh) {
                let normal = rotation.conjugate() * normal;
                voxels::material(grid, local / scale.abs(), normal)
            } else {
                0
            };
            if tag != 0 {
                return tag;
            }
        }
        col.surface_tag
    }

    pub(crate) fn surface_tag_at(&self, c: &rp::Collider, point: Vec3, normal: Vec3) -> u32 {
        let (e, body) = (entity_of(c).to_bits(), body_of(c).to_bits());
        self.tag(e, body, point, normal)
    }

    /// The body of collider entity `e`: a compound child's parent, else `e`.
    fn body_entity(&self) -> impl Fn(u64) -> u64 + '_ {
        let compounds = self.ext.compounds.iter();
        let parents: BTreeMap<u64, u64> = compounds
            .flat_map(|(body, kids)| kids.iter().map(|k| (k.entity, *body)))
            .collect();
        move |e| match self.bodies.contains_key(&e) {
            true => e,
            false => parents.get(&e).copied().unwrap_or(e),
        }
    }

    /// Names the surfaces of `collisions`, after the step: only those that
    /// begin are asked, never every touching pair.
    pub(crate) fn name_surfaces(&self, collisions: &mut [CollisionStarted]) {
        let body = self.body_entity();
        for c in collisions {
            c.surface_tag_a = self.tag(c.a, body(c.a), c.point, c.normal);
            c.surface_tag_b = self.tag(c.b, body(c.b), c.point, -c.normal);
        }
    }

    /// `hits`, their surfaces named, as og.SurfaceContact has them.
    pub(crate) fn surface_contacts(&self, hits: &[CollisionStarted]) -> Vec<crate::SurfaceContact> {
        let body = self.body_entity();
        let moves = |e: u64| {
            let tracked = self.bodies.get(&body(e));
            tracked
                .and_then(|b| self.world.bodies.get(b.handle))
                .is_some_and(|b| b.is_dynamic())
        };
        let contact = |c: &CollisionStarted| {
            // CollisionStarted's normal and velocity are a's, towards b.
            let a = (c.a, c.surface_tag_a);
            let b = (c.b, c.surface_tag_b);
            let (own, other, normal, velocity) = match moves(c.b) && !moves(c.a) {
                true => (b, a, c.normal, -c.relative_velocity),
                false => (a, b, -c.normal, c.relative_velocity),
            };
            let along = velocity.dot(normal);
            crate::SurfaceContact {
                kind: crate::SURFACE_IMPACT,
                entity: own.0,
                other: other.0,
                point: c.point,
                normal,
                approach: -along,
                slip: velocity - normal * along,
                impulse: c.impulse,
                surface_tag: own.1,
                other_surface_tag: other.1,
                ..Default::default()
            }
        };
        hits.iter().map(contact).collect()
    }

    /// Fills in how deep each of `contacts` lies under water; a splash is at
    /// its surface. A bed and the ground drawn over it differ by a hair, so
    /// what lies just under a bed is as deep as the water a little above it.
    /// `places` as [`crate::water::at`] takes them.
    pub(crate) fn wade(
        &self,
        contacts: &mut [crate::SurfaceContact],
        places: &[(u64, Vec3)],
        waters: &[crate::WaterBody],
        seconds: f64,
    ) {
        let (surfaces, lines) = (&self.surfaces, &self.lines);
        for c in contacts {
            if c.kind == crate::SURFACE_SPLASH {
                continue;
            }
            let over = [0.0, 0.01, 0.04].into_iter().find_map(|up| {
                let at = c.point + Vec3::Y * up;
                crate::water::at(waters, surfaces, lines, places, at, seconds)
            });
            c.water_depth = over.map_or(0.0, |w| w.height - c.point.y);
        }
    }

    /// The entities whose og.WaterSurface or og.WaterLine has stepped, in
    /// entity order.
    pub(crate) fn water_fields(&self) -> Vec<u64> {
        let fields = self.surfaces.keys().chain(self.lines.keys());
        let fields: Vec<u64> = fields.copied().collect();
        og_core::sort::set(fields).into_iter().collect()
    }

    pub(crate) fn surface_tag_of_entity(&self, entity: Entity) -> u32 {
        let e = entity.to_bits();
        if let Some(s) = self.statics.get(&e) {
            return s.collider.surface_tag;
        }
        if let Some(t) = self.bodies.get(&e)
            && let Some(col) = t.collider
        {
            return col.surface_tag;
        }
        for kids in self.ext.compounds.values() {
            if let Some(kid) = kids.iter().find(|k| k.entity == e) {
                return kid.collider.surface_tag;
            }
        }
        0
    }
}

/// A body as the last tick left it: its rapier handle and the component
/// values physics last read or wrote. A component that no longer equals
/// these was changed by something else, and the rapier body follows it.
#[derive(Clone, Serialize, Deserialize)]
pub(crate) struct Tracked {
    pub(crate) handle: rp::RigidBodyHandle,
    body: RigidBody,
    collider: Option<Collider>,
    scale: Vec3,
    pub(crate) position: Vec3,
    quaternion: Quat,
    velocity: Option<Velocity>,
}

/// A compound child collider as the last build of its body placed it
/// ([`crate::gather::Child`], its entity by bits).
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub(crate) struct TrackedChild {
    entity: u64,
    position: Vec3,
    quaternion: Quat,
    scale: Vec3,
    collider: Collider,
}

impl TrackedChild {
    fn of(c: &crate::gather::Child) -> TrackedChild {
        TrackedChild {
            entity: c.entity.to_bits(),
            position: c.position,
            quaternion: c.quaternion,
            scale: c.scale,
            collider: c.collider,
        }
    }
}

/// Auxiliary per-entity simulation state (compound children, sleep rest counts,
/// contact hooks, vehicle drivetrains, soft bodies, garments, height-field
/// chunks, and water submersion), serialized directly as part of [`Sim`].
#[derive(Default, Serialize, Deserialize)]
pub(crate) struct SimExt {
    /// Each compound body's child colliders, by body entity, as built.
    pub(crate) compounds: IdMap<u64, Vec<TrackedChild>>,
    /// The ticks each awake dynamic body has rested in a row, by entity,
    /// while sleep is on ([`sleep`]); none at 0. [`sleep::SLEPT`] for one
    /// that fell asleep in the last tick.
    pub(crate) still: IdMap<u64, u32>,
    /// Whether some collider has its contact hooks on ([`sync_hooks`]).
    pub(crate) hooked: bool,
    /// What a vehicle keeps beyond its controller, by entity: its
    /// gearbox (drivetrain model) and the og.VehicleWheel children it was
    /// built with; none for an arcade car on its four implicit wheels.
    pub(crate) vehicles: IdMap<u64, VehicleExt>,
    /// The soft volumes' points and surfaces, by entity (og.SoftBody).
    pub(crate) softs: IdMap<u64, crate::softbody::SoftState>,
    /// The garments' points and edges, by entity (og.Garment).
    pub(crate) garments: IdMap<u64, crate::garment::GarmentState>,
    /// Each static height-field collider built from multiple colliders (chunks
    /// per [`crate::FIELD_CHUNK`] and/or a trailing cliff-stamps triangle mesh),
    /// by entity: its height-field collider(s) in chunk order (the first is its
    /// [`TrackedStatic::handle`]), followed by the stamps collider when present.
    /// Each voxel collider's chunks too, an empty one's handle invalid.
    pub(crate) fields: IdMap<u64, Vec<rp::ColliderHandle>>,
    /// The bodies near each og.Water's surface and which side of it they
    /// were on ([`crate::water::Under`]).
    pub(crate) under: crate::water::Under,
    /// The waves things raise on each og.Water, by entity.
    pub(crate) waves: IdMap<u64, crate::water::Waves>,
    /// Derived local hull samples, invalidated by collider geometry, never saved.
    #[serde(skip)]
    pub(crate) water_hulls: super::ext::HullCache,
    /// Snapshot of the last tick's `og.ContactHook` map, so a query or an
    /// origin shift (`Sim::shift`) preserves one-way/ignore filtering when
    /// refreshing sleeping contacts.
    pub(crate) last_hooks: IdMap<u64, ContactHook>,
    /// Previous-tick world poses of active `og.LocalFrame` reference frame
    /// entities, persisted so inertial carry is deterministic across snapshots.
    pub(crate) frame_poses: BTreeMap<u64, (Vec3, Quat)>,
    /// What has been pressed into the soft ground, how deep each thing stands
    /// in it, and who trod last with the left foot.
    pub(crate) marks: og_env::marks::Marks,
    pub(crate) sunk: IdMap<u64, f32>,
    /// How far each character has settled into it.
    pub(crate) settled: IdMap<u64, f32>,
    pub(crate) left: BTreeSet<u64>,
}

impl Clone for SimExt {
    fn clone(&self) -> Self {
        Self {
            compounds: self.compounds.clone(),
            still: self.still.clone(),
            hooked: self.hooked,
            vehicles: self.vehicles.clone(),
            softs: self.softs.clone(),
            garments: self.garments.clone(),
            fields: self.fields.clone(),
            under: self.under.clone(),
            waves: self.waves.clone(),
            water_hulls: super::ext::HullCache::default(),
            last_hooks: self.last_hooks.clone(),
            frame_poses: self.frame_poses.clone(),
            marks: self.marks.clone(),
            sunk: self.sunk.clone(),
            settled: self.settled.clone(),
            left: self.left.clone(),
        }
    }
}

/// A vehicle's state beyond its controller ([`SimExt::vehicles`]).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub(crate) struct VehicleExt {
    pub(crate) gearbox: crate::drivetrain::Gearbox,
    /// Its controls as it last ran with them ([`controls`]): asleep, it wakes
    /// when they are others.
    pub(crate) controls: [f32; 4],
    /// Wheel identities and current mount/radius/rest, for canonical save records.
    pub(crate) wheels: Vec<(u64, [u32; 5])>,
}

/// What a driver does with a car, throttle first.
pub(crate) fn controls(v: &Vehicle) -> [f32; 4] {
    [v.throttle, v.steer, v.brake, v.handbrake]
}

/// A static collider (no body) as the last tick left it.
#[derive(Clone, Serialize, Deserialize)]
pub(crate) struct TrackedStatic {
    pub(crate) handle: rp::ColliderHandle,
    pub(crate) collider: Collider,
    scale: Vec3,
    position: Vec3,
    quaternion: Quat,
}

/// The rapier world kept between ticks (contacts, warm starts, broad
/// phase), with what each entity's components were when physics last
/// touched them. Saved whole in the world's `og.physics` state block.
#[derive(Default, Serialize, Deserialize)]
pub(crate) struct Sim {
    pub(crate) world: rp::PhysicsWorld,
    pub(crate) bodies: IdMap<u64, Tracked>,
    pub(crate) statics: IdMap<u64, TrackedStatic>,
    /// The fixed body world-anchored joints attach to.
    pub(crate) ground: Option<rp::RigidBodyHandle>,
    pub(crate) joints: IdMap<u64, ext::TrackedJoint>,
    pub(crate) vehicles: IdMap<u64, VehicleState>,
    pub(crate) ropes: IdMap<u64, crate::xpbd::RopeState>,
    pub(crate) cloths: IdMap<u64, crate::xpbd::ClothState>,
    pub(crate) fluids: IdMap<u64, crate::fluid::FluidState>,
    pub(crate) surfaces: IdMap<u64, crate::water::SurfaceState>,
    pub(crate) lines: IdMap<u64, crate::water::LineState>,
    pub(crate) ragdolls: IdMap<u64, super::RagdollState>,
    pub(crate) fluids3: IdMap<u64, crate::fluid::Fluid3State>,
    /// Per og.WaterSurface and og.Water, the bodies that cut it in the last
    /// ticks, for the renderer's ripples, wakes and hull wave suppression:
    /// not world state (never saved, never read by the tick).
    #[serde(skip)]
    pub(crate) wakes: IdMap<u64, crate::water::Wakes>,
    /// The scene's static colliders, by archetype, as the last [`sync`]
    /// left `statics` and the rapier world in line with them
    /// ([`Scene::static_runs`]): the next one passes over the archetypes
    /// nothing wrote since. Not world state (never saved): a simulation
    /// that was loaded has none, and its next sync reads every static.
    /// (A shift of the origin writes the columns it moves.)
    #[serde(skip)]
    pub(crate) static_runs: Vec<StaticRun>,
    /// [`Shared::ground`] as the last step or query took it (never saved
    /// here).
    #[serde(skip)]
    pub(crate) grounds: crate::Grounds,
    /// What the last step moved ([`Self::passed`]): not world state, for
    /// whoever asks in the tick of that step.
    #[serde(skip)]
    movers: passed::Movers,
    pub(crate) ext: SimExt,
}

impl Sim {
    /// Whether this simulation holds an entity and none of them is alive:
    /// everything it simulated was despawned (a restart), so what it keeps
    /// (its arenas' order, islands, contacts) belongs to no live world.
    pub(crate) fn outlived(&self, alive: &dyn Fn(u64) -> bool) -> bool {
        let mut held = self
            .bodies
            .keys()
            .chain(self.statics.keys())
            .chain(self.joints.keys())
            .chain(self.vehicles.keys())
            .chain(self.ropes.keys())
            .chain(self.cloths.keys())
            .chain(self.fluids.keys())
            .chain(self.surfaces.keys())
            .chain(self.lines.keys())
            .chain(self.ragdolls.keys())
            .chain(self.fluids3.keys())
            .chain(self.ext.softs.keys())
            .chain(self.ext.garments.keys())
            .peekable();
        held.peek().is_some() && !held.any(|&e| alive(e))
    }

    /// Point solvers run after the rigid readback. Publish their impulses
    /// too, otherwise the next ECS sync would overwrite the new velocities.
    pub(crate) fn read_point_reactions(&mut self, scene: &Scene, out: &mut StepOut) {
        let mut displaced = false;
        for (i, body) in scene.bodies.iter().enumerate() {
            if !simulated(body) {
                continue;
            }
            let Some(tracked) = self.bodies.get_mut(&body.entity.to_bits()) else {
                continue;
            };
            let rb = &self.world.bodies[tracked.handle];
            if rb.is_sleeping() {
                // It answers in the next step ([`Loads`]); it does not move.
                continue;
            }
            let velocity = unlocked(
                Velocity {
                    linear: unv(rb.linvel()),
                    angular: unangvel(rb.angvel()),
                },
                body.body.lock,
            );
            let (p, q) = unpose(rb.position(), body.position);
            if tracked.velocity == Some(velocity)
                && tracked.position == p
                && tracked.quaternion == q
            {
                continue;
            }
            displaced |= tracked.position != p || tracked.quaternion != q;
            tracked.velocity = Some(velocity);
            tracked.position = p;
            tracked.quaternion = q;
            out.moved[i] = Some((p, q, Some(velocity)));
        }
        if displaced {
            self.refresh_query_bounds();
        }
    }

    /// Clones simulation state for zero-copy in-process rollback: every
    /// `SharedShape` (`TriMesh`, `HeightField`, `ConvexPolyhedron`, `Polyline`)
    /// is shared via `Arc::clone()` with zero mesh serialization or rebuild.
    pub(crate) fn clone_for_rollback(&self) -> Sim {
        let mut world = rp::PhysicsWorld::default();
        world.gravity = self.world.gravity;
        world.integration_parameters = self.world.integration_parameters;
        world.islands = self.world.islands.clone();
        world.broad_phase = self.world.broad_phase.clone();
        world.narrow_phase = self.world.narrow_phase.clone();
        world.bodies = self.world.bodies.clone();
        world.colliders = self.world.colliders.clone();
        world.impulse_joints = self.world.impulse_joints.clone();
        world.multibody_joints = self.world.multibody_joints.clone();
        world.soft_bodies = self.world.soft_bodies.clone();
        let mut ext = self.ext.clone();
        ext.water_hulls = super::ext::HullCache::default();
        Sim {
            world,
            bodies: self.bodies.clone(),
            statics: self.statics.clone(),
            ground: self.ground,
            joints: self.joints.clone(),
            vehicles: self.vehicles.clone(),
            ropes: self.ropes.clone(),
            cloths: self.cloths.clone(),
            fluids: self.fluids.clone(),
            surfaces: self.surfaces.clone(),
            lines: self.lines.clone(),
            ragdolls: self.ragdolls.clone(),
            fluids3: self.fluids3.clone(),
            wakes: IdMap::new(),
            static_runs: Vec::new(),
            grounds: self.grounds.clone(),
            movers: passed::Movers::default(),
            ext,
        }
    }

    /// Whether this is the 2D profile (points stay in their entity's plane).
    pub(crate) fn flat(&self) -> bool {
        super::DIM == 2
    }

    /// og.Physics.gravity as the last step applied it.
    pub(crate) fn gravity(&self) -> Vec3 {
        unv(self.world.gravity)
    }

    /// Moves everything the simulation keeps in the world by `s.d`
    /// (og.WorldOrigin, R12), in place: every body's pose (a kinematic
    /// body's target with it) and every parentless collider's, the joints
    /// anchored to the world (the ground body stays at the zero), what each
    /// entity's components were (in its Transform frame), vehicles' wheel
    /// points, and the points of ropes, cloths, fluids, soft volumes and
    /// ragdoll targets. Contacts, warm starts and islands are relative to
    /// the bodies and stay; the broad phase refits to the moved colliders
    /// on the next step, as for any move, in handle order.
    pub(crate) fn shift(&mut self, s: &og_ecs::Shift) {
        self.movers = passed::Movers::default();
        let moved = |p: Vec3| s.moved(p);
        let rpm = |t: rp::Vector| v(moved(unv(t)));
        let ground = self.ground;
        let w = &mut self.world;
        let asleep: Vec<_> = w
            .bodies
            .iter()
            .filter(|(_, rb)| rb.is_dynamic() && rb.is_sleeping())
            .map(|(h, rb)| (h, rb.linvel(), rb.angvel()))
            .collect();
        for (h, rb) in w.bodies.iter_mut() {
            if Some(h) == ground {
                continue;
            }
            let kinematic = rb.body_type() == rp::RigidBodyType::KinematicPositionBased;
            let next = *rb.next_position();
            let mut at = *rb.position();
            at.translation = rpm(at.translation);
            rb.set_position(at, false);
            if kinematic {
                let mut to = next;
                to.translation = rpm(to.translation);
                rb.set_next_kinematic_position(to);
            }
        }
        for (_, c) in w.colliders.iter_mut() {
            if c.parent().is_none() {
                let mut at = *c.position();
                at.translation = rpm(at.translation);
                c.set_position(at);
            }
        }
        // Always update body-attached collider world poses right away, even
        // when no body is asleep, so saves/queries immediately after a shift
        // see the shifted poses.
        w.bodies
            .propagate_modified_body_positions_to_colliders(&mut w.colliders);
        // Rapier wakes every contact partner of a collider whose pose
        // changed, so a whole resting world would wake at the shift. Refresh
        // broad-phase/contacts using the active ContactHook snapshot so
        // one-way and ignore rules stay intact, then restore sleep.
        if !asleep.is_empty() {
            if self.ext.last_hooks.is_empty() {
                w.detect_collisions(&(), &());
            } else {
                w.detect_collisions(&Hooks(&self.ext.last_hooks), &());
            }
            for (h, linear, angular) in asleep {
                let rb = &mut w.bodies[h];
                rb.sleep();
                // What ropes and cloth answered it with, for the next step.
                rb.set_linvel(linear, false);
                rb.set_angvel(angular, false);
            }
        }
        self.refresh_query_bounds();
        self.static_runs.clear();
        ext::shift_joints(self, s);
        for (_, t) in self.bodies.iter_mut() {
            t.position = moved(t.position);
        }
        for (_, t) in self.statics.iter_mut() {
            t.position = moved(t.position);
        }
        for (_, v) in self.vehicles.iter_mut() {
            v.shift(s);
        }
        let points = |p: &mut Vec<Vec3>| p.iter_mut().for_each(|p| *p = moved(*p));
        for (_, r) in self.ropes.iter_mut() {
            points(&mut r.points);
        }
        for (_, c) in self.cloths.iter_mut() {
            points(&mut c.points);
        }
        for (_, f) in self.fluids.iter_mut() {
            for p in &mut f.positions {
                *p = moved(p.extend(0.0)).truncate();
            }
        }
        for (_, f) in self.fluids3.iter_mut() {
            points(&mut f.positions);
        }
        for (_, r) in self.ragdolls.iter_mut() {
            r.shift(s);
        }
        for (_, b) in self.ext.softs.iter_mut() {
            points(&mut b.points);
        }
        for (_, g) in self.ext.garments.iter_mut() {
            points(&mut g.points);
            points(&mut g.targets);
        }
        for (p, _) in self.ext.frame_poses.values_mut() {
            *p = moved(*p);
        }
        if !self.ext.marks.is_empty() {
            self.ext.marks.shift(moved);
        }
    }

    /// The solid colliders `entity` touches, each pair's points as one.
    pub(crate) fn contacts(&self, entity: Entity) -> Vec<Touch> {
        let w = &self.world;
        let key = entity.to_bits();
        let own: Vec<rp::ColliderHandle> = if let Some(t) = self.bodies.get(&key) {
            (w.bodies.get(t.handle)).map_or_else(Vec::new, |rb| rb.colliders().to_vec())
        } else if let Some(chunks) = self.ext.fields.get(&key) {
            chunks.clone()
        } else if let Some(t) = self.statics.get(&key) {
            vec![t.handle]
        } else {
            (w.colliders.iter())
                .filter_map(|(h, c)| (entity_of(c) == entity).then_some(h))
                .collect()
        };
        self.touches(own.into_iter().flat_map(|h| {
            w.narrow_phase
                .contact_pairs_with(h)
                .map(move |pair| (pair, h))
        }))
    }

    /// Visit the narrow phase once, including sleeping pairs. A newly placed
    /// collider need not exist in the physics world until the next step.
    pub(crate) fn contacts_for(&self, include: &dyn Fn(Entity) -> bool) -> Vec<Touch> {
        let w = &self.world;
        self.touches(w.narrow_phase.contact_pairs().flat_map(|pair| {
            [pair.collider1, pair.collider2]
                .into_iter()
                .filter(|&h| include(entity_of(&w.colliders[h])))
                .map(move |h| (pair, h))
        }))
    }

    fn touches<'a>(
        &self,
        pairs: impl Iterator<Item = (&'a rp::ContactPair, rp::ColliderHandle)>,
    ) -> Vec<Touch> {
        let mut touches = Vec::new();
        for (pair, mine) in pairs {
            let other = if mine == pair.collider1 {
                pair.collider2
            } else {
                pair.collider1
            };
            if in_touch(pair, &self.world)
                && let Some(touch) = self.touch(pair, mine, other)
            {
                touches.push((touch, mine, other));
            }
        }
        // Two entities may touch with several colliders (a terrain's chunks).
        og_core::sort::sort_by_key(&mut touches, |(t, h, theirs)| {
            let entities = (t.collider.to_bits(), t.other.to_bits());
            (entities, h.into_raw_parts(), theirs.into_raw_parts())
        });
        touches.into_iter().map(|t| t.0).collect()
    }

    fn touch(
        &self,
        pair: &rp::ContactPair,
        mine: rp::ColliderHandle,
        theirs: rp::ColliderHandle,
    ) -> Option<Touch> {
        let w = &self.world;
        let first = w.colliders.get(pair.collider1)?;
        let (c, other) = (w.colliders.get(mine)?, w.colliders.get(theirs)?);
        // Impulses on collider 1.
        let (mut push, mut drag) = (Vec3::ZERO, Vec3::ZERO);
        let (mut pressed, mut weighed) = (0.0, Vec3::ZERO);
        let (mut count, mut sum, mut facing) = (0.0, Vec3::ZERO, Vec3::ZERO);
        for m in pair.solver_manifolds() {
            let normal = unv(m.data.normal);
            // The solver takes a manifold's contacts so many at a time.
            for group in m.data.solver_contacts.chunks(rp::MAX_MANIFOLD_POINTS) {
                let points = (group.iter()).filter_map(|s| {
                    m.points
                        .get((s.contact_id[0] & !rp::NEW_CONTACT_BIT) as usize)
                });
                for p in points.clone() {
                    let (point, impulse) = (contact_point(first, m, p), p.data.impulse);
                    push -= normal * impulse;
                    pressed += impulse;
                    weighed += point * impulse;
                    count += 1.0;
                    sum += point;
                    facing -= normal;
                }
                drag += friction(normal, points.map(|p| &p.data));
            }
        }
        if count == 0.0 {
            return None;
        }
        let point = if pressed > 0.0 {
            weighed / pressed
        } else {
            sum / count
        };
        let side = if mine == pair.collider1 { 1.0 } else { -1.0 };
        let normal = push.try_normalize().or(facing.try_normalize())? * side;
        let moves = |c: &rp::Collider| {
            let rb = c.parent().and_then(|h| w.bodies.get(h));
            rb.map_or(Vec3::ZERO, |rb| unv(rb.velocity_at_point(v(point))))
        };
        let velocity = moves(c) - moves(other);
        let per_second = 1.0 / w.integration_parameters.dt;
        Some(Touch {
            collider: entity_of(c),
            other: entity_of(other),
            other_body: body_of(other),
            point,
            normal,
            force: push.length() * per_second,
            friction: drag * side * per_second,
            slip: velocity - normal * velocity.dot(normal),
            surface_tag: self.surface_tag_at(c, point, normal),
            other_surface_tag: self.surface_tag_at(other, point, normal),
        })
    }

    /// The solver's computed mass properties for `entity`'s body.
    pub(crate) fn mass_properties(&self, entity: u64) -> Option<MassProperties> {
        let t = self.bodies.get(&entity)?;
        let rb = self.world.bodies.get(t.handle)?;
        Some(MassProperties {
            mass: rb.mass(),
            center_of_mass: unv(rb.center_of_mass()),
            inertia: principal_inertia(rb),
        })
    }

    /// World-space linear velocity of `entity`'s body at world point `point`.
    pub(crate) fn velocity_at_point(&self, entity: u64, point: Vec3) -> Option<Vec3> {
        let t = self.bodies.get(&entity)?;
        let rb = self.world.bodies.get(t.handle)?;
        Some(unv(rb.velocity_at_point(v(flat(point)))))
    }
}
