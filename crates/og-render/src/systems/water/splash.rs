//! The water an og.WaterStir throws: bursts of drops off the surface where
//! the tick found some under it ([`StirPush::levels`]), kept through their
//! flight. Each follows from the tick, the stir and the place alone.

use super::prepare::WaterRenderer;
use crate::particles::InternalSystem;
use crate::{
    Burst, ColorCurve, Curve, EmitterShape, FxLook, ParticleAlign, ParticleEmitter, RenderScene,
    SimulationSpace,
};
use glam::{Mat4, Quat, Vec2, Vec3, Vec3Swizzles};
use og_core::hash::splitmix64;
use og_env::ocean::GRAVITY;
use og_env::stir::{PLACES, StirKind, StirPush};
use std::f32::consts::{PI, TAU};

const ID_TAG: u64 = 0x571c << 48;
/// Seconds between a stir's bursts, the places of each and the most in the air.
const EVERY: f32 = 0.1;
const SITES: usize = 4;
const MOST: usize = 48;
/// The emission cycle, longer than any drop flies (s).
const CYCLE: f64 = 4.0;

#[derive(Default)]
pub(super) struct Splashes {
    scene: u64,
    /// Each wake history's last tick seen, by its epoch.
    seen: Vec<(u64, u64)>,
    bursts: Vec<Thrown>,
}

struct Thrown {
    at: f64,
    origin: Vec3,
    system: InternalSystem,
}

impl WaterRenderer {
    pub(super) fn splash(&mut self, scene: &RenderScene, share: f32) {
        let now = super::extent::seconds(scene);
        let s = &mut self.splashes;
        if s.scene != scene.id() {
            *s = Splashes {
                scene: scene.id(),
                ..Default::default()
            };
        }
        let origin = scene.frame.origin;
        let mut seen = Vec::new();
        for body in scene.world.water.iter().filter(|b| b.disturbance > 0.0) {
            let Some(wakes) = body.wakes.as_deref() else {
                continue;
            };
            let Some(&(newest, _)) = wakes.ticks.last() else {
                continue;
            };
            if seen.iter().any(|(e, _)| *e == wakes.epoch) {
                continue;
            }
            seen.push((wakes.epoch, newest));
            let last = s.seen.iter().find(|(e, _)| *e == wakes.epoch).map(|p| p.1);
            let every = (EVERY / wakes.dt.max(1e-6)).round().max(1.0) as u64;
            let centre = wakes.place;
            let amount = share * body.foam.min(1.0);
            for (i, (tick, cuts)) in wakes.ticks.iter().enumerate() {
                if last.is_some_and(|l| *tick <= l) {
                    continue;
                }
                let before = i.checked_sub(1).map(|i| &wakes.ticks[i].1);
                for c in cuts {
                    let Some(push) = c.stir.as_ref() else {
                        continue;
                    };
                    let struck = before.is_some_and(|b| b.iter().all(|p| p.entity != c.entity));
                    if !struck && tick % every != 0 {
                        continue;
                    }
                    let seed = splitmix64(c.entity ^ tick.rotate_left(32));
                    let amount = amount * if struck { 2.0 } else { 1.0 };
                    let at = *tick as f64 / f64::from(scene.frame.tick_rate.max(1.0));
                    let foot = (centre + c.centre, c.half, c.axis);
                    s.bursts
                        .extend(throw(push, foot, amount, seed, at).map(|system| Thrown {
                            at,
                            origin,
                            system: body.throws(system),
                        }));
                }
            }
        }
        s.seen = seen;
        s.bursts.retain(|b| {
            let age = now - b.at;
            // A tick is drawn between it and the one before.
            age > -0.5 && age < f64::from(b.system.emitter.lifetime[1])
        });
        let over = s.bursts.len().saturating_sub(MOST);
        s.bursts.drain(..over);
        self.falls_frame.spray.extend(s.bursts.iter().map(|b| {
            let mut system = b.system.clone();
            system.transform.w_axis += (b.origin - origin).extend(0.0);
            system
        }));
    }
}

/// A burst at some of the wet places under `push`'s footprint (its centre,
/// half extents and axis, frame xz).
fn throw(
    push: &StirPush,
    (centre, half, axis): (Vec2, Vec2, Vec2),
    amount: f32,
    seed: u64,
    at: f64,
) -> impl Iterator<Item = InternalSystem> {
    let head = push
        .press
        .length()
        .max(push.blow * push.blow / (2.0 * GRAVITY));
    // A blow throws a column up all over it at once, coarse and dense, highest in
    // its middle, some four times what bears on the water throws off its places.
    let blow = push.blow > 0.0;
    let (sites, dense, coarse, most, up) = if blow {
        (PLACES, 6.0, 1.6, 22.0, 3.0)
    } else {
        (SITES, 1.0, 1.0, 10.0, 1.5)
    };
    // Water under a head springs up about as high as it.
    let speed = (up * (2.0 * GRAVITY * head).sqrt()).clamp(1.5, most);
    let area = match push.kind {
        StirKind::Disc => PI * half.x * half.x,
        StirKind::Ring => TAU * half.x * push.band.clamp(0.1, half.x.max(0.1)),
        StirKind::Strip => 4.0 * half.x * half.y,
    };
    let count = (60.0 * area.sqrt()).clamp(24.0, 480.0) * push.splash * amount * dense;
    let count = (count / sites as f32).round() as u32;
    let radius = (0.5 * (area / sites as f32).sqrt()).clamp(0.05, 2.0);
    let from = seed as usize % PLACES;
    let wet: Vec<(usize, f32)> = (0..PLACES)
        .map(|k| (from + 5 * k) % PLACES)
        .filter_map(|i| Some((i, push.levels[i]?)))
        .take(if count == 0 { 0 } else { sites })
        .collect();
    let push = *push;
    wet.into_iter().flat_map(move |(i, level)| {
        let off = push.place(i, half, axis);
        // Out from under the blow, and on the way it drives the water.
        let out = off.normalize_or_zero() * 0.35 + push.press.xz() / head.max(1e-3) * 0.7;
        let id = splitmix64(seed ^ i as u64);
        let far = off.length() / half.max_element().max(1e-3);
        let speed = if blow {
            speed * (1.0 - 0.6 * far.min(1.0))
        } else {
            speed
        };
        let drops = emitter((at % CYCLE) as f32, count, speed, radius, coarse);
        let fine = blow.then(|| veil(&drops, radius));
        let transform = Mat4::from_rotation_translation(
            Quat::from_rotation_arc(Vec3::Y, out.extend(1.0).xzy().normalize()),
            (centre + off).extend(level).xzy(),
        );
        let system = move |(k, emitter)| {
            let id = splitmix64(id ^ k);
            InternalSystem {
                start: 0,
                points: None,
                id: ID_TAG | (id & 0x0000_ffff_ffff_ffff),
                seed: id,
                transform,
                emitter,
            }
        };
        [Some((0, drops)), fine.map(|f| (1, f))]
            .into_iter()
            .flatten()
            .map(system)
    })
}

fn emitter(time: f32, count: u32, speed: f32, radius: f32, coarse: f32) -> ParticleEmitter {
    let flight = 2.0 * speed / GRAVITY;
    let size = (0.4 + 0.12 * speed) * coarse;
    ParticleEmitter {
        max_particles: count,
        rate: 0.0,
        duration: CYCLE as f32,
        bursts: vec![Burst::once(time, count)],
        shape: EmitterShape::Cone {
            angle_degrees: 22.0,
            radius,
        },
        lifetime: [0.35 * flight, flight],
        speed: [0.25 * speed, speed],
        size: [0.03 * size, 0.13 * size],
        size_over_life: Curve::new(&[(0.0, 0.6), (1.0, 2.0)]),
        color: [1.0, 1.0, 1.0, 0.45],
        color_over_life: ColorCurve::new(&[
            (0.0, [1.0, 1.0, 1.0, 0.0]),
            (0.06, [1.0; 4]),
            (0.6, [1.0, 1.0, 1.0, 0.7]),
            (1.0, [1.0, 1.0, 1.0, 0.0]),
        ]),
        gravity: -Vec3::Y * GRAVITY,
        drag: 0.4,
        wind: 0.3,
        look: Some(FxLook::MEDIUM),
        space: SimulationSpace::World,
        align: ParticleAlign::Velocity {
            stretch: 1.0 / 48.0,
        },
        soft_distance: 0.1,
        ..ParticleEmitter::default()
    }
}

/// The water of a column too fine to see its drops: puffs that rise in it, spread
/// and hang about it.
fn veil(drops: &ParticleEmitter, radius: f32) -> ParticleEmitter {
    let count = drops.max_particles.div_ceil(5);
    ParticleEmitter {
        max_particles: count,
        bursts: vec![Burst::once(drops.bursts[0].time, count)],
        lifetime: [0.6 * drops.lifetime[1], 1.3 * drops.lifetime[1]],
        speed: [0.1 * drops.speed[1], 0.8 * drops.speed[1]],
        size: [0.35 * radius.max(0.5), 0.9 * radius.max(0.5)],
        size_over_life: Curve::new(&[(0.0, 0.5), (1.0, 2.4)]),
        color: [1.0, 1.0, 1.0, 0.25],
        gravity: -Vec3::Y * (0.6 * GRAVITY),
        drag: 0.9,
        align: ParticleAlign::Camera,
        soft_distance: 0.5,
        ..drops.clone()
    }
}
