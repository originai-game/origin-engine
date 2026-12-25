use super::*;

/// Whether a collider's shape is built from a registered asset (a mesh or a
/// height field), so a save carries its key instead of its geometry.
fn from_asset(c: &Collider) -> bool {
    matches!(
        c.shape,
        SHAPE_CONVEX
            | SHAPE_TRIMESH
            | SHAPE_HEIGHTFIELD
            | SHAPE_POLYLINE
            | SHAPE_CAPSULES
            | SHAPE_VOXELS
    ) && c.instances == 0
        && c.mesh & crate::GENERATED_MESH == 0
}

fn asset_key(c: &Collider, scale: Vec3) -> ShapeKey {
    let s = if matches!(c.shape, SHAPE_HEIGHTFIELD | SHAPE_VOXELS) {
        scale.abs()
    } else {
        Vec3::new(
            if scale.x == 0.0 { 0.0 } else { scale.x },
            if scale.y == 0.0 { 0.0 } else { scale.y },
            if scale.z == 0.0 { 0.0 } else { scale.z },
        )
    };
    ShapeKey {
        shape: c.shape,
        mesh: c.mesh,
        scale: s.to_array().map(f32::to_bits),
        round_radius: c.round_radius.max(0.0).to_bits(),
    }
}

/// Borrowed view for single-pass [`UnifiedSimSnapshot`] encoding (zero clone
/// of simulation sets during `StateBlock::save`).
#[derive(Serialize)]
struct UnifiedSimRef<'a> {
    gravity: &'a rp::Vector,
    integration_parameters: &'a rp::IntegrationParameters,
    islands: &'a rp::IslandManager,
    broad_phase: &'a rp::BroadPhaseBvh,
    narrow_phase: &'a rp::NarrowPhase,
    bodies: &'a rp::RigidBodySet,
    colliders: &'a crate::persist::collider_codec::EncodedColliderSet,
    impulse_joints: &'a rp::ImpulseJointSet,
    multibody_joints: &'a rp::MultibodyJointSet,
    soft_bodies: &'a rp::SoftBodySet,
    tracked_bodies: &'a IdMap<u64, Tracked>,
    statics: &'a IdMap<u64, TrackedStatic>,
    ground: &'a Option<rp::RigidBodyHandle>,
    joints: &'a IdMap<u64, ext::TrackedJoint>,
    vehicles: &'a IdMap<u64, VehicleState>,
    ropes: &'a IdMap<u64, crate::xpbd::RopeState>,
    cloths: &'a IdMap<u64, crate::xpbd::ClothState>,
    fluids: &'a IdMap<u64, crate::fluid::FluidState>,
    surfaces: &'a IdMap<u64, crate::water::SurfaceState>,
    lines: &'a IdMap<u64, crate::water::LineState>,
    ragdolls: &'a IdMap<u64, super::super::RagdollState>,
    fluids3: &'a IdMap<u64, crate::fluid::Fluid3State>,
    ext: &'a SimExt,
}

/// Owned decoded representation of [`UnifiedSimRef`].
#[derive(Deserialize)]
struct UnifiedSimSnapshot {
    gravity: rp::Vector,
    integration_parameters: rp::IntegrationParameters,
    islands: rp::IslandManager,
    broad_phase: rp::BroadPhaseBvh,
    narrow_phase: rp::NarrowPhase,
    bodies: rp::RigidBodySet,
    colliders: crate::persist::collider_codec::EncodedColliderSet,
    impulse_joints: rp::ImpulseJointSet,
    multibody_joints: rp::MultibodyJointSet,
    soft_bodies: rp::SoftBodySet,
    tracked_bodies: IdMap<u64, Tracked>,
    statics: IdMap<u64, TrackedStatic>,
    ground: Option<rp::RigidBodyHandle>,
    joints: IdMap<u64, ext::TrackedJoint>,
    vehicles: IdMap<u64, VehicleState>,
    ropes: IdMap<u64, crate::xpbd::RopeState>,
    cloths: IdMap<u64, crate::xpbd::ClothState>,
    fluids: IdMap<u64, crate::fluid::FluidState>,
    surfaces: IdMap<u64, crate::water::SurfaceState>,
    lines: IdMap<u64, crate::water::LineState>,
    ragdolls: IdMap<u64, super::super::RagdollState>,
    fluids3: IdMap<u64, crate::fluid::Fluid3State>,
    ext: SimExt,
}

/// Encodes `sim` into a single unified snapshot (all Rapier sets, `Sim`, and
/// `SimExt` fields together, with asset-backed collider shapes factored out via
/// [`crate::persist::collider_codec`]).
pub(crate) fn save(sim: &Sim) -> Result<(Vec<ShapeKey>, Vec<u8>)> {
    let w = &sim.world;
    // Which colliders' shapes come from assets, by handle.
    let mut keyed: BTreeMap<(u32, u32), ShapeKey> = BTreeMap::new();
    for (key, t) in sim.bodies.iter() {
        let Some(rb) = w.bodies.get(t.handle) else {
            continue;
        };
        if let Some(c) = t.collider.as_ref().filter(|c| from_asset(c))
            && let Some(&h) = rb.colliders().first()
        {
            keyed.insert(h.into_raw_parts(), asset_key(c, t.scale));
        }
        // A compound's children follow its own collider, in build order.
        if let Some(children) = sim.ext.compounds.get(key) {
            let skip = usize::from(t.collider.is_some());
            for (child, &h) in children.iter().zip(rb.colliders().iter().skip(skip)) {
                if from_asset(&child.collider) {
                    keyed.insert(h.into_raw_parts(), asset_key(&child.collider, child.scale));
                }
            }
        }
    }
    for (key, t) in sim.statics.iter() {
        if !from_asset(&t.collider) {
            continue;
        }
        let whole = asset_key(&t.collider, t.scale);
        match sim.ext.fields.get(key) {
            Some(handles) => {
                let has_stamps = handles
                    .last()
                    .and_then(|&h| w.colliders.get(h))
                    .is_some_and(|c| c.shape().as_trimesh().is_some());
                let hf_handles = if has_stamps {
                    &handles[..handles.len() - 1]
                } else {
                    &handles[..]
                };
                if hf_handles.len() == 1 && t.collider.shape != SHAPE_VOXELS {
                    keyed.insert(hf_handles[0].into_raw_parts(), whole);
                } else {
                    for (k, &h) in hf_handles.iter().enumerate() {
                        keyed.insert(h.into_raw_parts(), crate::chunk_key(whole, k as u32));
                    }
                }
                if has_stamps {
                    let h = *handles.last().expect("stamps handle");
                    keyed.insert(h.into_raw_parts(), crate::stamps_key(whole));
                }
            }
            None => {
                keyed.insert(t.handle.into_raw_parts(), whole);
            }
        }
    }
    let slot_keys: Vec<Option<ShapeKey>> = if keyed.is_empty() {
        Vec::new()
    } else {
        w.colliders
            .iter()
            .map(|(h, _)| keyed.get(&h.into_raw_parts()).copied())
            .collect()
    };
    let encoded_colliders =
        crate::persist::collider_codec::encode_collider_set(&w.colliders, &slot_keys)?;
    let asset_shapes = encoded_colliders.asset_shapes.clone();
    let snap = UnifiedSimRef {
        gravity: &w.gravity,
        integration_parameters: &w.integration_parameters,
        islands: &w.islands,
        broad_phase: &w.broad_phase,
        narrow_phase: &w.narrow_phase,
        bodies: &w.bodies,
        colliders: &encoded_colliders,
        impulse_joints: &w.impulse_joints,
        multibody_joints: &w.multibody_joints,
        soft_bodies: &w.soft_bodies,
        tracked_bodies: &sim.bodies,
        statics: &sim.statics,
        ground: &sim.ground,
        joints: &sim.joints,
        vehicles: &sim.vehicles,
        ropes: &sim.ropes,
        cloths: &sim.cloths,
        fluids: &sim.fluids,
        surfaces: &sim.surfaces,
        lines: &sim.lines,
        ragdolls: &sim.ragdolls,
        fluids3: &sim.fluids3,
        ext: &sim.ext,
    };
    let mut bytes = Vec::new();
    crate::encode(&mut bytes, &snap).map_err(|e| {
        Error::new(
            ErrorKind::Invalid,
            format!("the physics simulation failed to serialize: {e}"),
        )
    })?;
    Ok((asset_shapes, bytes))
}

/// Decodes a [`UnifiedSimSnapshot`] written by [`save`], rebuilding asset-backed
/// collider shapes from the currently registered meshes and height fields.
pub(crate) fn load(bytes: &[u8], shared: &mut Shared) -> Result<Sim> {
    use bincode::Options;
    let parse = |e: bincode::Error| {
        Error::new(
            ErrorKind::Parse,
            format!("the rapier world does not decode: {e}"),
        )
    };
    let snap: UnifiedSimSnapshot = crate::codec().deserialize(bytes).map_err(parse)?;
    let colliders: rp::ColliderSet = crate::persist::collider_codec::decode_collider_set(
        &snap.colliders,
        |key| {
            let c = Collider {
                shape: key.shape,
                mesh: key.mesh,
                round_radius: f32::from_bits(key.round_radius),
                ..Collider::default()
            };
            let scale = Vec3::from_array(key.scale.map(f32::from_bits));
            shape(&c, scale, shared).map_err(|e| {
                e.context(
                    "the save's colliders are built from meshes and height fields, which are assets: load or register them before restoring",
                )
            })
        },
    )?;
    let world = rp::PhysicsWorld {
        gravity: snap.gravity,
        integration_parameters: snap.integration_parameters,
        islands: snap.islands,
        broad_phase: snap.broad_phase,
        narrow_phase: snap.narrow_phase,
        bodies: snap.bodies,
        colliders,
        impulse_joints: snap.impulse_joints,
        multibody_joints: snap.multibody_joints,
        soft_bodies: snap.soft_bodies,
        ..Default::default()
    };
    Ok(Sim {
        world,
        bodies: snap.tracked_bodies,
        statics: snap.statics,
        ground: snap.ground,
        joints: snap.joints,
        vehicles: snap.vehicles,
        ropes: snap.ropes,
        cloths: snap.cloths,
        fluids: snap.fluids,
        surfaces: snap.surfaces,
        lines: snap.lines,
        ragdolls: snap.ragdolls,
        fluids3: snap.fluids3,
        wakes: IdMap::new(),
        static_runs: Vec::new(),
        grounds: Default::default(),
        movers: Default::default(),
        ext: snap.ext,
    })
}
