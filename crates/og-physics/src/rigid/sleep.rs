//! Sleep (og.Physics.sleepTicks): a dynamic body slower than
//! og.Physics.sleepSpeed before and after each of `sleepTicks` steps in a
//! row (but for the speed ropes and cloth answered it with, [`Calm`])
//! sleeps, but only with every dynamic body it touches (contacts and
//! joints, transitively): a group sleeps whole or not at all. Speed alone
//! counts, not the rest rule's support (a body wedged in a pile deeper
//! than its 2 mm, barely moving, would keep the pile awake for ever). Rapier then leaves it out of the solver
//! (`RigidBody::sleep`, its own sleeping off with `can_sleep(false)`).
//!
//! Rapier leaves a sleeping body out of contact solving too: an awake body
//! already resting on one would sink through it, and rapier wakes a
//! sleeping body only when a contact with it starts. So the invariant here
//! is that no sleeping body touches an awake one when the solver runs:
//! before each step, and again after it (rapier may have woken some), every
//! sleeping body joined by a contact pair (touching or within rapier's
//! prediction distance) or a joint to an awake dynamic body or a moving
//! kinematic one is woken, to a fixpoint. Groups sleeping
//! whole keep that from undoing itself.
//!
//! Only dynamic bodies are ever put to sleep or woken here. Rapier puts
//! still kinematic and fixed bodies to sleep by itself, as it did before
//! (its activation is in the og.physics block): that is left alone,
//! so with sleep off a world steps byte for byte as it did
//! (`tests/unchanged.rs`, resting bodies).
//!
//! Nothing reads a clock or depends on an iteration order: the rest
//! counters are by entity, in the block's extension section; whether a body
//! sleeps is rapier's own flag, saved with its world; the wake closure and
//! the groups are fixpoints of the contact graph, whatever order they are
//! walked in; bodies are put to sleep in body order and the events are sent
//! in entity order.

use super::*;
use crate::SleepOut;

/// The entities whose bodies sleep, ascending (the tracked bodies are kept
/// in entity order).
pub(super) fn asleep(sim: &Sim) -> Vec<u64> {
    let w = &sim.world;
    sim.bodies
        .iter()
        .filter(|(_, t)| {
            w.bodies
                .get(t.handle)
                .is_some_and(|rb| rb.is_dynamic() && rb.is_sleeping())
        })
        .map(|(k, _)| *k)
        .collect()
}

/// A dynamic body that sleeps: the only kind this module puts to sleep and
/// wakes.
pub(super) fn dozing(rb: &rp::RigidBody) -> bool {
    rb.is_dynamic() && rb.is_sleeping()
}

/// Whether any body sleeps.
pub(super) fn any(w: &rp::PhysicsWorld) -> bool {
    w.bodies.iter().any(|(_, rb)| dozing(rb))
}

/// How calm a step left a body, by og.Physics.sleepSpeed.
#[derive(Clone, Copy, PartialEq)]
pub(super) enum Calm {
    /// Faster after the step, or made faster by game code before it.
    No,
    /// Slower before the step and after it.
    Yes,
    /// Slower after the step, and faster before it by what the last tick
    /// itself left: its own speed, or what ropes and cloth answered, which
    /// no step had balanced yet and is not motion. A body that was already
    /// counting goes on; one that was not starts.
    Answered,
}

/// In the rest counters, a body that fell asleep in the last tick: it keeps
/// the load of the next one ([`Loads`]).
pub(super) const SLEPT: u32 = u32::MAX;

/// The rest counters' key for a dynamic body no entity has as its own: a
/// ragdoll's bone, a 2D vehicle's wheel.
fn aux_key(h: rp::RigidBodyHandle) -> u64 {
    (1u64 << 63) | u64::from(h.into_raw_parts().0)
}

/// A body that keeps what it touches awake: an awake dynamic body, or a
/// kinematic one moving this tick that the solver lets push. A character is
/// none: its colliders are out of the solver, and what it does to a body
/// comes as an impulse, which wakes, or as its weight ([`Loads`]).
fn active(w: &rp::PhysicsWorld, rb: &rp::RigidBody) -> bool {
    if rb.is_sleeping() {
        return false;
    }
    let pushes = |h: &rp::ColliderHandle| {
        let groups = w.colliders.get(*h).map(|c| c.solver_groups());
        groups.is_some_and(|g| g.memberships != rp::Group::empty())
    };
    rb.is_dynamic()
        || (rb.is_kinematic()
            && (rb.is_moving() || rb.next_position() != rb.position())
            && rb.colliders().iter().any(pushes))
}

pub(super) type Link = (rp::RigidBodyHandle, rp::RigidBodyHandle);

/// Each car's chassis with every body its wheels stand on.
pub(super) fn stands(
    vehicles: &IdMap<u64, VehicleState>,
    handles: &Handles<'_>,
    w: &rp::PhysicsWorld,
) -> Vec<Link> {
    let mut out = Vec::new();
    for (key, state) in vehicles.iter() {
        let Some(&chassis) = handles.get(key) else {
            continue;
        };
        let under = vehicle_grounds(state).filter_map(|c| w.colliders.get(c)?.parent());
        out.extend(under.map(|ground| (chassis, ground)));
    }
    out
}

/// Whether a wheel of `state` stands on a collider that is gone, off, or was
/// moved this tick, or a height field that was edited: `moved` holds every
/// static one sync looked at, as it was.
fn ground_gone(state: &VehicleState, w: &rp::PhysicsWorld, moved: &[Mover]) -> bool {
    vehicle_grounds(state).any(|h| {
        w.colliders.get(h).is_none_or(|c| {
            !c.is_enabled()
                || moved.iter().any(|m| match m {
                    Mover::Rigid(moved, was) => *moved == h && was != c.position(),
                    Mover::Field(entity, _) => *entity == entity_of(c).to_bits(),
                })
        })
    })
}

/// The bodies of every solid pair in the contact graph and of every joint.
/// Touching or not: rapier wakes every contact-graph partner of a collider
/// whose pose changed (the rest rule resets poses), so a body near enough
/// to have a pair belongs to the group and to the wake.
/// `stands`: each car with what its wheels stand on ([`stands`]).
fn links(w: &rp::PhysicsWorld, stands: &[Link]) -> Vec<Link> {
    let mut out = stands.to_vec();
    for e in w.narrow_phase.contact_graph().raw_graph().raw_edges() {
        let pair = &e.weight;
        let parent = |c| w.colliders.get(c).and_then(|c: &rp::Collider| c.parent());
        if let (Some(a), Some(b)) = (parent(pair.collider1), parent(pair.collider2)) {
            out.push((a, b));
        }
    }
    for (_, j) in w.impulse_joints.iter() {
        out.push((j.body1(), j.body2()));
    }
    out
}

/// Wakes every sleeping body transitively linked (by contacts or joints) to
/// an active body, in O(V + E + J) via BFS.
pub(super) fn wake_touching(w: &mut rp::PhysicsWorld, stands: &[Link]) {
    if !w.bodies.iter().any(|(_, rb)| dozing(rb)) {
        return;
    }
    let index = |h: rp::RigidBodyHandle| h.into_raw_parts().0 as usize;
    let n = w
        .bodies
        .iter()
        .map(|(h, _)| index(h) + 1)
        .max()
        .unwrap_or(0);
    if n == 0 {
        return;
    }
    let edges = links(w, stands);
    if edges.is_empty() {
        return;
    }
    // Flat CSR adjacency (2 Vecs instead of N heap Vecs).
    let mut offsets = vec![0usize; n + 1];
    for &(a, b) in &edges {
        let (ia, ib) = (index(a), index(b));
        if ia < n && ib < n {
            offsets[ia + 1] += 1;
            offsets[ib + 1] += 1;
        }
    }
    for i in 0..n {
        offsets[i + 1] += offsets[i];
    }
    let mut cursor = offsets[..n].to_vec();
    let mut neighbors = vec![rp::RigidBodyHandle::invalid(); offsets[n]];
    for &(a, b) in &edges {
        let (ia, ib) = (index(a), index(b));
        if ia < n && ib < n {
            neighbors[cursor[ia]] = b;
            cursor[ia] += 1;
            neighbors[cursor[ib]] = a;
            cursor[ib] += 1;
        }
    }
    let mut queued = vec![false; n];
    let mut queue = std::collections::VecDeque::new();
    for (h, rb) in w.bodies.iter() {
        if active(w, rb) {
            let i = index(h);
            queued[i] = true;
            queue.push_back(h);
        }
    }
    let mut to_wake = Vec::new();
    while let Some(u) = queue.pop_front() {
        let iu = index(u);
        for &v in &neighbors[offsets[iu]..offsets[iu + 1]] {
            let iv = index(v);
            if queued[iv] {
                continue;
            }
            if w.bodies.get(v).is_some_and(dozing) {
                queued[iv] = true;
                to_wake.push(v);
                queue.push_back(v);
            }
        }
    }
    for h in to_wake {
        w.wake_up(h, true);
    }
}

/// Before the step of a tick at whose start a body slept, after everything
/// game code and the passes did to the bodies: with sleep off every sleeping
/// dynamic body wakes (one slept while it was on); a body whose game code
/// wrote `sleeping` false or `canSleep` false, or that it pushes, wakes, and
/// so does a car it drives, handles otherwise than before or takes the ground
/// from; then whatever touches an awake body. The tick's [`Loads`].
pub(super) fn before_step(
    settings: &Physics,
    dt: f32,
    scene: &Scene,
    sim: &mut Sim,
    handles: &Handles<'_>,
    pushes: &[crate::Push],
    moved: &[Mover],
) -> Loads {
    let Sim {
        world: w,
        ext,
        vehicles,
        ..
    } = sim;
    let stands = stands(vehicles, handles, w);
    let slept: BTreeSet<u64> = ext
        .still
        .iter()
        .filter(|(_, count)| **count == SLEPT)
        .map(|(key, _)| *key)
        .collect();
    ext.still.retain(|_, count| *count != SLEPT);
    if settings.sleep_ticks == 0 {
        let all: Vec<_> = w
            .bodies
            .iter()
            .filter(|(_, rb)| dozing(rb))
            .map(|(h, _)| h)
            .collect();
        for h in all {
            w.wake_up(h, true);
        }
    } else {
        for (b, &h) in scene.bodies.iter().zip(&handles.by_body) {
            if dozing(&w.bodies[h]) && (!b.body.sleeping || !b.body.can_sleep || !simulated(b)) {
                w.wake_up(h, true);
            }
        }
        for p in pushes.iter().filter(|p| p.vector != Vec3::ZERO) {
            if let Some(&h) = handles.get(&p.entity)
                && dozing(&w.bodies[h])
            {
                w.wake_up(h, true);
            }
        }
        for (e, car) in &scene.vehicles {
            let key = e.to_bits();
            let Some(&h) = handles.get(&key).filter(|h| dozing(&w.bodies[**h])) else {
                continue;
            };
            let ran = ext.vehicles.get(&key).map(|x| x.controls);
            let state = vehicles.get(&key);
            if car.throttle != 0.0
                || ran != Some(controls(car))
                || state.is_none_or(|s| ground_gone(s, w, moved))
            {
                w.wake_up(h, true);
            }
        }
        wake_touching(w, &stands);
    }
    let mut fresh = Vec::new();
    if !slept.is_empty() {
        let own = scene.bodies.iter().map(|b| b.entity.to_bits());
        for (key, &h) in own.zip(&handles.by_body) {
            if slept.contains(&key) {
                fresh.push(h.into_raw_parts().0);
            }
        }
        for (h, _) in w
            .bodies
            .iter()
            .filter(|(h, _)| slept.contains(&aux_key(*h)))
        {
            fresh.push(h.into_raw_parts().0);
        }
    }
    Loads::of_sleepers(w, dt, fresh, stands)
}

/// After the step, before the rest rule touches rapier (`calm`, per scene
/// body): wakes what touches an awake body, counts each body's ticks at rest,
/// and returns, per scene body, whether it falls asleep now: its whole group (dynamic bodies
/// joined by contacts and joints) has rested `sleepTicks` or sleeps
/// already, and none of it touches a moving kinematic body.
///
/// A body falling asleep keeps the pose the step left it at (moved by
/// less than restSpeed × dt): the rest rule's reset of its pose would be a
/// change rapier answers at the next step by waking it and everything it
/// touches.
#[allow(clippy::too_many_arguments)]
pub(super) fn decide(
    settings: &Physics,
    scene: &Scene,
    w: &mut rp::PhysicsWorld,
    counts: &mut IdMap<u64, u32>,
    vehicles: &IdMap<u64, VehicleState>,
    handles: &Handles<'_>,
    calm: &[Calm],
) -> Vec<bool> {
    let ticks = settings.sleep_ticks;
    let mut ready = vec![false; scene.bodies.len()];
    if ticks == 0 {
        counts.clear();
        return ready;
    }
    let stands = stands(vehicles, handles, w);
    if any(w) {
        wake_touching(w, &stands);
    }

    let index = |h: rp::RigidBodyHandle| h.into_raw_parts().0 as usize;
    let n = w
        .bodies
        .iter()
        .map(|(h, _)| index(h) + 1)
        .max()
        .unwrap_or(0);
    let mut is_scene = vec![false; n];
    for &h in &handles.by_body {
        let i = index(h);
        if i < n {
            is_scene[i] = true;
        }
    }

    // The ticks each awake body has rested, by entity (or tagged handle index
    // for auxiliary dynamic bodies such as ragdoll bones and 2D vehicle wheels).
    let mut next: Vec<(u64, u32)> = Vec::new();
    for (k, (b, &h)) in scene.bodies.iter().zip(&handles.by_body).enumerate() {
        let key = b.entity.to_bits();
        if simulated(b) && b.body.can_sleep && calm[k] != Calm::No && !dozing(&w.bodies[h]) {
            let count = match counts.get(&key) {
                Some(count) => count.min(&(SLEPT - 2)) + 1,
                None => u32::from(calm[k] == Calm::Yes),
            };
            ready[k] = count >= ticks;
            next.push((key, count));
        }
    }
    let sleep_speed = settings.sleep_speed;
    let mut aux_ready: Vec<(rp::RigidBodyHandle, u64)> = Vec::new();
    for (h, rb) in w.bodies.iter() {
        let i = index(h);
        if i >= n || is_scene[i] || !rb.is_dynamic() || dozing(rb) {
            continue;
        }
        let lin = unv(rb.linvel()).length();
        let ang = unangvel(rb.angvel()).length();
        if lin < sleep_speed && ang < sleep_speed {
            let key = aux_key(h);
            let count = counts.get(&key).copied().unwrap_or(0).min(SLEPT - 2) + 1;
            if count >= ticks {
                aux_ready.push((h, key));
            }
            next.push((key, count));
        }
    }
    next.sort_unstable_by_key(|e| e.0);
    *counts = next.into_iter().collect();
    if !ready.contains(&true) && aux_ready.is_empty() {
        return ready;
    }

    // The groups, by union-find over the links between dynamic bodies.
    let mut ok = vec![false; n];
    for (h, rb) in w.bodies.iter() {
        ok[index(h)] = dozing(rb);
    }
    for (k, &h) in handles.by_body.iter().enumerate() {
        ok[index(h)] |= ready[k];
    }
    for &(h, _) in &aux_ready {
        ok[index(h)] = true;
    }
    let mut root: Vec<usize> = (0..n).collect();
    fn find(root: &mut [usize], mut i: usize) -> usize {
        while root[i] != i {
            root[i] = root[root[i]];
            i = root[i];
        }
        i
    }
    let mut spoiled = Vec::new();
    for (a, b) in links(w, &stands) {
        let (Some(ra), Some(rb)) = (w.bodies.get(a), w.bodies.get(b)) else {
            continue;
        };
        match (ra.is_dynamic(), rb.is_dynamic()) {
            (true, true) => {
                let (x, y) = (find(&mut root, index(a)), find(&mut root, index(b)));
                root[x.max(y)] = x.min(y);
            }
            (true, false) if active(w, rb) => spoiled.push(index(a)),
            (false, true) if active(w, ra) => spoiled.push(index(b)),
            _ => {}
        }
    }
    let mut group_ok = vec![true; n];
    for (i, &ok) in ok.iter().enumerate() {
        let r = find(&mut root, i);
        group_ok[r] &= ok;
    }
    for i in spoiled {
        let r = find(&mut root, i);
        group_ok[r] = false;
    }
    for (k, (b, &h)) in scene.bodies.iter().zip(&handles.by_body).enumerate() {
        ready[k] &= group_ok[find(&mut root, index(h))];
        if ready[k] {
            counts.insert(b.entity.to_bits(), SLEPT);
        }
    }
    for (h, key) in aux_ready {
        if group_ok[find(&mut root, index(h))] {
            w.bodies[h].sleep();
            counts.insert(key, SLEPT);
        }
    }
    ready
}

/// What sleep changed this tick, against `before` (the entities asleep at
/// its start): the bodies that fell asleep and woke, in entity order, and
/// the og.RigidBody values whose `sleeping` is no longer what the body is.
pub(super) fn report(
    scene: &Scene,
    w: &rp::PhysicsWorld,
    handles: &Handles<'_>,
    before: &[u64],
) -> SleepOut {
    let mut out = SleepOut::default();
    for (b, &h) in scene.bodies.iter().zip(&handles.by_body) {
        let key = b.entity.to_bits();
        // Only a simulated body sleeps (rapier may call a still kinematic
        // one sleeping; a controller's made-up og.RigidBody is not there).
        let now = simulated(b) && dozing(&w.bodies[h]);
        let was = before.binary_search(&key).is_ok();
        if now && !was {
            out.slept.push(key);
        } else if was && !now {
            out.woke.push(key);
        }
        if b.body.sleeping != now {
            out.writes.push((
                b.entity,
                RigidBody {
                    sleeping: now,
                    ..b.body
                },
            ));
        }
    }
    out.slept.sort_unstable();
    out.woke.sort_unstable();
    out
}
