//! The physics beyond rigid bodies seen from game code (the E5 round):
//! the pushes (`og.physics.applyForce`, `applyImpulse`, `applyTorque`,
//! `applyTorqueImpulse`), the readouts of the last step (`og.physics.ropePoints`, `clothPoints`,
//! `fluidParticles`, `waterHeight`, `vehicleWheels`, `ragdollPose`), what
//! the last step cost (`stats`), the ragdoll rig (`setRagdollRig`,
//! `ragdollRigFromSkeleton`), and drawing a
//! ragdoll: a model posed by og-anim whose entity has a rig made from its
//! skeleton is drawn with its joints blended towards the bones' bodies by
//! og.Ragdoll.blend. Rigs are assets, like meshes: kept by the engine and
//! given again to a reloaded world's physics.

use crate::engine::{Engine, engine, running};
use crate::host::wire::{
    self, BonePose, PhysicsPhase, PhysicsStats, RagdollBoneDesc, RagdollRigDesc, SoftBodyPoints,
    ToJson, WheelPose, record,
};
use crate::present::extract::RenderState;
use glam::{Mat4, Quat, Vec3};
use og_ecs::{Entity, World};
use og_physics::{PhysicsSystem, RagdollBone, RagdollRig};

mod environment;
mod ragdoll;
pub(crate) use environment::{
    Reader, enable_env, env_reads, grant_mounted, schedule_env, water_over,
};
pub use environment::{og_physics_breaking_water, og_physics_water, og_physics_water_height};
pub(crate) use ragdoll::{
    KeptRig, blend_ragdoll, draw_ragdolls, schedule_ragdoll_targets, simulated_nodes,
};
pub use ragdoll::{
    og_physics_apply_ragdoll_impulse, og_physics_ragdoll_rig_from_skeleton,
    og_physics_set_ragdoll_rig,
};

// Data: Physika 6f44e4c, cloth/python/physika_fabrics.py (MIT OR Apache-2.0,
// Copyright (c) 2026 Nullframe, Inc., third_party/physika/LICENSE-MIT).
pub fn og_physics_fabric(world: u32, kind: u32) -> Result<wire::Fabric, String> {
    engine(world)?;
    // Mean directional energy at equal strain (stretch) or curvature (bend).
    let (density, stiffness, bending, friction) = match kind {
        0 => (
            0.081,
            (3726. + 1557.) / 2.,
            (5.492e-6 + 2.158e-6) / 2.,
            0.45,
        ),
        1 => (0.3536, 5810., 26.77e-6, 0.207),
        2 => (0.1255, 2363., 0.6472e-6, 0.205),
        3 => (
            0.088,
            (2582. + 1762.) / 2.,
            (3.432e-6 + 1.177e-6) / 2.,
            0.22,
        ),
        4 => (0.65, 5000., 124.55e-6, 0.4),
        5 => (1.1, 2000., 222e-6, 0.8),
        _ => return Err(format!("{kind} is none of og.FABRIC_*")),
    };
    Ok(wire::Fabric {
        density,
        stiffness,
        bending,
        friction,
    })
}

fn physics(eng: &Engine) -> Result<PhysicsSystem, String> {
    eng.state
        .borrow()
        .physics
        .clone()
        .ok_or_else(|| "this engine has no physics".to_string())
}

fn entity(e: f64) -> Result<Entity, String> {
    if e.fract() != 0.0 || !(0.0..9_007_199_254_740_992.0).contains(&e) {
        return Err(format!("{e} is not an entity"));
    }
    Ok(Entity::from_bits(e as u64))
}

/// A readout of the last step for `e`, refused with `what` when it has none.
fn readout<T, W: ToJson>(
    world: u32,
    e: f64,
    what: &str,
    read: impl FnOnce(&PhysicsSystem, Entity) -> Option<T>,
    wire: impl FnOnce(T) -> W,
) -> Result<W, String> {
    (|| {
        let eng = engine(world)?;
        let p = physics(&eng)?;
        let e = entity(e)?;
        read(&p, e).map(wire).ok_or_else(|| {
            format!(
                "entity {} has no {what} (or it has not stepped yet)",
                e.to_bits()
            )
        })
    })()
}

/// A push for `e`'s body, refused for an entity without an og.RigidBody
/// (inside a system as outside: archetype membership needs no declaration).
fn push(
    world: u32,
    e: f64,
    (name, value): (&str, &[u8]),
    point: Option<&[u8]>,
    apply: impl FnOnce(&PhysicsSystem, Entity, Vec3, Option<Vec3>) -> og_core::Result<()>,
) -> Result<(), String> {
    (|| {
        let eng = engine(world)?;
        let p = physics(&eng)?;
        let e = entity(e)?;
        let has_body = if let Some(f) = running(world) {
            // SAFETY: the frame is published while its system runs.
            let ctx = unsafe { f.ctx() };
            let id = ctx.id_by_name("og.RigidBody").map_err(|e| e.to_string())?;
            ctx.components_of(e).is_ok_and(|c| c.contains(&id))
        } else {
            let w = eng.world_ref()?;
            let id = w.id_by_name("og.RigidBody").map_err(|e| e.to_string())?;
            w.components_of(e).is_ok_and(|c| c.contains(&id))
        };
        if !has_body {
            return Err(format!(
                "entity {} has no og.RigidBody to push",
                e.to_bits()
            ));
        }
        let vector: Vec3 = wire::decode(Some(value), name)?;
        let point = point
            .map(|p| wire::decode::<Vec3>(Some(p), "point"))
            .transpose()?;
        apply(&p, e, vector, point).map_err(|e| e.to_string())
    })()
}

pub fn og_physics_resize_character(
    world: u32,
    e: f64,
    height: f64,
    radius: f64,
) -> Result<bool, String> {
    let eng = engine(world)?;
    let p = physics(&eng)?;
    let e = entity(e)?;
    if let Some(f) = running(world) {
        // SAFETY: the frame is published while this system runs.
        let ctx = unsafe { f.ctx() };
        let one_way_mask = if let Ok(pc) = ctx.get::<og_physics::PlatformerController>(e) {
            pc.one_way_mask
        } else if ctx.get::<og_physics::CharacterController>(e).is_ok() {
            0
        } else {
            return Err("resizeCharacter requires a character controller".into());
        };
        let c = ctx
            .get::<og_physics::Collider>(e)
            .map_err(|e| e.to_string())?;
        let mat = ctx.matrix_world(e).map_err(|e| e.to_string())?;
        let (scale, quaternion, position) = mat.to_scale_rotation_translation();
        let frame = og_physics::Transform {
            position,
            quaternion,
            scale,
        };
        let Some(c) = p
            .tick_query()
            .map_err(|e| e.to_string())?
            .resized_character_with_one_way(e, frame, c, height as f32, radius as f32, one_way_mask)
            .map_err(|e| e.to_string())?
        else {
            return Ok(false);
        };
        ctx.set(e, c).map_err(|e| e.to_string())?;
        Ok(true)
    } else {
        og_physics::resize_character(&mut *eng.world()?, &p, e, height as f32, radius as f32)
            .map_err(|e| e.to_string())
    }
}

pub fn og_physics_apply_force(
    world: u32,
    e: f64,
    force: &[u8],
    point: Option<&[u8]>,
) -> Result<(), String> {
    push(world, e, ("force", force), point, |p, e, v, at| {
        p.apply_force(e, v, at)
    })
}

pub fn og_physics_apply_impulse(
    world: u32,
    e: f64,
    impulse: &[u8],
    point: Option<&[u8]>,
) -> Result<(), String> {
    push(world, e, ("impulse", impulse), point, |p, e, v, at| {
        p.apply_impulse(e, v, at)
    })
}

pub fn og_physics_apply_torque(world: u32, e: f64, torque: &[u8]) -> Result<(), String> {
    push(world, e, ("torque", torque), None, |p, e, v, _| {
        p.apply_torque(e, v)
    })
}

pub fn og_physics_apply_torque_impulse(world: u32, e: f64, torque: &[u8]) -> Result<(), String> {
    push(world, e, ("torque", torque), None, |p, e, v, _| {
        p.apply_torque_impulse(e, v)
    })
}

pub fn og_physics_rope_points(world: u32, e: f64) -> Result<Vec<glam::Vec3>, String> {
    readout(world, e, "og.Rope", |p, e| p.rope_points(e), |pts| pts)
}

pub fn og_physics_cloth_points(world: u32, e: f64) -> Result<Vec<glam::Vec3>, String> {
    readout(world, e, "og.Cloth", |p, e| p.cloth_points(e), |c| c.points)
}

pub fn og_physics_garment_points(world: u32, e: f64) -> Result<Vec<glam::Vec3>, String> {
    readout(
        world,
        e,
        "og.Garment",
        |p, e| p.garment_points(e),
        |g| g.points,
    )
}

pub fn og_physics_soft_body_points(
    world: u32,
    e: f64,
) -> Result<crate::host::wire::SoftBodyPoints, String> {
    readout(
        world,
        e,
        "og.SoftBody",
        |p, e| p.soft_body_points(e),
        |s| SoftBodyPoints {
            points: s.points,
            indices: s.indices,
        },
    )
}

pub fn og_physics_fluid_overlaps(
    world: u32,
    e: f64,
    min: &[u8],
    max: &[u8],
) -> Result<bool, String> {
    let min: glam::Vec2 = wire::decode(Some(min), "min")?;
    let max: glam::Vec2 = wire::decode(Some(max), "max")?;
    if !min.is_finite() || !max.is_finite() || !min.cmplt(max).all() {
        return Err("fluidOverlaps needs finite min < max on both axes".into());
    }
    readout(
        world,
        e,
        "og.Fluid2D",
        |p, e| p.fluid_overlaps(e, min, max),
        |hit| hit,
    )
}

pub fn og_physics_fluid_particles(world: u32, e: f64) -> Result<Vec<glam::Vec2>, String> {
    readout(
        world,
        e,
        "og.Fluid2D",
        |p, e| p.fluid_particles(e),
        |pts| pts,
    )
}

pub fn og_physics_fluid3d_particles(world: u32, e: f64) -> Result<Vec<glam::Vec3>, String> {
    readout(
        world,
        e,
        "og.Fluid3D",
        |p, e| p.fluid3d_particles(e),
        |pts| pts,
    )
}

pub fn og_physics_vehicle_wheels(
    world: u32,
    e: f64,
) -> Result<Vec<crate::host::wire::WheelPose>, String> {
    // A car og.traffic carries along: physics turns no wheel of it.
    if let Ok(eng) = engine(world)
        && let Some(wheels) = entity(e)
            .ok()
            .and_then(|e| crate::bind::traffic::wheels(&eng, e))
    {
        return Ok(wheels);
    }
    readout(
        world,
        e,
        "og.Vehicle",
        |p, e| p.vehicle_wheels(e),
        |wheels| {
            wheels
                .into_iter()
                .map(|w| WheelPose {
                    position: w.position,
                    quaternion: w.quaternion,
                    steering: w.steering,
                    contact: w.contact,
                    slip: w.slip,
                    side_speed: w.side_speed,
                    entity: w.entity,
                    suspension_compression: w.suspension_compression,
                    load: w.load,
                    contact_point: w.contact_point,
                    contact_normal: w.contact_normal,
                    ground_entity: w.ground_entity,
                    angular_velocity: w.angular_velocity,
                    sunk: w.sunk,
                })
                .collect::<Vec<_>>()
        },
    )
}

pub fn og_physics_sunk(world: u32, e: f64) -> Result<f32, String> {
    (|| Ok(physics(&*engine(world)?)?.sunk(entity(e)?)))()
}

pub fn og_physics_pressed(world: u32, point: &[u8]) -> Result<f32, String> {
    (|| {
        let point: Vec3 = wire::decode(Some(point), "point")?;
        Ok(physics(&*engine(world)?)?.pressed(point))
    })()
}

pub fn og_physics_lay_track(world: u32, ground: f64, track: Option<&[u8]>) -> Result<(), String> {
    (|| {
        let t: wire::GroundTrackDesc = wire::decode(track, "track")?;
        let physics = physics(&*engine(world)?)?;
        physics
            .lay_track(entity(ground)?, &t.points, t.width, t.load)
            .map_err(|e| e.to_string())
    })()
}

pub fn og_physics_ragdoll_pose(
    world: u32,
    e: f64,
) -> Result<Vec<crate::host::wire::BonePose>, String> {
    readout(
        world,
        e,
        "og.Ragdoll",
        |p, e| p.ragdoll_pose(e),
        |bones| {
            bones
                .into_iter()
                .map(|(position, quaternion)| BonePose {
                    position,
                    quaternion,
                })
                .collect::<Vec<_>>()
        },
    )
}

/// `og.physics.stats`: the last step's phases, their times and whether
/// each ran on the lanes pool.
pub fn og_physics_stats(world: u32) -> Result<PhysicsStats, String> {
    (|| {
        let eng = engine(world)?;
        let stats = physics(&eng)?.stats();
        let phases: Vec<PhysicsPhase> = stats
            .phases
            .iter()
            .map(|p| PhysicsPhase {
                name: p.name.into(),
                ms: p.ms,
                split: p.split,
            })
            .collect();
        // Before the first step, every phase at zero.
        let phases = if phases.is_empty() {
            og_physics::Phase::ALL
                .iter()
                .map(|p| PhysicsPhase {
                    name: p.name().into(),
                    ms: 0.0,
                    split: false,
                })
                .collect()
        } else {
            phases
        };
        Ok(PhysicsStats {
            tick: stats.tick as f64,
            bodies: stats.bodies,
            threads: stats.threads,
            pool: stats.pool,
            ms: stats.ms,
            phases,
        })
    })()
}

/// `og.physics.sensorContents`: what is inside a sensor after the last
/// step, from the og.Contact pairs it sent (in a system, the ones it
/// delivered this tick: the same pairs). Refused for an entity without an
/// og.Collider (membership needs no declaration); a solid holds nothing.
pub fn og_physics_sensor_contents(world: u32, e: f64) -> Result<Vec<u64>, String> {
    (|| {
        let eng = engine(world)?;
        let e = entity(e)?;
        let err = |e: og_core::Error| e.to_string();
        let (collider, contacts) = if let Some(f) = running(world) {
            // SAFETY: the frame is published while its system runs.
            let ctx = unsafe { f.ctx() };
            let id = ctx.id_by_name("og.Collider").map_err(err)?;
            let collider = ctx.components_of(e).is_ok_and(|c| c.contains(&id));
            (collider, ctx.events::<og_physics::Contact>().map_err(err)?)
        } else {
            let w = eng.world_ref()?;
            let id = w.id_by_name("og.Collider").map_err(err)?;
            let collider = w.components_of(e).is_ok_and(|c| c.contains(&id));
            (
                collider,
                w.pending_events::<og_physics::Contact>().map_err(err)?,
            )
        };
        if !collider {
            return Err(format!("entity {} has no og.Collider", e.to_bits()));
        }
        Ok(og_physics::sensor_contents(&contacts, e.to_bits()))
    })()
}
