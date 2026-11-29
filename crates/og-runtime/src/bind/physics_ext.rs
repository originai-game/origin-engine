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
    self, BonePose, FromJson, PhysicsPhase, PhysicsStats, RagdollBoneDesc, RagdollRigDesc,
    SoftBodyPoints, ToJson, WheelPose, record,
};
use crate::present::extract::RenderState;
use crate::present::fx::rows;
use glam::{Mat4, Quat, Vec3};
use og_ecs::{Entity, World};
use og_physics::{PhysicsSystem, RagdollBone, RagdollRig};
use serde_json::{Value, json};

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
            let w = eng.world()?;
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
        if ctx.get::<og_physics::CharacterController>(e).is_err()
            && ctx.get::<og_physics::PlatformerController>(e).is_err()
        {
            return Err("resizeCharacter requires a character controller".into());
        }
        let t = ctx
            .get::<og_physics::Transform>(e)
            .map_err(|e| e.to_string())?;
        let c = ctx
            .get::<og_physics::Collider>(e)
            .map_err(|e| e.to_string())?;
        let (position, quaternion, scale) = og_core::math::world_pose(
            e,
            (t.position, t.quaternion, t.scale),
            |e| {
                ctx.get::<og_physics::Parent>(e)
                    .ok()
                    .filter(|p| p.entity != 0)
                    .map(|p| Entity::from_bits(p.entity))
            },
            |e| {
                ctx.get::<og_physics::Transform>(e)
                    .ok()
                    .map(|t| (t.position, t.quaternion, t.scale))
            },
        );
        let frame = og_physics::Transform {
            position,
            quaternion,
            scale,
        };
        let Some(c) = p
            .tick_query()
            .map_err(|e| e.to_string())?
            .resized_character_capsule(e, frame, c, height as f32, radius as f32)
            .map_err(|e| e.to_string())?
        else {
            return Ok(false);
        };
        ctx.set(e, c).map_err(|e| e.to_string())?;
        Ok(true)
    } else {
        og_physics::resize_character(eng.world()?, &p, e, height as f32, radius as f32)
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
                })
                .collect::<Vec<_>>()
        },
    )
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
            let w = eng.world()?;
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

/// What og.physics.waterHeight and the bodies in water read of the world: the
/// world itself (between ticks, and as a tick starts), or, inside a system
/// (a boat a game floats in its own tick), its context, through the
/// system's declared reads: og.Water and og.Transform (og.Parent for a
/// water under a parent; og.WorldOrigin when the world has one).
pub(crate) enum Reader<'a> {
    World(&'a World),
    System(&'a og_ecs::SystemContext<'a>),
}

impl<'a> Reader<'a> {
    pub(crate) fn of(eng: &'a Engine, world: u32) -> Result<Reader<'a>, String> {
        Ok(match running(world) {
            // SAFETY: the frame is published while its system runs.
            Some(f) => Reader::System(unsafe { f.ctx() }),
            None => Reader::World(eng.world()?),
        })
    }

    fn get<T: og_core::reflect::Reflect>(&self, e: Entity) -> Option<T> {
        match self {
            Reader::World(w) => w.get::<T>(e).ok(),
            Reader::System(c) => c.get::<T>(e).ok(),
        }
    }

    /// Every row of a component as packed bytes, in entity order (zero JSON
    /// decoding); in a system, an error when the component is undeclared.
    pub(crate) fn raw_rows(
        &self,
        layout: Option<&crate::host::codec::Layout>,
    ) -> Result<Vec<(u64, Vec<u8>)>, String> {
        let Some(layout) = layout else {
            return Ok(Vec::new());
        };
        let q = og_ecs::QueryDesc {
            read: vec![layout.schema.clone()],
            ..og_ecs::QueryDesc::default()
        };
        match self {
            Reader::World(w) => {
                let Ok(id) = w.id_by_name(&layout.schema) else {
                    return Ok(Vec::new());
                };
                let all = w.query(&q).map_err(|e| e.to_string())?;
                let mut entities: Vec<Entity> = all.flat_map(|a| a.entities().to_vec()).collect();
                og_core::sort::sort_by_key(&mut entities, |e| e.index());
                Ok(entities
                    .into_iter()
                    .filter_map(|e| Some((e.to_bits(), w.get_bytes(e, id).ok()?)))
                    .collect())
            }
            Reader::System(c) => {
                let Ok(id) = c.id_by_name(&layout.schema) else {
                    return Ok(Vec::new());
                };
                let all = c.query_with(&q).map_err(|e| e.to_string())?;
                let mut entities: Vec<Entity> = all.flat_map(|a| a.entities().to_vec()).collect();
                og_core::sort::sort_by_key(&mut entities, |e| e.index());
                Ok(entities
                    .into_iter()
                    .filter_map(|e| Some((e.to_bits(), c.get_bytes(e, id).ok()?)))
                    .collect())
            }
        }
    }

    /// Packed bytes of one entity's component, in O(1) without JSON decoding.
    pub(crate) fn row_bytes(
        &self,
        layout: Option<&crate::host::codec::Layout>,
        e: Entity,
    ) -> Option<Vec<u8>> {
        let layout = layout?;
        match self {
            Reader::World(w) => {
                let id = w.id_by_name(&layout.schema).ok()?;
                w.get_bytes(e, id).ok()
            }
            Reader::System(c) => {
                let id = c.id_by_name(&layout.schema).ok()?;
                c.get_bytes(e, id).ok()
            }
        }
    }

    /// Every row of a component, decoded, in entity order (as
    /// [`crate::present::fx::rows`]); in a system, an error when it is undeclared.
    pub(crate) fn rows(
        &self,
        layout: Option<&crate::host::codec::Layout>,
    ) -> Result<Vec<(u64, Value)>, String> {
        let c = match self {
            Reader::World(w) => return Ok(rows(w, layout)),
            Reader::System(c) => c,
        };
        let Some(layout) = layout else {
            return Ok(Vec::new());
        };
        let Ok(id) = c.id_by_name(&layout.schema) else {
            return Ok(Vec::new());
        };
        let q = og_ecs::QueryDesc {
            read: vec![layout.schema.clone()],
            ..og_ecs::QueryDesc::default()
        };
        let all = c.query_with(&q).map_err(|e| e.to_string())?;
        let mut entities: Vec<Entity> = all.flat_map(|a| a.entities().to_vec()).collect();
        og_core::sort::sort_by_key(&mut entities, |e| e.index());
        Ok(entities
            .into_iter()
            .filter_map(|e| Some((e.to_bits(), layout.decode(&c.get_bytes(e, id).ok()?))))
            .collect())
    }

    /// Where og.WorldOrigin puts the world's zero (zero without one).
    fn zero(&self, layout: Option<&crate::host::codec::Layout>) -> Result<glam::DVec3, String> {
        use crate::host::codec::{Rec, Row};
        let Some(layout) = layout else {
            return Ok(glam::DVec3::ZERO);
        };
        let bytes = match self {
            Reader::World(w) => {
                let Ok(id) = w.id_by_name(crate::world::origin::RESOURCE) else {
                    return Ok(glam::DVec3::ZERO);
                };
                if !w.has_resource_id(id) {
                    return Ok(glam::DVec3::ZERO);
                }
                w.resource_bytes(id).map_err(|e| e.to_string())?
            }
            Reader::System(c) => {
                let Ok(id) = c.id_by_name(crate::world::origin::RESOURCE) else {
                    return Ok(glam::DVec3::ZERO);
                };
                if !c.has_resource_id(id).unwrap_or(false) {
                    return Ok(glam::DVec3::ZERO);
                }
                c.resource_bytes(id).map_err(|e| e.to_string())?
            }
        };
        let row = Row::new(layout, &bytes);
        Ok(glam::DVec3::new(
            row.num("x").unwrap_or(0.0),
            row.num("y").unwrap_or(0.0),
            row.num("z").unwrap_or(0.0),
        ))
    }

    /// A resource row decoded as JSON, if registered and present.
    pub(crate) fn resource(&self, layout: Option<&crate::host::codec::Layout>) -> Option<Value> {
        let l = layout?;
        match self {
            Reader::World(w) => crate::present::fx::resource(w, Some(l)).map(|v| (*v).clone()),
            Reader::System(c) => {
                let id = c.id_by_name(&l.schema).ok()?;
                if !c.has_resource_id(id).unwrap_or(false) {
                    return None;
                }
                Some(l.decode(&c.resource_bytes(id).ok()?))
            }
        }
    }

    fn time(&self) -> og_core::Time {
        match self {
            Reader::World(w) => w.time(),
            Reader::System(c) => c.time(),
        }
    }

    /// An entity's world position: its og.Transform after its parents'
    /// (including parent scale, matching `Hierarchy::world_of`).
    fn position(&self, e: Entity) -> Option<Vec3> {
        self.pose(e).map(|(at, _, _)| at)
    }

    /// The og.Volume on `e` (as [`crate::world::region::volume_of`]).
    pub(crate) fn volume(
        &self,
        layout: Option<&crate::host::codec::Layout>,
        e: Entity,
    ) -> Option<og_env::volume::Volume> {
        let c = match self {
            Reader::World(w) => return crate::world::region::volume_of(w, layout, e),
            Reader::System(c) => c,
        };
        let l = layout?;
        let id = c.id_by_name(&l.schema).ok()?;
        let v: record::Volume = l.read(&c.get_bytes(e, id).ok()?).ok()?;
        Some(og_env::volume::Volume {
            size: v.size,
            radius: v.radius,
            fade: v.fade,
        })
    }

    /// An entity's world position, rotation and accumulated scale (matching
    /// `Hierarchy::world_of` so physics and rendering agree under scaled parents).
    pub(crate) fn pose(&self, e: Entity) -> Option<(Vec3, Quat, Vec3)> {
        use og_physics::{Parent, Transform};
        let t = self.get::<Transform>(e)?;
        Some(og_core::math::world_pose(
            e,
            (t.position, t.quaternion, t.scale),
            |c| {
                self.get::<Parent>(c)
                    .filter(|p| p.entity != 0)
                    .map(|p| Entity::from_bits(p.entity))
            },
            |p| {
                self.get::<Transform>(p)
                    .map(|t| (t.position, t.quaternion, t.scale))
            },
        ))
    }
}

/// The world's og.Water bodies in entity order, cached by a fingerprint over
/// the packed `og.Water` bytes, world poses, `og.WorldOrigin`, referenced
/// `og.Terrain` poses/generations and `og.Water.geometry` mesh revisions.
/// Avoids rebuilding `Ocean` spectra, `WaterMesh` grids or `Vec<WaterBody>`
/// across repeated `og.physics.water` / `og.physics.waterHeight` calls.
pub(crate) fn waters_cached(
    eng: &Engine,
    r: &Reader<'_>,
) -> Result<std::sync::Arc<Vec<og_physics::WaterBody>>, String> {
    use crate::host::codec::{Rec, Row};
    let (layout, origin, terrain) = {
        let st = eng.state.borrow();
        (
            st.layouts.get("og.Water").cloned(),
            st.layouts.get(crate::world::origin::RESOURCE).cloned(),
            st.layouts.get("og.Terrain").cloned(),
        )
    };
    let Some(water_layout) = layout.as_ref() else {
        return Ok(std::sync::Arc::new(Vec::new()));
    };
    let rows = r.raw_rows(Some(water_layout))?;
    if rows.is_empty() {
        return Ok(std::sync::Arc::new(Vec::new()));
    }
    let zero = r.zero(origin.as_ref())?;
    let rs = eng.render.borrow();
    let terrains = &rs.terrain;

    // Fast fingerprint over all inputs that determine the resulting WaterBody list.
    let mut hash = og_core::hash::StableHasher::new();
    for c in [zero.x, zero.y, zero.z] {
        hash.write_u64(c.to_bits());
    }
    let hash_pose = |hash: &mut og_core::hash::StableHasher, pose: Option<(Vec3, Quat, Vec3)>| {
        if let Some((at, q, scale)) = pose {
            hash.write(&[1]);
            for f in at
                .to_array()
                .into_iter()
                .chain(q.to_array())
                .chain(scale.to_array())
            {
                hash.write_u32(f.to_bits());
            }
        } else {
            hash.write(&[0]);
        }
    };
    let mut parsed = Vec::with_capacity(rows.len());
    for (id, bytes) in &rows {
        let e = Entity::from_bits(*id);
        let pose = r.pose(e);
        let w = crate::present::atmosphere::read_water(&Row::new(water_layout, bytes));
        hash.write_u64(*id);
        hash.write_u64(bytes.len() as u64);
        hash.write(bytes);
        hash_pose(&mut hash, pose);
        for target in [w.terrain, w.seabed] {
            if target != 0 {
                let te = Entity::from_bits(target);
                hash.write_u64(target);
                hash_pose(&mut hash, r.pose(te));
                if let (Some(tl), Some(tb)) = (terrain.as_ref(), r.row_bytes(terrain.as_ref(), te))
                {
                    hash.write(&tb);
                    if let Some(idx) = Row::new(tl, &tb)
                        .uint("data")
                        .and_then(|d| crate::world::assets::index_of(d as f64))
                        && let Some(loaded) = terrains.loaded.get(idx)
                    {
                        hash.write_u64(loaded.generation);
                    }
                }
            }
        }
        if w.geometry != 0 {
            if let Some(&handle) = rs.geometries.get((w.geometry & 0xffff_ffff) as usize) {
                hash.write_u64(rs.scene.mesh_revision(handle.index()));
            }
        }
        parsed.push((*id, pose, w));
    }
    let fingerprint = hash.finish();
    if let Some(cached) = eng.modules.atmosphere.cached_bodies(fingerprint) {
        return Ok(cached);
    }

    let mut out = Vec::new();
    for (id, pose, w) in parsed {
        let Some((position, q, scale)) = pose else {
            continue;
        };
        if w.terrain != 0 {
            // A generated terrain's lakes, rivers and optional sea, each with a
            // stable sub_id under this water entity.
            let Some(t) =
                crate::bind::terrain_water::waters_of(terrains, terrain.as_ref(), r, w.terrain)
            else {
                continue;
            };
            let mut sub_id = 0u32;
            for (_, mesh, depth) in &t.lakes {
                out.push(og_physics::WaterBody {
                    entity: id,
                    sub_id,
                    position,
                    depth: *depth + 1.0,
                    shape: og_physics::WaterShape::Mesh(mesh.clone()),
                });
                sub_id += 1;
            }
            for (river, depth) in &t.rivers {
                out.push(og_physics::WaterBody {
                    entity: id,
                    sub_id,
                    position,
                    depth: *depth + 1.0,
                    shape: og_physics::WaterShape::River(river.clone()),
                });
                sub_id += 1;
            }
            if let Some(sea_y) = t.sea_level {
                let sea_pos = Vec3::new(t.centre.x, sea_y, t.centre.z);
                let extent = (!w.endless).then_some((t.size, t.rotation));
                let shore = crate::bind::seabed::shore_of(
                    terrains,
                    terrain.as_ref(),
                    r,
                    w.terrain,
                    sea_pos,
                    t.size,
                    w.endless,
                );
                let shape = match crate::present::atmosphere::ocean_of(
                    eng.id,
                    w.wind,
                    w.swell,
                    w.choppiness,
                ) {
                    Some(ocean) => {
                        let trains = og_env::ocean::ShoreTrains::new(
                            ocean.significant_height(),
                            w.shore,
                            w.shore_wave_length,
                        );
                        og_physics::WaterShape::Sea {
                            extent,
                            ocean,
                            zero,
                            shore: shore.map(|s| (s, trains)),
                        }
                    }
                    None => og_physics::WaterShape::Plane { extent, shore },
                };
                out.push(og_physics::WaterBody {
                    entity: id,
                    sub_id,
                    position: sea_pos,
                    depth: w.depth,
                    shape,
                });
            }
            continue;
        }
        if w.geometry != 0 {
            let world = glam::Mat4::from_scale_rotation_translation(scale, q, position);
            if let Some(mesh) =
                crate::present::atmosphere::water_mesh_from(eng, &rs, w.geometry, world)
            {
                out.push(og_physics::WaterBody {
                    entity: id,
                    sub_id: 0,
                    position,
                    depth: w.depth,
                    shape: og_physics::WaterShape::Mesh(mesh),
                });
            }
            continue;
        }
        if let Some(river) = crate::present::atmosphere::river_of(eng.id, &w) {
            out.push(og_physics::WaterBody {
                entity: id,
                sub_id: 0,
                position,
                depth: w.depth,
                shape: og_physics::WaterShape::River(river),
            });
            continue;
        }
        let extent = (!w.endless).then_some((w.size, q));
        let shore = crate::bind::seabed::shore_of(
            terrains,
            terrain.as_ref(),
            r,
            w.seabed,
            position,
            w.size,
            w.endless,
        );
        let shape =
            match crate::present::atmosphere::ocean_of(eng.id, w.wind, w.swell, w.choppiness) {
                Some(ocean) => {
                    let trains = og_env::ocean::ShoreTrains::new(
                        ocean.significant_height(),
                        w.shore,
                        w.shore_wave_length,
                    );
                    og_physics::WaterShape::Sea {
                        extent,
                        ocean,
                        zero,
                        shore: shore.map(|s| (s, trains)),
                    }
                }
                None => og_physics::WaterShape::Plane { extent, shore },
            };
        out.push(og_physics::WaterBody {
            entity: id,
            sub_id: 0,
            position,
            depth: w.depth,
            shape,
        });
    }
    let arc = std::sync::Arc::new(out);
    eng.modules
        .atmosphere
        .store_bodies(fingerprint, arc.clone());
    Ok(arc)
}

/// Owned clone of [`waters_cached`], used by `ENV_SYSTEM` to feed `PhysicsSystem::set_waters`.
pub(crate) fn waters(eng: &Engine, r: &Reader<'_>) -> Result<Vec<og_physics::WaterBody>, String> {
    Ok((*waters_cached(eng, r)?).clone())
}

/// The name of the pre-physics environment sync system (og.Water, og.Wind,
/// og.WindMotor and og.ForceField), running after game systems and scene/cell
/// loads so physics and particles see same-tick environment state with zero lag.
pub(crate) const ENV_SYSTEM: &str = "og.physics.env";

const ENV_LAZY: &[&str] = &[
    "og.Water",
    "og.Terrain",
    "og.Wind",
    "og.WindMotor",
    "og.ForceField",
    "og.Volume",
    crate::world::origin::RESOURCE,
];

/// Grants a lazily registered environment record to [`ENV_SYSTEM`].
pub(crate) fn enable_env(world: &mut World, name: &str) -> og_core::Result<()> {
    match world.grant(ENV_SYSTEM, &[name]) {
        Err(e) if e.kind() == og_core::ErrorKind::NotFound && !e.reason().contains("type") => {
            Ok(())
        }
        r => r,
    }
}

/// Schedules [`ENV_SYSTEM`] right before `og.physics`: gathers og.Water,
/// og.Wind, og.WindMotor and og.ForceField from the world's current state
/// after game systems, scenes, timelines and streamed cells have run.
pub(crate) fn schedule_env(
    world: &mut World,
    engine_id: u32,
    physics: &PhysicsSystem,
) -> Result<(), String> {
    let mut desc = og_ecs::SystemDesc::new(ENV_SYSTEM);
    desc.reads.push("og.Transform".into());
    desc.reads.push("og.Parent".into());
    for &name in ENV_LAZY {
        if world.id_by_name(name).is_ok() {
            desc.reads.push(name.into());
        }
    }
    let physics = physics.clone();
    world
        .add_system(desc, move |ctx| {
            let Ok(eng) = engine(engine_id) else {
                return Ok(());
            };
            let r = Reader::System(ctx);
            if ctx.id_by_name("og.Water").is_ok() {
                physics.set_waters(waters(&eng, &r).unwrap_or_default());
            }
            crate::bind::wind::sync_env(&eng, Some(&physics), &r);
            crate::bind::forces::sync_env(&eng, Some(&physics), &r);
            Ok(())
        })
        .map(|_| ())
        .map_err(|e| e.reason().to_string())
}

/// An og.Water's surface world y (the highest matching sub-body over world
/// `(x, z)` this tick, or `default_y` outside all of the entity's sub-bodies);
/// `None` for an entity without an og.Water.
fn body_height(
    eng: &Engine,
    r: &Reader<'_>,
    e: Entity,
    default_y: f32,
    x: f64,
    z: f64,
) -> Result<Option<f32>, String> {
    let all = waters_cached(eng, r)?;
    let bits = e.to_bits();
    let mut found = false;
    let mut best: Option<f32> = None;
    let seconds = r.time().elapsed();
    for b in all.iter().filter(|b| b.entity == bits) {
        found = true;
        if let Some(h) = b.height(x, z, seconds) {
            let y = b.position.y + h;
            if best.is_none_or(|prev| y > prev) {
                best = Some(y);
            }
        }
    }
    if !found {
        return Ok(None);
    }
    Ok(Some(best.unwrap_or(default_y)))
}

/// `og.physics.waterHeight`: the entity's og.Water surface world y (or rest
/// level outside it) plus the waves bodies raised on its og.WaterSurface or
/// og.WaterLine, each from the one function the simulation floats bodies on.
pub fn og_physics_water_height(
    world: u32,
    e: f64,
    x: f64,
    z: f64,
) -> Result<serde_json::Value, String> {
    (|| {
        let eng = engine(world)?;
        let e = entity(e)?;
        let r = Reader::of(&eng, world)?;
        let at = r.position(e).ok_or_else(|| {
            format!(
                "entity {} has no og.Transform (or the running system does not read it)",
                e.to_bits()
            )
        })?;
        let body = body_height(&eng, &r, e, at.y, x, z)?;
        let ripple = match (physics(&eng), body) {
            (Ok(p), _) => p.water_ripple(e, at, x as f32, z as f32),
            (Err(_), Some(_)) => None,
            (Err(why), None) => return Err(why),
        };
        if body.is_none() && ripple.is_none() {
            return Err(format!(
                "entity {} has no og.Water, og.WaterSurface or og.WaterLine (or its waves have not stepped yet)",
                e.to_bits()
            ));
        }
        Ok(json!(body.unwrap_or(at.y) + ripple.unwrap_or(0.0)))
    })()
}

/// `og.physics.water`: the water whose surface stands highest over the
/// point, as [`og_physics::PhysicsSystem::water_at`] answers: every
/// og.Water as [`waters_cached`] reads it and every og.WaterSurface and
/// og.WaterLine that has stepped, each at its entity's world position, at
/// the tick over its rate. A world without physics has no water to ask.
pub fn og_physics_water(
    world: u32,
    point: &[u8],
) -> Result<Option<crate::wire::WaterPoint>, String> {
    (|| {
        let eng = engine(world)?;
        let p = physics(&eng)?;
        let point: Vec3 = wire::decode(Some(point), "point")?;
        if !point.is_finite() {
            return Err("point is not finite".to_string());
        }
        let r = Reader::of(&eng, world)?;
        let bodies = waters_cached(&eng, &r)?;
        let places: Vec<(u64, Vec3)> = p
            .water_fields()
            .into_iter()
            .filter_map(|e| Some((e, r.position(Entity::from_bits(e))?)))
            .collect();
        let seconds = r.time().elapsed();
        Ok(p.water_at(&bodies, &places, point, seconds)
            .map(|w| crate::wire::WaterPoint {
                water: w.water,
                height: w.height,
                depth: w.depth,
                velocity: w.velocity,
                acceleration: w.acceleration,
                normal: w.normal,
            }))
    })()
}

// ── ragdoll rigs ────────────────────────────────────────────────────────

/// A rig as the engine keeps it: what physics simulates, and the skeleton
/// joints its bones stand for (drawing).
#[derive(Clone, Debug)]
pub(crate) struct KeptRig {
    pub rig: RagdollRig,
    pub skeleton: u64,
    pub joints: Vec<i32>,
    stretch: Option<Mat4>,
}

impl KeptRig {
    pub(crate) fn physics_rig(&self) -> RagdollRig {
        let mut rig = self.rig.clone();
        if let Some(stretch) = self.stretch {
            for b in &mut rig.bones {
                let direction = stretch.transform_vector3(b.rest.1 * b.axis * b.length);
                let hinge = stretch.transform_vector3(b.rest.1 * b.hinge_axis);
                let (_, rotation, position) = (stretch
                    * Mat4::from_rotation_translation(b.rest.1, b.rest.0))
                .to_scale_rotation_translation();
                b.rest = (position, unit(rotation));
                b.length = direction.length();
                b.axis = b.rest.1.conjugate() * direction.normalize_or(Vec3::Y);
                if b.joint_kind == 1 {
                    b.hinge_axis = b.rest.1.conjugate() * hinge.normalize();
                }
            }
        }
        rig
    }
}

/// A rotation as a rig keeps it: a zero quaternion is the identity.
fn unit(q: Quat) -> Quat {
    if q.length_squared() < 1e-12 {
        Quat::IDENTITY
    } else {
        q.normalize()
    }
}

/// A RagdollRigDesc into a kept rig.
fn rig_of(d: RagdollRigDesc) -> Result<KeptRig, String> {
    let bones = d.bones;
    if bones.is_empty() {
        return Err("a ragdoll rig needs at least one bone".into());
    }
    let mut rig = RagdollRig::default();
    let mut joints = Vec::with_capacity(bones.len());
    for (i, b) in bones.iter().enumerate() {
        let parent = b.parent;
        if i64::from(parent) >= i as i64 {
            return Err(format!(
                "bone {i}: its parent ({parent}) must come before it"
            ));
        }
        rig.bones.push(RagdollBone {
            parent: (parent >= 0).then_some(parent as u32),
            rest: (b.position, unit(b.quaternion)),
            length: b.length,
            axis: b.axis,
            mass: b.mass,
            shape: b.shape as u32,
            joint_kind: b.joint_kind as u32,
            hinge_axis: b.hinge_axis,
            swing: b.swing,
            twist_min: b.twist_min,
            twist_max: b.twist_max,
        });
        joints.push(b.joint);
    }
    Ok(KeptRig {
        rig,
        skeleton: d.skeleton,
        joints,
        stretch: None,
    })
}

pub fn og_physics_set_ragdoll_rig(world: u32, e: f64, desc: Option<&[u8]>) -> Result<(), String> {
    let r = (|| -> Result<(), String> {
        let eng = engine(world)?;
        let p = physics(&eng)?;
        let e = entity(e)?;
        let kept = rig_of(wire::decode(desc, "desc")?)?;
        p.set_ragdoll_rig(e, kept.rig.clone())
            .map_err(|err| err.reason().to_string())?;
        eng.render.borrow_mut().atmo.rigs.insert(e.to_bits(), kept);
        Ok(())
    })();
    match r {
        Ok(()) => Ok(()),
        Err(e) => Err(e),
    }
}

/// A rig from a skeleton's first skin: a bone per joint, parents first,
/// each from its joint's rest pose in model space to its first child joint
/// (a leaf gets 60% of its parent's length, pointing on).
pub(crate) fn rig_from_skeleton(
    s: &og_anim::SkeletonAsset,
    selected: &[u32],
) -> Result<RagdollRigDesc, String> {
    let skin = s.skins.first().ok_or("the skeleton has no skin")?;
    if selected.is_empty() || selected.iter().any(|&j| j as usize >= skin.joints.len()) {
        return Err("bones must explicitly select valid skin joints".into());
    }
    let model = s.model_matrices(&s.rest_pose());
    let joint_of = |node: u32| skin.joints.iter().position(|&n| n == node);
    // The nearest ancestor that is a joint.
    let parent_joint = |node: u32| {
        let mut n = s.nodes[node as usize].parent;
        while n != og_anim::NONE {
            if let Some(j) = joint_of(n).filter(|j| selected.contains(&(*j as u32))) {
                return Some(j);
            }
            n = s.nodes[n as usize].parent;
        }
        None
    };
    // Parents first: by depth, then joint order.
    let depth = |mut j: usize| {
        let mut d = 0;
        while let Some(p) = parent_joint(skin.joints[j]) {
            j = p;
            d += 1;
            if d > 512 {
                break;
            }
        }
        d
    };
    let mut order: Vec<usize> = selected.iter().map(|&j| j as usize).collect();
    og_core::sort::sort_by_key(&mut order, |&j| (depth(j), j));
    order.dedup();
    let bone_of = |j: usize| order.iter().position(|&o| o == j);
    let mut bones: Vec<RagdollBoneDesc> = Vec::with_capacity(order.len());
    let mut lengths: Vec<f32> = Vec::with_capacity(order.len());
    for &j in &order {
        let node = skin.joints[j];
        let (_, rotation, position) = model[node as usize].to_scale_rotation_translation();
        let rotation = unit(rotation);
        let child = order
            .iter()
            .copied()
            .find(|&c| parent_joint(skin.joints[c]) == Some(j));
        let parent = parent_joint(node).and_then(bone_of);
        let (length, axis) = match child {
            Some(c) => {
                let d = model[skin.joints[c] as usize].w_axis.truncate() - position;
                (d.length(), rotation.conjugate() * d)
            }
            None => {
                let pl = parent.map_or(0.2, |p| lengths[p] * 0.6);
                let dir = parent_joint(node)
                    .map(|p| position - model[skin.joints[p] as usize].w_axis.truncate())
                    .unwrap_or(Vec3::Y);
                (pl, rotation.conjugate() * dir)
            }
        };
        let length = length.max(0.02);
        lengths.push(length);
        let axis = axis.normalize_or(Vec3::Y);
        bones.push(RagdollBoneDesc {
            parent: parent.map_or(-1, |p| p as i32),
            position,
            quaternion: rotation,
            length,
            axis,
            joint: j as i32,
            mass: 0.0,
            shape: Default::default(),
            joint_kind: Default::default(),
            hinge_axis: Vec3::ZERO,
            swing: 0.0,
            twist_min: 0.0,
            twist_max: 0.0,
        });
    }
    Ok(RagdollRigDesc { bones, skeleton: 0 })
}

/// The system that hands each og.Ragdoll the animation's pose of this
/// tick (after og.anim, before og.physics): every bone of a rig made from a
/// skeleton (`ragdollRigFromSkeleton`) follows its joint, in world space, so
/// a ragdoll at weight 0 tracks the animation and goes limp from it. A bone
/// with no joint, or an entity with no pose yet, keeps the rig's rest pose.
pub(crate) fn schedule_ragdoll_targets(
    world: &mut og_ecs::World,
    engine_id: u32,
    physics: &og_physics::PhysicsSystem,
) -> Result<(), String> {
    use og_physics::{Parent, Ragdoll, Transform};
    let physics = physics.clone();
    world
        .register::<Transform>()
        .and_then(|_| world.register::<Ragdoll>())
        .and_then(|_| world.register::<Parent>())
        .map_err(|e| e.reason().to_string())?;
    world
        .add_system(
            og_ecs::SystemDesc::new(RAGDOLL_TARGETS)
                .read::<Ragdoll>()
                .read::<Transform>()
                .read::<Parent>()
                .query(
                    og_ecs::QueryDesc::new()
                        .read::<Ragdoll>()
                        .read::<Transform>(),
                ),
            move |ctx| {
                let Ok(eng) = engine(engine_id) else {
                    return Ok(());
                };
                let anim = eng.state.try_borrow().ok().and_then(|s| s.anim.clone());
                let Ok(mut render) = eng.render.try_borrow_mut() else {
                    return Ok(());
                };
                let rigs = &mut render.atmo.rigs;
                rigs.retain(|&e, _| ctx.is_alive(Entity::from_bits(e)));
                if rigs.is_empty() {
                    return Ok(());
                }
                let frames = ctx.parent_frames()?;
                for a in ctx.query(0)? {
                    for &e in a.entities() {
                        let Some(kept) = rigs.get_mut(&e.to_bits()) else {
                            continue;
                        };
                        let skeleton = anim.as_ref().and_then(|a| a.skeleton(kept.skeleton));
                        let model = skeleton.as_ref().and_then(|s| {
                            anim.as_ref()?.pose(e).map(|pose| s.model_matrices(&pose))
                        });
                        let skin = skeleton.as_ref().and_then(|s| s.skins.first());
                        let matrix = og_ecs::transform::world_matrix(
                            e,
                            &frames,
                            |p| {
                                ctx.get::<Parent>(p)
                                    .ok()
                                    .filter(|p| p.entity != 0)
                                    .map(|p| Entity::from_bits(p.entity))
                            },
                            |p| ctx.get::<Transform>(p).ok(),
                        );
                        // Scale the rest geometry exactly once. Targets use the same
                        // complete world matrix, including all entity ancestors.
                        let (_, local_rotation, _) = matrix.to_scale_rotation_translation();
                        let stretch = Mat4::from_quat(local_rotation.conjugate())
                            * Mat4::from_cols(
                                matrix.x_axis,
                                matrix.y_axis,
                                matrix.z_axis,
                                glam::Vec4::W,
                            );
                        if kept.stretch.is_none_or(|s| !s.abs_diff_eq(stretch, 1e-5)) {
                            kept.stretch = Some(stretch);
                            physics.set_ragdoll_rig(e, kept.physics_rig())?;
                        }
                        let targets = kept
                            .rig
                            .bones
                            .iter()
                            .zip(&kept.joints)
                            .map(|(b, &j)| {
                                let local = usize::try_from(j)
                                    .ok()
                                    .and_then(|j| skin?.joints.get(j))
                                    .and_then(|&n| model.as_ref()?.get(n as usize))
                                    .copied()
                                    .unwrap_or_else(|| {
                                        Mat4::from_rotation_translation(b.rest.1, b.rest.0)
                                    });
                                let (_, q, p) = (matrix * local).to_scale_rotation_translation();
                                (p, unit(q))
                            })
                            .collect();
                        physics.set_ragdoll_targets(e, targets);
                    }
                }
                Ok(())
            },
        )
        .map(|_| ())
        .map_err(|e| e.reason().to_string())
}

/// The name of the ragdoll target system.
pub(crate) const RAGDOLL_TARGETS: &str = "og.ragdollTargets";

pub fn og_physics_ragdoll_rig_from_skeleton(
    world: u32,
    skeleton: f64,
    bones: &[u8],
) -> Result<RagdollRigDesc, String> {
    (|| {
        let eng = engine(world)?;
        let anim = eng
            .state
            .borrow()
            .anim
            .clone()
            .ok_or("this engine has no animation")?;
        if skeleton.fract() != 0.0 || !(0.0..9_007_199_254_740_992.0).contains(&skeleton) {
            return Err(format!("{skeleton} is not a skeleton handle"));
        }
        let s = anim
            .skeleton(skeleton as u64)
            .ok_or_else(|| format!("{skeleton} is not a loaded skeleton (og.load.animation)"))?;
        let selected: Vec<u32> = wire::decode(Some(bones), "bones")?;
        let mut rig = rig_from_skeleton(&s, &selected)?;
        rig.skeleton = skeleton as u64;
        Ok(rig)
    })()
}

pub fn og_physics_apply_ragdoll_impulse(
    world: u32,
    e: f64,
    bone_index: u32,
    impulse: &[u8],
    point: &[u8],
) -> Result<(), String> {
    let eng = engine(world)?;
    physics(&eng)?
        .apply_ragdoll_impulse(
            entity(e)?,
            bone_index,
            wire::decode(Some(impulse), "impulse")?,
            wire::decode(Some(point), "point")?,
        )
        .map_err(|e| e.reason().to_string())
}

/// The ragdolls' drawing: each posed model (palette `palettes[e]`) whose
/// entity has a rig from its skeleton gets its joints blended towards the
/// bones' bodies by og.Ragdoll.blend, interpolated between the previous
/// tick's bone poses and the current tick's during display frames.
// Rendering only: the drawn ragdoll's skin palette.
#[allow(clippy::disallowed_methods)]
pub(crate) fn draw_ragdolls(
    world: &World,
    rs: &mut RenderState,
    world_and_alpha: &mut dyn FnMut(u64) -> (Mat4, Option<f32>),
) {
    let RenderState {
        scene,
        fx,
        draw,
        atmo,
        interp,
        ..
    } = rs;
    let (Some(physics), Some(anim)) = (draw.atmo.physics.as_ref(), fx.anim.as_ref()) else {
        return;
    };
    let snap_sq = interp.snap_sq();
    let layout = draw.atmo.ragdoll.as_ref();
    for (e, v) in rows(world, layout) {
        let Ok(v) = record::Ragdoll::from_json(&v) else {
            continue;
        };
        let blend = v.blend.clamp(0.0, 1.0);
        let (Some(kept), Some(&palette)) = (atmo.rigs.get(&e), atmo.palettes.get(&e)) else {
            continue;
        };
        if blend <= 0.0 {
            continue;
        }
        let (Some(skeleton), Some(bodies)) = (
            anim.skeleton(kept.skeleton),
            physics.ragdoll_pose(Entity::from_bits(e)),
        ) else {
            continue;
        };
        let Some(skin) = skeleton.skins.first() else {
            continue;
        };
        let Some(matrices) = scene
            .objects
            .joint_palettes
            .get_mut(palette as usize)
            .map(|p| &mut p.matrices)
        else {
            continue;
        };
        let (world_mat, alpha) = world_and_alpha(e);
        let prev = alpha
            .and_then(|_| interp.ragdoll_prev(e))
            .filter(|prev| prev.len() == bodies.len());
        let to_model = world_mat.inverse();
        let Some(animated_pose) = anim.pose(Entity::from_bits(e)) else {
            continue;
        };
        let mut animated = skeleton.model_matrices(&animated_pose);
        // Use the renderer's interpolated animation, including non-joint ancestors.
        for (j, &node) in skin.joints.iter().enumerate() {
            if let (Some(m), Some(ib)) = (matrices.get(j), skin.inverse_bind.get(j)) {
                animated[node as usize] = *m * ib.inverse();
            }
        }
        let mut simulated = vec![None; skeleton.nodes.len()];
        for (bone, &(p, q)) in bodies.iter().enumerate() {
            let Some(j) = kept.joints.get(bone).and_then(|&j| usize::try_from(j).ok()) else {
                continue;
            };
            let Some(&node) = skin.joints.get(j) else {
                continue;
            };
            let (p, q) = match (alpha, prev) {
                (Some(a), Some(prev)) if prev[bone].0.distance_squared(p) <= snap_sq => {
                    let (p0, q0) = prev[bone];
                    let q1 = if q0.dot(q) < 0.0 { -q } else { q };
                    (p0.lerp(p, a), q0.slerp(q1, a))
                }
                _ => (p, q),
            };
            if v.bone_mask.contains(&(bone as u32)) {
                simulated[node as usize] = Some(to_model * Mat4::from_rotation_translation(q, p));
            }
        }
        let mut physical = vec![Mat4::IDENTITY; skeleton.nodes.len()];
        let mut blended = physical.clone();
        for (n, node) in skeleton.nodes.iter().enumerate() {
            let (ap, pp, bp) = if node.parent == og_anim::NONE {
                (Mat4::IDENTITY, Mat4::IDENTITY, Mat4::IDENTITY)
            } else {
                let p = node.parent as usize;
                (animated[p], physical[p], blended[p])
            };
            let local = ap.inverse() * animated[n];
            physical[n] = simulated[n].unwrap_or(pp * local);
            let (scale, rotation, translation) = local.to_scale_rotation_translation();
            let (_, target_rotation, target_translation) =
                (pp.inverse() * physical[n]).to_scale_rotation_translation();
            // Local translation stays animated for child bones: blending
            // their world positions shortens limbs. Only rig roots translate.
            let root = kept.joints.iter().enumerate().any(|(b, &j)| {
                kept.rig.bones[b].parent.is_none()
                    && j >= 0
                    && skin.joints.get(j as usize) == Some(&(n as u32))
            });
            let position = if root {
                translation.lerp(target_translation, blend)
            } else {
                translation
            };
            blended[n] = bp
                * Mat4::from_scale_rotation_translation(
                    scale,
                    rotation.slerp(target_rotation, blend),
                    position,
                );
        }
        for (j, &node) in skin.joints.iter().enumerate() {
            if let (Some(m), Some(ib)) = (matrices.get_mut(j), skin.inverse_bind.get(j)) {
                *m = blended[node as usize] * *ib;
            }
        }
    }
}
