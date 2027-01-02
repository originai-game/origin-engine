//! The fall of a thin blade, a leaf, through the air
//! ([`ParticleEmitter::blade`]): it slips along its own plane far easier than
//! it sinks through it, the air it carries turns it broadside to its way and
//! its turning lifts it. A light one so sways from side to side as it comes
//! down and a heavy one tumbles over and over. Each keeps to an upright plane
//! of its own, in which the whole state is how far the blade has turned and
//! how fast it turns: a particle's rotation and angular velocity. That plane
//! turns about as the blade descends, so one that lies keeps its heading.
//! `blade_fall` in particles_sim.wgsl is the same, line for line.
//!
//! The falling plate of Andersen, Pesavento and Wang ("Unsteady aerodynamics
//! of fluttering and tumbling plates", J. Fluid Mech. 541, 2005), by the
//! implicit steps of symplect3d's `leaf.rs` taken in one plane. MIT License,
//! Copyright (c) 2026 tuzumi minami: the full notice is in
//! third_party/symplect3d/LICENSE.

use super::ParticleState;
use glam::Vec3;
use og_core::math::sin_cos;

/// The air's density (kg/m³), and the lightest and heaviest blade's mass
/// (kg/m²): a dry leaf's to one still full of sap.
const AIR: f32 = 1.2;
const MASS: [f32; 2] = [0.1, 0.3];
/// The drag through the blade and along it, and the lift of its turning.
const THROUGH: f32 = 1.2;
const ALONG: f32 = 0.12;
const LIFT: f32 = 1.1;
/// A disc's rim speed as its drag's torque weighs it, and the share of its way
/// that damps its turning.
const RIM: f32 = 0.679;
const WAKE: f32 = 0.1;
/// The longest step that still sways (s), and the most to a tick.
const STEP: f32 = 0.0028;
const STEPS: f32 = 12.0;
/// How far its plane turns to a metre down (radians).
const WINDS: f32 = 0.35;
/// The shortest and longest it lies before it is gone (s).
pub const LIES: [f32; 2] = [4.0, 8.0];
/// How far off the ground the middle of one that lies is, a share of its size:
/// it is bent, and rests on its ends or its edges.
const RISES: f32 = 0.1;
/// How fast one that has come off what it lay on starts to turn again.
const STIRS: f32 = 0.5;

/// The level way the blade of random value `random` keeps to, `up` metres
/// over its emitter.
fn heading(random: f32, up: f32) -> Vec3 {
    let (s, c) = sin_cos(std::f32::consts::TAU * (random * 43.758).fract() + WINDS * up);
    Vec3::new(c, 0.0, s)
}

/// One tick of a blade `chord` across and `weight` of a leaf's weight for its
/// face at `vel` in air moving at `air`, which
/// gravity pulls down at `g`: how far it comes. One that lies (it does not
/// turn) only leans on the ground, from as high as it stands on a slope.
pub(super) fn fall(
    (chord, weight): (f32, f32),
    p: &mut ParticleState,
    up: f32,
    (vel, air): (Vec3, Vec3),
    g: f32,
    dt: f32,
) -> (Vec3, Vec3) {
    let [size, mut turn, mut spin, random] = p.misc;
    if spin == 0.0 {
        let rests = Vec3::new(0.0, -1.0, 0.0);
        return (rests * (dt + 2.0 * RISES * size), rests);
    }
    let b = 0.5 * chord;
    let per = AIR / (weight * (MASS[0] + (MASS[1] - MASS[0]) * (random * 91.17).fract()));
    // A disc's added mass and moment about its diameter, to its own mass.
    let added = 0.848_83 * b * per;
    let mass = 1.0 + added;
    let own = 0.25 * b * b;
    let inertia = own + 0.113_18 * b * b * b * per;
    let n = (dt / STEP).ceil().clamp(1.0, STEPS);
    let h = dt / n;
    let (through, along) = (0.5 * THROUGH * per * h, 0.5 * ALONG * per * h);
    let lift = 0.5 * LIFT * per * b * h;
    let ahead = heading(random, up);
    let side = Vec3::new(-ahead.z, 0.0, ahead.x);
    let v = vel - air;
    let (mut x, mut y, mut z) = (v.dot(ahead), v.y, v.dot(side));
    let mut way = Vec3::ZERO;
    for _ in 0..n as u32 {
        let (s, c) = sin_cos(turn);
        y -= g * h;
        let (slips, sinks) = (x * c + y * s, y * c - x * s + g * h * c * (added / mass));
        let k = lift * spin;
        let (r, q) = (mass * sinks + k * slips, slips - k * sinks);
        let d = 1.0 / (mass + k * k);
        let (sinks, slips) = ((r + k * q) * d, (mass * q - k * r) * d);
        let torque = inertia * spin - h * added * sinks * slips;
        let speed = (slips * slips + sinks * sinks + z * z).sqrt();
        let slows = 1.0 / (1.0 + along * speed);
        let slips = slips * slows;
        z *= slows;
        let sinks = mass * sinks / (mass + through * speed);
        spin = torque / (inertia + through * own * (WAKE * speed + RIM * b * spin.abs()));
        // Its momentum, the air's it carries with it, keeps its direction.
        let (ds, dc) = sin_cos(h * spin);
        let (along_it, across) = (
            slips * dc + mass * sinks * ds,
            mass * sinks * dc - slips * ds,
        );
        turn += h * spin;
        let (s, c) = sin_cos(turn);
        let across = across / mass;
        (x, y) = (along_it * c - across * s, along_it * s + across * c);
        way += (ahead * x + Vec3::Y * y + side * z + air) * h;
    }
    (p.misc[1], p.misc[2]) = (turn, spin);
    (way, ahead * x + Vec3::Y * y + side * z + air)
}

/// What a tick's end leaves of a blade's turning: one that met ground it can
/// lie on, `normal` its normal, settles on it and has its time to lie left.
pub(super) fn land(p: &mut ParticleState, up: f32, normal: Option<Vec3>) {
    let [size, turn, spin, random] = p.misc;
    let Some(n) = normal.filter(|n| n.y > 0.5) else {
        if spin == 0.0 {
            p.misc[2] = STIRS;
        }
        return;
    };
    let lies = -(n.dot(heading(random, up)) / n.y).atan();
    let half = std::f32::consts::PI;
    let flat = lies + half * ((turn - lies) / half).round();
    (p.misc[1], p.misc[2]) = (turn + 0.3 * (flat - turn), 0.0);
    for (at, n) in p.pos_age.iter_mut().zip(n.to_array()) {
        *at += RISES * size * n;
    }
    let left = LIES[0] + (LIES[1] - LIES[0]) * (random * 17.31).fract();
    if spin != 0.0 {
        p.vel_life[3] = p.vel_life[3].min(p.pos_age[3] + left);
    }
}
