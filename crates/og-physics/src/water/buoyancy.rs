//! og.Buoyancy: what floats on the water it lies in (an og.Water's sea, a surface): a body's hull, a limp og.Ragdoll's bones, an og.CharacterController.

use super::*;
use crate::WaterShape;
use og_core::glam::Vec2;

/// A body's hull for og.Buoyancy, in its own frame: the centres of the
/// cells of its colliders' box (`samples` a side, `lo` its low corner)
/// that lie in a solid collider, with their cell indices, each standing
/// for an equal share (`each`) of the colliders' volume; `cell` is a
/// cell's size.
pub(crate) struct Hull {
    parts: Vec<(rp::SharedShape, rp::Pose)>,
    samples: u32,
    points: Vec<Vec3>,
    lo: Vec3,
    hi: Vec3,
    cell: Vec3,
    each: f32,
    triangles: Vec<[Vec3; 3]>,
}

pub(crate) type HullCache = BTreeMap<(u32, u32), Hull>;

/// Geometry identity includes local collider poses, not the body's motion
/// or material. Holding the Arc also prevents allocation-address reuse.
pub(super) fn cached_hull<'a>(
    cache: &'a mut HullCache,
    colliders: &rp::ColliderSet,
    rb: &rp::RigidBody,
    handle: rp::RigidBodyHandle,
    samples: u32,
) -> Option<&'a Hull> {
    let handle = handle.into_raw_parts();
    let same = cache.get(&handle).is_some_and(|h| {
        h.samples == samples
            && h.parts
                .iter()
                .zip(
                    rb.colliders()
                        .iter()
                        .map(|&c| &colliders[c])
                        .filter(|c| !c.is_sensor()),
                )
                .all(|((shape, at), c)| {
                    std::sync::Arc::ptr_eq(&shape.0, &c.shared_shape().0)
                        && *at == *c.position_wrt_parent().unwrap_or(&rp::Pose::IDENTITY)
                })
            && h.parts.len()
                == rb
                    .colliders()
                    .iter()
                    .filter(|&&c| !colliders[c].is_sensor())
                    .count()
    });
    if !same {
        cache.remove(&handle);
        cache.insert(handle, hull(colliders, rb, samples)?);
    }
    cache.get(&handle)
}

impl Hull {
    pub(super) fn world_triangles(&self, at: &rp::Pose, centre: Vec3) -> Vec<[Vec3; 3]> {
        let offset = unv(at.translation) - centre;
        self.triangles
            .iter()
            .map(|t| t.map(|p| unv(at.rotation * v(p)) + offset))
            .collect()
    }

    pub(super) fn volume(&self) -> f32 {
        self.each * self.points.len() as f32
    }
}

fn hull(colliders: &rp::ColliderSet, rb: &rp::RigidBody, samples: u32) -> Option<Hull> {
    let parts: Vec<&rp::Collider> = rb
        .colliders()
        .iter()
        .map(|&c| &colliders[c])
        .filter(|c| !c.is_sensor())
        .collect();
    let at = |c: &rp::Collider| *c.position_wrt_parent().unwrap_or(&rp::Pose::IDENTITY);
    let mut lo = Vec3::splat(f32::MAX);
    let mut hi = Vec3::splat(f32::MIN);
    for c in &parts {
        let b = c.shape().compute_aabb(&at(c));
        lo = lo.min(unv(b.mins));
        hi = hi.max(unv(b.maxs));
    }
    if parts.is_empty() || lo.x > hi.x {
        return None;
    }
    let n = samples.clamp(1, 12);
    let nz = if DIM == 3 { n } else { 1 };
    let cell = (hi - lo) / Vec3::new(n as f32, n as f32, nz as f32);
    let mut points = Vec::new();
    for k in 0..nz {
        for j in 0..n {
            for i in 0..n {
                let p = lo + cell * Vec3::new(i as f32 + 0.5, j as f32 + 0.5, k as f32 + 0.5);
                if parts.iter().any(|c| c.shape().contains_point(&at(c), v(p))) {
                    points.push(p);
                }
            }
        }
    }
    if points.is_empty() {
        let mid = n / 2;
        let p = lo + cell * Vec3::new(mid as f32 + 0.5, mid as f32 + 0.5, (nz / 2) as f32 + 0.5);
        points.push(p);
    }
    let volume: f32 = parts
        .iter()
        .map(|c| c.shape().mass_properties(1.0).mass())
        .sum();
    let volume = if volume > 0.0 {
        volume
    } else {
        cell.x * cell.y * cell.z.max(if DIM == 3 { 0.0 } else { 1.0 }) * points.len() as f32
    };
    // A partially triangulated compound would undercount its volume.
    let triangles = parts
        .iter()
        .map(|c| {
            Some(
                super::super::water_geometry::triangles(c.shared_shape())?
                    .into_iter()
                    .map(|t| t.map(|p| unv(at(c).transform_point(v(p)))))
                    .collect::<Vec<_>>(),
            )
        })
        .collect::<Option<Vec<_>>>()
        .unwrap_or_default()
        .into_iter()
        .flatten()
        .collect();
    Some(Hull {
        triangles,
        parts: parts
            .iter()
            .map(|c| (c.shared_shape().clone(), at(c)))
            .collect(),
        samples,
        each: volume / points.len() as f32,
        points,
        lo,
        hi,
        cell,
    })
}

/// The world box of a body's solid colliders; `None` with none.
pub(super) fn solid_box(world: &rp::PhysicsWorld, rb: &rp::RigidBody) -> Option<(Vec3, Vec3)> {
    let mut min = Vec3::splat(f32::MAX);
    let mut max = Vec3::splat(f32::MIN);
    for &c in rb.colliders() {
        let c = &world.colliders[c];
        if c.is_sensor() {
            continue;
        }
        let aabb = c.compute_aabb();
        min = min.min(unv(aabb.mins));
        max = max.max(unv(aabb.maxs));
    }
    (min.x <= max.x).then_some((min, max))
}

/// A limp og.Ragdoll's bones in the water for a tick (og.Buoyancy on its
/// entity): each bone uses its own cached collider-volume samples and
/// local water level, including its own shoreline cut. Returns the wet
/// mass fraction, not a fictitious volume derived from the bone's mass.
#[allow(clippy::too_many_arguments)]
fn bones(
    scene: &Scene,
    g: f32,
    sub_dt: f32,
    waters: &[crate::WaterBody],
    basins: &[Basin],
    sim: &mut Sim,
    entity: u64,
    b: &Buoyancy,
    drag: &mut Vec<crate::RiverDrag>,
    cuts: &mut BTreeMap<u64, Vec<crate::water::WaterCut>>,
    record_out: bool,
    loads: &mut super::super::sim::Loads,
) -> Option<f32> {
    let bones = sim
        .ragdolls
        .get(&entity)
        .filter(|s| s.dynamic)?
        .bones
        .clone();
    let (mut total, mut under) = (0.0, 0.0);
    for h in bones {
        let mass = sim.world.bodies[h].mass();
        total += mass;
        under += mass
            * float(
                scene, g, sub_dt, waters, basins, sim, h, entity, b, drag, cuts, record_out, loads,
            )
            .unwrap_or(0.0);
    }
    if total <= 0.0 {
        return Some(0.0);
    }
    Some(under / total)
}

/// The footprint of a floating body's hull (its box `hull.lo` to `hull.hi`,
/// turned and placed by `at`) in each og.Water of `cuts` it lies over:
/// the rectangle its own x and z axes span over the water's xz, its box,
/// and the water it pushes aside there: `wet`, the cells under water with the
/// volume that lifts it at each.
#[allow(clippy::too_many_arguments)]
fn hull_cuts(
    entity: u64,
    hull: &Hull,
    at: &rp::Pose,
    velocity: Vec3,
    wet: &[(Vec3, f32)],
    scene: &Scene,
    waters: &[crate::WaterBody],
    cuts: &mut BTreeMap<u64, Vec<crate::water::WaterCut>>,
) {
    if wet.is_empty() {
        return;
    }
    let size = hull.hi - hull.lo;
    let centre = unv(at.transform_point(v(hull.lo + size * 0.5)));
    let turn = |a: Vec3| unv(at.rotation * v(a));
    let turned = [turn(Vec3::X), turn(Vec3::Y), turn(Vec3::Z)];
    let flat = |a: Vec3| Vec2::new(a.x, a.z);
    let axis = flat(turned[0]).try_normalize().unwrap_or(Vec2::X);
    let side = Vec2::new(-axis.y, axis.x);
    // A box of half extents `half` turned with the hull, along `d`.
    let reach = |half: Vec3, d: Vec2| {
        (flat(turned[0]).dot(d) * half.x).abs()
            + (flat(turned[1]).dot(d) * half.y).abs()
            + (flat(turned[2]).dot(d) * half.z).abs()
    };
    let half = size * 0.5;
    let foot = Vec2::new(reach(half, axis), reach(half, side));
    let extent = Vec2::new(reach(half, Vec2::X), reach(half, Vec2::Y));
    let cell = hull.cell * 0.5;
    let cell = Vec2::new(reach(cell, axis), reach(cell, side));
    let mut draft = og_env::draft::Draft::dry(Vec2::new(size.x, size.z));
    for &(p, volume) in wet {
        let p = flat(p - centre);
        draft.push(foot, Vec2::new(p.dot(axis), p.dot(side)), cell, volume);
    }
    let top = centre.y
        + turned[0].y.abs() * half.x
        + turned[1].y.abs() * half.y
        + turned[2].y.abs() * half.z;
    for w in waters {
        let Some(list) = cuts.get_mut(&w.entity) else {
            continue;
        };
        let Some(surface) = w.surface(centre.x.into(), centre.z.into(), scene.seconds) else {
            continue;
        };
        if w.depth_at(surface.height, centre.x.into(), centre.z.into()) <= 0.0
            || w.position.y + surface.height >= top
        {
            continue;
        }
        let local = Vec2::new(centre.x, centre.z) - w.stirred.place;
        let calm = w.calm(centre.x.into(), centre.z.into(), scene.seconds);
        list.push(crate::water::WaterCut {
            entity,
            min: local - extent,
            max: local + extent,
            centre: local,
            half: foot,
            axis,
            draft,
            speed: velocity.y - calm.unwrap_or_default().velocity.y,
            part: 0,
            through: flat(velocity - surface.velocity),
            rim: 0.0,
            level: w.position.y + surface.height,
            stir: None,
        });
    }
}

/// A box, low corner and high, that all of one water's surface lies in.
type Basin = (Vec3, Vec3);

/// The basins of all the water of a tick. No bed: what lies under a surface
/// counts as in it.
fn basins(scene: &Scene, waters: &[crate::WaterBody]) -> Vec<Basin> {
    /// More than the last bit of a place 16 km out.
    const MARGIN: f32 = 0.01;
    let basin = |lo: Vec2, hi: Vec2, top: f32| {
        (
            Vec3::new(lo.x, f32::NEG_INFINITY, lo.y) - MARGIN,
            Vec3::new(hi.x, top, hi.y) + MARGIN,
        )
    };
    let square = |p: Vec3, half: Vec2, top: f32| {
        let p = Vec2::new(p.x, p.z);
        basin(p - half, p + half, top)
    };
    // A river's level is its course's, a mesh's its triangles': no one height
    // is over all of it.
    let top = |w: &crate::WaterBody| match &w.shape {
        WaterShape::Plane { extent, .. } | WaterShape::Sea { extent, .. } => {
            let tilt = extent.map_or(0.0, |(size, turn)| {
                let rise = |axis: Vec3, side: f32| ((turn * axis).y * side * 0.5).abs();
                rise(Vec3::X, size.x) + rise(Vec3::Z, size.y)
            });
            w.position.y + w.reach() + tilt
        }
        WaterShape::River(_) | WaterShape::Mesh(_) => f32::INFINITY,
    };
    let surfaces = scene.surfaces.iter().map(|(e, p, w)| {
        let sea = waters.iter().filter(|w| w.entity == e.to_bits());
        square(
            *p,
            Vec2::splat(w.size * 0.5),
            sea.map(top).fold(p.y, f32::max),
        )
    });
    let lines = scene
        .lines
        .iter()
        .map(|(_, p, w)| square(*p, Vec2::new(w.width * 0.5, f32::INFINITY), p.y));
    let bodies = waters.iter().map(|w| {
        let (lo, hi) = w
            .shape
            .bounds_xz(w.position)
            .unwrap_or((Vec2::NEG_INFINITY, Vec2::INFINITY));
        basin(lo, hi, top(w))
    });
    surfaces.chain(lines).chain(bodies).collect()
}

/// Applies og.Buoyancy forces and torques inside each substep using a single
/// velocity snapshot per body so hull cells do not mutate velocity mid-loop.
/// When `record_out` is true (the final substep), writes `out.floats` and
/// appends hull footprints to `cuts`.
#[allow(clippy::too_many_arguments)]
pub(crate) fn buoyancy_substep(
    scene: &Scene,
    settings: &Physics,
    sub_dt: f32,
    waters: &[crate::WaterBody],
    sim: &mut Sim,
    handles: &super::super::sim::Handles<'_>,
    out: &mut StepOut,
    cuts: &mut BTreeMap<u64, Vec<crate::water::WaterCut>>,
    record_out: bool,
    loads: &mut super::super::sim::Loads,
) {
    sim.ext.water_hulls.retain(|&(i, g), _| {
        sim.world
            .bodies
            .contains(rp::RigidBodyHandle::from_raw_parts(i, g))
    });
    super::surfaces::surface_buoyancy_substep(scene, settings, sub_dt, sim, handles, loads);
    if scene.floats.is_empty() && scene.vehicles.is_empty() {
        return;
    }
    let g = -settings.gravity.y;
    let basins = basins(scene, waters);
    for (e, b) in &scene.floats {
        let key = e.to_bits();
        let hull = handles.get(&key).and_then(|&h| {
            float(
                scene,
                g,
                sub_dt,
                waters,
                &basins,
                sim,
                h,
                key,
                b,
                &mut out.river_drag,
                cuts,
                record_out,
                loads,
            )
        });
        let bones = bones(
            scene,
            g,
            sub_dt,
            waters,
            &basins,
            sim,
            key,
            b,
            &mut out.river_drag,
            cuts,
            record_out,
            loads,
        );
        if record_out && let Some(submerged) = bones.or(hull) {
            // The cells' shares of a hull wholly under may add up to a bit over 1.
            let submerged = submerged.min(1.0);
            out.floats.push((*e, Buoyancy { submerged, ..*b }));
        }
    }
    chassis(
        scene,
        g,
        sub_dt,
        waters,
        &basins,
        sim,
        handles,
        &mut out.river_drag,
        cuts,
        record_out,
        loads,
    );
}

/// The chassis of the vehicles no og.Buoyancy floats, held back by the
/// og.Water they are in. (A field or a line of water holds back every body.)
#[allow(clippy::too_many_arguments)]
fn chassis(
    scene: &Scene,
    g: f32,
    sub_dt: f32,
    waters: &[crate::WaterBody],
    basins: &[Basin],
    sim: &mut Sim,
    handles: &super::super::sim::Handles<'_>,
    drag: &mut Vec<crate::RiverDrag>,
    cuts: &mut BTreeMap<u64, Vec<crate::water::WaterCut>>,
    record_out: bool,
    loads: &mut super::super::sim::Loads,
) {
    for (e, veh) in &scene.vehicles {
        let key = e.to_bits();
        let floats = scene
            .floats
            .binary_search_by_key(&key, |f| f.0.to_bits())
            .is_ok();
        let Some(&h) = handles.get(&key).filter(|_| !floats && DIM == 3) else {
            continue;
        };
        let samples = Buoyancy::default().samples;
        let rb = &sim.world.bodies[h];
        let pool = solid_box(&sim.world, rb).is_some_and(|(lo, hi)| {
            super::surfaces::overlaps_surface_or_line(scene, lo, hi, false)
        });
        let volume = cached_hull(
            &mut sim.ext.water_hulls,
            &sim.world.colliders,
            rb,
            h,
            samples,
        )
        .map_or(0.0, Hull::volume);
        let wheels = super::super::wheels(sim, key).unwrap_or_default();
        let rb = &sim.world.bodies[h];
        let density = super::wading::density(veh, rb.mass(), wheels.iter().map(|w| w.radius));
        if let Some(b) = super::wading::chassis_drag(density, rb, volume).filter(|_| !pool) {
            float(
                scene, g, sub_dt, waters, basins, sim, h, key, &b, drag, cuts, record_out, loads,
            );
        }
    }
}

/// Moves the waves of every og.Water on a tick, by what cut it (`cuts`) and what
/// stirs it, and gives them to `waters`, as they stand now.
pub(crate) fn raise_waves(
    sim: &mut Sim,
    waters: &mut [crate::WaterBody],
    cuts: &BTreeMap<u64, Vec<crate::water::WaterCut>>,
    stirs: &[(u64, crate::water::WaterCut)],
    dt: f32,
) {
    let mut now = std::mem::take(&mut sim.ext.waves);
    // Held by nothing else, a field steps in place.
    for w in waters.iter_mut() {
        w.stirred.waves = crate::Waves::default();
    }
    now.retain(|e, _| waters.iter().any(|w| w.entity == *e));
    for i in 0..waters.len() {
        let entity = waters[i].entity;
        if waters[..i].iter().any(|w| w.entity == entity) {
            continue;
        }
        // One field over all of a terrain's waters.
        let own: Vec<_> = waters.iter().filter(|w| w.entity == entity).collect();
        let shown = own.iter().any(|w| w.stirred.scale > 0.0);
        let mut waves = now.remove(&entity).unwrap_or_default();
        if shown && DIM == 3 {
            let mut list = cuts.get(&entity).cloned().unwrap_or_default();
            list.extend(stirs.iter().filter(|s| s.0 == entity).map(|s| s.1));
            let place = waters[i].stirred.place;
            // A hundredth of a sea's own waves is lost among them.
            let seas = own.iter().filter_map(|w| match &w.shape {
                crate::WaterShape::Sea { ocean, .. } => Some(0.01 * ocean.significant_height()),
                _ => None,
            });
            let still = seas.fold(crate::water::waves::STILL, f32::max);
            waves.step(&list, dt, still, |at| {
                let (x, z) = (f64::from(place.x + at.x), f64::from(place.y + at.y));
                let deep = |w: &&crate::WaterBody| {
                    let level = w.shape.rest(w.position, x, z)?;
                    Some(w.depth_at(level, x, z))
                };
                // Full waves from a hand's breadth of water on.
                own.iter().filter_map(deep).fold(0.0, f32::max) / 0.15
            });
        } else {
            waves = crate::Waves::default();
        }
        for w in waters.iter_mut().filter(|w| w.entity == entity) {
            w.stirred.waves = waves.clone();
        }
        if waves != crate::Waves::default() {
            sim.ext.waves.insert(entity, waves);
        }
    }
}

/// Records the tick's water surface cuts for the renderer's wakes/ripples
/// once per tick after the substep loop, what stirs them (`stirs`, by water)
/// and which of `floaters` drip.
#[allow(clippy::too_many_arguments)]
pub(crate) fn record_water_wakes(
    sim: &mut Sim,
    scene: &Scene,
    waters: &[crate::WaterBody],
    floaters: &[Floater],
    dt: f32,
    tick: u64,
    cuts: BTreeMap<u64, Vec<crate::water::WaterCut>>,
    stirs: Vec<(u64, crate::water::WaterCut)>,
) {
    for (key, list) in cuts {
        sim.wakes
            .entry(key)
            .or_default()
            .record_water(dt, tick, list);
        let (Some(water), Some(wakes)) = (
            waters.iter().find(|w| w.entity == key),
            sim.wakes.get_mut(&key),
        ) else {
            continue;
        };
        wakes.drip(tick, dt, water.stirred.place, floaters, |f| {
            let half = (f.max.y - f.min.y) * 0.5;
            crate::water::level(
                &scene.surfaces,
                &scene.lines,
                waters,
                f.centre,
                half,
                scene.seconds,
            )
            .is_some_and(|w| w.surface.height > f.min.y)
        });
    }
    for (key, stir) in stirs {
        if let Some(wakes) = sim.wakes.get_mut(&key) {
            wakes.stir(tick, stir);
        }
    }
}

/// How early a hull feels the water it pushes aside (s): some tenth of the
/// damping that stops a boat's heave.
const EDDIES: f32 = 0.05;

/// One floating body's hull in the water for one substep: computes net lift,
/// drag force, and torque from a single pre-substep velocity snapshot and
/// applies them as a load.
#[allow(clippy::too_many_arguments)]
fn float(
    scene: &Scene,
    g: f32,
    sub_dt: f32,
    waters: &[crate::WaterBody],
    basins: &[Basin],
    sim: &mut Sim,
    h: rp::RigidBodyHandle,
    entity: u64,
    b: &Buoyancy,
    drag: &mut Vec<crate::RiverDrag>,
    cuts: &mut BTreeMap<u64, Vec<crate::water::WaterCut>>,
    record_out: bool,
    loads: &mut super::super::sim::Loads,
) -> Option<f32> {
    let rb = &sim.world.bodies[h];
    if !rb.is_dynamic() {
        return None;
    }
    let hull = cached_hull(
        &mut sim.ext.water_hulls,
        &sim.world.colliders,
        rb,
        h,
        b.samples,
    )?;
    let at = *rb.position();
    let size = hull.hi - hull.lo;
    let centre = unv(at.transform_point(v(hull.lo + size * 0.5)));
    let axes = [Vec3::X, Vec3::Y, Vec3::Z].map(|a| unv(at.rotation * v(a)));
    let turned = axes.map(Vec3::abs);
    let reach = (turned[0] * size.x + turned[1] * size.y + turned[2] * size.z) * 0.5;
    let (low, high) = (centre - reach, centre + reach);
    if !basins
        .iter()
        .any(|(lo, hi)| low.cmple(*hi).all() && high.cmpge(*lo).all())
    {
        return Some(0.0);
    }
    let com = unv(rb.center_of_mass());
    let linvel = unv(rb.linvel());
    let angvel_snap = unangvel(rb.angvel());
    let mass = rb.mass();
    // A cell's half height in the world, its box turned with the body.
    let up = turned.map(|a| a.y);
    let half = 0.5 * (up[0] * hull.cell.x + up[1] * hull.cell.y + up[2] * hull.cell.z);
    let share = 1.0 / hull.points.len() as f32;
    let inv_dt = if sub_dt > 0.0 { 1.0 / sub_dt } else { 0.0 };
    let drag_rate = (1.0 - og_core::math::exp(-(b.drag.max(0.0) * sub_dt))) * inv_dt;
    // A push held through the solver's iterations moves a body less than one
    // given at once by this much of its speed: read where the body is now, a
    // float's would add to its heave each time.
    let iterations = sim
        .world
        .integration_parameters
        .num_solver_iterations
        .max(1) as f32;
    let lead = sub_dt * (iterations - 1.0) / (2.0 * iterations);
    let dragged = b.drag_axes.clamp(Vec3::ZERO, Vec3::ONE);
    let mut under = 0.0;
    let mut wet = Vec::new();
    let mut net_force = Vec3::ZERO;
    let mut net_torque = Vec3::ZERO;
    let mut pushed = Vec3::ZERO;
    for p in &hull.points {
        let w = unv(at.transform_point(v(*p)));
        let Some(volume) = crate::water::level(
            &scene.surfaces,
            &scene.lines,
            waters,
            w,
            half,
            scene.seconds,
        ) else {
            continue;
        };
        let water = volume.surface;
        let raised = volume.raised;
        let calm = water.height - raised.height;
        // How much of the cell is in the water without the waves things raise,
        // which is what it presses that with.
        let sunk = |y: f32| {
            let deep = (calm.min(y + half) - volume.bottom.max(y - half)) / (2.0 * half).max(1e-6);
            deep.clamp(0.0, 1.0)
        };
        // The waves are of the last tick's press: since then the body has come
        // down on the water and the water risen. Felt late, a push back would
        // feed the heave it answers; felt early, it takes from it what the
        // eddies off a hull do.
        let falls = (linvel + angvel_snap.cross(w - com)).y - (water.velocity.y - raised.speed);
        let (ahead, early) = if raised.age > 0.0 {
            (lead, EDDIES)
        } else {
            (0.0, 0.0)
        };
        let since = sunk(w.y + falls * ahead) - sunk(w.y - falls * (raised.age + early));
        let level =
            water.height + 2.0 * half * since - falls * lead + raised.speed * (raised.age + ahead);
        let fraction = if half > 1e-6 {
            ((level.min(w.y + half) - volume.bottom.max(w.y - half)) / (2.0 * half)).clamp(0.0, 1.0)
        } else if w.y < level {
            1.0
        } else {
            0.0
        };
        if record_out {
            let deep = sunk(w.y);
            if deep > 0.0 {
                wet.push((w, hull.each * deep));
            }
        }
        if fraction <= 0.0 {
            continue;
        }
        under += fraction * share;
        let held = Vec3::Y * g + water.acceleration;
        let held = Vec3::new(held.x, held.y.max(0.0), held.z);
        let lift_force = held * (b.water_density * hull.each * fraction);
        pushed += raised.falls() * (b.water_density * hull.each * fraction);
        // Distributed drag acts on translation only. Applying explicit
        // point-velocity drag can amplify spin when m*r²/I is large;
        // rotational drag is integrated exponentially once below.
        let through = linvel - water.velocity;
        let rel_vel = axes[0] * (through.dot(axes[0]) * dragged.x)
            + axes[1] * (through.dot(axes[1]) * dragged.y)
            + axes[2] * (through.dot(axes[2]) * dragged.z);
        let drag_force = rel_vel * (drag_rate * mass * share * fraction);
        // The body receives -drag_force. Integrate its opposite at this
        // sample every substep, independently of the final wake readout.
        if let Some(water) = volume.river
            && b.water_density > 0.0
        {
            let force = flat(drag_force);
            let impulse = og_core::glam::Vec2::new(force.x, force.z) * (sub_dt / b.water_density);
            if impulse.is_finite() && impulse != og_core::glam::Vec2::ZERO {
                drag.push(crate::RiverDrag {
                    water,
                    point: og_core::glam::Vec2::new(w.x, w.z),
                    impulse,
                });
            }
        }
        let cell_force = flat(lift_force - drag_force);
        net_force += cell_force;
        net_torque += (w - com).cross(cell_force);
    }
    // A hull climbs the wave it raises before it, which its drag stands for
    // already: what waves hold it back with along its way is not told twice.
    let way = Vec3::new(linvel.x, 0.0, linvel.z);
    let speed = way.length();
    if speed > 0.0 {
        let back = (-pushed.dot(way) / speed).max(0.0) * speed.min(1.0);
        net_force += way * (back / speed);
    }
    if under > 0.0 {
        loads.add(&mut sim.world.bodies, h, net_force, net_torque);
        let rb = &sim.world.bodies[h];
        if !rb.is_sleeping() && (b.angular_drag > 0.0 || b.drag > 0.0) {
            // A turn about one axis moves the hull along the other two, the
            // more the farther it reaches: `drag` slows it as it does those.
            let (d, s) = (dragged, size * size);
            let turns = Vec3::new(
                d.y * s.z + d.z * s.y,
                d.z * s.x + d.x * s.z,
                d.x * s.y + d.y * s.x,
            ) / Vec3::new(s.y + s.z, s.z + s.x, s.x + s.y).max(Vec3::splat(1e-12));
            let mut spin = Vec3::ZERO;
            for (axis, share) in axes.into_iter().zip(turns.to_array()) {
                let rate = b.angular_drag.max(0.0) + b.drag.max(0.0) * share;
                spin +=
                    axis * (angvel_snap.dot(axis) * og_core::math::exp(-(rate * under * sub_dt)));
            }
            sim.world.bodies[h].set_angvel(angvel(spin), true);
        }
    }
    if record_out {
        hull_cuts(entity, hull, &at, linvel, &wet, scene, waters, cuts);
    }
    Some(under)
}

/// The water a character or platformer controller with og.Buoyancy is in
/// (2D or 3D): its og.Buoyancy, how much of its colliders' box is under the
/// level at its centre, and the water there. `None` without og.Buoyancy.
pub(crate) fn swims(
    scene: &Scene,
    waters: &[crate::WaterBody],
    sim: &Sim,
    h: rp::RigidBodyHandle,
    entity: u64,
) -> Option<(Buoyancy, f32, og_env::ocean::SurfacePoint)> {
    let i = scene
        .floats
        .binary_search_by_key(&entity, |f| f.0.to_bits())
        .ok()?;
    let b = scene.floats[i].1;
    let (min, max) = solid_box(&sim.world, &sim.world.bodies[h])?;
    let centre = (min + max) * 0.5;
    let water = crate::water::level(
        &scene.surfaces,
        &scene.lines,
        waters,
        centre,
        (max.y - min.y) * 0.5,
        scene.seconds,
    );
    let under = water.as_ref().map_or(0.0, |w| {
        ((w.surface.height.min(max.y) - w.bottom.max(min.y)) / (max.y - min.y).max(1e-6))
            .clamp(0.0, 1.0)
    });
    Some((b, under, water.map(|w| w.surface).unwrap_or_default()))
}

/// Stroke approaches a water-relative target over time. Entering water at
/// speed retains momentum; a held upward input is never an instant brake.
pub(crate) fn swim_stroke(
    vertical: f32,
    wanted: f32,
    b: &Buoyancy,
    under: f32,
    water: f32,
    dt: f32,
) -> f32 {
    let floats = (1.0 / b.water_density.max(1e-3)).min(0.9);
    let reach = if wanted > 0.0 {
        ((under - floats) / (1.0 - floats)).clamp(0.0, 1.0)
    } else {
        1.0
    };
    let target = water + wanted * reach;
    if (wanted > 0.0 && target > vertical) || (wanted < 0.0 && target < vertical) {
        vertical + (target - vertical) * (b.drag.max(0.0) * under * dt).min(1.0)
    } else {
        vertical
    }
}
