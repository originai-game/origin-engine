//! A fall's drops and spray as emitters of the engine's one particle
//! system ([`InternalSystem`]), made by the renderer from the river alone: their
//! places, amounts and seeds follow the fall's data, and the particle
//! system steps them on the tick's clock as any other, so they are the same
//! on every run.
//!
//! - The drops: the water the jet tears into past its break-up length
//!   ([`Jet::torn`]), and along its fraying edges above it, thrown on at
//!   the jet's speed and falling to the pool, as many as the discharge
//!   over the lip carries.
//! - The spray: drops thrown up and out of the impact at a fraction of the
//!   jet's speed, falling back in a few seconds and drifting with the air,
//!   as many to a metre of the jet's width as it shatters
//!   ([`Jet::shatter`]): a half-metre step's splash is drops, a plunge's is
//!   clouds (their sizes, growth and lives scale with the drop, full from
//!   4 m).
//!
//! Their counts are a share (`WaterQuality::spray` times the river's mist)
//! of the full ones; the mist itself is not particles (`mist.rs`).

use super::jet::{G, Jet};
use crate::particles::InternalSystem;
use crate::{
    CollisionTarget, ColorCurve, Curve, EmitterShape, FxLook, ParticleAlign, ParticleCollision,
    ParticleEmitter, ParticleNoise, SimulationSpace,
};
use glam::{Mat4, Vec3};

/// The ids the falls' systems take: this tag over the fall's hash, clear
/// of entity ids and of the weather's.
const ID_TAG: u64 = 0xfa11 << 48;

fn lit_white(alpha: f32) -> [f32; 4] {
    [0.92, 0.95, 0.98, alpha]
}

/// The fall's emitters at `share` of their full counts; none at a share
/// too small for a particle.
pub(super) fn sprays(jet: &Jet, share: f32) -> Vec<InternalSystem> {
    let mut out = Vec::new();
    if share <= 0.0 {
        return out;
    }
    let id = |kind: u64| ID_TAG | (jet.hash & 0x0000_ffff_ffff_fff0) | kind;
    if let Some(drops) = drops(jet, share) {
        out.push(InternalSystem {
            start: 0,
            points: None,
            id: id(1),
            seed: jet.hash ^ 1,
            transform: drops.1,
            emitter: drops.0,
        });
    }
    if let Some(spray) = spray(jet, share) {
        out.push(InternalSystem {
            start: 0,
            points: None,
            id: id(2),
            seed: jet.hash ^ 2,
            transform: Mat4::from_translation(jet.fall.foot),
            emitter: spray,
        });
    }
    out
}

/// The drops and the frame they leave from (the scene's frame): across the
/// jet where it tears (or, for a jet that lands whole, two thirds of the
/// way down), its +y along the jet.
fn drops(jet: &Jet, share: f32) -> Option<(ParticleEmitter, Mat4)> {
    let fall = &jet.fall;
    let drop = jet.drop().max(1e-3);
    let fallen = jet.break_up.min(0.66 * drop);
    let s = (fallen / drop).sqrt();
    let (at, forward) = jet.at(s);
    let speed = jet.speed(s * jet.time).max(0.3);
    let heading = jet.toward();
    let across = Vec3::Y
        .cross(forward)
        .try_normalize()
        .unwrap_or(heading.cross(Vec3::Y));
    let frame = Mat4::from_cols(
        across.extend(0.0),
        forward.extend(0.0),
        across.cross(forward).normalize_or(heading).extend(0.0),
        at.extend(1.0),
    );
    // The rest of the flight at about that speed, and what the drops gain.
    let flight = (1.0 - s) * jet.time * 1.15 + 0.1;
    // Many where the jet tears, few off the edges of one that lands whole.
    let tears = 0.25 + 0.75 * jet.torn(jet.drop(), 1.0);
    let rate =
        (fall.width * 160.0 * jet.q.sqrt().clamp(0.3, 3.0) * tears).clamp(60.0, 6000.0) * share;
    if rate < 1.0 {
        return None;
    }
    let emitter = ParticleEmitter {
        max_particles: (rate * flight * 1.2).ceil() as u32,
        shape: EmitterShape::Box {
            half_extents: Vec3::new(jet.half_width(fallen), 0.05, 0.25 * jet.brink),
        },
        rate,
        lifetime: [flight * 0.8, flight * 1.1],
        speed: [speed * 0.85, speed * 1.1],
        spread_degrees: 9.0,
        // Drops a few millimetres across, drawn as the streaks they make in
        // a film camera's exposure (as the rain's, 1/48 s).
        size: [0.006, 0.014],
        color: lit_white(0.55),
        color_over_life: ColorCurve::new(&[
            (0.0, [1.0, 1.0, 1.0, 0.0]),
            (0.1, [1.0, 1.0, 1.0, 1.0]),
            (0.85, [1.0, 1.0, 1.0, 1.0]),
            (1.0, [1.0, 1.0, 1.0, 0.0]),
        ]),
        gravity: Vec3::new(0.0, -G, 0.0),
        // Down its way each falls in the wake of others; across it they
        // meet the whole wind, a drop of 1.5 mm at some 1/s.
        drag: 0.05,
        wind: 1.0 / 0.05,
        look: Some(FxLook::MEDIUM),
        space: SimulationSpace::World,
        align: ParticleAlign::Velocity {
            stretch: 1.0 / 48.0,
        },
        // By what the camera sees: a river's falls lie all along it, and to
        // meet the colliders each would hold the rock about it, seen or not.
        collision: Some(ParticleCollision {
            against: CollisionTarget::Depth,
            die: true,
            ..ParticleCollision::default()
        }),
        ..ParticleEmitter::default()
    };
    Some((emitter, frame))
}

/// The spray out of the impact, emitted up from the pool's level.
fn spray(jet: &Jet, share: f32) -> Option<ParticleEmitter> {
    let shatter = jet.shatter();
    let strike = jet.impact();
    let scale = (jet.drop() / 4.0).clamp(0.12, 1.0);
    let life = 0.3 + 0.7 * scale;
    let rate = (jet.fall.width * 240.0 * shatter).clamp(30.0, 3000.0) * share;
    if rate < 1.0 {
        return None;
    }
    Some(ParticleEmitter {
        max_particles: (rate * 3.0 * life).ceil() as u32,
        shape: EmitterShape::Cone {
            angle_degrees: 55.0,
            radius: jet.landing(),
        },
        rate,
        lifetime: [1.2 * life, 2.8 * life],
        speed: [0.15 * strike, 0.35 * strike],
        // Each a puff of drops, not one: a plunge's splash skirt is dense.
        size: [0.2 * scale, 0.5 * scale],
        size_over_life: Curve::new(&[(0.0, 0.6), (1.0, 1.0 + 1.5 * scale)]),
        color: lit_white(0.3),
        color_over_life: ColorCurve::new(&[
            (0.0, [1.0, 1.0, 1.0, 0.0]),
            (0.12, [1.0, 1.0, 1.0, 1.0]),
            (1.0, [1.0, 1.0, 1.0, 0.0]),
        ]),
        gravity: Vec3::new(0.0, -0.5 * G, 0.0),
        drag: 1.2,
        wind: 1.0,
        noise: ParticleNoise {
            strength: 0.6,
            frequency: 0.4,
            scroll: 0.3,
        },
        rotation_degrees: [0.0, 360.0],
        look: Some(FxLook::MEDIUM),
        space: SimulationSpace::World,
        soft_distance: 0.5,
        ..ParticleEmitter::default()
    })
}
