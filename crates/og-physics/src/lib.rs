//! Origin Engine deterministic physics over rapier2d/rapier3d (`enhanced-determinism`).
//! Public API contract lives in `crates/og-api/api/physics.rs`.
//!
//! The rapier world and secondary solvers (joints, vehicles, controllers, ragdolls,
//! XPBD ropes/cloth/soft bodies/garments, PBF fluids, water, destruction) persist in
//! the `og.physics` [`og_ecs::StateBlock`] so snapshot/restore and `world_hash` remain
//! bit-exact across runs. Profiles (`dim2.rs`, `dim3.rs`) compile shared modules via `#[path]`.

#[path = "vehicle/drivetrain.rs"]
mod drivetrain;
mod fluid;
#[path = "soft/garment.rs"]
mod garment;
mod gather;
mod lanes;
#[path = "rigid/outline.rs"]
mod outline;
mod schema;
#[path = "soft/softbody.rs"]
mod softbody;
mod stats;
#[path = "vehicle/wheels.rs"]
mod vehicle_wheels;
mod water;
#[path = "soft/xpbd.rs"]
mod xpbd;
pub use water::{Wakes, WaterAt, WaterBody, WaterCut, WaterMesh, WaterShape};

#[cfg(feature = "dim3")]
#[path = "rigid/articulation.rs"]
pub mod articulation;
#[cfg(feature = "dim2")]
mod dim2;
#[cfg(feature = "dim3")]
mod dim3;

#[cfg(feature = "dim3")]
pub use dim3::instance_stands;
pub use garment::{GarmentPoints, GarmentPose, GarmentRig};
pub use lanes::{Grains, PhysicsLanes, grains, pool_bodies};
pub use outline::outline;
pub use schema::*;
pub use stats::{Phase, PhaseStats, PhysicsStats, set_clock};

pub use gather::world_pose;
use gather::{Ids, QUERIES, Scene};
use og_core::Reflect as _;
use og_core::glam::{Quat, Vec2, Vec3};
use og_core::{Error, ErrorKind, IdMap, Result};
use og_ecs::{Entity, StateBlock, SystemContext, SystemDesc, World};
use serde::{Deserialize, Serialize};
use std::any::Any;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::{Arc, Mutex};
mod contact;
pub use contact::{
    SURFACE_IMPACT, SURFACE_SPLASH, SURFACE_STEP, SURFACE_STRIKE, SurfaceContact, SurfaceContacts,
    enable_surface_contacts, send_surface_contacts, surface_contacts_wanted,
};
mod desc;
#[path = "character/resize.rs"]
mod resize;
pub use resize::resize_character;
pub mod destruction;
mod persist;
#[path = "rigid/query.rs"]
mod query;
mod readout;
mod shared;
mod tick;
pub use desc::*;
use persist::*;
pub use query::*;
pub use readout::*;
pub use shared::*;
use tick::*;
pub use tick::{RiverDrag, sensor_contents};

/// The name of the scheduled system.
pub const SYSTEM_NAME: &str = "og.physics";

pub use og_physics_data::{MeshDesc, PolylineDesc};

/// The bit of a mesh handle that marks a mesh generated from world state
/// (a tilemap's merged solid regions) rather than loaded as an asset:
/// the shapes of colliders naming one are saved with the world, so a save
/// restores without the mesh registered. Asset handles never set it, and
/// a handle with it still fits a JavaScript number (below 2^53).
pub const GENERATED_MESH: u64 = 1 << 52;

/// A generated mesh's handle: FNV-1a over its geometry's 32-bit words with
/// [`GENERATED_MESH`] set, so equal meshes share one and a replay or a
/// restore names the same handle.
pub fn generated_mesh_handle(mesh: &MeshDesc) -> u64 {
    let coords = mesh.positions.iter().flat_map(|p| p.to_array());
    let words = coords
        .map(f32::to_bits)
        .chain(mesh.indices.iter().flatten().copied());
    let h = og_core::hash::hash_words(words.map(u64::from));
    GENERATED_MESH | (h & (GENERATED_MESH - 1))
}

/// A rotation taking unit vector `from` to unit vector `to`, from square
/// roots only (glam's `from_rotation_arc` reaches for `sin_cos` when they
/// are opposite).
pub(crate) fn arc(from: Vec3, to: Vec3) -> Quat {
    let d = from.dot(to);
    if d < -0.999_999 {
        let o = from.any_orthonormal_vector();
        return Quat::from_xyzw(o.x, o.y, o.z, 0.0);
    }
    let c = from.cross(to);
    Quat::from_xyzw(c.x, c.y, c.z, 1.0 + d).normalize()
}

/// The handle to an installed physics system: mesh registration and scene
/// queries. Cloning shares the same system.
#[derive(Clone)]
pub struct PhysicsSystem {
    shared: Arc<Mutex<Shared>>,
    ids: Arc<Ids>,
}

impl std::fmt::Debug for PhysicsSystem {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("PhysicsSystem").finish_non_exhaustive()
    }
}

use og_core::lock;

/// The simulation as the `og.physics` state block saves it: a profile tag
/// (none, 2 or 3) and the bincode of the profile's [`dim3::Sim`].
struct PhysicsState(Arc<Mutex<Shared>>);

#[cfg(feature = "dim3")]
pub use og_physics_data::{BakeKind, bake_collider};

/// Registers the physics types, inserts `settings` as the `og.Physics`
/// resource (replacing one already there) and schedules the `og.physics`
/// system at the end of the schedule, with its `og.physics` state block.
/// Install it after the systems that move kinematic bodies and before the
/// ones that read the simulated transforms.
pub fn install(world: &mut World, settings: Physics) -> Result<PhysicsSystem> {
    let physics = PhysicsSystem::register(world, settings)?;
    physics.schedule(world)?;
    Ok(physics)
}

/// The name of the system [`PhysicsSystem::query_system`] returns.
pub const QUERY_SYSTEM_NAME: &str = "og.physics.queries";

impl PhysicsSystem {
    /// The first half of [`install`]: registers the types and inserts
    /// `settings` as `og.Physics`, scheduling nothing. A host that runs
    /// [`Self::query_system`] before its own systems calls this, adds that
    /// system, adds its systems, then calls [`Self::schedule`].
    pub fn register(world: &mut World, settings: Physics) -> Result<PhysicsSystem> {
        check_profile(settings.profile)?;
        let ids = Arc::new(Ids::register(world)?);
        world.insert_resource(settings)?;
        Ok(PhysicsSystem {
            shared: Arc::new(Mutex::new(Shared::default())),
            ids,
        })
    }

    /// The second half of [`install`]: schedules `og.physics` at the end of
    /// the schedule, with its `og.physics` state block.
    pub fn schedule(&self, world: &mut World) -> Result<()> {
        self.schedule_with_river_drag(world, |_| {})
    }

    /// Like `schedule`, returning drag reactions to the host's hydraulic
    /// solver once after a successful step, never during a query or substep.
    pub fn schedule_with_river_drag(
        &self,
        world: &mut World,
        react: impl Fn(&[RiverDrag]) + Send + 'static,
    ) -> Result<()> {
        schedule(world, &self.shared, &self.ids, react)
    }

    /// Initializes the authoritative simulation before gameplay on the first
    /// tick (also after restoring a snapshot without physics state). Once it
    /// exists this system does no gathering or synchronization: queries read
    /// what the preceding step left. Schedule before gameplay, after terrain
    /// restore replay. It never advances physics or consumes queued pushes.
    /// A world with nothing to simulate builds none, as the step builds none
    /// (tick.rs): its queries find nothing.
    pub fn query_system(
        &self,
    ) -> (
        SystemDesc,
        impl Fn(&mut SystemContext<'_>) -> Result<()> + Send + 'static + use<>,
    ) {
        let mut desc = SystemDesc::new(QUERY_SYSTEM_NAME)
            .read::<Physics>()
            .read::<RigidBody>()
            .read::<Collider>();
        desc.reads.push(gather::TRANSFORM.to_string());
        desc.reads.push(Velocity::NAME.to_string());
        for name in gather::READ {
            desc.reads.push(name.to_string());
        }
        let (shared, ids) = (self.shared.clone(), self.ids.clone());
        let run = move |ctx: &mut SystemContext<'_>| {
            {
                let mut shared = lock(&shared);
                forget_outlived(&mut shared, &|e| ctx.is_alive(Entity::from_bits(e)));
                if has_sim(&shared) {
                    return Ok(());
                }
            }
            let settings = *ctx.resource::<Physics>()?;
            let scene = ctx.with_parent_frames(|frames| {
                gather::gather(
                    &|i| ctx.query_with(&QUERIES[i].desc(false)),
                    &|e, id| ctx.get_bytes(e, id),
                    &ids,
                    &mut ids.kept(),
                    frames,
                    None,
                )
            })??;
            initialize_sim(&settings, ctx.time().dt(), &scene, &mut lock(&shared))
        };
        (desc, run)
    }

    /// A cheap handle to scene queries over the authoritative simulation.
    /// Gameplay systems run before physics, so they see the tick-start state.
    /// Refused until `query_system` or a step initializes it.
    pub fn tick_query(&self) -> Result<PhysicsQuery> {
        let shared = lock(&self.shared);
        if !has_sim(&shared) && !shared.nothing {
            return Err(Error::new(
                ErrorKind::Invalid,
                "physics queries need initialization: schedule og.physics.queries before gameplay",
            ));
        }
        Ok(PhysicsQuery {
            shared: self.shared.clone(),
            ahead: false,
        })
    }

    /// Best-effort incremental query sync from inside a running system.
    /// If the calling system does not declare read access to Transform/Collider,
    /// skips sync silently and returns `tick_query()` over the tick-start state.
    pub fn tick_query_synced(&self, ctx: &SystemContext<'_>) -> Result<PhysicsQuery> {
        let can_sync = has_sim(&lock(&self.shared));
        if can_sync {
            let gathered = ctx.with_parent_frames(|frames| {
                gather::gather(
                    &|i| ctx.query_with(&QUERIES[i].desc(false)),
                    &|e, id| ctx.get_bytes(e, id),
                    &self.ids,
                    &mut gather::Kept::default(),
                    frames,
                    None,
                )
            });
            if let Ok(Ok(scene)) = gathered {
                // It has a simulation: none is built, so no settings are read.
                let none = |_: &mut Shared| Ok(Sims::default());
                return self.query_scene(&scene, Some(ctx.time().tick), none);
            }
        }
        self.tick_query()
    }
}

fn schedule(
    world: &mut World,
    shared: &Arc<Mutex<Shared>>,
    ids: &Arc<Ids>,
    react: impl Fn(&[RiverDrag]) + Send + 'static,
) -> Result<()> {
    let mut desc = SystemDesc::new(SYSTEM_NAME)
        .read::<Physics>()
        .write::<RigidBody>()
        .read::<Collider>()
        .write::<Velocity>()
        .read::<Contact>()
        .write::<Contact>()
        .write::<CollisionStarted>()
        .write::<CollisionEnded>()
        .write::<SensorEntered>()
        .write::<SensorExited>()
        .write::<CharacterEvent>()
        .write::<Splash>()
        .write::<BodySlept>()
        .write::<BodyWoke>()
        .write::<JointBroken>();
    desc.writes.push(gather::TRANSFORM.to_string());
    for name in gather::WRITTEN {
        desc.writes.push(name.to_string());
    }
    for name in gather::READ {
        if !gather::WRITTEN.contains(&name) {
            desc.reads.push(name.to_string());
        }
    }
    for q in QUERIES {
        desc = desc.query(q.desc(true));
    }
    let (s, i) = (shared.clone(), ids.clone());
    world.add_system(desc, move |ctx| {
        let drag = run(ctx, &i, &s)?;
        if !drag.is_empty() {
            react(&drag);
        }
        Ok(())
    })?;
    world.add_state_block(SYSTEM_NAME, Box::new(PhysicsState(shared.clone())))?;
    Ok(())
}

fn check_profile(profile: u32) -> Result<()> {
    match profile {
        #[cfg(feature = "dim2")]
        PROFILE_2D => Ok(()),
        #[cfg(not(feature = "dim2"))]
        PROFILE_2D => Err(Error::new(
            ErrorKind::Invalid,
            "og.Physics.profile is 2; this build does not include the `dim2` physics feature",
        )),
        #[cfg(feature = "dim3")]
        PROFILE_3D => Ok(()),
        #[cfg(not(feature = "dim3"))]
        PROFILE_3D => Err(Error::new(
            ErrorKind::Invalid,
            "og.Physics.profile is 3; this build does not include the `dim3` physics feature",
        )),
        other => Err(Error::new(
            ErrorKind::Invalid,
            format!("og.Physics.profile is {other}; it must be 2 (2D) or 3 (3D)"),
        )),
    }
}

impl PhysicsSystem {
    /// Registers (or replaces) the geometry of mesh `handle` for convex,
    /// polygon and triangle-mesh colliders. Meshes are assets, not world
    /// state: a world restored into a fresh engine needs them registered
    /// again, like every other asset. New geometry rebuilds the colliders
    /// made from the mesh at the next step; the same geometry again changes
    /// nothing.
    pub fn set_mesh(&self, handle: u64, mesh: MeshDesc) -> Result<()> {
        mesh.check(handle)?;
        let mut shared = lock(&self.shared);
        if shared.meshes.get(&handle).is_some_and(|m| **m == mesh) {
            return Ok(());
        }
        shared.mesh_hashes.insert(handle, mesh.content_hash());
        shared.meshes.insert(handle, Arc::new(mesh));
        shared.stale_meshes.insert(handle);
        shared.field_edits.remove(&handle);
        #[cfg(feature = "dim3")]
        shared.shapes3.retain(|k, _| k.mesh != handle);
        #[cfg(feature = "dim2")]
        shared.shapes2.retain(|k, _| k.mesh != handle);
        Ok(())
    }

    /// Registers native segments for SHAPE_POLYLINE without a mesh round trip.
    /// Like meshes, these are assets and must be registered after a fresh load.
    pub fn set_polyline(&self, handle: u64, line: PolylineDesc) -> Result<()> {
        if line.positions.len() < 2
            || line.positions.iter().any(|p| !p.is_finite())
            || line.segments.is_empty()
            || line
                .segments
                .iter()
                .any(|s| s[0] == s[1] || s.iter().any(|&i| i as usize >= line.positions.len()))
        {
            return Err(Error::new(
                ErrorKind::Invalid,
                "a polyline needs finite vertices and valid, non-degenerate segments",
            ));
        }
        let mut shared = lock(&self.shared);
        if shared.polylines.get(&handle).is_some_and(|p| **p == line) {
            return Ok(());
        }
        shared.polylines.insert(handle, Arc::new(line));
        shared.stale_meshes.insert(handle);
        #[cfg(feature = "dim2")]
        shared.shapes2.retain(|k, _| k.mesh != handle);
        #[cfg(feature = "dim3")]
        shared.shapes3.retain(|k, _| k.mesh != handle);
        Ok(())
    }

    /// A collider shape [`bake_collider`] baked for mesh `handle`,
    /// decoded now (between ticks, not in the step that first needs it): a
    /// SHAPE_TRIMESH collider naming the same content hash takes its BVH,
    /// transformed at any scale, instead of rebuilding one.
    /// Refused for bytes another bake format wrote. 3D only.
    #[cfg(feature = "dim3")]
    pub fn set_baked_collider(&self, handle: u64, bytes: &[u8]) -> Result<()> {
        let shape = dim3::unbake(bytes)?;
        let mut shared = lock(&self.shared);
        shared.baked3.insert(handle, shape);
        shared.shapes3.retain(|k, _| k.mesh != handle);
        shared.stale_meshes.insert(handle);
        Ok(())
    }

    #[cfg(not(feature = "dim3"))]
    pub fn set_baked_collider(&self, _handle: u64, _bytes: &[u8]) -> Result<()> {
        Err(Error::new(
            ErrorKind::Invalid,
            "baked 3D colliders require the `dim3` feature",
        ))
    }

    /// What a convex or triangle-mesh collider whose `mesh` was never given
    /// to [`set_mesh`](Self::set_mesh) is built from: the host's geometry
    /// under that handle, asked for once, when a collider first needs it
    /// (`None`: no such geometry, the collider is refused as before). A host
    /// that holds many geometries few colliders use (a large scene's
    /// meshes) need not copy every one into physics up front.
    pub fn set_mesh_source(&self, source: Option<MeshSource>) {
        lock(&self.shared).mesh_source = source;
    }

    /// Where this world's physics runs on the lanes from the next step:
    /// on the pool or kept on the stepping thread, and with which grains
    /// ([`PhysicsLanes`]). The world's, not the process's; never world state.
    pub fn set_lanes(&self, lanes: PhysicsLanes) {
        lock(&self.shared).lanes = lanes;
    }

    /// Registers (or replaces) the height field `handle` that
    /// [`SHAPE_HEIGHTFIELD`] colliders name (a terrain; 3D only). An asset
    /// like a mesh: a world restored into a fresh engine needs it
    /// registered again. New heights (a terrain edit) rebuild the colliders
    /// made from it at the next step; the same heights change nothing.
    pub fn set_heightfield(&self, handle: u64, field: HeightfieldDesc) -> Result<()> {
        self.check_heightfield(handle, &field)?;
        if field.heights.iter().any(|h| !h.is_finite()) {
            return Err(Error::new(
                ErrorKind::Invalid,
                format!("height field {handle}: its size must be positive and its heights finite"),
            ));
        }
        let mut shared = lock(&self.shared);
        if shared
            .heightfields
            .get(&handle)
            .is_some_and(|f| **f == field)
        {
            return Ok(());
        }
        shared.heightfields.insert(handle, Arc::new(field));
        #[cfg(feature = "dim3")]
        if reload_restored(&mut shared, handle)? {
            return Ok(());
        }
        shared.stale_meshes.insert(handle);
        shared.field_edits.remove(&handle);
        #[cfg(feature = "dim3")]
        {
            shared.shapes3.retain(|k, _| k.mesh != handle);
            shared.chunks3.retain(|k, _| k.mesh != handle);
        }
        Ok(())
    }

    /// What height field `handle` is made of from place to place, for every
    /// surface tag a contact or a query answers on it (`None`: one material,
    /// its collider's). Like the heights, an asset to register again in a
    /// fresh engine; no collider is rebuilt.
    pub fn set_ground(&self, handle: u64, tag: Option<GroundTag>) {
        let mut shared = lock(&self.shared);
        let grounds = Arc::make_mut(&mut shared.grounds);
        match tag {
            Some(tag) => grounds.insert(handle, tag),
            None => grounds.remove(&handle),
        };
    }

    /// Registers new heights for height field `handle` that differ from
    /// the ones registered only inside `lo`..`hi` (the field's own space:
    /// metres, centred on it; a terrain edit's rectangle), with the same
    /// columns, rows and size. Its static colliders rebuild at the next
    /// step only the chunks ([`FIELD_CHUNK`] cells a side) under the
    /// rectangle, keeping the others and their contacts; a field of one
    /// chunk, or one not registered yet, is set whole as
    /// [`set_heightfield`](Self::set_heightfield) does. Heights outside the
    /// rectangle are taken as they are, unchecked.
    pub fn edit_heightfield(
        &self,
        handle: u64,
        field: HeightfieldDesc,
        lo: Vec2,
        hi: Vec2,
    ) -> Result<()> {
        let same_shape = {
            let shared = lock(&self.shared);
            shared.heightfields.get(&handle).is_some_and(|f| {
                (f.columns, f.rows, f.size) == (field.columns, field.rows, field.size)
                    && f.stamps == field.stamps
            })
        };
        let (cx, cz) = field_chunks(field.columns, field.rows);
        if !same_shape || cx * cz <= 1 || !(lo.is_finite() && hi.is_finite()) {
            return self.set_heightfield(handle, field);
        }
        self.check_heightfield(handle, &field)?;
        let chunks = chunks_under(&field, lo.min(hi), lo.max(hi));
        for &k in &chunks {
            let ([c0, c1], [r0, r1]) = chunk_samples(&field, k);
            for r in r0..=r1 {
                let row = &field.heights
                    [(r * field.columns + c0) as usize..=(r * field.columns + c1) as usize];
                if row.iter().any(|h| !h.is_finite()) {
                    return Err(Error::new(
                        ErrorKind::Invalid,
                        format!("height field {handle}: its heights must be finite"),
                    ));
                }
            }
        }
        let mut shared = lock(&self.shared);
        let whole_pending =
            shared.stale_meshes.contains(&handle) && !shared.field_edits.contains_key(&handle);
        shared.heightfields.insert(handle, Arc::new(field));
        #[cfg(feature = "dim3")]
        if reload_restored(&mut shared, handle)? {
            return Ok(());
        }
        shared.stale_meshes.insert(handle);
        // A body's collider is the whole field: built again.
        #[cfg(feature = "dim3")]
        {
            shared.shapes3.retain(|k, _| k.mesh != handle);
            shared.chunks3.retain(|k, _| {
                k.mesh != handle
                    || key_chunk(k.shape).is_some_and(|c| chunks.binary_search(&c).is_err())
            });
        }
        if !whole_pending {
            shared.field_edits.entry(handle).or_default().extend(chunks);
        }
        Ok(())
    }

    /// Refuses a height field its dimensions cannot take.
    fn check_heightfield(&self, handle: u64, field: &HeightfieldDesc) -> Result<()> {
        if field.columns < 2 || field.rows < 2 {
            return Err(Error::new(
                ErrorKind::Invalid,
                format!(
                    "height field {handle} needs at least 2 × 2 heights, got {} × {}",
                    field.columns, field.rows
                ),
            ));
        }
        if field.heights.len() != (field.columns * field.rows) as usize {
            return Err(Error::new(
                ErrorKind::Invalid,
                format!(
                    "height field {handle}: {} × {} needs {} heights, got {}",
                    field.columns,
                    field.rows,
                    field.columns * field.rows,
                    field.heights.len()
                ),
            ));
        }
        if let Some(h) = &field.holes
            && h.len() != ((field.columns - 1) * (field.rows - 1)) as usize
        {
            return Err(Error::new(
                ErrorKind::Invalid,
                format!(
                    "height field {handle}: {} × {} heights have {} cells, its holes {}",
                    field.columns,
                    field.rows,
                    (field.columns - 1) * (field.rows - 1),
                    h.len()
                ),
            ));
        }
        if !(field.size.x > 0.0 && field.size.y > 0.0 && field.size.is_finite()) {
            return Err(Error::new(
                ErrorKind::Invalid,
                format!("height field {handle}: its size must be positive and its heights finite"),
            ));
        }
        Ok(())
    }

    fn push(
        &self,
        entity: Entity,
        kind: PushKind,
        vector: Vec3,
        point: Option<Vec3>,
    ) -> Result<()> {
        if !vector.is_finite() || point.is_some_and(|p| !p.is_finite()) {
            return Err(Error::new(
                ErrorKind::Invalid,
                format!("a force, impulse or torque must be finite, got {vector} at {point:?}"),
            ));
        }
        lock(&self.shared).pushes.push(Push {
            entity: entity.to_bits(),
            kind,
            vector,
            point,
        });
        Ok(())
    }

    /// Pushes the dynamic body of `entity` with `force` (N, world axes)
    /// over the next step, at `point` (world space) or its centre of mass:
    /// call it every tick for a steady force (thrust, wind, downforce).
    /// Applied by the next `og.physics` step, in the order given, and gone
    /// after it; a hit stop drops it. Other bodies ignore it.
    pub fn apply_force(&self, entity: Entity, force: Vec3, point: Option<Vec3>) -> Result<()> {
        self.push(entity, PushKind::Force, force, point)
    }

    /// Gives the dynamic body of `entity` an `impulse` (N·s, world axes) at
    /// `point` or its centre of mass: a sudden change of its momentum (a
    /// kick, a hit, a jump), applied by the next step (after a hit stop
    /// ends).
    pub fn apply_impulse(&self, entity: Entity, impulse: Vec3, point: Option<Vec3>) -> Result<()> {
        self.push(entity, PushKind::Impulse, impulse, point)
    }

    /// Turns the dynamic body of `entity` with `torque` (N·m about each
    /// world axis; 2D uses z) over the next step, as [`Self::apply_force`].
    pub fn apply_torque(&self, entity: Entity, torque: Vec3) -> Result<()> {
        self.push(entity, PushKind::Torque, torque, None)
    }

    /// Gives the dynamic body of `entity` an angular impulse (N·m·s about
    /// each world axis; 2D uses z), as [`Self::apply_impulse`].
    pub fn apply_torque_impulse(&self, entity: Entity, torque: Vec3) -> Result<()> {
        self.push(entity, PushKind::TorqueImpulse, torque, None)
    }

    /// Registers (or replaces) the instance set `handle` that colliders
    /// with `instances` name: each instance's kind and its position,
    /// rotation and scale in the collider's frame. An asset like a mesh;
    /// new instances rebuild the colliders made from it at the next step.
    pub fn set_instances(
        &self,
        handle: u64,
        instances: impl Into<Arc<Vec<shared::InstancePose>>>,
    ) -> Result<()> {
        let instances = instances.into();
        if handle == 0
            || instances
                .iter()
                .any(|(_, p, q, s)| !p.is_finite() || !q.is_finite() || !s.is_finite())
        {
            return Err(Error::new(
                ErrorKind::Invalid,
                format!("instance set {handle}: its handle must not be 0 and its instances finite"),
            ));
        }
        let mut shared = lock(&self.shared);
        if shared
            .instances
            .get(&handle)
            .is_some_and(|i| *i == instances)
        {
            return Ok(());
        }
        shared.instances.insert(handle, instances);
        shared.stale_meshes.insert(handle);
        Ok(())
    }

    /// Removes instance set `handle`; colliders still naming it fail the
    /// next step.
    pub fn remove_instances(&self, handle: u64) {
        let mut shared = lock(&self.shared);
        shared.instances.remove(&handle);
        shared.stale_meshes.insert(handle);
    }

    /// Removes mesh `handle`; colliders still naming it fail the next step.
    pub fn remove_mesh(&self, handle: u64) {
        let mut shared = lock(&self.shared);
        shared.meshes.remove(&handle);
        shared.polylines.remove(&handle);
        shared.mesh_hashes.remove(&handle);
        #[cfg(feature = "dim3")]
        shared.baked3.remove(&handle);
        shared.heightfields.remove(&handle);
        if shared.grounds.contains_key(&handle) {
            Arc::make_mut(&mut shared.grounds).remove(&handle);
        }
        shared.stale_meshes.insert(handle);
        shared.field_edits.remove(&handle);
        #[cfg(feature = "dim3")]
        {
            shared.shapes3.retain(|k, _| k.mesh != handle);
            shared.chunks3.retain(|k, _| k.mesh != handle);
        }
        #[cfg(feature = "dim2")]
        shared.shapes2.retain(|k, _| k.mesh != handle);
    }

    /// Queries over `world` as it stands between ticks: the authoritative
    /// simulation, or a copy with the edits since its last step (static
    /// colliders, new bodies, moved fixed ones, what is gone). It changes
    /// nothing a step reads.
    pub fn query(&self, world: &World) -> Result<PhysicsQuery> {
        let settings = *world.resource::<Physics>()?;
        let scene = world.with_parent_frames(|frames| {
            gather::gather(
                &|i| world.query(&QUERIES[i].desc(false)),
                &|e, id| world.get_bytes(e, id),
                &self.ids,
                // Outside a system nothing kept can be relied on (`gather::Kept`).
                &mut gather::Kept::default(),
                frames,
                None,
            )
        })??;
        self.query_scene(&scene, None, |shared| {
            build_sims(&settings, world.time().dt(), &scene, shared)
        })
    }

    /// Queries over `scene`, asked for by a system of `tick` or between ticks;
    /// `build` makes the simulation they read before the first step.
    fn query_scene(
        &self,
        scene: &Scene,
        tick: Option<u64>,
        build: impl FnOnce(&mut Shared) -> Result<Sims>,
    ) -> Result<PhysicsQuery> {
        let shared = &mut *lock(&self.shared);
        let kept = shared.ahead.take().filter(|a| a.tick == tick);
        let sims = match kept {
            Some(ahead) => Some(ahead.sims),
            None if has_sim(shared) => outside(|| copy_behind(scene, shared)),
            None => Some(build(shared)?),
        };
        if let Some(sims) = sims {
            outside(|| {
                #[cfg(feature = "dim3")]
                if let Some(sim) = &sims.sim3 {
                    lock(sim).sync_queries(scene, shared)?;
                }
                #[cfg(feature = "dim2")]
                if let Some(sim) = &sims.sim2 {
                    lock(sim).sync_queries(scene, shared)?;
                }
                Ok::<(), Error>(())
            })?;
            shared.ahead = Some(Ahead { sims, tick });
        }
        Ok(PhysicsQuery {
            shared: self.shared.clone(),
            ahead: true,
        })
    }
}

/// A copy of the simulation for queries, when `scene` was edited since it stepped.
fn copy_behind(scene: &Scene, shared: &Shared) -> Option<Sims> {
    let mut copy = Sims::default();
    #[cfg(feature = "dim3")]
    if let Some(sim) = shared.sim3.as_deref() {
        let sim = lock(sim);
        copy.sim3 = Some(
            sim.behind(scene)
                .then(|| Arc::new(Mutex::new(Box::new(sim.for_queries()))))?,
        );
    }
    #[cfg(feature = "dim2")]
    if let Some(sim) = shared.sim2.as_deref() {
        let sim = lock(sim);
        copy.sim2 = Some(
            sim.behind(scene)
                .then(|| Arc::new(Mutex::new(Box::new(sim.for_queries()))))?,
        );
    }
    Some(copy)
}

/// Drops a simulation everything of which was despawned (a restart): the
/// next is built as a fresh world's is, so the restarted world's first step
/// is a fresh start's to the bit.
pub(crate) fn forget_outlived(shared: &mut Shared, alive: &dyn Fn(u64) -> bool) {
    #[cfg(feature = "dim3")]
    if shared
        .sim3
        .as_deref()
        .is_some_and(|s| lock(s).outlived(alive))
    {
        shared.sim3 = None;
        shared.restored = None;
    }
    #[cfg(feature = "dim2")]
    if shared
        .sim2
        .as_deref()
        .is_some_and(|s| lock(s).outlived(alive))
    {
        shared.sim2 = None;
    }
}

fn has_sim(shared: &Shared) -> bool {
    let mut active = false;
    #[cfg(feature = "dim3")]
    {
        active |= shared.sim3.is_some();
    }
    #[cfg(feature = "dim2")]
    {
        active |= shared.sim2.is_some();
    }
    active
}

fn initialize_sim(settings: &Physics, dt: f32, scene: &Scene, shared: &mut Shared) -> Result<()> {
    if has_sim(shared) {
        return Ok(());
    }
    // A game without physics never builds rapier's world.
    shared.nothing = scene.is_empty();
    let built = build_sims(settings, dt, scene, shared)?;
    #[cfg(feature = "dim3")]
    {
        shared.sim3 = built.sim3;
    }
    #[cfg(feature = "dim2")]
    {
        shared.sim2 = built.sim2;
    }
    Ok(())
}

/// The simulation of `scene` before any step; none of nothing to simulate.
fn build_sims(settings: &Physics, dt: f32, scene: &Scene, shared: &mut Shared) -> Result<Sims> {
    check_profile(settings.profile)?;
    let mut sims = Sims::default();
    if !scene.is_empty() {
        build_sim(settings, dt, scene, shared, &mut sims)?;
    }
    Ok(sims)
}

#[inline(never)]
fn build_sim(
    settings: &Physics,
    dt: f32,
    scene: &Scene,
    shared: &mut Shared,
    sims: &mut Sims,
) -> Result<()> {
    outside(|| {
        match settings.profile {
            #[cfg(feature = "dim3")]
            PROFILE_3D => {
                let sim = dim3::Sim::initialize(settings, dt, scene, shared)?;
                sims.sim3 = Some(Arc::new(Mutex::new(Box::new(sim))));
            }
            #[cfg(feature = "dim2")]
            PROFILE_2D => {
                let sim = dim2::Sim::initialize(settings, dt, scene, shared)?;
                sims.sim2 = Some(Arc::new(Mutex::new(Box::new(sim))));
            }
            other => return Err(check_profile(other).unwrap_err()),
        }
        Ok(())
    })
}

/// Runs `f`, physics work outside the step (building a query view, a
/// raycast, a shape cast, an overlap), where og-lanes runs work outside its
/// helpers ([`og_lanes::serial`]): on the calling thread inside its
/// one-thread pool, so parry's own `rayon::join` (its tree traversals, a
/// shape against a large triangle mesh) runs inline there and never reaches
/// rayon's global pool or waits on another thread; on the web a panic in it
/// traps the engine thread with the structured crash instead of hanging it.
/// A fault injected at the physics site fires here.
fn outside<R: Send>(f: impl FnOnce() -> R + Send) -> R {
    og_lanes::serial(og_lanes::Site::Physics, f)
}

/// `v` normalised; refused when zero (or zero in the profile's plane).
pub(crate) fn direction(v: Vec3, what: &str, profile: &str) -> Result<Vec3> {
    let len2 = v.length_squared();
    if !len2.is_finite() || len2 <= 0.0 {
        return Err(Error::new(
            ErrorKind::Invalid,
            format!(
                "{what}.direction must be finite and non-zero in the {profile} profile, got {v}"
            ),
        ));
    }
    Ok(v / len2.sqrt())
}

/// `q` normalised; a zero or non-finite quaternion is the identity.
pub(crate) fn unit(q: Quat) -> Quat {
    let len2 = q.length_squared();
    if len2 > 1e-12 && len2.is_finite() {
        q / len2.sqrt()
    } else {
        Quat::IDENTITY
    }
}
