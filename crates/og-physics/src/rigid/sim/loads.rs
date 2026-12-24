//! What pushes on bodies from outside rapier's solver, tick after tick:
//! water, wind, force fields, the weight of a character standing on one,
//! and what ropes, cloth, soft bodies and fluids answered with.
//!
//! An awake body takes them as forces. A sleeping one rests under them: it
//! keeps the load of its first tick asleep in rapier's own force and torque,
//! which rapier does not integrate while it sleeps and saves with it, and
//! wakes when what it is offered is no longer that. The kept load never
//! follows the offered one, so a change too small to see in one tick wakes
//! it once it has added up. A game's own forces and impulses do not come
//! through here: they always wake.
//!
//! What ropes and cloth answer comes at the end of a tick, for the next
//! step: it waits in the body's velocity, asleep or awake, and so is saved.

use super::sleep::{Link, dozing, wake_touching};
use super::*;

/// How much of a body's weight its load may change by while it sleeps: at
/// 9.81 m/s² what would accelerate it by 0.05 m/s², and a floating body's
/// waterline by 1/200 of the depth it floats at.
const SLACK: f32 = 0.005;

/// The gravity (m/s²) a body is weighed in where there is less.
const LEAST_GRAVITY: f32 = 2.0;

/// The loads of one tick.
#[derive(Default)]
pub(crate) struct Loads {
    /// The awake bodies given a force this substep, cleared after it.
    pub(super) forced: Vec<rp::RigidBodyHandle>,
    /// Whether a body slept as the tick began: else nothing below is used.
    dozed: bool,
    /// The bodies in their first tick asleep, by handle index, ascending:
    /// they keep the load they are offered.
    fresh: Vec<u32>,
    /// What the bodies that slept as the tick began are under all through
    /// it, whatever wakes them.
    steady: Vec<(rp::RigidBodyHandle, Vec3, Vec3)>,
    /// What cars stand on ([`super::sleep::stands`]).
    stands: Vec<Link>,
    /// Force and torque offered to each sleeping body this substep.
    offered: BTreeMap<u32, (Vec3, Vec3)>,
}

fn index(h: rp::RigidBodyHandle) -> u32 {
    h.into_raw_parts().0
}

fn clear(rb: &mut rp::RigidBody) {
    rb.reset_forces(false);
    rb.reset_torques(false);
}

/// Whether `force` and `torque` are no longer the load `rb` keeps, by its
/// own weight in `gravity`, and for the torque that at its radius of
/// gyration.
fn changed(rb: &rp::RigidBody, gravity: f32, force: Vec3, torque: Vec3) -> bool {
    let mass = rb.mass();
    let slack = SLACK * mass * (gravity * rb.gravity_scale().abs()).max(LEAST_GRAVITY);
    let lever = (principal_inertia(rb).max_element() / mass.max(f32::MIN_POSITIVE)).sqrt();
    let near = |a: Vec3, b: Vec3, slack: f32| (a - b).length() <= slack;
    !near(force, unv(rb.user_force()), slack)
        || !near(torque, unangvel(rb.user_torque()), slack * lever)
}

impl Loads {
    /// The loads of a tick at whose start some body slept, once everything
    /// but them has woken what it wakes. `fresh`: the bodies that fell
    /// asleep in the last tick.
    pub(super) fn of_sleepers(
        w: &mut rp::PhysicsWorld,
        dt: f32,
        mut fresh: Vec<u32>,
        stands: Vec<Link>,
    ) -> Loads {
        fresh.sort_unstable();
        let mut loads = Loads {
            dozed: true,
            fresh,
            stands,
            ..Loads::default()
        };
        // What the last tick's ropes and cloth answered a body still asleep.
        let answered: Vec<_> = w
            .bodies
            .iter()
            .filter(|(_, rb)| dozing(rb) && (rb.linvel(), rb.angvel()) != Default::default())
            .map(|(h, _)| h)
            .collect();
        for h in answered {
            let rb = &mut w.bodies[h];
            let force = unv(rb.linvel()) * (rb.mass() / dt);
            let inertia = rb.mass_properties().effective_angular_inertia();
            let torque = unangvel(inertia * rb.angvel()) / dt;
            rb.set_linvel(v(Vec3::ZERO), false);
            rb.set_angvel(angvel(Vec3::ZERO), false);
            loads.steady.push((h, force, torque));
        }
        loads
    }

    /// Puts `force`, and `torque` about its centre of mass, on body `h` for
    /// this substep.
    pub(crate) fn add(
        &mut self,
        bodies: &mut rp::RigidBodySet,
        h: rp::RigidBodyHandle,
        force: Vec3,
        torque: Vec3,
    ) {
        if dozing(&bodies[h]) {
            let load = self.offered.entry(index(h)).or_default();
            load.0 += force;
            load.1 += torque;
        } else if force != Vec3::ZERO || torque != Vec3::ZERO {
            let rb = &mut bodies[h];
            rb.add_force(v(force), true);
            rb.add_torque(angvel(torque), true);
            self.forced.push(h);
        }
    }

    /// Rests `force` at `point` on body `h` for the whole tick if it sleeps;
    /// false when it is awake.
    pub(crate) fn rest_on(
        &mut self,
        bodies: &rp::RigidBodySet,
        h: rp::RigidBodyHandle,
        force: Vec3,
        point: Vec3,
    ) -> bool {
        let rb = &bodies[h];
        let asleep = dozing(rb);
        if asleep {
            let torque = (point - unv(rb.center_of_mass())).cross(force);
            self.steady.push((h, force, torque));
        }
        asleep
    }

    /// Once the substep's loads are all in: a sleeping body whose load is no
    /// longer the one it keeps wakes, with all it touches, and takes it.
    pub(super) fn settle(&mut self, w: &mut rp::PhysicsWorld) {
        if !self.dozed {
            return;
        }
        for (h, force, torque) in self.steady.clone() {
            self.add(&mut w.bodies, h, force, torque);
        }
        let offered = std::mem::take(&mut self.offered);
        let fresh = std::mem::take(&mut self.fresh);
        let gravity = unv(w.gravity).length();
        let (mut keep, mut wake) = (Vec::new(), Vec::new());
        for (h, rb) in w.bodies.iter().filter(|(_, rb)| dozing(rb)) {
            let (force, torque) = offered.get(&index(h)).copied().unwrap_or_default();
            if fresh.binary_search(&index(h)).is_ok() {
                keep.push((h, force, torque));
            } else if changed(rb, gravity, force, torque) {
                wake.push(h);
            }
        }
        for (h, force, torque) in keep {
            if force != Vec3::ZERO || torque != Vec3::ZERO {
                let rb = &mut w.bodies[h];
                rb.add_force(v(force), false);
                rb.add_torque(angvel(torque), false);
            }
        }
        if wake.is_empty() {
            return;
        }
        let slept: Vec<_> = w
            .bodies
            .iter()
            .filter(|(_, rb)| dozing(rb))
            .map(|(h, _)| h)
            .collect();
        for h in wake {
            w.wake_up(h, true);
        }
        wake_touching(w, &self.stands);
        for h in slept {
            if dozing(&w.bodies[h]) {
                continue;
            }
            // What it kept is not what it is under now.
            clear(&mut w.bodies[h]);
            if let Some(&(force, torque)) = offered.get(&index(h)) {
                self.add(&mut w.bodies, h, force, torque);
            }
        }
    }

    /// Takes every force off the awake bodies: those of the substep that
    /// ran, and what a body something else woke had kept.
    pub(super) fn lift(&mut self, w: &mut rp::PhysicsWorld) {
        for h in self.forced.drain(..) {
            if let Some(rb) = w.bodies.get_mut(h) {
                clear(rb);
            }
        }
        if !self.dozed {
            return;
        }
        let kept = |rb: &rp::RigidBody| {
            (rb.user_force(), rb.user_torque()) != Default::default() && !dozing(rb)
        };
        let woken: Vec<_> = w
            .bodies
            .iter()
            .filter(|(_, rb)| kept(rb))
            .map(|(h, _)| h)
            .collect();
        for h in woken {
            clear(&mut w.bodies[h]);
        }
    }
}
