//! What the system keeps between ticks, and the keys and chunks of the
//! shapes it builds.

use super::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub(crate) struct ShapeKey {
    pub shape: u32,
    pub mesh: u64,
    pub scale: [u32; 3],
    pub round_radius: u32,
}

const STAMPS_SHAPE: u32 = SHAPE_HEIGHTFIELD | !0xff;

/// The key of chunk `chunk` of the height field ([`FIELD_CHUNK`]) or voxel
/// grid `key` names: the chunk plus 1 in the shape code's bits from 8 (a
/// save's [`Hole`] names a chunk so); a code with none there is the whole.
pub(crate) fn chunk_key(key: ShapeKey, chunk: u32) -> ShapeKey {
    ShapeKey {
        shape: (key.shape & 0xff) | ((chunk + 1) << 8),
        ..key
    }
}

/// The chunk a shape code names ([`chunk_key`]), if it is a chunk's.
pub(crate) fn key_chunk(shape: u32) -> Option<u32> {
    (matches!(shape & 0xff, SHAPE_HEIGHTFIELD | SHAPE_VOXELS)
        && shape >> 8 != 0
        && shape != STAMPS_SHAPE)
        .then(|| (shape >> 8) - 1)
}

/// The key of the cliff-stamps triangle mesh of the height field `key` names
/// (a save's [`Hole`] and the shape cache name it so).
pub(crate) fn stamps_key(key: ShapeKey) -> ShapeKey {
    ShapeKey {
        shape: STAMPS_SHAPE,
        ..key
    }
}

/// Whether a shape code names a height field's cliff stamps ([`stamps_key`]).
pub(crate) fn is_stamps_shape(shape: u32) -> bool {
    shape == STAMPS_SHAPE
}

/// Segments extracted from a `MeshDesc` for [`SHAPE_POLYLINE`]: empty `indices`
/// gives a single open chain `0..n`; each `[a, b, c]` with `c == a || c == b`
/// yields a single segment `[a, b]`, otherwise the three triangle edges.
pub(crate) fn polyline_segments(mesh: &crate::MeshDesc) -> Option<Vec<[u32; 2]>> {
    if mesh.indices.is_empty() {
        return None;
    }
    let mut segs = Vec::with_capacity(mesh.indices.len());
    for &[a, b, c] in &mesh.indices {
        if c == a || c == b {
            if a != b {
                segs.push([a, b]);
            }
        } else {
            segs.push([a, b]);
            segs.push([b, c]);
            segs.push([c, a]);
        }
    }
    Some(segs)
}

/// What a [`Push`] is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) enum PushKind {
    /// A force (N) over the next step.
    Force,
    /// An impulse (N·s) at once.
    Impulse,
    /// A torque (N·m) over the next step.
    Torque,
    /// An angular impulse (N·m·s) at once.
    TorqueImpulse,
    /// An explosion on the water about its point: `vector` is its radius (m)
    /// and the speed (m/s) it drives the water down with. On no entity.
    Blast,
    /// A track laid in the soft ground of its entity begins at its point:
    /// `vector` is half its width (m) and what bore on it (N).
    TrackFrom,
    /// It goes on from the push before to its point.
    TrackTo,
}

/// A force, impulse or torque game code gave a body, applied by the next
/// step (world state: the `og.physics` state block saves those not yet
/// applied).
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub(crate) struct Push {
    pub entity: u64,
    pub kind: PushKind,
    /// The force, impulse, torque or angular impulse, in world axes.
    pub vector: Vec3,
    /// Where a force or impulse acts (world space); `None` at the centre of mass.
    pub point: Option<Vec3>,
}

impl Push {
    /// The stir of a [`PushKind::Blast`].
    pub(crate) fn blast(&self) -> Option<og_env::stir::Stir> {
        let at = self.point.filter(|_| self.kind == PushKind::Blast)?;
        Some(og_env::stir::Stir::blast(at, self.vector.x, self.vector.y))
    }
}

/// The host's geometry by handle, for [`PhysicsSystem::set_mesh_source`].
pub type MeshSource = Arc<dyn Fn(u64) -> Option<MeshDesc> + Send + Sync>;

/// Where a height field is touched, for its [`GroundKind`].
#[derive(Clone, Copy, Debug)]
pub struct GroundPoint {
    /// The point in the field's own space, as [`HeightfieldDesc`] has it
    /// (unscaled, about its centre). A contact's lies on the other shape, so
    /// a little in or out of the surface.
    pub at: Vec3,
    /// The contact's or query's world normal, out of the field.
    pub normal: Vec3,
    /// How the field stands in the world.
    pub rotation: Quat,
    pub scale: Vec3,
}

/// What a height field is made of where it is touched.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Ground {
    /// Its surface tag; 0 leaves it to og.Collider.surfaceTag.
    pub tag: u32,
    /// How it gives under what bears on it.
    pub soft: og_env::marks::Soft,
}

/// What a height field is made of from place to place
/// ([`PhysicsSystem::set_ground`]).
#[derive(Clone)]
pub struct GroundKind {
    pub at: Arc<dyn Fn(&GroundPoint) -> Ground + Send + Sync>,
    /// Whether it is soft anywhere, and whether it lets go of dust or powder.
    pub soft: bool,
    pub dusty: bool,
}

/// What walks on feet of its own this tick, and those that came down.
#[derive(Default)]
pub(crate) struct Footfalls {
    pub footed: Vec<Entity>,
    /// Each with the body whose foot it is.
    pub steps: Vec<(Entity, crate::SurfaceContact)>,
    /// Whose feet tell where they come down ([`FootPrint`]), and where they
    /// did.
    pub printed: Vec<Entity>,
    pub prints: Vec<FootPrint>,
}

/// A foot that an animation put down on the ground.
#[derive(Clone, Copy, Debug)]
pub struct FootPrint {
    /// The body whose foot it is, and which of its feet.
    pub body: Entity,
    pub foot: u32,
    /// The middle of its sole on the ground, and which way it points.
    pub point: Vec3,
    pub ahead: Vec3,
    /// The body of the ground it stands on.
    pub ground: Entity,
}

/// What the ground is made of from place to place, as colliders have it.
#[derive(Clone, Default)]
pub(crate) struct Grounds {
    /// [`Shared::grounds`].
    pub fields: Arc<IdMap<u64, GroundKind>>,
    pub voxels: voxels::Voxels,
}

impl Shared {
    pub fn ground(&self) -> Grounds {
        Grounds {
            fields: self.grounds.clone(),
            voxels: self.voxels.clone(),
        }
    }

    /// The step takes in what was dug and filled since the last one.
    pub fn take_voxel_edits(&mut self) {
        for (handle, chunks) in self.voxels.take() {
            if !chunks.is_empty() {
                self.stale_meshes.insert(handle);
                self.field_edits.entry(handle).or_default().extend(chunks);
            }
        }
    }
}

/// The simulation of the active profile.
#[derive(Clone, Default)]
pub(crate) struct Sims {
    #[cfg(feature = "dim3")]
    pub sim3: Option<Arc<Mutex<Box<dim3::Sim>>>>,
    #[cfg(feature = "dim2")]
    pub sim2: Option<Arc<Mutex<Box<dim2::Sim>>>>,
}

/// What the system keeps between ticks: the simulation of the active
/// profile (world state, saved by [`PhysicsState`]), registered meshes and
/// the shapes built from them (assets and caches).
#[derive(Default)]
pub(crate) struct Shared {
    #[cfg(feature = "dim3")]
    pub sim3: Option<Arc<Mutex<Box<dim3::Sim>>>>,
    #[cfg(feature = "dim2")]
    pub sim2: Option<Arc<Mutex<Box<dim2::Sim>>>>,
    /// What queries between ticks read while the world has edits no step took
    /// in: a simulation of their own. Neither a step nor a system of the tick
    /// reads it: who asks between ticks, and what, is no part of the world, and
    /// two peers of a session ask differently.
    pub ahead: Option<Sims>,
    /// Initialization found nothing to simulate and built no simulation:
    /// queries answer that nothing is there until a step builds one.
    pub nothing: bool,
    /// Meshes registered with new geometry since the last step; colliders
    /// built from them are rebuilt.
    pub stale_meshes: BTreeSet<u64>,
    pub meshes: IdMap<u64, Arc<MeshDesc>>,
    pub polylines: IdMap<u64, Arc<PolylineDesc>>,
    pub mesh_hashes: IdMap<u64, u64>,
    /// Where a collider's mesh nobody registered comes from
    /// ([`PhysicsSystem::set_mesh_source`]).
    pub mesh_source: Option<MeshSource>,
    /// Height fields by handle (assets, like meshes).
    pub heightfields: IdMap<u64, Arc<HeightfieldDesc>>,
    /// The materials of the height fields that have more than one, by the
    /// same handles ([`PhysicsSystem::set_ground`]).
    pub grounds: Arc<IdMap<u64, GroundKind>>,
    /// The world's voxel grids (world state, saved with the simulation).
    pub voxels: voxels::Voxels,
    /// Whether the world has og.SurfaceContact, so that a step says which pairs
    /// already bore on each other ([`crate::tick::StepOut::pressed`]).
    pub contacts_heard: bool,
    /// The last tick's og.Contact events, in order, for the step to take
    /// ([`crate::tick::StepOut::touched`]); empty between ticks.
    pub touched: Vec<crate::Contact>,
    /// The feet that came down this tick before physics ran, which its
    /// contacts tell ([`PhysicsSystem::tell_steps`]); empty between ticks.
    pub footfalls: Footfalls,
    /// Instance sets by handle (assets, like meshes): each instance's kind
    /// and its position, rotation and scale in its collider's frame
    /// ([`PhysicsSystem::set_instances`]).
    pub instances: IdMap<u64, Arc<Vec<InstancePose>>>,
    /// Per stale height field whose every change since the last step was a
    /// region edit ([`PhysicsSystem::edit_heightfield`]), or edited voxel
    /// grid: the chunks those edits reached, which are all its static
    /// colliders rebuild. A stale field without an entry is rebuilt whole.
    pub field_edits: IdMap<u64, BTreeSet<u32>>,
    /// The chunk shapes of static height-field colliders of more than one
    /// chunk ([`FIELD_CHUNK`]), keyed like the shape cache with the chunk in
    /// the key's shape code ([`chunk_key`]); outside the cache's limit, so
    /// a large field's chunks are never cleared together.
    #[cfg(feature = "dim3")]
    pub chunks3: BTreeMap<ShapeKey, rapier3d::prelude::SharedShape>,
    /// Never filled (height fields are 3D only); the step is written once.
    #[cfg(feature = "dim2")]
    pub chunks2: BTreeMap<ShapeKey, rapier2d::prelude::SharedShape>,
    /// The bytes of the simulation a restore applied, until the next step
    /// ([`Restored`]).
    #[cfg(feature = "dim3")]
    pub restored: Option<Restored>,
    #[cfg(feature = "dim3")]
    pub shapes3: BTreeMap<ShapeKey, rapier3d::prelude::SharedShape>,
    #[cfg(feature = "dim2")]
    pub shapes2: BTreeMap<ShapeKey, rapier2d::prelude::SharedShape>,
    /// Triangle-mesh shapes the cook baked over a mesh at scale 1, by mesh
    /// handle ([`PhysicsSystem::set_baked_collider`]): taken instead of a
    /// build when the mesh is exactly the one baked.
    #[cfg(feature = "dim3")]
    pub baked3: IdMap<u64, og_physics_data::trimesh::BakedCollider>,
    /// Ragdoll rigs by entity (assets, like meshes) and the animation's
    /// bone poses the host gave for this tick.
    pub rigs: IdMap<u64, Arc<RagdollRig>>,
    pub ragdoll_targets: IdMap<u64, Vec<(Vec3, Quat)>>,
    /// Garment rigs by entity, with the key the host gave them (assets,
    /// like ragdoll rigs) and what holds their points, and the skin's pose of each for this tick
    /// ([`PhysicsSystem::set_garment_pose`]), taken by the step.
    pub garment_rigs: IdMap<u64, (u64, Arc<GarmentRig>, Arc<og_core::cloth::Sheet>)>,
    pub garment_poses: IdMap<u64, GarmentPose>,
    /// What the last step cost ([`PhysicsSystem::stats`]; not world state).
    pub stats: PhysicsStats,
    /// Last completed controller sweeps for diagnostics, never replay state.
    pub travel: IdMap<u64, (u64, Vec3)>,
    /// The steps run so far ([`PhysicsSystem::steps`]; not world state).
    pub steps: u64,
    /// Forces and impulses waiting for the next step, in the order given
    /// (world state, saved with the simulation).
    pub pushes: Vec<Push>,
    /// The og.Water bodies og.Buoyancy floats on, as the host read them
    /// as the tick started ([`PhysicsSystem::set_waters`]; derived from the
    /// world's components, not world state).
    pub waters: Vec<WaterBody>,
    /// The og.WaterStirs over them ([`PhysicsSystem::set_stirs`]; derived
    /// from the world's components, not world state). They move no body.
    pub stirs: Vec<og_env::stir::Stir>,
    /// How soaked each og.Cloth is, 0 dry to 1, that is not dry, as the host
    /// read it when the tick started ([`PhysicsSystem::set_soaked`]; derived
    /// from the world's components, not world state here).
    pub soaked: IdMap<u64, f32>,
    /// The world's air the next steps move things through: og.Wind and
    /// the og.WindMotors as the host read them when the tick started
    /// ([`PhysicsSystem::set_air`]; derived from the world's components,
    /// not world state here).
    pub air: og_env::air::Air,
    /// How deep the snow lies that has fallen on the ground (m), as the host
    /// read og.WeatherState when the tick started
    /// ([`PhysicsSystem::set_snow`]; not world state here).
    pub snow: f32,
    /// The world's force fields the next steps accelerate things by: the
    /// og.ForceFields as the host read them when the tick started
    /// ([`PhysicsSystem::set_forces`]; derived from the world's
    /// components, not world state here).
    pub forces: og_env::force::Forces,
    /// Where the steps run on the lanes ([`PhysicsSystem::set_lanes`];
    /// not world state).
    pub lanes: crate::PhysicsLanes,
    /// What the author is still to be told ([`PhysicsSystem::take_warnings`])
    /// and the entities already told of, each once (not world state).
    pub warnings: Vec<String>,
    pub warned: BTreeSet<u64>,
}

/// At most this many mesh-derived shapes are cached (a scale animated every
/// tick would otherwise grow the cache without bound).
pub(crate) const SHAPE_CACHE_LIMIT: usize = 1024;

/// Cells per side of one chunk of a static height-field collider. A field
/// of more cells along x or z is built as one rapier collider per chunk
/// (each a height field over its square, sharing its border samples with
/// its neighbours), so a region edit ([`PhysicsSystem::edit_heightfield`])
/// rebuilds only the chunks under it: parry's height field cannot change
/// its heights in place. A field of one chunk is one collider, as before.
pub(crate) const FIELD_CHUNK: u32 = 256;

/// The chunks along x and z of a height field of `columns` × `rows`
/// heights ([`FIELD_CHUNK`]).
pub(crate) fn field_chunks(columns: u32, rows: u32) -> (u32, u32) {
    (
        (columns.max(2) - 1).div_ceil(FIELD_CHUNK),
        (rows.max(2) - 1).div_ceil(FIELD_CHUNK),
    )
}

/// The heights chunk `k` covers (row by row, [`field_chunks`]'s x first):
/// its first and last column and row, inclusive.
pub(crate) fn chunk_samples(f: &HeightfieldDesc, k: u32) -> ([u32; 2], [u32; 2]) {
    let (cx, _) = field_chunks(f.columns, f.rows);
    let (i, j) = (k % cx, k / cx);
    let c0 = i * FIELD_CHUNK;
    let r0 = j * FIELD_CHUNK;
    (
        [c0, (c0 + FIELD_CHUNK).min(f.columns - 1)],
        [r0, (r0 + FIELD_CHUNK).min(f.rows - 1)],
    )
}

/// A height field's spacing between samples along x and z.
pub(crate) fn field_cell(f: &HeightfieldDesc) -> Vec2 {
    Vec2::new(
        f.size.x / (f.columns - 1) as f32,
        f.size.y / (f.rows - 1) as f32,
    )
}

/// Where chunk `k`'s centre lies from its field's, in the frame of a
/// collider at `scale`.
pub(crate) fn chunk_offset(f: &HeightfieldDesc, scale: Vec3, k: u32) -> Vec3 {
    let ([c0, c1], [r0, r1]) = chunk_samples(f, k);
    let centre = field_cell(f) * Vec2::new((c0 + c1) as f32, (r0 + r1) as f32) * 0.5 - f.size * 0.5;
    Vec3::new(centre.x, 0.0, centre.y) * scale.abs()
}

/// The chunks whose heights a change inside `lo`..`hi` (the field's own
/// space: metres, centred on it) can reach, ascending. A sample on a
/// chunk's edge belongs to both chunks beside it.
pub(crate) fn chunks_under(f: &HeightfieldDesc, lo: Vec2, hi: Vec2) -> Vec<u32> {
    let (cx, cz) = field_chunks(f.columns, f.rows);
    let span = |a: f32, b: f32, size: f32, n: u32, chunks: u32| {
        let cell = size / (n - 1) as f32;
        let at = |x: f32| ((x + size * 0.5) / cell).clamp(0.0, (n - 1) as f32);
        let (s0, s1) = (at(a).floor() as u32, at(b).ceil() as u32);
        (
            s0.saturating_sub(1) / FIELD_CHUNK,
            (s1 / FIELD_CHUNK).min(chunks - 1),
        )
    };
    let (i0, i1) = span(lo.x, hi.x, f.size.x, f.columns, cx);
    let (j0, j1) = span(lo.y, hi.y, f.size.y, f.rows, cz);
    (j0..=j1)
        .flat_map(|j| (i0..=i1).map(move |i| j * cx + i))
        .collect()
}

/// One instance a collider stands at: its kind, position, rotation and scale.
pub type InstancePose = (u16, Vec3, Quat, Vec3);
