//! What physics keeps beyond the components, read for drawing and by
//! game code: the points, poses and heights as the last step left them.

use super::*;

/// One bone of a ragdoll rig, in the entity's space at the rest pose.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct RagdollBone {
    /// The parent bone's index in [`RagdollRig::bones`] (it comes earlier); `None` for the root.
    pub parent: Option<u32>,
    /// The bone's rest position and rotation relative to the entity.
    pub rest: (Vec3, Quat),
    /// How long the bone is (to its child, or a guess for a leaf).
    pub length: f32,
    /// The direction the bone points in its own frame (towards its child).
    pub axis: Vec3,
    /// Per-bone mass in kg; zero disables the override (uses the rig's mass distribution).
    pub mass: f32,
    /// Half its width; zero takes the ragdoll's thickness times its length.
    pub radius: f32,
    /// Capsule (0), box (1), or sphere (2).
    pub shape: u32,
    /// Cone/twist (0) or hinge (1).
    pub joint_kind: u32,
    /// Rest-local cone axis; zero uses the collider axis.
    pub twist_axis: Vec3,
    /// Hinge axis in the bone's rest-local frame; required for a hinge.
    pub hinge_axis: Vec3,
    /// Swing half-angle; zero disables the per-bone cone limit.
    pub swing: f32,
    /// Asymmetric twist/hinge range. Both zero disables the per-bone limit.
    pub twist_min: f32,
    pub twist_max: f32,
}

/// The bones a ragdoll is made of: registered by the host for an entity
/// with an `og.Ragdoll` ([`PhysicsSystem::set_ragdoll_rig`]); an asset, not
/// world state, like meshes.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct RagdollRig {
    pub bones: Vec<RagdollBone>,
    /// Per bone, the index of the skin joint it stands for in the host's
    /// skeleton (-1, or past the end: none). Physics never reads it; the
    /// host poses the skeleton's joints from the bodies with it.
    pub joints: Vec<i32>,
}

/// Where a vehicle's wheels stand in its frame, with its springs at rest (m).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Axles {
    /// The middle of the rearmost axle.
    pub rear: Vec3,
    /// How far before it the first one is.
    pub base: f32,
    /// How far to either side the outermost wheels are.
    pub half_track: f32,
    /// The largest wheel's radius.
    pub radius: f32,
}

/// A wheel of an `og.Vehicle` as it is now, for drawing (and for smoke,
/// skid marks and a squeal).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WheelPose {
    pub position: Vec3,
    pub quaternion: Quat,
    pub radius: f32,
    /// Yaw in the chassis frame, excluding axle spin (radians).
    pub steering: f32,
    /// Whether it touches the ground.
    pub contact: bool,
    /// Regularised combined slip: zero gripping, towards one sliding.
    /// Zero without ground contact, in both profiles.
    pub slip: f32,
    /// How fast the tyre's contact moves sideways over the ground, m/s
    /// (along the axle; 0 in the air and in 2D).
    pub side_speed: f32,
    /// Its og.VehicleWheel entity's bits; 0 for an implicit wheel.
    pub entity: u64,
    /// Rest length minus current suspension length, metres (negative at droop).
    pub suspension_compression: f32,
    /// Normal load in newtons.
    pub load: f32,
    pub contact_point: Vec3,
    pub contact_normal: Vec3,
    pub ground_entity: u64,
    /// Wheel speed in radians/second, positive forwards.
    pub angular_velocity: f32,
    /// How deep it stands in soft ground (m).
    pub sunk: f32,
}

/// A cloth's points as the last step left them, row-major.
#[derive(Clone, Debug, PartialEq)]
pub struct ClothPoints {
    pub columns: u32,
    pub rows: u32,
    pub points: Vec<Vec3>,
    /// The points `pins` holds to the entity, ascending.
    pub pinned: Vec<u32>,
    /// Whether it hangs in the xy plane (the 2D profile).
    pub flat: bool,
}

/// An og.SoftBody's points and its surface's triangles, three indices each.
#[derive(Clone, Debug, PartialEq)]
pub struct SoftBodyPoints {
    pub points: Vec<Vec3>,
    pub indices: Vec<u32>,
    /// The points `pinTop` holds to the entity, ascending.
    pub pinned: Vec<u32>,
    /// Whether it was built in the xy plane (the 2D profile: a ring).
    pub flat: bool,
}

/// A height field's heights (relative to its entity's y), row-major, rows along +z.
#[derive(Clone, Debug, PartialEq)]
pub struct WaterHeights {
    pub resolution: u32,
    pub size: f32,
    pub heights: Vec<f32>,
}

/// Counts of rigid bodies in the physics world.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct PhysicsBodyCounts {
    pub tracked: usize,
    pub rapier: usize,
    pub dynamic: usize,
    pub fixed: usize,
    pub kinematic: usize,
    pub awake: usize,
    pub sleeping: usize,
}

/// Counts of colliders in the physics world.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct PhysicsColliderCounts {
    pub total: usize,
    pub statics: usize,
    pub sensors: usize,
    pub compounds: usize,
}

/// Snapshot of one tracked rigid body.
#[derive(Clone, Debug, PartialEq)]
pub struct PhysicsBodyDump {
    pub entity: u64,
    pub kind: &'static str,
    pub sleeping: bool,
    pub position: Vec3,
    pub linear_velocity: Vec3,
    pub angular_velocity: Vec3,
    pub colliders: usize,
}

/// Snapshot of one tracked joint.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PhysicsJointDump {
    pub entity: u64,
    pub kind: &'static str,
    pub other: u64,
}

/// Snapshot of an active solid contact pair or sensor intersection.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PhysicsContactDump {
    pub a: u64,
    pub b: u64,
    pub sensor: bool,
    pub manifolds: usize,
    pub points: usize,
    pub deepest_dist: f32,
    pub point: Vec3,
    pub normal: Vec3,
}

/// Snapshot of a tracked vehicle.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PhysicsVehicleDump {
    pub entity: u64,
    pub wheels: usize,
    pub grounded_wheels: usize,
}

/// Snapshot of a tracked ragdoll.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PhysicsRagdollDump {
    pub entity: u64,
    pub bones: usize,
    pub dynamic: bool,
}

/// Geometric description of one collider shape (Seam X-12).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum ColliderShapeFact {
    #[serde(rename_all = "camelCase")]
    Box { half_extents: [f32; 3] },
    #[serde(rename_all = "camelCase")]
    Sphere { radius: f32 },
    #[serde(rename_all = "camelCase")]
    Capsule { half_height: f32, radius: f32 },
    #[serde(rename_all = "camelCase")]
    Cylinder { half_height: f32, radius: f32 },
    #[serde(rename_all = "camelCase")]
    Cone { half_height: f32, radius: f32 },
    #[serde(rename_all = "camelCase")]
    Hull { vertices: u32 },
    #[serde(rename_all = "camelCase")]
    TriMesh { triangles: u32 },
    #[serde(rename_all = "camelCase")]
    Polyline { segments: u32 },
    #[serde(rename_all = "camelCase")]
    Heightfield { rows: u32, cols: u32 },
    #[serde(rename_all = "camelCase")]
    Voxels { cells: u32 },
    #[serde(rename_all = "camelCase")]
    Compound { parts: u32 },
    #[serde(rename_all = "camelCase")]
    Unknown { name: String },
}

/// Canonical Seam X-12 read-only diagnostic snapshot of one active Rapier collider.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ColliderFact {
    pub index: u32,
    pub entity: u64,
    pub shape: ColliderShapeFact,
    pub local_offset: [f32; 3],
    pub world_aabb: [[f32; 3]; 2],
    pub sensor: bool,
    pub membership_bits: u32,
    pub filter_bits: u32,
    pub body_kind: String,
    pub sleeping: bool,
}

/// Read-only diagnostic snapshot of the physics simulation (`dump_physics`).
#[derive(Clone, Debug, PartialEq)]
pub struct PhysicsDump {
    pub profile: &'static str,
    pub gravity: Vec3,
    pub stats: PhysicsStats,
    pub body_counts: PhysicsBodyCounts,
    pub collider_counts: PhysicsColliderCounts,
    pub bodies: Vec<PhysicsBodyDump>,
    pub colliders: Vec<ColliderFact>,
    pub joints: Vec<PhysicsJointDump>,
    pub contacts: Vec<PhysicsContactDump>,
    pub vehicles: Vec<PhysicsVehicleDump>,
    pub ragdolls: Vec<PhysicsRagdollDump>,
    pub ropes: Vec<(u64, usize)>,
    pub cloths: Vec<(u64, usize)>,
    pub soft_bodies: Vec<(u64, usize)>,
    pub garments: Vec<(u64, usize)>,
    pub fluids2d: Vec<(u64, usize)>,
    pub fluids3d: Vec<(u64, usize)>,
    pub water_surfaces: usize,
    pub water_lines: usize,
}

/// Runs `$body` with `$s` bound to the active profile's simulation, or
/// answers `None` when there is none yet.
macro_rules! with_sim {
    ($shared:expr, |$s:ident| $body:expr) => {{
        let shared = lock(&$shared);
        #[cfg(feature = "dim3")]
        if let Some(sim) = shared.sim3.as_deref() {
            let $s = lock(sim);
            return $body;
        }
        #[cfg(feature = "dim2")]
        if let Some(sim) = shared.sim2.as_deref() {
            let $s = lock(sim);
            return $body;
        }
        None
    }};
}

/// What physics keeps beyond the components, read for drawing and by game
/// code (`og.physics.ropePoints` and friends): as the last step left it.
impl PhysicsSystem {
    /// Read-only diagnostic snapshot of the active simulation (`None` before
    /// the first step).
    pub fn dump(&self) -> Option<PhysicsDump> {
        let shared = lock(&self.shared);
        let mut out: Option<PhysicsDump> = None;
        #[cfg(feature = "dim3")]
        if let Some(s) = shared.sim3.as_deref() {
            out = Some(lock(s).dump());
        }
        #[cfg(feature = "dim2")]
        if out.is_none()
            && let Some(s) = shared.sim2.as_deref()
        {
            out = Some(lock(s).dump());
        }
        let mut out = out?;
        out.stats = shared.stats.clone();
        Some(out)
    }

    /// Read-only Seam X-12 snapshot of every active Rapier collider in
    /// deterministic order (`entity`, then per-entity index). Empty before the
    /// first step.
    pub fn dump_colliders(&self) -> Vec<ColliderFact> {
        (|| with_sim!(self.shared, |s| Some(s.dump_colliders())))().unwrap_or_default()
    }

    /// Where `entity`'s static or kinematic colliders reach into other static
    /// or kinematic ones, which no step reports as contacts: two buildings
    /// that stand in each other. `a` is `entity`. Empty before the first step.
    pub fn still_overlaps(&self, entity: Entity) -> Vec<PhysicsContactDump> {
        (|| with_sim!(self.shared, |s| Some(s.still_overlaps(entity))))().unwrap_or_default()
    }

    /// The physics overlay's segments with their RGBA colours: collider
    /// shapes, joints and contacts as the last step left them (rapier's
    /// debug render). For drawing only; `None` before the first step.
    pub fn debug_lines(&self) -> Option<Vec<(Vec3, Vec3, [f32; 4])>> {
        with_sim!(self.shared, |s| Some(s.debug_lines()))
    }

    /// The points of the og.Rope on `entity`, start to end.
    pub fn rope_points(&self, entity: Entity) -> Option<Vec<Vec3>> {
        with_sim!(self.shared, |s| s
            .ropes
            .get(&entity.to_bits())
            .map(|r| r.points.clone()))
    }

    /// og.Physics.gravity as the last step applied it (`None` before it).
    pub fn gravity(&self) -> Option<Vec3> {
        with_sim!(self.shared, |s| Some(s.gravity()))
    }

    /// The air at `p` as the steps take it: the wind and every motor's
    /// push there (m/s).
    pub fn air_at(&self, p: Vec3) -> Vec3 {
        lock(&self.shared).air.at(p)
    }

    /// The force fields' acceleration at `p` as the steps take it (m/s²;
    /// [`PhysicsSystem::set_forces`]).
    pub fn force_at(&self, p: Vec3) -> Vec3 {
        lock(&self.shared).forces.at(p)
    }

    /// The points of the og.Cloth on `entity`.
    pub fn cloth_points(&self, entity: Entity) -> Option<ClothPoints> {
        with_sim!(self.shared, |s| s.cloths.get(&entity.to_bits()).map(|c| {
            let (columns, rows) = c.dims();
            ClothPoints {
                columns,
                rows,
                points: c.points.clone(),
                pinned: (0..rows)
                    .flat_map(|y| (0..columns).map(move |x| (x, y)))
                    .filter(|&(x, y)| xpbd::pinned(c.pins, x, y, columns))
                    .map(|(x, y)| y * columns + x)
                    .collect(),
                flat: s.flat(),
            }
        }))
    }

    /// The points of the og.SoftBody on `entity` and the triangles of its
    /// surface (2D: a fan over its ring, for drawing).
    pub fn soft_body_points(&self, entity: Entity) -> Option<SoftBodyPoints> {
        with_sim!(self.shared, |s| s.ext.softs.get(&entity.to_bits()).map(
            |b| {
                SoftBodyPoints {
                    points: b.points.clone(),
                    indices: b.triangles.iter().flatten().copied().collect(),
                    pinned: b.pinned().to_vec(),
                    flat: b.flat(),
                }
            }
        ))
    }

    /// Particle centres strictly inside the given world-space rectangle.
    pub fn fluid_overlaps(&self, entity: Entity, min: Vec2, max: Vec2) -> Option<bool> {
        with_sim!(self.shared, |s| s.fluids.get(&entity.to_bits()).map(|f| {
            f.positions
                .iter()
                .any(|p| p.cmpgt(min).all() && p.cmplt(max).all())
        }))
    }

    /// The particle positions of the og.Fluid2D on `entity` (xy).
    pub fn fluid_particles(&self, entity: Entity) -> Option<Vec<Vec2>> {
        with_sim!(self.shared, |s| s
            .fluids
            .get(&entity.to_bits())
            .map(|f| f.positions.clone()))
    }

    /// The mix of the og.Fluid2D on `entity` when it shares a group: its
    /// lane in the group (entity order) and, per particle, how much of it
    /// is each lane's fluid (summing to 1). `None` for a fluid alone.
    pub fn fluid_mix(&self, entity: Entity) -> Option<(u32, Vec<[f32; 4]>)> {
        with_sim!(self.shared, |s| s
            .fluids
            .get(&entity.to_bits())
            .filter(|f| f.slot != u32::MAX)
            .map(|f| (f.slot, f.mix.clone())))
    }

    /// The particle positions of the og.Fluid3D on `entity` (world space).
    pub fn fluid3d_particles(&self, entity: Entity) -> Option<Vec<Vec3>> {
        with_sim!(self.shared, |s| s
            .fluids3
            .get(&entity.to_bits())
            .map(|f| f.positions.clone()))
    }

    /// The mix of the og.Fluid3D on `entity` when it shares a group, as
    /// [`Self::fluid_mix`] is for og.Fluid2D. `None` for a fluid alone.
    pub fn fluid3d_mix(&self, entity: Entity) -> Option<(u32, Vec<[f32; 4]>)> {
        with_sim!(self.shared, |s| s
            .fluids3
            .get(&entity.to_bits())
            .filter(|f| f.slot != u32::MAX)
            .map(|f| (f.slot, f.mix.clone())))
    }

    /// The heights of the og.WaterSurface on `entity`.
    pub fn water_heights(&self, entity: Entity) -> Option<WaterHeights> {
        with_sim!(self.shared, |s| s.surfaces.get(&entity.to_bits()).map(
            |w| {
                WaterHeights {
                    resolution: w.resolution.clamp(8, 256),
                    size: w.size,
                    heights: w.heights.clone(),
                }
            }
        ))
    }

    /// The bodies that cut the og.WaterSurface on `entity` in the last
    /// ticks, for the renderer's ripples (not world state).
    pub fn water_wakes(&self, entity: Entity) -> Option<Wakes> {
        with_sim!(self.shared, |s| s.wakes.get(&entity.to_bits()).cloned())
    }

    /// Whether something moves through a water or drips from one: what it
    /// throws follows from each tick's cuts alone, so a picture that left
    /// ticks out would lack theirs.
    pub fn water_thrown(&self) -> bool {
        let moves = |c: &crate::water::WaterCut| {
            c.stir.is_none() && (c.through.length() > 0.1 || c.speed.abs() > 0.1)
        };
        let thrown = (|| {
            with_sim!(self.shared, |s| Some(s.wakes.values().any(|w| {
                !w.drips.is_empty()
                    || (w.ticks.back()).is_some_and(|(_, cuts)| cuts.iter().any(moves))
            })))
        })();
        thrown.unwrap_or(false)
    }

    /// The waves things raised on the og.Water `entity`, for the picture.
    pub fn water_waves(&self, entity: Entity) -> Vec<og_env::stir::WaveTile> {
        let drawn = (|| {
            with_sim!(self.shared, |s| s
                .ext
                .waves
                .get(&entity.to_bits())
                .map(|w| w.drawn()))
        })();
        drawn.unwrap_or_default()
    }

    /// How far the waves bodies raised on `entity`'s og.Water, og.WaterSurface or
    /// og.WaterLine stand over its rest level at world point (`x`, `z`),
    /// the entity at `centre` (a line reads `x` alone); 0 outside it.
    /// `None` for an entity with none of them, or before its first step.
    /// An og.Water shows `scale` of its waves ([`crate::Stirred::scale`]).
    pub fn water_ripple(
        &self,
        entity: Entity,
        centre: Vec3,
        scale: f32,
        x: f32,
        z: f32,
    ) -> Option<f32> {
        with_sim!(self.shared, |s| water::ripple(
            &s.ext.waves,
            &s.surfaces,
            &s.lines,
            entity.to_bits(),
            centre,
            scale,
            x,
            z
        ))
    }

    /// The entities whose og.WaterSurface or og.WaterLine has stepped, in
    /// entity order: the waters [`Self::water_at`] is given the places of.
    pub fn water_fields(&self) -> Vec<u64> {
        let fields = (|| with_sim!(self.shared, |s| Some(s.water_fields())))();
        fields.unwrap_or_default()
    }

    /// The water at world `point` at `seconds` of the world's clock
    /// ([`WaterAt`]): of the og.Water bodies `waters` and the height fields
    /// and lines at `places` (each of [`Self::water_fields`] with its
    /// entity's world position), the one standing highest over the point.
    /// Before the first step only `waters` answer.
    pub fn water_at(
        &self,
        waters: &[WaterBody],
        places: &[(u64, Vec3)],
        point: Vec3,
        seconds: f64,
    ) -> Option<WaterAt> {
        let stepped = (|| {
            with_sim!(self.shared, |s| Some(water::at(
                &water::stirred(waters, &s.ext.waves),
                &s.surfaces,
                &s.lines,
                places,
                point,
                seconds
            )))
        })();
        stepped
            .unwrap_or_else(|| water::at(waters, &IdMap::new(), &IdMap::new(), &[], point, seconds))
    }

    /// The spring heights of the og.WaterLine on `entity`, left to right
    /// (relative to its entity's y).
    pub fn water_line(&self, entity: Entity) -> Option<Vec<f32>> {
        with_sim!(self.shared, |s| s
            .lines
            .get(&entity.to_bits())
            .map(|l| l.heights.clone()))
    }

    /// Where `entity`'s wheels stand in its own frame at rest, as of the last
    /// step; `None` for no vehicle, and in 2D.
    pub fn vehicle_axles(&self, entity: Entity) -> Option<Axles> {
        #[cfg(feature = "dim3")]
        if let Some(s) = lock(&self.shared).sim3.as_deref() {
            return dim3::axles(&lock(s), entity.to_bits());
        }
        None
    }

    /// The wheels of the og.Vehicle on `entity` as they are now.
    pub fn vehicle_wheels(&self, entity: Entity) -> Option<Vec<WheelPose>> {
        let shared = lock(&self.shared);
        #[cfg(feature = "dim3")]
        if let Some(s) = shared.sim3.as_deref() {
            return dim3::wheels(&lock(s), entity.to_bits());
        }
        #[cfg(feature = "dim2")]
        if let Some(s) = shared.sim2.as_deref() {
            return dim2::wheels(&lock(s), entity.to_bits());
        }
        None
    }

    /// Warnings since the last call, each entity named once.
    pub fn take_warnings(&self) -> Vec<String> {
        std::mem::take(&mut lock(&self.shared).warnings)
    }

    pub fn has_warnings(&self) -> bool {
        !lock(&self.shared).warnings.is_empty()
    }

    /// What the last step cost, phase by phase, and which phases ran on the
    /// lanes pool ([`PhysicsStats`]); the default before the first step.
    /// Timings are wall clock, never world state.
    pub fn stats(&self) -> PhysicsStats {
        lock(&self.shared).stats.clone()
    }

    /// Physics tick and actual world displacement, including ride and collision response.
    pub fn controller_travel(&self, entity: Entity) -> Option<(u64, Vec3)> {
        lock(&self.shared).travel.get(&entity.to_bits()).copied()
    }

    /// The bones of the og.Ragdoll on `entity` as the bodies hold them
    /// (rig order, world space; in 2D at their targets' z); `None` before
    /// its first step.
    pub fn ragdoll_pose(&self, entity: Entity) -> Option<Vec<(Vec3, Quat)>> {
        let shared = lock(&self.shared);
        #[cfg(feature = "dim3")]
        if let Some(s) = shared.sim3.as_deref() {
            return dim3::ragdoll_pose(&lock(s), entity.to_bits());
        }
        #[cfg(feature = "dim2")]
        if let Some(s) = shared.sim2.as_deref() {
            return dim2::ragdoll_pose(&lock(s), entity.to_bits());
        }
        None
    }

    /// Registers the rig an og.Ragdoll on `entity` is built from. Every
    /// bone's parent comes before it. A new rig rebuilds the ragdoll.
    pub fn set_ragdoll_rig(&self, entity: Entity, rig: RagdollRig) -> Result<()> {
        if rig.bones.is_empty() {
            return Err(Error::new(
                ErrorKind::Invalid,
                "a ragdoll needs explicit bones",
            ));
        }
        for (i, b) in rig.bones.iter().enumerate() {
            if b.parent.is_some_and(|p| p as usize >= i) {
                return Err(Error::new(
                    ErrorKind::Invalid,
                    format!("ragdoll rig bone {i}: its parent must come before it"),
                ));
            }
            if !(b.length.is_finite()
                && b.length > 0.0
                && b.rest.0.is_finite()
                && b.rest.1.is_finite()
                && b.rest.1.length_squared() > 0.0
                && b.axis.is_finite()
                && b.axis.length_squared() > 0.0
                && b.mass.is_finite()
                && b.mass >= 0.0
                && b.radius.is_finite()
                && b.radius >= 0.0
                && b.shape <= 2
                && b.joint_kind <= 1
                && b.twist_axis.is_finite()
                && b.hinge_axis.is_finite()
                && (b.joint_kind != 1 || b.hinge_axis.length_squared() > 0.0)
                && b.swing.is_finite()
                && b.swing >= 0.0
                && b.twist_min.is_finite()
                && b.twist_max.is_finite()
                && b.twist_min <= b.twist_max)
            {
                return Err(Error::new(
                    ErrorKind::Invalid,
                    format!("ragdoll rig bone {i} is not finite"),
                ));
            }
        }
        let mut shared = lock(&self.shared);
        shared.rigs.insert(entity.to_bits(), Arc::new(rig));
        Ok(())
    }

    /// Whether `entity` has a ragdoll rig registered.
    pub fn has_ragdoll_rig(&self, entity: Entity) -> bool {
        lock(&self.shared).rigs.contains_key(&entity.to_bits())
    }

    /// The ragdoll rig registered for `entity`.
    pub fn ragdoll_rig(&self, entity: Entity) -> Option<Arc<RagdollRig>> {
        lock(&self.shared).rigs.get(&entity.to_bits()).cloned()
    }

    /// How many steps this system has run: a count that changes whenever
    /// the bodies may have moved, for what is derived from their poses.
    /// Not world state.
    pub fn steps(&self) -> u64 {
        lock(&self.shared).steps
    }

    /// Registers the rig the og.Garment on `entity` is built from, under
    /// `key` (the host's name for it: a model's mesh); a rig of another key
    /// rebuilds the garment on the skin at its next step.
    pub fn set_garment_rig(&self, entity: Entity, key: u64, rig: GarmentRig) -> Result<()> {
        rig.check()?;
        lock(&self.shared)
            .garment_rigs
            .insert(entity.to_bits(), (key, Arc::new(rig)));
        Ok(())
    }

    /// The key of the garment rig registered for `entity`, if any.
    pub fn garment_rig_key(&self, entity: Entity) -> Option<u64> {
        lock(&self.shared)
            .garment_rigs
            .get(&entity.to_bits())
            .map(|r| r.0)
    }

    /// Where the skin puts the points of the garment on `entity` this tick
    /// (rig order, world space), for its next step. A garment given no pose
    /// in a tick keeps its points.
    pub fn set_garment_pose(&self, entity: Entity, pose: GarmentPose) {
        lock(&self.shared)
            .garment_poses
            .insert(entity.to_bits(), pose);
    }

    /// The points of the og.Garment on `entity` after the last step and the
    /// targets that step held them to (rig order, world space).
    pub fn garment_points(&self, entity: Entity) -> Option<GarmentPoints> {
        with_sim!(self.shared, |s| s.ext.garments.get(&entity.to_bits()).map(
            |g| GarmentPoints {
                points: g.points.clone(),
                targets: g.targets.clone(),
            }
        ))
    }

    /// The animation's bone poses (rig order, world space) the ragdoll on
    /// `entity` follows at its next step while its weight is 0.
    pub fn set_ragdoll_targets(&self, entity: Entity, targets: Vec<(Vec3, Quat)>) {
        lock(&self.shared)
            .ragdoll_targets
            .insert(entity.to_bits(), targets);
    }

    /// Apply an impulse at a world-space point to one dynamic bone in rig order.
    pub fn apply_ragdoll_impulse(
        &self,
        entity: Entity,
        bone: u32,
        impulse: Vec3,
        point: Vec3,
    ) -> Result<()> {
        if !impulse.is_finite() || !point.is_finite() {
            return Err(Error::new(
                ErrorKind::Invalid,
                "ragdoll impulse and point must be finite",
            ));
        }
        let mut shared = lock(&self.shared);
        #[cfg(feature = "dim3")]
        if let Some(s) = shared.sim3.as_mut() {
            return dim3::ragdoll_impulse(&mut lock(s), entity.to_bits(), bone, impulse, point);
        }
        #[cfg(feature = "dim2")]
        if let Some(s) = shared.sim2.as_mut() {
            return dim2::ragdoll_impulse(&mut lock(s), entity.to_bits(), bone, impulse, point);
        }
        Err(Error::new(ErrorKind::Invalid, "ragdoll has not stepped"))
    }

    /// The og.Water bodies the next steps float og.Buoyancy bodies on (the
    /// host reads them from the world as each tick starts, in entity
    /// order), replacing the last ones.
    pub fn set_waters(&self, waters: Vec<WaterBody>) {
        lock(&self.shared).waters = waters;
    }

    /// The entities whose og.Cloth is stepped or held, in entity order.
    pub fn cloths(&self) -> Option<Vec<Entity>> {
        with_sim!(self.shared, |s| Some(
            s.cloths.keys().map(|e| Entity::from_bits(*e)).collect()
        ))
    }

    /// The og.WaterStirs of the next steps, replacing the last ones: each
    /// stirs the og.Waters under it ([`crate::Waves`]).
    pub fn set_stirs(&self, stirs: Vec<og_env::stir::Stir>) {
        lock(&self.shared).stirs = stirs;
    }

    /// Strikes the og.Waters within `radius` of `at` in the next step, once: an
    /// explosion that drives the water down at `speed` (m/s).
    pub fn blast_water(&self, at: Vec3, radius: f32, speed: f32) {
        lock(&self.shared).pushes.push(crate::Push {
            entity: 0,
            kind: crate::PushKind::Blast,
            vector: Vec3::new(radius, speed, 0.0),
            point: Some(at),
        });
    }

    /// Lays a tyre's track `width` metres wide along `points` in the soft
    /// ground of `ground`, as if a wheel that bears `load` newtons had rolled
    /// there: the next step presses it.
    pub fn lay_track(&self, ground: Entity, points: &[Vec3], width: f32, load: f32) -> Result<()> {
        let finite = points.iter().all(|p| p.is_finite());
        if points.len() < 2 || !finite || !(width > 0.0 && width.is_finite() && load.is_finite()) {
            return Err(Error::new(
                ErrorKind::Invalid,
                "a track needs two finite points or more, a width above 0 and a finite load",
            ));
        }
        let mut shared = lock(&self.shared);
        for (i, p) in points.iter().enumerate() {
            shared.pushes.push(crate::Push {
                entity: ground.to_bits(),
                kind: if i == 0 {
                    crate::PushKind::TrackFrom
                } else {
                    crate::PushKind::TrackTo
                },
                vector: Vec3::new(0.5 * width, load, 0.0),
                point: Some(*p),
            });
        }
        Ok(())
    }

    /// How soaked each cloth is that is not dry (0 to 1), for the next steps,
    /// replacing the last ones: the water it holds weighs on it.
    pub fn set_soaked(&self, soaked: impl IntoIterator<Item = (Entity, f32)>) {
        lock(&self.shared).soaked = soaked.into_iter().map(|(e, w)| (e.to_bits(), w)).collect();
    }

    /// How soaked `cloth` was given to be, 0 dry.
    pub fn soaked(&self, cloth: Entity) -> f32 {
        let shared = lock(&self.shared);
        shared.soaked.get(&cloth.to_bits()).copied().unwrap_or(0.0)
    }

    /// Tells `steps`, feet that came down this tick before physics runs, with
    /// this tick's own contacts, their water depth filled in. The controllers
    /// among `footed` walk on feet told here, and tell no strides of their own, only their
    /// landing from the air.
    /// Each step comes with the body whose foot it is.
    pub fn tell_steps(&self, footed: Vec<Entity>, steps: Vec<(Entity, crate::SurfaceContact)>) {
        let falls = &mut lock(&self.shared).footfalls;
        (falls.footed, falls.steps) = (footed, steps);
    }

    /// Tells `prints`, where the feet of the bodies among `printed` came down
    /// this tick before physics runs: these press soft ground there, in place
    /// of their controllers' strides.
    pub fn tell_prints(&self, printed: Vec<Entity>, prints: Vec<crate::FootPrint>) {
        let falls = &mut lock(&self.shared).footfalls;
        (falls.printed, falls.prints) = (printed, prints);
    }

    /// Whether any height field gives under what bears on it
    /// ([`PhysicsSystem::set_ground`]).
    pub fn soft_ground(&self) -> bool {
        lock(&self.shared).grounds.values().any(|g| g.soft)
    }

    /// Every vehicle's wheels that stand on ground which lets go of its dust
    /// or its powder, for the picture.
    pub fn raised(&self) -> Vec<og_env::marks::Raised> {
        #[cfg(feature = "dim3")]
        if let Some(s) = lock(&self.shared).sim3.as_deref() {
            return lock(s).raised();
        }
        Vec::new()
    }

    /// How deep `entity` stands in soft ground (m): a vehicle's deepest wheel,
    /// a character's last print, a body's own; 0 on hard ground.
    pub fn sunk(&self, entity: Entity) -> f32 {
        let deep = || with_sim!(self.shared, |s| s.ext.sunk.get(&entity.to_bits()).copied());
        deep().unwrap_or(0.0)
    }

    /// How deep the ground at `p`, on its surface, is pressed as of the last
    /// step (m).
    pub fn pressed(&self, p: Vec3) -> f32 {
        let deep = || {
            with_sim!(self.shared, |s| Some(
                s.ext.marks.sunk(p, s.ext.marks.now())
            ))
        };
        deep().unwrap_or(0.0)
    }

    /// The marks in soft ground within `reach` of `at` (xz, m), oldest first,
    /// what is left of each as of the last step, and its number.
    pub fn marks(&self, at: Vec2, reach: f32) -> Vec<(og_env::marks::Mark, f32, u64)> {
        let near = || {
            with_sim!(self.shared, |s| Some(s.ext.marks.near(
                at,
                reach,
                s.ext.marks.now()
            )))
        };
        near().unwrap_or_default()
    }

    /// How deep snow lies on the ground (m, the host reads og.WeatherState as
    /// each tick starts): what falls fills the marks in soft ground.
    pub fn set_snow(&self, lying: f32) {
        lock(&self.shared).snow = lying;
    }

    /// The world's air (the host reads og.Wind and the og.WindMotors as
    /// each tick starts) the next steps move things through. Every
    /// og.Rope, og.Cloth and og.Garment is pushed by the air where it
    /// hangs, its velocity as an acceleration per second added to their
    /// own `wind`; a body with og.RigidBody.airDrag is carried towards it.
    pub fn set_air(&self, air: og_env::air::Air) {
        lock(&self.shared).air = air;
    }

    /// The world's force fields (the host reads the og.ForceFields as
    /// each tick starts) the next steps accelerate things by, whatever
    /// their mass. A dynamic body takes the fields where its centre of
    /// mass is and stays awake while one reaches it; an og.Rope, og.Cloth,
    /// og.Garment, og.SoftBody and a fluid take them at the middle of
    /// their points; an og.CharacterController with gravity takes their
    /// vertical part where it stands.
    pub fn set_forces(&self, forces: og_env::force::Forces) {
        lock(&self.shared).forces = forces;
    }

    /// The solid colliders `entity` touches (with any collider of its body), as
    /// the last step left them, by its collider, then the other. None before
    /// the first step, and none with what is no longer `alive`: a world
    /// despawned and started again has no contacts until it steps.
    pub fn contacts(&self, entity: Entity, alive: &dyn Fn(Entity) -> bool) -> Vec<Touch> {
        if !alive(entity) {
            return Vec::new();
        }
        let mut touches =
            (|| with_sim!(self.shared, |s| Some(s.contacts(entity))))().unwrap_or_default();
        touches.retain(|t| alive(t.collider) && alive(t.other) && alive(t.other_body));
        touches
    }

    /// Last step's contacts on the selected colliders, in collider-pair order.
    pub fn contacts_for(&self, include: &dyn Fn(Entity) -> bool) -> Vec<Touch> {
        (|| with_sim!(self.shared, |s| Some(s.contacts_for(include))))().unwrap_or_default()
    }

    /// The solver's mass properties for `entity`'s body (`None` if not yet stepped or not a body).
    pub fn mass_properties(&self, entity: Entity) -> Option<MassProperties> {
        with_sim!(self.shared, |s| s.mass_properties(entity.to_bits()))
    }

    /// The world-space velocity of `entity`'s body at world `point` (`None` if not yet stepped or not a body).
    pub fn velocity_at_point(&self, entity: Entity, point: Vec3) -> Result<Option<Vec3>> {
        if !point.is_finite() {
            return Err(Error::new(
                ErrorKind::Invalid,
                format!("velocityAtPoint point must be finite, got {point}"),
            ));
        }
        let v = (|| {
            with_sim!(self.shared, |s| s
                .velocity_at_point(entity.to_bits(), point))
        })();
        Ok(v)
    }
}

#[cfg(test)]
mod collider_fact_tests {
    use super::*;

    #[test]
    fn collider_fact_schema_fields() {
        let fact = ColliderFact {
            index: 0,
            entity: 42,
            shape: ColliderShapeFact::Capsule {
                half_height: 0.6,
                radius: 0.3,
            },
            local_offset: [0.0, 0.9, 0.0],
            world_aabb: [[-0.3, 0.0, -0.3], [0.3, 1.8, 0.3]],
            sensor: false,
            membership_bits: 0x1,
            filter_bits: 0xffff_ffff,
            body_kind: "dynamic".into(),
            sleeping: false,
        };
        assert_eq!(fact.index, 0);
        assert_eq!(fact.entity, 42);
        assert_eq!(fact.local_offset[1], 0.9);
        assert_eq!(fact.world_aabb[1][1], 1.8);
        assert_eq!(fact.body_kind, "dynamic");
        assert!(!fact.sensor && !fact.sleeping);
    }
}
