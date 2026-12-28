use super::*;

// ---- the system ------------------------------------------------------------------

/// A controller's component after its move.
pub(crate) enum ControlOut {
    Character(CharacterController, Vec3),
    /// Only a 2D world moves a platformer controller.
    #[cfg(feature = "dim2")]
    Platformer(PlatformerController),
}

/// What sleep made of the tick: the `og.RigidBody` values to write (their
/// `sleeping` changed) and the bodies that fell asleep and woke, each in
/// entity order.
#[derive(Default)]
pub(crate) struct SleepOut {
    pub(crate) writes: Vec<(Entity, RigidBody)>,
    pub(crate) slept: Vec<u64>,
    pub(crate) woke: Vec<u64>,
}

/// A hull sample's horizontal reaction on a simulated river, in world xz.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RiverDrag {
    pub water: (u64, u32),
    pub point: Vec2,
    /// Drag impulse divided by the sample's water density (m⁴/s).
    pub impulse: Vec2,
}

/// What one step produced.
#[derive(Default)]
pub(crate) struct StepOut {
    pub river_drag: Vec<RiverDrag>,
    /// Per `Scene::bodies` index: the new pose of dynamic bodies (with
    /// their velocity) and of controllers (without).
    pub moved: Vec<Option<(Vec3, Quat, Option<Velocity>)>>,
    /// Every touching pair, sorted by (a, b).
    pub touching: Vec<Contact>,
    /// The hits of the touching pairs the tick may tell, sorted by (a, b):
    /// those not in `touched` and, where og.SurfaceContact is heard, those
    /// not in `pressed`. Their surface tags are still unnamed.
    pub started: Vec<CollisionStarted>,
    /// The last tick's og.Contact events, in order.
    pub touched: Vec<Contact>,
    /// Solid pairs that collided during an earlier substep of this tick and
    /// separated before the final substep (emits Started + Ended when not
    /// already touching on the prior tick).
    pub transient_started: Vec<CollisionStarted>,
    /// The solid pairs the solver held apart in the step before this one, in
    /// order (`Shared::contacts_heard`). `touching` pairs may still be
    /// centimetres apart; one that bears without having is a hit.
    pub pressed: Vec<(u64, u64)>,
    /// The components a step writes back.
    pub controls: Vec<(Entity, ControlOut)>,
    /// Dynamic bodies receiving virtual-controller impulses this tick.
    pub controller_impulses: Vec<u64>,
    pub joints: Vec<(Entity, Joint)>,
    pub joint_axes: Vec<(Entity, JointAxes)>,
    /// The joints that broke, in the order they did.
    pub broken: Vec<JointBroken>,
    pub vehicles: Vec<(Entity, Vehicle)>,
    pub ragdolls: Vec<(Entity, Ragdoll)>,
    pub ragdoll_transforms: Vec<(Entity, Vec3, Quat)>,
    pub events: Vec<CharacterEvent>,
    pub splashes: Vec<Splash>,
    /// The splashes and the controllers' steps as og.SurfaceContact.
    pub contacts: Vec<SurfaceContact>,
    /// The soft volumes' written fields.
    pub softs: Vec<(Entity, SoftBody)>,
    /// The floating bodies' written fields (og.Buoyancy.submerged).
    pub floats: Vec<(Entity, Buoyancy)>,
    /// What sleep changed (og.Physics.sleepTicks).
    pub sleep: SleepOut,
    /// The step's phases, timed on the thread it ran on.
    pub laps: Option<stats::Laps>,
}

pub(super) fn run(
    ctx: &mut SystemContext<'_>,
    ids: &Ids,
    shared: &Mutex<Shared>,
) -> Result<Vec<RiverDrag>> {
    // The world's own lanes setting, for the whole tick: its gather, step
    // and write-back, and whatever reaches the pool from them.
    let lanes = lock(shared).lanes;
    og_lanes::with_enabled(lanes.on, || {
        crate::lanes::with_grains(lanes.grains, || run_here(ctx, ids, shared))
    })
}

/// The water over `steps` in a tick time stands still in, which gathers no
/// scene: the waters are as the last step left them, where they are now.
fn wade_stopped(ctx: &SystemContext<'_>, shared: &Mutex<Shared>, steps: &mut [SurfaceContact]) {
    if steps.is_empty() {
        return;
    }
    let seconds = ctx.time().elapsed();
    // Asked for with nothing locked: what poses the parents reads physics.
    let places = |fields: Vec<u64>| -> Vec<(u64, Vec3)> {
        let place = |e| {
            let m = ctx.matrix_world(Entity::from_bits(e)).ok()?;
            Some((e, m.w_axis.truncate()))
        };
        fields.into_iter().filter_map(place).collect()
    };
    #[cfg(feature = "dim3")]
    {
        let sim = lock(shared).sim3.clone();
        if let Some(sim) = sim {
            let fields = lock(&sim).water_fields();
            let places = places(fields);
            let shared = lock(shared);
            lock(&sim).wade(steps, &places, &shared.waters, seconds);
        }
    }
    #[cfg(feature = "dim2")]
    {
        let sim = lock(shared).sim2.clone();
        if let Some(sim) = sim {
            let fields = lock(&sim).water_fields();
            let places = places(fields);
            lock(&sim).wade(steps, &places, &[], seconds);
        }
    }
}

fn run_here(
    ctx: &mut SystemContext<'_>,
    ids: &Ids,
    shared: &Mutex<Shared>,
) -> Result<Vec<RiverDrag>> {
    let settings = *ctx.resource::<Physics>()?;
    // Slow motion steps by the scaled tick; a hit stop (scaled dt 0) holds
    // the simulation as it is and carries the touching pairs over, so no
    // contact ends or starts while time stands still.
    let dt = ctx.scaled_dt();
    let footfalls = std::mem::take(&mut lock(shared).footfalls);
    if dt <= 0.0 {
        // A creature posed every few ticks may step now for those before.
        let mut steps: Vec<_> = footfalls.steps.into_iter().map(|(_, s)| s).collect();
        wade_stopped(ctx, shared, &mut steps);
        send_surface_contacts(ctx, steps)?;
        for c in ctx.events::<Contact>()? {
            ctx.send(c)?;
        }
        // A force acts over a step: none passes. Impulses wait for one.
        let mut state = lock(shared);
        #[cfg(feature = "dim3")]
        if let Some(sim) = state.sim3.as_deref() {
            lock(sim).hold();
        }
        #[cfg(feature = "dim2")]
        if let Some(sim) = state.sim2.as_deref() {
            lock(sim).hold();
        }
        for travel in state.travel.values_mut() {
            *travel = (ctx.time().tick, Vec3::ZERO);
        }
        state
            .pushes
            .retain(|p| !matches!(p.kind, PushKind::Force | PushKind::Torque));
        return Ok(Vec::new());
    }
    let started = stats::now_ms();
    let mut laps = stats::Laps::start();
    let synced_statics: Option<Vec<gather::StaticRun>> = {
        let mut s = lock(shared);
        s.take_voxel_edits();
        if s.stale_meshes.is_empty() && s.field_edits.is_empty() {
            match settings.profile {
                #[cfg(feature = "dim3")]
                PROFILE_3D => s.sim3.as_deref().map(|sim| lock(sim).static_runs.clone()),
                #[cfg(feature = "dim2")]
                PROFILE_2D => s.sim2.as_deref().map(|sim| lock(sim).static_runs.clone()),
                _ => None,
            }
        } else {
            None
        }
    };
    let mut scene: Scene = ctx.with_parent_frames(|frames| {
        gather::gather(
            &|i| ctx.query(i),
            &|e, id| ctx.get_bytes(e, id),
            ids,
            &mut ids.kept(),
            frames,
            synced_statics.as_deref(),
        )
    })??;
    // The world's clock as the sea's (og.physics.waterHeight's, the renderer's): its tick over its rate.
    scene.seconds = ctx.time().elapsed();
    scene.footed = footfalls.footed;
    let mut touched = ctx.events::<Contact>()?;
    og_core::sort::sort(&mut touched);
    touched.dedup();
    laps.lap(stats::Phase::Gather);
    let tick = ctx.time().tick;
    let threads = og_lanes::threads();
    // The simulation is taken out for the step and put back only when it
    // succeeds: a failed tick leaves none, and the next one rebuilds it.
    #[cfg_attr(not(feature = "dim3"), allow(unused_variables))]
    let tracks: Vec<crate::Push>;
    let out = {
        let mut shared = lock(shared);
        shared
            .rigs
            .retain(|&e, _| ctx.is_alive(Entity::from_bits(e)));
        shared
            .ragdoll_targets
            .retain(|&e, _| ctx.is_alive(Entity::from_bits(e)));
        crate::forget_outlived(&mut shared, &|e| ctx.is_alive(Entity::from_bits(e)));
        // A world with nothing to simulate, and no simulation yet, builds
        // none: a game without physics never runs rapier. Its first body
        // builds the simulation as any first step does.
        let blast = |p: &crate::Push| p.kind == PushKind::Blast;
        let stirs = !shared.stirs.is_empty() || shared.pushes.iter().any(blast);
        let stirred = stirs && !shared.waters.is_empty();
        let track = |p: &crate::Push| matches!(p.kind, PushKind::TrackFrom | PushKind::TrackTo);
        if scene.is_empty() && !has_sim(&shared) && !stirred {
            shared.pushes.retain(track);
            return Ok(Vec::new());
        }
        shared.contacts_heard = surface_contacts_wanted(ctx);
        (tracks, shared.pushes) = std::mem::take(&mut shared.pushes)
            .into_iter()
            .partition(track);
        shared.touched = touched;
        shared.ahead = None;
        match settings.profile {
            #[cfg(feature = "dim3")]
            PROFILE_3D => {
                #[cfg(feature = "dim2")]
                {
                    shared.sim2 = None;
                }
                // Stepped: the restored bytes are behind the simulation now.
                shared.restored = None;
                let sim = shared.sim3.take().unwrap_or_default();
                let out = dim3::step(&settings, dt, tick, &scene, &mut shared, &mut lock(&sim))?;
                shared.sim3 = Some(sim);
                out
            }
            #[cfg(feature = "dim2")]
            PROFILE_2D => {
                #[cfg(feature = "dim3")]
                {
                    shared.sim3 = None;
                }
                let sim = shared.sim2.take().unwrap_or_default();
                let out = dim2::step(&settings, dt, tick, &scene, &mut shared, &mut lock(&sim))?;
                shared.sim2 = Some(sim);
                out
            }
            other => return Err(check_profile(other).unwrap_err()),
        }
    };
    laps.skip();
    gather::write_back(ctx, ids, &scene, &out)?;
    for (e, c) in &out.controls {
        match c {
            ControlOut::Character(c, _) => ctx.set(*e, *c)?,
            #[cfg(feature = "dim2")]
            ControlOut::Platformer(p) => ctx.set(*e, *p)?,
        }
    }
    for (e, j) in &out.joints {
        ctx.set(*e, *j)?;
    }
    for (e, a) in &out.joint_axes {
        ctx.set(*e, *a)?;
    }
    for (e, v) in &out.vehicles {
        ctx.set(*e, *v)?;
    }
    for (e, r) in &out.ragdolls {
        ctx.set(*e, *r)?;
    }
    if !out.ragdoll_transforms.is_empty() {
        ctx.with_parent_frames(|frames| -> og_core::Result<()> {
            for &(e, p, q) in &out.ragdoll_transforms {
                let mut t = ctx.get::<Transform>(e)?;
                let parent = ctx.get::<Parent>(e).ok().filter(|p| p.entity != 0);
                let frame = parent.map_or(og_core::glam::Mat4::IDENTITY, |p| {
                    og_ecs::transform::world_matrix(
                        Entity::from_bits(p.entity),
                        frames,
                        |e| {
                            ctx.get::<Parent>(e)
                                .ok()
                                .filter(|p| p.entity != 0)
                                .map(|p| Entity::from_bits(p.entity))
                        },
                        |e| ctx.get::<Transform>(e).ok(),
                    )
                });
                let (_, rotation, _) = frame.to_scale_rotation_translation();
                t.position = frame.inverse().transform_point3(p);
                t.quaternion = (rotation.conjugate() * q).normalize();
                ctx.set(e, t)?;
            }
            Ok(())
        })??;
    }
    for ev in &out.events {
        ctx.send(*ev)?;
    }
    for s in &out.splashes {
        ctx.send(*s)?;
    }
    for (e, s) in &out.softs {
        ctx.set(*e, *s)?;
    }
    for (e, b) in &out.floats {
        ctx.set(*e, *b)?;
    }
    for (e, b) in &out.sleep.writes {
        ctx.set(*e, *b)?;
    }
    for b in &out.broken {
        ctx.send(*b)?;
    }
    for &entity in &out.sleep.slept {
        ctx.send(BodySlept { entity })?;
    }
    for &entity in &out.sleep.woke {
        ctx.send(BodyWoke { entity })?;
    }

    let mut began = Vec::new();
    // Started/Ended from the pairs the previous step carried over.
    let (previous, current) = (&out.touched, &out.touching);
    let key = |c: &Contact| (c.a, c.b, c.sensor != 0);
    let (mut i, mut j) = (0, 0);
    loop {
        match (previous.get(i), current.get(j)) {
            (None, None) => break,
            (Some(p), Some(c)) if key(p) == key(c) => {
                if p.sensor != c.sensor {
                    // Only emit Exited/Entered for the sensor bits that actually flipped.
                    let exited = p.sensor & !c.sensor;
                    let entered = c.sensor & !p.sensor;
                    if exited != 0 {
                        sensor_events(
                            ctx,
                            &Contact {
                                sensor: exited,
                                ..*p
                            },
                            false,
                        )?;
                    }
                    if entered != 0 {
                        sensor_events(
                            ctx,
                            &Contact {
                                sensor: entered,
                                ..*c
                            },
                            true,
                        )?;
                    }
                }
                i += 1;
                j += 1;
            }
            (Some(p), c) if c.is_none_or(|c| key(p) < key(c)) => {
                // Skip end/exit events when both bodies were despawned (e.g. a
                // full scene tear-down): neither entity exists to observe them.
                if ctx.is_alive(Entity::from_bits(p.a)) || ctx.is_alive(Entity::from_bits(p.b)) {
                    if p.sensor == 0 {
                        ctx.send(CollisionEnded { a: p.a, b: p.b })?;
                    } else {
                        sensor_events(ctx, p, false)?;
                    }
                }
                i += 1;
            }
            (_, Some(c)) => {
                if c.sensor == 0 {
                    let at = out
                        .started
                        .binary_search_by_key(&(c.a, c.b), |s| (s.a, s.b));
                    began.push(out.started[at.expect("a new pair's hit is read")]);
                } else {
                    sensor_events(ctx, c, true)?;
                }
                j += 1;
            }
            (Some(_), None) => unreachable!("handled by the arm above"),
        }
    }
    // Transient solid hits that occurred on an earlier substep and separated
    // before tick end: if not already touching on the prior tick, emit both
    // Started and Ended so fast impacts are never lost.
    for cs in &out.transient_started {
        let probe = Contact {
            a: cs.a,
            b: cs.b,
            sensor: 0,
        };
        if previous.binary_search(&probe).is_err() {
            began.push(*cs);
            ctx.send(CollisionEnded { a: cs.a, b: cs.b })?;
        }
    }
    for &c in current {
        ctx.send(c)?;
    }
    let mut hits: Vec<CollisionStarted> = Vec::new();
    let heard = surface_contacts_wanted(ctx);
    if heard {
        let bearing = out.started.iter().chain(&out.transient_started);
        let new = |c: &&CollisionStarted| {
            c.impulse > 0.0 && out.pressed.binary_search(&(c.a, c.b)).is_err()
        };
        hits.extend(bearing.filter(new));
    }
    let mut contacts = out.contacts;
    #[cfg(feature = "dim3")]
    let snow = lock(shared).snow;
    #[cfg(feature = "dim3")]
    let (tracks, waiting): (Vec<_>, Vec<_>) = {
        let shared = lock(shared);
        let sim = shared.sim3.as_deref().map(lock);
        (tracks.into_iter())
            .filter(|p| ctx.is_alive(Entity::from_bits(p.entity)))
            .partition(|p| sim.as_ref().is_some_and(|s| s.stands(p.entity)))
    };
    // A track laid before its ground is there waits for it.
    #[cfg(feature = "dim3")]
    lock(shared).pushes.extend(waiting);
    #[cfg(feature = "dim3")]
    if let Some(sim) = lock(shared).sim3.as_deref() {
        // A controller's own strides, then the feet the animation told.
        let step = |c: &&SurfaceContact| c.kind == SURFACE_STEP;
        let own = contacts.iter().filter(step).map(|c| (c.entity, *c));
        let told = footfalls.steps.iter().map(|(e, c)| (e.to_bits(), *c));
        let steps: Vec<_> = own.chain(told).collect();
        let gravity = settings.gravity.length();
        let feet = crate::dim3::Feet {
            steps: &steps,
            printed: &footfalls.printed,
            prints: &footfalls.prints,
        };
        lock(sim).press_ground(&scene, &tracks, &feet, gravity, dt, snow);
    }
    contacts.extend(footfalls.steps.into_iter().map(|(_, s)| s));
    if !began.is_empty() || !hits.is_empty() || !contacts.is_empty() {
        let shared = lock(shared);
        #[cfg(feature = "dim3")]
        if let Some(sim) = shared.sim3.as_deref() {
            let sim = lock(sim);
            sim.name_surfaces(&mut began);
            sim.name_surfaces(&mut hits);
            contacts.extend(sim.surface_contacts(&hits));
            let places = scene.water_places();
            sim.wade(&mut contacts, &places, &shared.waters, scene.seconds);
        }
        #[cfg(feature = "dim2")]
        if let Some(sim) = shared.sim2.as_deref() {
            let sim = lock(sim);
            sim.name_surfaces(&mut began);
            sim.name_surfaces(&mut hits);
            contacts.extend(sim.surface_contacts(&hits));
            sim.wade(&mut contacts, &scene.water_places(), &[], scene.seconds);
        }
    }
    for c in began {
        ctx.send(c)?;
    }
    if heard {
        // Bodies that come to rest on each other make no hit.
        contacts.retain(|c| c.kind != SURFACE_IMPACT || c.approach > settings.rest_speed);
        send_surface_contacts(ctx, contacts)?;
    }
    laps.lap(stats::Phase::WriteBack);
    if let Some(step) = &out.laps {
        laps.merge(step);
    }
    let pool = laps.phases[stats::Phase::Rapier as usize].split;
    let mut shared = lock(shared);
    let mut bodies = 0usize;
    #[cfg(feature = "dim3")]
    if let Some(s) = shared.sim3.as_deref() {
        bodies = lock(s).world.bodies.len();
    }
    #[cfg(feature = "dim2")]
    if bodies == 0
        && let Some(s) = shared.sim2.as_deref()
    {
        bodies = lock(s).world.bodies.len();
    }
    shared.steps += 1;
    shared.travel.clear();
    for (e, control) in &out.controls {
        match control {
            ControlOut::Character(_, delta) => {
                shared.travel.insert(e.to_bits(), (tick, *delta));
            }
            #[cfg(feature = "dim2")]
            ControlOut::Platformer(_) => {}
        }
    }
    shared.stats = PhysicsStats {
        tick,
        bodies: bodies as u32,
        threads,
        pool,
        ms: (stats::now_ms() - started).max(0.0),
        phases: laps.phases.to_vec(),
    };
    Ok(out.river_drag)
}

/// What is inside `sensor` as one step's pairs (its og.Contact events)
/// have it: every entity overlapping it, each once, in entity order. A pair
/// counts only on the side its `sensor` bits name, so a solid touching a
/// sensor's entity is not in it; empty for an entity that is no sensor.
pub fn sensor_contents(contacts: &[Contact], sensor: u64) -> Vec<u64> {
    let mut inside: Vec<u64> = contacts
        .iter()
        .filter_map(|c| match () {
            _ if c.a == sensor && c.sensor & 1 != 0 => Some(c.b),
            _ if c.b == sensor && c.sensor & 2 != 0 => Some(c.a),
            _ => None,
        })
        .collect();
    og_core::sort::sort(&mut inside);
    inside.dedup();
    inside
}

fn sensor_events(ctx: &SystemContext<'_>, c: &Contact, entered: bool) -> Result<()> {
    let mut pairs = Vec::with_capacity(2);
    if c.sensor & 1 != 0 {
        pairs.push((c.a, c.b));
    }
    if c.sensor & 2 != 0 {
        pairs.push((c.b, c.a));
    }
    for (sensor, other) in pairs {
        if entered {
            ctx.send(SensorEntered { sensor, other })?;
        } else {
            ctx.send(SensorExited { sensor, other })?;
        }
    }
    Ok(())
}
