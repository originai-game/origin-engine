use super::*;

/// Every body's linear and angular velocity before a substep, by handle
/// index (with the generation-bearing handle): the motions the solver meets
/// a new contact with. A body a controller moves is taken at the velocity
/// that carries it to its target, as rapier gives it inside the step.
pub(crate) type Motions = Vec<Option<(rp::RigidBodyHandle, Vec3, Vec3)>>;

fn motions_now(w: &rp::PhysicsWorld) -> Motions {
    let inv_dt = w.integration_parameters.inv_dt();
    let mut motions = Vec::with_capacity(w.bodies.len());
    for (h, rb) in w.bodies.iter() {
        if rb.is_fixed() || (rb.is_dynamic() && rb.is_sleeping()) {
            continue;
        }
        let i = h.into_raw_parts().0 as usize;
        if i >= motions.len() {
            motions.resize(i + 1, None);
        }
        let vels = if rb.body_type() == rp::RigidBodyType::KinematicPositionBased {
            rp::RigidBodyPosition {
                position: *rb.position(),
                next_position: *rb.next_position(),
            }
            .interpolate_velocity(inv_dt, rb.local_center_of_mass())
        } else {
            *rb.vels()
        };
        motions[i] = Some((h, unv(vels.linvel), unangvel(vels.angvel)));
    }
    motions
}

/// The pairs touching after the substeps before the last, by their
/// colliders: the normal impulse they took so far and their relative
/// velocity as the first of those substeps began.
type Carried = BTreeMap<(u64, u64), (f32, Vec3)>;

/// Which solid pairs' hits the tick tells: those that were not touching at
/// the end of the last one and, where og.SurfaceContact is heard, those that
/// touched without bearing on each other. The rest only go on touching.
#[derive(Clone, Copy)]
pub(super) struct Told<'a> {
    /// The last tick's og.Contact events, in order.
    touched: &'a [Contact],
    /// The pairs that bore on each other, in order, where that is heard.
    pressed: Option<&'a [(u64, u64)]>,
}

impl Told<'_> {
    fn tells(&self, a: u64, b: u64) -> bool {
        let contact = Contact { a, b, sensor: 0 };
        self.touched.binary_search(&contact).is_err()
            || (self.pressed).is_some_and(|p| p.binary_search(&(a, b)).is_err())
    }

    /// [`Self::tells`] of pairs asked in order: what is before one is dropped.
    pub(super) fn tells_next(&mut self, a: u64, b: u64) -> bool {
        fn holds<T: Ord>(rest: &mut &[T], x: &T) -> bool {
            while let [first, after @ ..] = *rest
                && first < x
            {
                *rest = after;
            }
            rest.first() == Some(x)
        }
        !holds(&mut self.touched, &Contact { a, b, sensor: 0 })
            || (self.pressed.as_mut()).is_some_and(|p| !holds(p, &(a, b)))
    }
}

/// What the step's readout needs to report a hit: the pairs to report, the
/// motions before the last substep and what the earlier ones carried.
pub(super) struct Hits<'a> {
    pub(super) told: &'a Told<'a>,
    pub(super) motions: &'a Motions,
    pub(super) carried: &'a Carried,
}

/// Whether the two of `pair` touched in the step just stepped. A `ccd` body
/// has a contact with all it would meet on its way (`foresight`), also behind
/// what stops it: those it never got to pushed nothing.
pub(crate) fn in_touch(pair: &rp::ContactPair, w: &rp::PhysicsWorld) -> bool {
    let foresees = |c: rp::ColliderHandle| {
        let body = (w.colliders.get(c)).and_then(|c| w.bodies.get(c.parent()?));
        body.is_some_and(|b| b.soft_ccd_prediction() > 0.0)
    };
    let near = w.integration_parameters.prediction_distance();
    pair.has_any_active_contact()
        && (!foresees(pair.collider1) && !foresees(pair.collider2)
            || pair.total_impulse_magnitude() > 0.0
            || (pair.solver_manifolds().iter())
                .flat_map(|m| &m.data.solver_contacts)
                .any(|c| c.dist < near))
}

pub(super) fn pair_key(pair: &rp::ContactPair) -> (u64, u64) {
    (
        pair.collider1.into_raw_parts().0 as u64 | (pair.collider1.into_raw_parts().1 as u64) << 32,
        pair.collider2.into_raw_parts().0 as u64 | (pair.collider2.into_raw_parts().1 as u64) << 32,
    )
}

/// A touching pair's hit in the substep just stepped: the normal impulse
/// the solver gave it (N·s, summed over its contact points) and collider
/// 1's velocity relative to collider 2 at the deepest point, each body's
/// velocity taken from `motions` (before the substep) with its angular
/// part about its centre of mass now. A collider without a body is still.
pub(super) fn hit(
    pair: &rp::ContactPair,
    colliders: &rp::ColliderSet,
    bodies: &rp::RigidBodySet,
    motions: &Motions,
) -> (f32, Vec3) {
    let Some((manifold, contact)) = pair.find_deepest_contact() else {
        return (0.0, Vec3::ZERO);
    };
    let c1 = &colliders[pair.collider1];
    let point = contact_point(c1, manifold, contact);
    let at = |c: &rp::Collider| {
        let Some(h) = c.parent() else {
            return Vec3::ZERO;
        };
        match motions.get(h.into_raw_parts().0 as usize) {
            Some(Some((handle, linear, angular))) if *handle == h => {
                let com = unv(bodies[h].center_of_mass());
                *linear + angular.cross(point - com)
            }
            _ => Vec3::ZERO,
        }
    };
    let impulse = pair.total_impulse_magnitude().max(0.0);
    (impulse, at(c1) - at(&colliders[pair.collider2]))
}

/// A touching pair as og.CollisionStarted has it, its surfaces unnamed:
/// `velocity` is collider 1's relative to collider 2.
pub(super) fn collision(
    pair: &rp::ContactPair,
    colliders: &rp::ColliderSet,
    impulse: f32,
    velocity: Vec3,
) -> CollisionStarted {
    let (c1, c2) = (&colliders[pair.collider1], &colliders[pair.collider2]);
    let (e1, e2) = (entity_of(c1).to_bits(), entity_of(c2).to_bits());
    let (mut point, mut normal) = (Vec3::ZERO, Vec3::ZERO);
    if let Some((manifold, contact)) = pair.find_deepest_contact() {
        point = contact_point(c1, manifold, contact);
        normal = unv(manifold.data.normal);
    }
    let (a, b, normal, relative_velocity) = if e1 < e2 {
        (e1, e2, normal, velocity)
    } else {
        (e2, e1, -normal, -velocity)
    };
    CollisionStarted {
        a,
        b,
        point,
        normal,
        impulse,
        relative_velocity,
        ..Default::default()
    }
}

/// The entity pairs the last step's solver held apart, in order: read from
/// what the narrow phase keeps, which a save holds too.
fn pressed(w: &rp::PhysicsWorld) -> Vec<(u64, u64)> {
    let mut pairs: Vec<(u64, u64)> = (w.narrow_phase.contact_pairs())
        .filter(|p| p.has_any_active_contact() && p.total_impulse_magnitude() > 0.0)
        .filter_map(|p| {
            let (a, b) = (w.colliders.get(p.collider1)?, w.colliders.get(p.collider2)?);
            let (a, b) = (entity_of(a).to_bits(), entity_of(b).to_bits());
            Some((a.min(b), a.max(b)))
        })
        .collect();
    og_core::sort::sort(&mut pairs);
    pairs.dedup();
    pairs
}

/// After a substep but the last, for the pairs `told` tells: each touching
/// solid pair's impulse added to what it carried, its first relative velocity
/// kept; also records the contact into `seen` (keyed by canonical entity
/// pair) so transient impacts that separate before the final substep still
/// fire CollisionStarted + CollisionEnded.
fn carry(
    sim: &Sim,
    told: &Told<'_>,
    motions: &Motions,
    carried: &mut Carried,
    seen: &mut BTreeMap<(u64, u64), CollisionStarted>,
) {
    let w = &sim.world;
    let mut next = Carried::new();
    for pair in w.narrow_phase.contact_pairs() {
        if !in_touch(pair, w) {
            continue;
        }
        let (c1, c2) = (&w.colliders[pair.collider1], &w.colliders[pair.collider2]);
        let (e1, e2) = (entity_of(c1).to_bits(), entity_of(c2).to_bits());
        if !told.tells(e1.min(e2), e1.max(e2)) {
            continue;
        }
        let (impulse, velocity) = hit(pair, &w.colliders, &w.bodies, motions);
        let key = pair_key(pair);
        let entry = match carried.get(&key) {
            Some(&(earlier, first)) => (earlier + impulse, first),
            None => (impulse, velocity),
        };
        next.insert(key, entry);

        if e1 == e2 {
            continue;
        }
        let one = collision(pair, &w.colliders, impulse, velocity);
        match seen.get_mut(&(one.a, one.b)) {
            Some(prev) => {
                if impulse > prev.impulse {
                    prev.point = one.point;
                    prev.normal = one.normal;
                }
                prev.impulse += impulse;
            }
            None => {
                seen.insert((one.a, one.b), one);
            }
        }
    }
    *carried = next;
}

fn body_kind(b: &Body) -> Result<rp::RigidBodyType> {
    let e = b.entity;
    let kind = match b.body.kind {
        _ if b.control.is_some() => rp::RigidBodyType::KinematicPositionBased,
        BODY_DYNAMIC => rp::RigidBodyType::Dynamic,
        BODY_STATIC => rp::RigidBodyType::Fixed,
        BODY_KINEMATIC if b.body.use_target => rp::RigidBodyType::KinematicPositionBased,
        BODY_KINEMATIC => rp::RigidBodyType::KinematicVelocityBased,
        other => {
            return Err(Error::new(
                ErrorKind::Invalid,
                format!(
                    "entity {e}: og.RigidBody.kind {other} is not a kind (0 dynamic, 1 static, 2 kinematic)"
                ),
            ));
        }
    };
    for (what, x) in [
        ("mass", b.body.mass),
        ("linearDamping", b.body.linear_damping),
        ("angularDamping", b.body.angular_damping),
        ("airDrag", b.body.air_drag),
    ] {
        if !(x >= 0.0 && x.is_finite()) {
            return Err(Error::new(
                ErrorKind::Invalid,
                format!("entity {e}: og.RigidBody.{what} must be finite and at least 0, got {x}"),
            ));
        }
    }
    if !b.body.gravity_scale.is_finite() {
        return Err(Error::new(
            ErrorKind::Invalid,
            format!(
                "entity {e}: og.RigidBody.gravityScale must be finite, got {}",
                b.body.gravity_scale
            ),
        ));
    }
    if !b.body.center_of_mass.is_finite() {
        return Err(Error::new(
            ErrorKind::Invalid,
            format!(
                "entity {e}: og.RigidBody.centerOfMass must be finite, got {}",
                b.body.center_of_mass
            ),
        ));
    }
    if !b.position.is_finite() || !b.quaternion.is_finite() || !b.scale.is_finite() {
        return Err(Error::new(
            ErrorKind::Invalid,
            format!("entity {e}: og.Transform must be finite"),
        ));
    }
    if let Some(vel) = b.velocity
        && (!vel.linear.is_finite() || !vel.angular.is_finite())
    {
        return Err(Error::new(
            ErrorKind::Invalid,
            format!("entity {e}: og.Velocity must be finite"),
        ));
    }
    Ok(kind)
}

/// How far ahead (m) a body looks for what it will meet within a step: with
/// `ccd`, as far as it goes. The solver then stops it, or drives what it
/// meets, before the two are through each other.
pub(super) fn foresight(body: &RigidBody) -> f32 {
    if body.ccd { 1.0e6 } else { 0.0 }
}

/// Adds `b` to the rapier world at its transform and velocity.
pub(super) fn insert_body(
    w: &mut rp::PhysicsWorld,
    b: &Body,
    shared: &mut Shared,
) -> Result<rp::RigidBodyHandle> {
    let (e, body) = (b.entity, &b.body);
    let kind = body_kind(b)?;
    // A compound body's mass is shared among its non-sensor colliders by
    // their density-weighted volume; sensor colliders never add mass.
    let masses = compound_masses(b, shared)?;
    let custom_com = body.center_of_mass != Vec3::ZERO || body.inertia != Vec3::ZERO;
    if body.inertia != Vec3::ZERO
        && (!body.inertia.is_finite()
            || body.inertia.z <= 0.0
            || (DIM == 3 && body.inertia.min_element() <= 0.0))
    {
        return Err(Error::new(
            ErrorKind::Invalid,
            "RigidBody.inertia needs positive principal moments or the zero vector",
        ));
    }
    let mut total_mp = rp::MassProperties::default();
    let mut solid_count = 0usize;

    let own = match &b.collider {
        Some(c) => {
            let local = local_pose(c, b.scale);
            let share = if c.sensor {
                0.0
            } else {
                solid_count += 1;
                masses.as_ref().map_or(body.mass, |m| m[0])
            };
            let pass_mass = if custom_com && !c.sensor { -1.0 } else { share };
            let built = collider(c, b.scale, local, e, pass_mass, shared)?;
            if custom_com && !c.sensor {
                total_mp +=
                    collider_mass_props(&built.shape, c.density, share).transform_by(&local);
            }
            Some(built)
        }
        None => None,
    };
    let mut children = Vec::with_capacity(b.children.len());
    for (k, child) in b.children.iter().enumerate() {
        let at = pose(child.position, child.quaternion) * local_pose(&child.collider, child.scale);
        let share = if child.collider.sensor {
            0.0
        } else {
            solid_count += 1;
            masses
                .as_ref()
                .map_or(0.0, |m| m[k + usize::from(b.collider.is_some())])
        };
        let pass_mass = if custom_com && !child.collider.sensor {
            -1.0
        } else {
            share
        };
        let built = collider(
            &child.collider,
            child.scale,
            at,
            child.entity,
            pass_mass,
            shared,
        )?
        // Its body in the high bits (entity_of reads the low ones).
        .user_data(child.entity.to_bits() as u128 | (e.to_bits() as u128) << 64);
        if custom_com && !child.collider.sensor {
            total_mp +=
                collider_mass_props(&built.shape, child.collider.density, share).transform_by(&at);
        }
        children.push(built);
    }
    // Rapier holds a body to an eighth of a turn a step, for one that turns
    // further may turn past what it should meet. A ball turning about its
    // middle passes nothing, and must spin as fast as it rolls.
    let ball = !custom_com
        && children.is_empty()
        && own.as_ref().is_some_and(|c| {
            c.shape.as_ball().is_some() && c.position.translation == rp::Vector::ZERO
        });
    let mut builder = rp::RigidBodyBuilder::new(kind)
        .pose(pose(b.position, b.quaternion))
        .allow_fast_rotation(ball)
        .linear_damping(body.linear_damping)
        .angular_damping(body.angular_damping)
        .gravity_scale(body.gravity_scale)
        .locked_axes(rp::LockedAxes::from_bits_truncate((body.lock & 63) as u8))
        .ccd_enabled(body.ccd)
        .soft_ccd_prediction(foresight(body))
        .dominance_group(body.dominance.clamp(-127, 127) as i8)
        .enabled(body.enabled)
        .additional_solver_iterations(body.additional_solver_iterations.min(32) as usize)
        // Resting and sleep are driven by og-physics' deterministic sleep pass.
        .can_sleep(false)
        .user_data(e.to_bits() as u128);
    builder = gyroscopic_builder(builder, body.gyroscopic);
    if kind != rp::RigidBodyType::Fixed {
        let vel = unlocked(b.velocity.unwrap_or_default(), body.lock);
        builder = builder
            .linvel(v(flat(vel.linear)))
            .angvel(angvel(vel.angular));
    }
    if kind == rp::RigidBodyType::Dynamic {
        if solid_count == 0 && body.inertia == Vec3::ZERO {
            builder = builder.additional_mass(if body.mass > 0.0 { body.mass } else { 1.0 });
        } else if custom_com {
            if total_mp.mass() <= 0.0 {
                let m = if body.mass > 0.0 { body.mass } else { 1.0 };
                total_mp.set_mass(m, false);
            }
            total_mp.local_com += v(flat(body.center_of_mass * b.scale));
            if body.inertia != Vec3::ZERO {
                total_mp = rp::MassProperties::new(
                    total_mp.local_com,
                    total_mp.mass(),
                    angvel(body.inertia),
                );
            }
            builder = builder.additional_mass_properties(total_mp);
        }
    }
    let h = w.bodies.insert(builder);
    if let Some(c) = own {
        w.colliders.insert_with_parent(c, h, &mut w.bodies);
    }
    for c in children {
        w.colliders.insert_with_parent(c, h, &mut w.bodies);
    }
    Ok(h)
}

/// Each collider's share of a compound body's `mass` (its own first, then
/// its children's), in proportion to their solid masses at their densities;
/// sensor colliders always receive 0. None when the body is not a compound
/// or takes its mass from densities.
fn compound_masses(b: &Body, shared: &mut Shared) -> Result<Option<Vec<f32>>> {
    if b.children.is_empty() || b.body.mass <= 0.0 {
        return Ok(None);
    }
    let mut own = Vec::with_capacity(b.children.len() + 1);
    let mut is_solid = Vec::with_capacity(b.children.len() + 1);
    if let Some(c) = &b.collider {
        is_solid.push(!c.sensor);
        own.push(if c.sensor {
            0.0
        } else {
            shape(c, b.scale, shared)?.mass_properties(c.density).mass()
        });
    }
    for child in &b.children {
        let c = &child.collider;
        is_solid.push(!c.sensor);
        own.push(if c.sensor {
            0.0
        } else {
            shape(c, child.scale, shared)?
                .mass_properties(c.density)
                .mass()
        });
    }
    let total: f32 = own.iter().sum();
    let solids = is_solid.iter().filter(|&&s| s).count() as f32;
    Ok(Some(
        own.iter()
            .zip(is_solid)
            .map(|(&m, solid)| {
                if !solid {
                    0.0
                } else if total > 0.0 {
                    b.body.mass * m / total
                } else if solids > 0.0 {
                    b.body.mass / solids
                } else {
                    0.0
                }
            })
            .collect(),
    ))
}

/// The entity of the body a collider belongs to: a compound child's body
/// (the user data's high bits), else the collider's own entity.
pub(crate) fn body_of(c: &rp::Collider) -> Entity {
    match ((c.user_data & !USER_DATA_HEIGHTFIELD_BIT) >> 64) as u64 {
        0 => entity_of(c),
        body => Entity::from_bits(body),
    }
}

/// Brings the persistent rapier world in line with `scene`, steps it
/// `substeps` times and reads the dynamic bodies and the touching pairs
/// back. On an error `sim` is left half-updated; the caller drops it.
///
/// All of it runs where og-lanes puts it: from [`crate::pool_bodies`] awake
/// bodies for the pool's thread count, on the lanes pool (natively and in the lanes
/// wasm), where rapier's `parallel` build splits its broad phase, narrow
/// phase and solver and the contact readout splits by pairs; below that,
/// and with lanes off, on the calling thread, where rapier finds one thread
/// and runs serially. Rapier computes the same bits on any number of
/// threads (`enhanced-determinism`, its solver's layout fixed for eight
/// workers whatever the pool), so the world is the same either way.
/// Resolves any collider mesh handles not yet in `shared.meshes` on the
/// calling thread before stepping on the lanes pool (a host's `mesh_source`
/// may read engine-thread state).
fn pre_resolve_meshes(scene: &Scene, shared: &mut Shared) {
    if shared.mesh_source.is_none() {
        return;
    }
    let need = |c: &Collider| matches!(c.shape, SHAPE_CONVEX | SHAPE_TRIMESH | SHAPE_POLYLINE);
    for b in &scene.bodies {
        if let Some(c) = &b.collider
            && need(c)
        {
            let _ = mesh(shared, c.mesh);
        }
        for child in &b.children {
            if need(&child.collider) {
                let _ = mesh(shared, child.collider.mesh);
            }
        }
    }
    for s in &scene.statics {
        if need(&s.collider) {
            let _ = mesh(shared, s.collider.mesh);
        }
    }
    for (_, _, _, sb) in &scene.softs {
        if sb.shape == SOFT_MESH && sb.mesh != 0 {
            let _ = mesh(shared, sb.mesh);
        }
    }
}

pub(crate) fn step(
    settings: &Physics,
    dt: f32,
    tick: u64,
    scene: &Scene,
    shared: &mut Shared,
    sim: &mut Sim,
) -> Result<StepOut> {
    pre_resolve_meshes(scene, shared);
    // The bodies left awake by the last tick (with ragdoll bones and vehicle
    // wheels), and those this one adds.
    let awake = sim
        .world
        .bodies
        .iter()
        .filter(|(_, rb)| !rb.is_fixed() && !rb.is_sleeping())
        .count()
        + scene.bodies.len().saturating_sub(sim.bodies.len());
    // The world's forced grains go with the step onto the pool's thread.
    let forced = crate::lanes::forced();
    og_lanes::install_from(
        og_lanes::Site::Physics,
        awake,
        crate::pool_bodies(og_lanes::threads(), sim.flat()),
        |split| {
            crate::lanes::with_grains(forced, || {
                step_here(settings, dt, tick, scene, shared, sim, split)
            })
        },
    )
}

/// [`step`] on the thread `install` chose; `split` when that is the pool.
fn step_here(
    settings: &Physics,
    dt: f32,
    tick: u64,
    scene: &Scene,
    shared: &mut Shared,
    sim: &mut Sim,
    split: bool,
) -> Result<StepOut> {
    let substeps = settings.substeps.clamp(1, 16);
    let sub_dt = dt / substeps as f32;
    let mut out = StepOut::default();
    let mut laps = Laps::start();
    sim.grounds = shared.ground();
    let pressed = shared.contacts_heard.then(|| pressed(&sim.world));
    let touched = std::mem::take(&mut shared.touched);
    let told = Told {
        touched: &touched,
        pressed: pressed.as_deref(),
    };
    let asleep = sleep::asleep(sim);
    let dozed = sleep::any(&sim.world);
    let mut movers = passed::on_bodies(&sim.world);
    let mut handles = sync(settings, dt, scene, shared, sim)?;
    let on_bodies = movers.len();
    movers.append(&mut handles.moved_statics);
    let pre_frame_deltas = prepare_pre_local_frames(scene, sim, &handles);
    let slept_local_moved = apply_dynamic_local_frames(scene, sim, &handles, &pre_frame_deltas);
    let pushes = std::mem::take(&mut shared.pushes);
    let mut pushed_handles: Vec<rp::RigidBodyHandle> = Vec::new();
    apply_impulses(sim, &handles, &pushes, &mut pushed_handles);
    // A vortex turns about the profile's up.
    shared.air.axis = if sim.flat() { Vec3::Z } else { Vec3::Y };
    laps.lap(Phase::Sync);
    ext::sync_joints(scene, sim, &handles)?;
    laps.lap(Phase::Joints);
    super::ragdolls(scene, dt, sim, &handles, shared, &mut out)?;
    laps.lap(Phase::Ragdolls);
    for w in &mut shared.waters {
        w.stirred.waves = sim.ext.waves.get(&w.entity).cloned().unwrap_or_default();
    }
    let (mut cuts, floaters) = ext::water(
        scene,
        settings,
        dt,
        tick,
        &shared.waters,
        sim,
        &handles,
        &mut out,
    )?;
    laps.lap(Phase::Water);
    sync_hooks(scene, sim, &handles.added_colliders);
    let mut loads = if dozed {
        sleep::before_step(
            settings,
            dt,
            scene,
            sim,
            &handles,
            &pushes,
            &movers[on_bodies..],
        )
    } else {
        Loads::default()
    };
    laps.lap(Phase::Readout);

    // Track every body that received an external force or impulse this tick so
    // the rest rule never glues a body against a gentle continuous force.
    let mut had_force = vec![false; sim.world.bodies.len().max(1)];
    let mark_forced = |flags: &mut Vec<bool>, hs: &[rp::RigidBodyHandle]| {
        for &h in hs {
            let i = h.into_raw_parts().0 as usize;
            if i >= flags.len() {
                flags.resize(i + 1, false);
            }
            flags[i] = true;
        }
    };
    mark_forced(&mut had_force, &pushed_handles);

    // Each substep applies continuous forces through Rapier's `add_force` /
    // `add_torque` (respecting LockedAxes and substep-independent integration),
    // steps the solver, clears those forces, and carries contact impulses and
    // transient hits forward.
    let mut carried = BTreeMap::new();
    let mut substep_seen: BTreeMap<(u64, u64), CollisionStarted> = BTreeMap::new();
    let mut motions = Vec::new();
    let solver_dt = {
        let p = &sim.world.integration_parameters;
        p.dt / p.num_solver_iterations.max(1) as f32
    };
    let mut controller_paths = pre_step_controllers(
        scene, settings, dt, shared, sim, &handles, &mut loads, &mut out,
    )?;
    apply_controller_local_frames(
        scene,
        sim,
        &handles,
        &pre_frame_deltas,
        &mut controller_paths,
        &mut out,
    );
    for b in &scene.bodies {
        if b.body.kind == BODY_KINEMATIC && b.body.use_target && b.control.is_none() {
            let Some(&h) = handles.get(&b.entity.to_bits()) else {
                continue;
            };
            if !b.body.target_position.is_finite() || !b.body.target_quaternion.is_finite() {
                return Err(Error::new(
                    ErrorKind::Invalid,
                    "Kinematic target must be finite",
                ));
            }
            controller_paths.push((
                h,
                *sim.world.bodies[h].position(),
                pose(b.body.target_position, b.body.target_quaternion),
            ));
        }
    }
    // Controller impulses are already applied; preserve gentle pushes through
    // the rest rule, just like the game's explicit impulses.
    for e in &out.controller_impulses {
        if let Some(&h) = handles.get(e) {
            mark_forced(&mut had_force, &[h]);
        }
    }
    laps.lap(Phase::Controllers);
    // A character may have pushed a sleeping body awake.
    loads.lift(&mut sim.world);
    for k in 0..substeps {
        for &(h, start, end) in &controller_paths {
            let rb = &mut sim.world.bodies[h];
            if k == 0 {
                rb.set_position(start, false);
            }
            rb.set_next_kinematic_position(start.lerp(&end, (k + 1) as f32 / substeps as f32));
        }
        apply_forces(sim, &handles, &pushes, &mut loads.forced);
        ext::air_drag(scene, &shared.air, sub_dt, sim, &handles, &mut loads);
        ext::force_fields(scene, &shared.forces, sim, &handles, &mut loads);
        for w in &mut shared.waters {
            w.stirred.age = (k + 1) as f32 * sub_dt;
        }
        ext::buoyancy_substep(
            scene,
            settings,
            sub_dt,
            &shared.waters,
            sim,
            &handles,
            &mut out,
            &mut cuts,
            k + 1 == substeps,
            &mut loads,
        );
        loads.settle(&mut sim.world);
        super::vehicles(
            settings,
            scene,
            &shared.waters,
            sub_dt,
            sim,
            &handles,
            &mut out,
        )?;
        mark_forced(&mut had_force, &loads.forced);

        motions = motions_now(&sim.world);
        if scene.hooks.is_empty() {
            sim.world.step();
        } else {
            sim.world.step_with_events(&Hooks(&scene.hooks), &());
        }
        warn_of_overflow(&sim.world, tick, shared);
        // Clear per-substep user forces/torques so they never leak across
        // substeps, ticks, or saved snapshots.
        loads.lift(&mut sim.world);
        ext::break_joints(sim, solver_dt, &mut out);
        if k + 1 < substeps {
            carry(sim, &told, &motions, &mut carried, &mut substep_seen);
        }
    }
    super::vehicle_readback(scene, sim, &mut out);
    let mut stirs: Vec<_> = pushes.iter().filter_map(crate::Push::blast).collect();
    stirs.extend_from_slice(&shared.stirs);
    let stirs = crate::water::submersion::stirred(&shared.waters, &stirs, scene.seconds);
    ext::raise_waves(sim, &mut shared.waters, &cuts, &stirs, dt);
    ext::record_water_wakes(sim, scene, &shared.waters, &floaters, dt, tick, cuts, stirs);
    laps.lap(Phase::Rapier);
    if split {
        laps.split(Phase::Rapier);
    }

    let hits = Hits {
        told: &told,
        motions: &motions,
        carried: &carried,
    };
    let (touching, started, moved) =
        after_step(settings, scene, sim, &handles, &had_force, &hits, split);
    if !substep_seen.is_empty() {
        for ((a, b), cs) in substep_seen {
            let probe = Contact { a, b, sensor: 0 };
            if touching.binary_search(&probe).is_err() {
                out.transient_started.push(cs);
            }
        }
    }
    out.touching = touching;
    out.started = started;
    out.touched = touched;
    out.pressed = pressed.unwrap_or_default();
    for (slot, rigid) in out.moved.iter_mut().zip(moved) {
        if slot.is_none() {
            *slot = rigid;
        }
    }
    for (idx, p, q) in slept_local_moved {
        if out.moved[idx].is_none() {
            out.moved[idx] = Some((p, q, None));
            let key = scene.bodies[idx].entity.to_bits();
            if let Some(t) = sim.bodies.get_mut(&key) {
                t.position = p;
                t.quaternion = q;
            }
        }
    }
    apply_post_local_frames(scene, sim, &handles, &mut out);
    for (b, movement) in scene.bodies.iter().zip(&out.moved) {
        if b.control.is_some()
            && let Some((p, q, _)) = movement
            && let Some(t) = sim.bodies.get_mut(&b.entity.to_bits())
        {
            t.position = *p;
            t.quaternion = *q;
        }
    }
    out.sleep = sleep::report(scene, &sim.world, &handles, &asleep);
    super::ragdoll_readout(scene, sim, &shared.rigs, &mut out);
    laps.lap(Phase::Readout);
    ext::soft(
        scene, settings, dt, tick, shared, sim, &handles, &mut out, &mut laps,
    )?;
    // Deferred soft/fluid reaction impulses can wake a body this tick.
    out.sleep = sleep::report(scene, &sim.world, &handles, &asleep);
    ext::joint_values(scene, sim, &mut out);
    for (e, j) in &out.joints {
        ext::joint_written(sim, *e, j);
    }
    sim.movers = passed::Movers::new(movers);
    laps.lap(Phase::Joints);
    out.laps = Some(laps);
    Ok(out)
}

/// Tells the author which bodies and colliders rapier disabled in the step
/// it just ran because their state was no longer finite. Rapier keeps the
/// list until its next step.
fn warn_of_overflow(w: &rp::PhysicsWorld, tick: u64, shared: &mut Shared) {
    let mut warn = |entity: Entity, what: &str| {
        if shared.warned.insert(entity.to_bits()) {
            shared
                .warnings
                .push(format!("og.physics: at tick {tick}, {what}"));
        }
    };
    let list = w.quarantine();
    for rb in list.bodies().iter().filter_map(|&h| w.bodies.get(h)) {
        let entity = Entity::from_bits(rb.user_data as u64);
        warn(
            entity,
            &format!(
                "the position or velocity of entity {entity} became infinite or NaN. Its body \
                 was stopped where it last was and no longer moves or collides. Look for a force, \
                 impulse or velocity too large for its mass. To bring it back, set its \
                 og.RigidBody.enabled false for a tick, then true"
            ),
        );
    }
    for c in list.colliders().iter().filter_map(|&h| w.colliders.get(h)) {
        let entity = entity_of(c);
        warn(
            entity,
            &format!(
                "the collider of entity {entity} had an infinite or NaN size or position and no \
                 longer collides. Look at its og.Collider sizes and its scale"
            ),
        );
    }
}

/// Refresh broad-phase bounds only for colliders inserted/modified this tick
/// and colliders on non-fixed bodies, without consuming Rapier's pending
/// collision changes or scanning untouched static colliders.
pub(crate) fn refresh_controller_queries(w: &mut rp::PhysicsWorld, dirty: &[rp::ColliderHandle]) {
    w.bodies
        .propagate_modified_body_positions_to_colliders(&mut w.colliders);
    for &h in dirty {
        if let Some(c) = w.colliders.get(h)
            && c.is_enabled()
        {
            w.broad_phase
                .set_aabb(&w.integration_parameters, h, c.compute_aabb());
        }
    }
    for (_, rb) in w.bodies.iter() {
        if !rb.is_fixed() && !rb.is_sleeping() {
            for &h in rb.colliders() {
                if let Some(c) = w.colliders.get(h)
                    && c.is_enabled()
                {
                    w.broad_phase
                        .set_aabb(&w.integration_parameters, h, c.compute_aabb());
                }
            }
        }
    }
}

/// Current supporting frame, for compound bodies and moved static colliders.
pub(crate) fn support_pose(
    sim: &Sim,
    handles: &Handles<'_>,
    body: u64,
    collider: u64,
) -> Option<rp::Pose> {
    if let Some(&h) = handles.get(&body) {
        return Some(*sim.world.bodies[h].position());
    }
    sim.statics
        .get(&collider)
        .and_then(|t| Some(*sim.world.colliders.get(t.handle)?.position()))
}

/// Publish one virtual character immediately, so the next character queries
/// its new pose. Virtual contacts, not the infinite-mass solver, own pushing.
pub(crate) fn write_controller_pose(sim: &mut Sim, handle: rp::RigidBodyHandle, at: rp::Pose) {
    let rb = &mut sim.world.bodies[handle];
    rb.set_position(at, false);
    rb.set_next_kinematic_position(at);
    let colliders = rb.colliders().to_vec();
    sim.world
        .bodies
        .propagate_modified_body_positions_to_colliders(&mut sim.world.colliders);
    for h in colliders {
        sim.world.colliders[h].set_solver_groups(rp::InteractionGroups::new(
            rp::Group::empty(),
            rp::Group::empty(),
            rp::InteractionTestMode::And,
        ));
        let c = &sim.world.colliders[h];
        if c.is_enabled() {
            sim.world
                .broad_phase
                .set_aabb(&sim.world.integration_parameters, h, c.compute_aabb());
        }
    }
}

impl Sim {
    /// [`crate::PhysicsSystem::stop_controller`].
    pub(crate) fn stop_controller(&mut self, entity: u64, position: Vec3) {
        let Some(t) = self.bodies.get_mut(&entity) else {
            return;
        };
        t.position = position;
        let (handle, at) = (t.handle, pose(position, t.quaternion));
        write_controller_pose(self, handle, at);
    }
}

type ControllerPath = (rp::RigidBodyHandle, rp::Pose, rp::Pose);

/// A place the game writes detaches saved support; it is not platform carry.
/// Turning it where it is does not: a character turns as it jumps, falls and swims.
/// New or rebuilt bodies have no tracked frame to inherit support from.
pub(crate) fn controller_teleported(sim: &Sim, b: &Body) -> bool {
    sim.bodies
        .get(&b.entity.to_bits())
        .is_none_or(|t| b.placed_elsewhere(t.position, b.quaternion))
}

/// The pre-step controller phase: sync has finished; every controller sees
/// the current broad phase and publishes its pose before the next one moves.
#[allow(clippy::too_many_arguments)]
fn pre_step_controllers(
    scene: &Scene,
    settings: &Physics,
    dt: f32,
    shared: &Shared,
    sim: &mut Sim,
    handles: &Handles<'_>,
    loads: &mut Loads,
    out: &mut StepOut,
) -> Result<Vec<ControllerPath>> {
    let has_controllers = scene.bodies.iter().any(|b| b.control.is_some());
    out.moved.resize(scene.bodies.len(), None);
    if !has_controllers {
        // 3D vehicle wheel casts also query the broad phase before the first substep.
        if !scene.vehicles.is_empty() {
            refresh_controller_queries(&mut sim.world, &handles.dirty_colliders);
        }
        return Ok(Vec::new());
    }
    refresh_controller_queries(&mut sim.world, &handles.dirty_colliders);
    let starts: Vec<_> = scene
        .bodies
        .iter()
        .filter(|b| b.control.is_some())
        .map(|b| {
            let h = *handles.get(&b.entity.to_bits()).unwrap();
            (h, *sim.world.bodies[h].position())
        })
        .collect();
    ext::characters(scene, settings, dt, shared, sim, handles, loads, out)?;
    super::platformers(scene, settings, dt, shared, sim, handles, loads, out)?;
    Ok(starts
        .into_iter()
        .map(|(h, start)| (h, start, *sim.world.bodies[h].position()))
        .collect())
}

/// The hooks every collider of a hooked entity runs (og.ContactHook).
fn all_hooks() -> rp::ActiveHooks {
    rp::ActiveHooks::FILTER_CONTACT_PAIRS
        | rp::ActiveHooks::FILTER_INTERSECTION_PAIR
        | rp::ActiveHooks::MODIFY_SOLVER_CONTACTS
}

/// Turns the contact hooks on for the colliders of the entities (or their
/// compound parent bodies) that have an og.ContactHook and off for the others.
/// When a hook is added, removed or edited, wakes affected bodies and their
/// touching partners so sleeping bodies respond immediately (e.g. a conveyor
/// turning on or an ignore list changing).
fn sync_hooks(scene: &Scene, sim: &mut Sim, added_colliders: &[rp::ColliderHandle]) {
    if scene.hooks.is_empty() && !sim.ext.hooked {
        return;
    }
    let mut changed_entities: BTreeSet<u64> = BTreeSet::new();
    for (&e, h) in scene.hooks.iter() {
        if sim.ext.last_hooks.get(&e) != Some(h) {
            changed_entities.insert(e);
        }
    }
    for &e in sim.ext.last_hooks.keys() {
        if !scene.hooks.contains_key(&e) {
            changed_entities.insert(e);
        }
    }
    if changed_entities.is_empty() && added_colliders.is_empty() {
        return;
    }
    let mut candidates: Vec<rp::ColliderHandle> = added_colliders.to_vec();
    if !changed_entities.is_empty() {
        let mut need_compound_children = false;
        for &e in &changed_entities {
            let mut found = false;
            if let Some(t) = sim.bodies.get(&e)
                && let Some(rb) = sim.world.bodies.get(t.handle)
            {
                candidates.extend_from_slice(rb.colliders());
                found = true;
            }
            if let Some(chunks) = sim.ext.fields.get(&e) {
                candidates.extend_from_slice(chunks);
                found = true;
            } else if let Some(t) = sim.statics.get(&e) {
                candidates.push(t.handle);
                found = true;
            }
            if !found {
                need_compound_children = true;
            }
        }
        if need_compound_children {
            for &bkey in sim.ext.compounds.keys() {
                if let Some(t) = sim.bodies.get(&bkey)
                    && let Some(rb) = sim.world.bodies.get(t.handle)
                {
                    candidates.extend_from_slice(rb.colliders());
                }
            }
        }
    }
    let mut change = Vec::new();
    let mut wake_colliders = Vec::new();
    for h in candidates {
        let Some(c) = sim.world.colliders.get(h) else {
            continue;
        };
        let ce = entity_of(c).to_bits();
        let cb = body_of(c).to_bits();
        let want = if scene.hooks.get(&ce).is_some() || scene.hooks.get(&cb).is_some() {
            all_hooks()
        } else {
            rp::ActiveHooks::empty()
        };
        if c.active_hooks() != want {
            change.push((h, want));
        }
        if !changed_entities.is_empty()
            && (changed_entities.contains(&ce) || changed_entities.contains(&cb))
        {
            wake_colliders.push(h);
        }
    }
    for (h, want) in change {
        if let Some(c) = sim.world.colliders.get_mut(h) {
            c.set_active_hooks(want);
        }
    }
    if !wake_colliders.is_empty() {
        let mut wake_bodies = Vec::new();
        for ch in wake_colliders {
            if let Some(p) = sim.world.colliders.get(ch).and_then(|c| c.parent()) {
                wake_bodies.push(p);
            }
            for pair in sim.world.narrow_phase.contact_pairs_with(ch) {
                for other in [pair.collider1, pair.collider2] {
                    if let Some(p) = sim.world.colliders.get(other).and_then(|c| c.parent()) {
                        wake_bodies.push(p);
                    }
                }
            }
        }
        for bh in wake_bodies {
            sim.world.wake_up(bh, true);
        }
    }
    sim.ext.hooked = !scene.hooks.is_empty();
    if scene.hooks.is_empty() {
        sim.ext.last_hooks.clear();
    } else if !changed_entities.is_empty() {
        sim.ext.last_hooks = scene.hooks.clone();
    }
}

/// The contact hooks the solver reads, frozen for the step: read only, so
/// the same on any number of threads.
pub(super) struct Hooks<'a>(pub(super) &'a IdMap<u64, ContactHook>);

/// Cosine of the 45° one-way acceptance cone.
const ONE_WAY_COS: f32 = std::f32::consts::FRAC_1_SQRT_2;

impl Hooks<'_> {
    fn of(&self, c: &rp::Collider) -> Option<&ContactHook> {
        self.0
            .get(&entity_of(c).to_bits())
            .or_else(|| self.0.get(&body_of(c).to_bits()))
    }

    /// Whether either collider's hook ignores the other (its entity or its body).
    fn ignored(&self, c1: &rp::Collider, c2: &rp::Collider) -> bool {
        let ignores = |h: &ContactHook, other: &rp::Collider| {
            let (e, b) = (entity_of(other).to_bits(), body_of(other).to_bits());
            h.ignore
                .as_slice()
                .iter()
                .any(|&x| x != 0 && (x == e || x == b))
        };
        self.of(c1).is_some_and(|h| ignores(h, c2)) || self.of(c2).is_some_and(|h| ignores(h, c1))
    }
}

/// Independent 2-bit one-way state for one side of a contact manifold
/// (`shift` = 0 for collider1, 2 for collider2): 0 unknown, 1 allowed, 2 forbidden.
fn check_one_way(
    local_n1: rp::Vector,
    allowed_local_n1: rp::Vector,
    user_data: &mut u32,
    shift: u32,
) -> bool {
    const UNKNOWN: u32 = 0;
    const ALLOWED: u32 = 1;
    const FORBIDDEN: u32 = 2;
    let state = (*user_data >> shift) & 0b11;
    let ok = local_n1.dot(allowed_local_n1) >= ONE_WAY_COS;
    match state {
        UNKNOWN => {
            if ok {
                *user_data = (*user_data & !(0b11 << shift)) | (ALLOWED << shift);
                true
            } else {
                if local_n1.length_squared() > 0.1 {
                    *user_data = (*user_data & !(0b11 << shift)) | (FORBIDDEN << shift);
                }
                false
            }
        }
        FORBIDDEN => false,
        _ => true,
    }
}

impl rp::PhysicsHooks for Hooks<'_> {
    fn filter_contact_pair(&self, ctx: &rp::PairFilterContext) -> Option<rp::SolverFlags> {
        let (c1, c2) = (&ctx.colliders[ctx.collider1], &ctx.colliders[ctx.collider2]);
        (!self.ignored(c1, c2)).then_some(rp::SolverFlags::COMPUTE_RIGID_IMPULSES)
    }

    fn filter_intersection_pair(&self, ctx: &rp::PairFilterContext) -> bool {
        let (c1, c2) = (&ctx.colliders[ctx.collider1], &ctx.colliders[ctx.collider2]);
        !self.ignored(c1, c2)
    }

    fn modify_solver_contacts(&self, ctx: &mut rp::ContactModificationContext) {
        let (c1, c2) = (&ctx.colliders[ctx.collider1], &ctx.colliders[ctx.collider2]);
        let (h1, h2) = (self.of(c1).copied(), self.of(c2).copied());
        if h1.is_none() && h2.is_none() {
            return;
        }
        let to_local1 = c1.position().rotation.inverse();
        let Some(m) = ctx.rigid_mut() else {
            return;
        };
        // Evaluate each side's one-way constraint independently using disjoint
        // 2-bit slots in `user_data` so two one-way hooks never clobber each other.
        let mut forbidden = false;
        if let Some(h) = h1 {
            let ow = flat(h.one_way);
            if ow != Vec3::ZERO && ow.is_finite() {
                let allowed = to_local1 * v(ow.normalize());
                if !check_one_way(m.manifold.local_n1, allowed, m.user_data, 0) {
                    forbidden = true;
                }
            }
        }
        if let Some(h) = h2 {
            let ow = flat(h.one_way);
            if ow != Vec3::ZERO && ow.is_finite() {
                let allowed = to_local1 * v(-ow.normalize());
                if !check_one_way(m.manifold.local_n1, allowed, m.user_data, 2) {
                    forbidden = true;
                }
            }
        }
        if forbidden {
            m.solver_contacts.clear();
            return;
        }
        // Symmetric, handle-order-independent merging of friction and restitution.
        let f1 = h1
            .map(|h| h.friction)
            .filter(|&x| x >= 0.0 && x.is_finite());
        let f2 = h2
            .map(|h| h.friction)
            .filter(|&x| x >= 0.0 && x.is_finite());
        match (f1, f2) {
            (Some(a), Some(b)) => *m.friction = 0.5 * (a + b),
            (Some(a), None) | (None, Some(a)) => *m.friction = a,
            (None, None) => {}
        }
        let r1 = h1
            .map(|h| h.restitution)
            .filter(|&x| x >= 0.0 && x.is_finite());
        let r2 = h2
            .map(|h| h.restitution)
            .filter(|&x| x >= 0.0 && x.is_finite());
        match (r1, r2) {
            (Some(a), Some(b)) => *m.restitution = 0.5 * (a + b),
            (Some(a), None) | (None, Some(a)) => *m.restitution = a,
            (None, None) => {}
        }
        // Additive conveyor velocity: c1 pushes c2 by +s1, c2 pushes c1 by +s2,
        // so the net tangent velocity of c2 relative to c1 is s1 - s2.
        let s1 = h1
            .map(|h| flat(h.surface_velocity))
            .filter(|s| s.is_finite())
            .unwrap_or(Vec3::ZERO);
        let s2 = h2
            .map(|h| flat(h.surface_velocity))
            .filter(|s| s.is_finite())
            .unwrap_or(Vec3::ZERO);
        let net_surface = s1 - s2;
        if net_surface != Vec3::ZERO {
            for c in m.solver_contacts.iter_mut() {
                c.tangent_velocity = v(net_surface);
            }
        }
    }
}

// ── og.LocalFrame inertial reference frames ──────────────────────────────────

type FramePose = (Vec3, Quat);
type FrameDeltas = BTreeMap<u64, (FramePose, FramePose)>;

/// Current world `(position, quaternion)` of a reference frame entity, reading
/// its live Rapier body, static collider, or gathered ECS transform.
fn frame_pose_of(
    frame: u64,
    scene: &Scene,
    sim: &Sim,
    handles: &Handles<'_>,
) -> Option<(Vec3, Quat)> {
    let fallback_z = scene
        .frame_transforms
        .get(&frame)
        .map_or(Vec3::ZERO, |&(p, _)| p);
    if let Some(&h) = handles.get(&frame)
        && let Some(rb) = sim.world.bodies.get(h)
    {
        let p = if rb.body_type() == rp::RigidBodyType::KinematicPositionBased {
            rb.next_position()
        } else {
            rb.position()
        };
        return Some(unpose(p, fallback_z));
    }
    if let Some(ts) = sim.statics.get(&frame)
        && let Some(c) = sim.world.colliders.get(ts.handle)
    {
        return Some(unpose(c.position(), ts.position));
    }
    scene.frame_transforms.get(&frame).copied()
}

fn pose_changed(before: (Vec3, Quat), after: (Vec3, Quat)) -> bool {
    (after.0 - before.0).length_squared() > 1e-12 || before.1.angle_between(after.1) > 1e-6
}

fn frame_carry_controller(
    before: (Vec3, Quat),
    after: (Vec3, Quat),
    cur_pos: Vec3,
    lf: LocalFrame,
    flat_mode: bool,
) -> (Vec3, Quat) {
    let up = if flat_mode { Vec3::Z } else { Vec3::Y };
    let relative = pose(after.0, after.1) * pose(before.0, before.1).inverse();
    let delta = if !lf.inherit_velocity {
        Vec3::ZERO
    } else if lf.inherit_rotation {
        flat(unv(relative.transform_point(v(cur_pos))) - cur_pos)
    } else {
        flat(after.0 - before.0)
    };
    let yaw = if lf.inherit_rotation {
        let (_, q) = unpose(&relative, Vec3::ZERO);
        let vec = Vec3::new(q.x, q.y, q.z);
        let twist = up * vec.dot(up);
        let y = Quat::from_xyzw(twist.x, twist.y, twist.z, q.w);
        if y.length_squared() > 1e-12 {
            y.normalize()
        } else {
            Quat::IDENTITY
        }
    } else {
        Quat::IDENTITY
    };
    (delta, yaw)
}

fn frame_carry_dynamic(
    before: (Vec3, Quat),
    after: (Vec3, Quat),
    cur_pos: Vec3,
    cur_rot: Quat,
    lf: LocalFrame,
    flat_mode: bool,
) -> (Vec3, Quat, Quat) {
    let relative = pose(after.0, after.1) * pose(before.0, before.1).inverse();
    let (_, delta_q) = unpose(&relative, Vec3::ZERO);
    let mut new_pos = if !lf.inherit_velocity {
        cur_pos
    } else if lf.inherit_rotation {
        let p = unv(relative.transform_point(v(cur_pos)));
        if flat_mode {
            Vec3::new(p.x, p.y, cur_pos.z)
        } else {
            p
        }
    } else {
        cur_pos + flat(after.0 - before.0)
    };
    if flat_mode {
        new_pos.z = cur_pos.z;
    }
    let rot_delta = if lf.inherit_rotation {
        crate::unit(delta_q)
    } else {
        Quat::IDENTITY
    };
    let new_rot = crate::unit(rot_delta * cur_rot);
    (new_pos, new_rot, rot_delta)
}

fn is_grounded_on(entity: u64, frame: u64, out: &StepOut) -> bool {
    for (e, ctrl) in &out.controls {
        if e.to_bits() != entity {
            continue;
        }
        return match ctrl {
            crate::ControlOut::Character(c, _) => c.grounded && c.ground == frame,
            #[cfg(feature = "dim2")]
            crate::ControlOut::Platformer(p) => p.grounded && p.ground == frame,
        };
    }
    false
}

/// Half 1: detect frames that moved before substeps (Transform-driven / static /
/// transform-only frames), seed any newly seen frames, and return `(before, now)`
/// deltas keyed by frame entity.
fn prepare_pre_local_frames(scene: &Scene, sim: &mut Sim, handles: &Handles<'_>) -> FrameDeltas {
    let mut deltas = BTreeMap::new();
    if scene.local_frames.is_empty() {
        sim.ext.frame_poses.clear();
        return deltas;
    }
    let mut active_frames = BTreeSet::new();
    for &(_, lf) in &scene.local_frames {
        if lf.frame != 0 {
            active_frames.insert(lf.frame);
        }
    }
    sim.ext.frame_poses.retain(|k, _| active_frames.contains(k));
    for frame in active_frames {
        let Some(now) = frame_pose_of(frame, scene, sim, handles) else {
            continue;
        };
        match sim.ext.frame_poses.get(&frame).copied() {
            Some(before) if pose_changed(before, now) => {
                deltas.insert(frame, (before, now));
                sim.ext.frame_poses.insert(frame, now);
            }
            Some(_) => {}
            None => {
                sim.ext.frame_poses.insert(frame, now);
            }
        }
    }
    deltas
}

/// Applies pre-substep frame deltas to dynamic `RigidBody` entities so they
/// co-move with Transform-driven frames before collision detection runs.
/// Returns `(body_idx, new_pos, new_rot)` for any sleeping dynamic bodies moved.
fn apply_dynamic_local_frames(
    scene: &Scene,
    sim: &mut Sim,
    handles: &Handles<'_>,
    deltas: &FrameDeltas,
) -> Vec<(usize, Vec3, Quat)> {
    let mut slept_moved = Vec::new();
    if deltas.is_empty() {
        return slept_moved;
    }
    let body_index: IdMap<u64, usize> = scene
        .bodies
        .iter()
        .enumerate()
        .map(|(i, b)| (b.entity.to_bits(), i))
        .collect();
    let flat_mode = sim.flat();
    let mut any_moved = false;
    for &(e, lf) in &scene.local_frames {
        if lf.frame == 0 || lf.frame == e || (!lf.inherit_velocity && !lf.inherit_rotation) {
            continue;
        }
        let Some(&(before, after)) = deltas.get(&lf.frame) else {
            continue;
        };
        let Some(&idx) = body_index.get(&e) else {
            continue;
        };
        let b = &scene.bodies[idx];
        if !simulated(b) {
            continue;
        }
        let h = handles.by_body[idx];
        let rb = &mut sim.world.bodies[h];
        let (cur_p, cur_q) = unpose(rb.position(), b.position);
        let (new_p, new_q, rot_delta) =
            frame_carry_dynamic(before, after, cur_p, cur_q, lf, flat_mode);
        let asleep = rb.is_sleeping();
        rb.set_position(pose(new_p, new_q), false);
        if lf.inherit_rotation && !asleep {
            let lv = rot_delta * unv(rb.linvel());
            rb.set_linvel(v(flat(lv)), false);
            let av = rot_delta * unangvel(rb.angvel());
            rb.set_angvel(angvel(av), false);
        }
        if asleep {
            slept_moved.push((idx, new_p, new_q));
        }
        any_moved = true;
    }
    if any_moved {
        sim.world
            .bodies
            .propagate_modified_body_positions_to_colliders(&mut sim.world.colliders);
    }
    slept_moved
}

/// Applies pre-substep frame deltas to controllers that are NOT already grounded
/// on `lf.frame` (airborne / detached riders).
fn apply_controller_local_frames(
    scene: &Scene,
    sim: &mut Sim,
    handles: &Handles<'_>,
    deltas: &FrameDeltas,
    controller_paths: &mut [ControllerPath],
    out: &mut StepOut,
) {
    if deltas.is_empty() || controller_paths.is_empty() {
        return;
    }
    let body_index: IdMap<u64, usize> = scene
        .bodies
        .iter()
        .enumerate()
        .map(|(i, b)| (b.entity.to_bits(), i))
        .collect();
    let flat_mode = sim.flat();
    for &(e, lf) in &scene.local_frames {
        if lf.frame == 0 || lf.frame == e || (!lf.inherit_velocity && !lf.inherit_rotation) {
            continue;
        }
        let Some(&(before, after)) = deltas.get(&lf.frame) else {
            continue;
        };
        let Some(&idx) = body_index.get(&e) else {
            continue;
        };
        let b = &scene.bodies[idx];
        if b.control.is_none() || is_grounded_on(e, lf.frame, out) {
            continue;
        }
        let h = handles.by_body[idx];
        let (cur_p, cur_q) = out.moved[idx]
            .map(|(p, q, _)| (p, q))
            .unwrap_or((b.position, b.quaternion));
        let (delta, yaw) = frame_carry_controller(before, after, cur_p, lf, flat_mode);
        let new_p = cur_p + delta;
        let new_q = crate::unit(yaw * cur_q);
        let new_pose = pose(new_p, new_q);
        write_controller_pose(sim, h, new_pose);
        out.moved[idx] = Some((new_p, new_q, None));
        if let Some(path) = controller_paths.iter_mut().find(|(ph, _, _)| *ph == h) {
            path.2 = new_pose;
        }
    }
}

/// Half 2: detect frames that moved during substeps (Velocity-driven kinematic
/// or Dynamic frames), apply their delta to dynamic bodies and ungrounded
/// controllers, and record final frame poses for the next tick.
fn apply_post_local_frames(scene: &Scene, sim: &mut Sim, handles: &Handles<'_>, out: &mut StepOut) {
    if scene.local_frames.is_empty() {
        return;
    }
    let mut active_frames = BTreeSet::new();
    for &(_, lf) in &scene.local_frames {
        if lf.frame != 0 {
            active_frames.insert(lf.frame);
        }
    }
    let mut post_deltas = BTreeMap::new();
    for frame in active_frames {
        let Some(after) = frame_pose_of(frame, scene, sim, handles) else {
            continue;
        };
        if let Some(before) = sim.ext.frame_poses.get(&frame).copied()
            && pose_changed(before, after)
        {
            post_deltas.insert(frame, (before, after));
        }
        sim.ext.frame_poses.insert(frame, after);
    }
    if post_deltas.is_empty() {
        return;
    }
    let body_index: IdMap<u64, usize> = scene
        .bodies
        .iter()
        .enumerate()
        .map(|(i, b)| (b.entity.to_bits(), i))
        .collect();
    let flat_mode = sim.flat();
    let mut any_moved = false;
    for &(e, lf) in &scene.local_frames {
        if lf.frame == 0 || lf.frame == e || (!lf.inherit_velocity && !lf.inherit_rotation) {
            continue;
        }
        let Some(&(before, after)) = post_deltas.get(&lf.frame) else {
            continue;
        };
        let Some(&idx) = body_index.get(&e) else {
            continue;
        };
        let b = &scene.bodies[idx];
        let h = handles.by_body[idx];
        if b.control.is_some() {
            if is_grounded_on(e, lf.frame, out) {
                continue;
            }
            let (cur_p, cur_q) = out.moved[idx]
                .map(|(p, q, _)| (p, q))
                .unwrap_or((b.position, b.quaternion));
            let (delta, yaw) = frame_carry_controller(before, after, cur_p, lf, flat_mode);
            let new_p = cur_p + delta;
            let new_q = crate::unit(yaw * cur_q);
            write_controller_pose(sim, h, pose(new_p, new_q));
            out.moved[idx] = Some((new_p, new_q, None));
            any_moved = true;
        } else if simulated(b) {
            let rb = &mut sim.world.bodies[h];
            let (cur_p, cur_q) = unpose(rb.position(), b.position);
            let (new_p, new_q, rot_delta) =
                frame_carry_dynamic(before, after, cur_p, cur_q, lf, flat_mode);
            let asleep = rb.is_sleeping();
            rb.set_position(pose(new_p, new_q), false);
            let vel = if asleep {
                None
            } else {
                if lf.inherit_rotation {
                    let lv = rot_delta * unv(rb.linvel());
                    rb.set_linvel(v(flat(lv)), false);
                    let av = rot_delta * unangvel(rb.angvel());
                    rb.set_angvel(angvel(av), false);
                }
                Some(unlocked(
                    Velocity {
                        linear: unv(rb.linvel()),
                        angular: unangvel(rb.angvel()),
                    },
                    b.body.lock,
                ))
            };
            out.moved[idx] = Some((new_p, new_q, vel));
            if let Some(t) = sim.bodies.get_mut(&e) {
                t.position = new_p;
                t.quaternion = new_q;
                if let Some(v) = vel {
                    t.velocity = Some(v);
                }
            }
            any_moved = true;
        }
    }
    if any_moved {
        sim.refresh_query_bounds();
    }
}
