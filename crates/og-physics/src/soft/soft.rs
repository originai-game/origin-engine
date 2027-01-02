//! Ropes, cloth, soft bodies and garments, and the fluids stepped beside them.

use super::*;

/// Where a tracked body or collider entity stands now (rope ends).
fn position_of(scene: &Scene, entity: u64) -> Option<Vec3> {
    scene
        .bodies
        .iter()
        .find(|b| b.entity.to_bits() == entity)
        .map(|b| b.position)
        .or_else(|| {
            scene
                .statics
                .iter()
                .find(|s| s.entity.to_bits() == entity)
                .map(|s| s.position)
        })
        .or_else(|| scene.anchors.get(&entity).copied())
}

/// The bodies' final positions this tick, by entity (controllers moved).
fn final_position(scene: &Scene, out: &StepOut, entity: u64) -> Option<Vec3> {
    for (k, b) in scene.bodies.iter().enumerate() {
        if b.entity.to_bits() == entity {
            return Some(out.moved[k].map_or(b.position, |m| m.0));
        }
    }
    position_of(scene, entity)
}

/// Steps every rope and cloth, fluid and water after the bodies moved.
///
/// Each rope, each cloth and each fluid (alone, or its group's set) steps
/// from its own state and the solid colliders around it, read only, so
/// they step side by side on the lanes once their work gives two tasks of
/// a grain (`crate::lanes`), each one exactly as it would alone; building
/// and rebuilding them stays serial, in entity order.
#[allow(clippy::too_many_arguments)]
pub(crate) fn soft(
    scene: &Scene,
    settings: &Physics,
    dt: f32,
    tick: u64,
    shared: &mut crate::Shared,
    sim: &mut Sim,
    handles: &Handles<'_>,
    out: &mut StepOut,
    laps: &mut crate::stats::Laps,
) -> Result<()> {
    use crate::lanes::{Soft, soft_each};
    use crate::stats::Phase;
    let grains = crate::lanes::now();
    let flat2 = DIM == 2;
    let gravity = flat(settings.gravity);
    // Every integrator samples fields and air at each point.
    let air = shared.air.clone();
    let air = &air;
    // The force fields accelerate each as gravity does, where it is.
    let forces = shared.forces.clone();
    let forces = &forces;
    let waters = shared.waters.clone();
    let waters = &waters;
    let reactions = Reactions::default();
    let point_world = PointWorld {
        world: &sim.world,
        hooks: (!scene.hooks.is_empty()).then_some(&scene.hooks),
        handles: Some(handles),
        forces,
        air,
        surfaces: &scene.surfaces,
        lines: &scene.lines,
        waters,
        seconds: scene.seconds,
        reactions: &reactions,
    };
    let colliders = &point_world;
    // Ropes.
    let live: BTreeSet<u64> = og_core::sort::set(scene.ropes.iter().map(|r| r.0.to_bits()));
    sim.ropes.retain(|e, _| live.contains(e));
    let mut ropes: IdMap<u64, (&Rope, Vec3, Option<Vec3>)> = IdMap::new();
    for (e, position, rope) in &scene.ropes {
        let position = final_position(scene, out, e.to_bits()).unwrap_or(*position);
        let start = flat_keep(position + rope.offset, position.z, flat2);
        let end = if rope.end != 0 {
            final_position(scene, out, rope.end)
                .map(|p| flat_keep(p + rope.end_offset, position.z, flat2))
        } else {
            None
        };
        let key = e.to_bits();
        let rebuild = sim
            .ropes
            .get(&key)
            .is_none_or(|s| s.segments != rope.segments);
        if rebuild {
            sim.ropes.insert(key, RopeState::new(rope, start, end));
        }
        ropes.insert(key, (rope, start, end));
    }
    let mut pulling: BTreeMap<u64, f32> = BTreeMap::new();
    for (entity, (rope, _, end)) in &ropes {
        let [first, last] = sim.ropes[entity].pulls(rope);
        for (body, pulls) in [(*entity, first), (rope.end, last && end.is_some())] {
            if pulls {
                *pulling.entry(body).or_default() += 1.0;
            }
        }
    }
    let sharing = |entity: u64| pulling.get(&entity).copied().unwrap_or(1.0);
    let mut jobs: Vec<_> = sim
        .ropes
        .iter_mut()
        .map(|(k, s)| (s, &ropes[k], *k))
        .collect();
    let work = jobs
        .iter()
        .map(|(s, (rope, ..), _)| s.points.len() * rope.iterations.clamp(1, 64) as usize)
        .sum();
    soft_each(Soft::Ropes, &mut jobs, work, grains.rope_work, |job| {
        let (rope, start, end) = *job.1;
        let state = &mut *job.0;
        let near = Near::tied(colliders, (job.2, start), end.map(|end| (rope.end, end)));
        let sharing = [sharing(job.2), sharing(rope.end)];
        state.step(rope, dt, gravity, job.2, start, end, sharing, flat2, &near);
    });
    // Cloth.
    let live: BTreeSet<u64> = og_core::sort::set(scene.cloths.iter().map(|c| c.0.to_bits()));
    sim.cloths.retain(|e, _| live.contains(e));
    let mut cloths: IdMap<u64, (&Cloth, Vec3, Quat, f32)> = IdMap::new();
    for (e, position, rotation, cloth) in &scene.cloths {
        let key = e.to_bits();
        let rotation = if flat2 { Quat::IDENTITY } else { *rotation };
        let rebuild = sim.cloths.get(&key).is_none_or(|s| {
            s.columns != cloth.columns
                || s.rows != cloth.rows
                || s.spacing != cloth.spacing
                || s.pins != cloth.pins
        });
        if rebuild {
            sim.cloths
                .insert(key, ClothState::new(cloth, *position, rotation));
        }
        if cloth.simulation == SIMULATION_VISUAL {
            // The renderer simulates it; the tick carries its rest shape.
            sim.cloths
                .get_mut(&key)
                .expect("built above")
                .hold(cloth, *position, rotation);
            continue;
        }
        let water = shared.soaked.get(&key).copied().unwrap_or(0.0);
        cloths.insert(key, (cloth, *position, rotation, water));
    }
    let mut jobs: Vec<_> = sim
        .cloths
        .iter_mut()
        .filter_map(|(k, s)| cloths.get(k).map(|c| (s, c, *k)))
        .collect();
    let work = jobs
        .iter()
        .map(|(s, (cloth, ..), _)| {
            s.points.len()
                * cloth.iterations.clamp(1, 64) as usize
                * cloth.substeps.clamp(1, 16) as usize
        })
        .sum();
    soft_each(Soft::Cloths, &mut jobs, work, grains.cloth_work, |job| {
        let (cloth, position, rotation, water) = *job.1;
        let state = &mut *job.0;
        let near = Near::new(colliders, job.2);
        let cloth = Cloth {
            density: crate::soaked_density(cloth.cloth().density, water),
            ..*cloth
        };
        state.step(&cloth, dt, tick, gravity, position, rotation, flat2, &near);
    });
    // Soft volumes (og.SoftBody), kept in the block's trailer.
    let live: BTreeSet<u64> = og_core::sort::set(scene.softs.iter().map(|s| s.0.to_bits()));
    sim.ext.softs.retain(|e, _| live.contains(e));
    let mut softs: IdMap<u64, (&SoftBody, Vec3, Quat)> = IdMap::new();
    for (e, position, rotation, body) in &scene.softs {
        let key = e.to_bits();
        let mesh = (body.shape == SOFT_MESH)
            .then(|| super::super::sim::mesh(shared, body.mesh))
            .flatten();
        let mesh_revision = if body.shape == SOFT_MESH && mesh.is_some() {
            shared.mesh_hashes.get(&body.mesh).copied().unwrap_or(0)
        } else {
            0
        };
        let shape_key = crate::softbody::SoftKey::of(body, mesh_revision);
        let rebuild = sim.ext.softs.get(&key).is_none_or(|s| s.key != shape_key);
        if rebuild {
            let state = crate::softbody::SoftState::new(
                body,
                *position,
                *rotation,
                flat2,
                mesh.as_deref(),
                mesh_revision,
            )
            .map_err(|e| e.context(format!("og.SoftBody of entity {key}")))?;
            sim.ext.softs.insert(key, state);
        }
        if body.simulation == SIMULATION_VISUAL {
            sim.ext
                .softs
                .get_mut(&key)
                .expect("built above")
                .hold(*position, *rotation);
        } else {
            softs.insert(key, (body, *position, *rotation));
        }
    }
    let mut jobs: Vec<_> = sim
        .ext
        .softs
        .iter_mut()
        .filter_map(|(k, s)| softs.get(k).map(|b| (s, b, *k)))
        .collect();
    let work = jobs
        .iter()
        .map(|(s, (body, ..), _)| {
            s.points.len()
                * body.iterations.clamp(1, 64) as usize
                * body.substeps.clamp(1, 16) as usize
        })
        .sum();
    soft_each(Soft::Cloths, &mut jobs, work, grains.cloth_work, |job| {
        let (body, position, rotation) = *job.1;
        let state = &mut *job.0;
        let near = Near::new(colliders, job.2);
        state.step(body, dt, gravity, position, rotation, &near);
    });
    // Garments (og.Garment, 3D), each towards the pose the host gave it
    // this tick; one given none keeps its points.
    let live: BTreeSet<u64> = og_core::sort::set(scene.garments.iter().map(|g| g.0.to_bits()));
    sim.ext.garments.retain(|e, _| live.contains(e));
    let poses = std::mem::take(&mut shared.garment_poses);
    let mut garments = IdMap::new();
    if !flat2 {
        for (e, garment) in &scene.garments {
            let key = e.to_bits();
            let (Some((rig_key, rig, sheet)), Some(pose)) =
                (shared.garment_rigs.get(&key), poses.get(&key))
            else {
                continue;
            };
            let n = rig.rest.len();
            if pose.targets.len() != n || pose.normals.len() != n {
                return Err(og_core::Error::new(
                    og_core::ErrorKind::Invalid,
                    format!(
                        "og.Garment of entity {key}: a pose of {} targets and {} normals for a rig of {n} points",
                        pose.targets.len(),
                        pose.normals.len()
                    ),
                ));
            }
            let rebuild = sim
                .ext
                .garments
                .get(&key)
                .is_none_or(|s| s.key != (*rig_key, garment.pin_top.to_bits()));
            if rebuild {
                sim.ext.garments.insert(
                    key,
                    crate::garment::GarmentState::new(garment, *rig_key, rig, sheet, pose),
                );
            }
            if garment.simulation == SIMULATION_VISUAL {
                sim.ext
                    .garments
                    .get_mut(&key)
                    .expect("built above")
                    .hold(pose);
            } else {
                garments.insert(key, (garment, pose, &**rig, &**sheet));
            }
        }
        let mut jobs: Vec<_> = sim
            .ext
            .garments
            .iter_mut()
            .filter_map(|(k, s)| garments.get(k).map(|g| (s, *g, *k)))
            .collect();
        let work = jobs
            .iter()
            .map(|(s, (g, ..), _)| {
                s.points.len()
                    * g.iterations.clamp(1, 64) as usize
                    * g.substeps.clamp(1, 16) as usize
            })
            .sum();
        soft_each(Soft::Cloths, &mut jobs, work, grains.cloth_work, |job| {
            let (garment, pose, rig, sheet) = job.1;
            let state = &mut *job.0;
            let near = Near::new(colliders, job.2);
            state.step(garment, pose, dt, (rig, sheet), gravity, &near);
        });
        crate::garment::separate(&mut jobs, dt, scene);
    }
    laps.lap(Phase::Soft);
    // Fluids: each alone, or with the others of its group (the first four
    // in entity order); each set steps from its own particles.
    let live: BTreeSet<u64> = og_core::sort::set(scene.fluids.iter().map(|f| f.0.to_bits()));
    sim.fluids.retain(|e, _| live.contains(e));
    let g = Vec2::new(settings.gravity.x, settings.gravity.y);
    let mut groups: IdMap<u32, Vec<usize>> = IdMap::new();
    for (k, (e, position, fluid)) in scene.fluids.iter().enumerate() {
        let key = e.to_bits();
        let centre = Vec2::new(position.x, position.y);
        let rebuild = sim
            .fluids
            .get(&key)
            .is_none_or(|s| s.count != fluid.count || s.seed != fluid.seed || s.size != fluid.size);
        if rebuild {
            let near = Near::new(colliders, key);
            let contact = crate::fluid::contact_radius(fluid.radius);
            let clear = |p: Vec2| near.clear(Vec3::new(p.x, p.y, position.z), contact);
            sim.fluids
                .insert(key, FluidState::new(fluid, centre, clear));
        }
        if fluid.group != 0 {
            groups.entry(fluid.group).or_default().push(k);
        }
    }
    let mut sets: Vec<Vec<usize>> = Vec::new();
    let mut grouped: BTreeSet<u64> = BTreeSet::new();
    for members in groups.values_mut() {
        og_core::sort::sort_by_key(members, |&k| scene.fluids[k].0.to_bits());
        members.truncate(crate::fluid::GROUP_SIZE);
        if members.len() < 2 {
            continue;
        }
        grouped.extend(members.iter().map(|&k| scene.fluids[k].0.to_bits()));
        sets.push(members.clone());
    }
    for (k, (e, ..)) in scene.fluids.iter().enumerate() {
        if !grouped.contains(&e.to_bits()) {
            sets.push(vec![k]);
        }
    }
    let mut jobs: Vec<FluidSet<'_, FluidState>> = sets
        .iter()
        .map(|members| {
            let taken = members
                .iter()
                .map(|&k| {
                    let key = scene.fluids[k].0.to_bits();
                    (key, sim.fluids.remove(&key).expect("built above"))
                })
                .collect();
            (members.as_slice(), taken)
        })
        .collect();
    let work = jobs
        .iter()
        .map(|(members, taken)| {
            let particles: usize = taken.iter().map(|(_, s)| s.positions.len()).sum();
            let substeps = members
                .iter()
                .map(|&k| scene.fluids[k].2.substeps.clamp(1, 8))
                .max()
                .unwrap_or(1);
            particles * substeps as usize
        })
        .sum();
    soft_each(Soft::Fluids, &mut jobs, work, grains.fluid_work, |job| {
        let (members, taken) = (job.0, &mut job.1);
        fluid_set(scene, members, taken, dt, g, colliders);
    });
    for (_, taken) in jobs {
        sim.fluids.extend(taken);
    }
    laps.lap(Phase::Fluids);
    fluids3(scene, settings, forces, air, dt, &reactions, handles, sim);
    let count = ropes.len() + cloths.len() + softs.len() + garments.len();
    if dt > 0. && count > 0 && count + sim.fluids.len() + sim.fluids3.len() > 1 {
        let mut surfaces = Vec::new();
        for (&id, s) in sim.ropes.iter_mut() {
            let r = ropes[&id].0;
            if r.radius > 0. && r.substeps > 0 {
                surfaces.push(s.surface(id, r.radius));
            }
        }
        for (&id, s) in sim.cloths.iter_mut() {
            if let Some(&(c, ..)) = cloths.get(&id)
                && c.radius > 0.
                && c.substeps > 0
            {
                surfaces.push(s.surface(id, c.radius));
            }
        }
        for (&id, s) in sim.ext.softs.iter_mut() {
            if let Some(&(b, ..)) = softs.get(&id)
                && b.thickness > 0.
                && b.substeps > 0
            {
                surfaces.push(s.surface(id, b.thickness));
            }
        }
        for (&id, s) in sim.ext.garments.iter_mut() {
            if let Some(&(g, pose, rig, _)) = garments.get(&id)
                && g.radius > 0.
                && g.substeps > 0
                && pose.scale != 0.
                && let Some(surface) = s.surface(id, g.radius * pose.scale.abs(), &rig.triangles)
            {
                surfaces.push(surface);
            }
        }
        crate::flex::meet(&mut surfaces, scene, flat2, dt);
        for (e, at, f) in &scene.fluids {
            let id = e.to_bits();
            let s = sim.fluids.get_mut(&id).unwrap();
            let mut points: Vec<_> = s.positions.iter().map(|v| v.extend(at.z)).collect();
            let mut velocities: Vec<_> = s.velocities.iter().map(|v| v.extend(0.)).collect();
            let mut water = crate::flex::Surface {
                id,
                radius: crate::fluid::contact_radius(f.radius),
                points: &mut points,
                velocities: &mut velocities,
                weights: &s.inverse.0,
                faces: crate::flex::Faces::Particles,
            };
            crate::flex::water(&mut water, &mut surfaces, scene, flat2, dt);
            for (i, p) in points.iter().enumerate() {
                s.positions[i] = p.truncate();
                s.velocities[i] = velocities[i].truncate();
            }
        }
        for (e, _, f) in &scene.fluids3 {
            let id = e.to_bits();
            let Some(s) = sim.fluids3.get_mut(&id) else {
                continue;
            };
            if s.positions.is_empty() {
                continue;
            }
            let mut water = crate::flex::Surface {
                id,
                radius: crate::fluid::contact_radius(f.radius),
                points: &mut s.positions,
                velocities: &mut s.velocities,
                weights: &s.inverse.0,
                faces: crate::flex::Faces::Particles,
            };
            crate::flex::water(&mut water, &mut surfaces, scene, false, dt);
        }
    }
    for (e, _, _, body) in &scene.softs {
        let s = &sim.ext.softs[&e.to_bits()];
        let volume = if body.simulation == SIMULATION_VISUAL {
            1.0
        } else if s.rest_volume > 0.0 {
            s.volume() / s.rest_volume
        } else {
            1.0
        };
        out.softs.push((
            *e,
            SoftBody {
                volume,
                center: s.center(),
                ..*body
            },
        ));
    }
    apply_reactions(reactions, &mut sim.world.bodies, dt);
    sim.world
        .bodies
        .propagate_modified_body_positions_to_colliders(&mut sim.world.colliders);
    sim.read_point_reactions(scene, out);
    laps.lap(Phase::Fluids3d);
    Ok(())
}

fn flat_keep(p: Vec3, z: f32, flat2: bool) -> Vec3 {
    if flat2 { Vec3::new(p.x, p.y, z) } else { p }
}
