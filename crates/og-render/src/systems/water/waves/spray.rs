//! Sea spray. Sample the nearest sea at fixed instants of the water clock,
//! before the particle pass (no readback of the finer FFT waves). A burst
//! belongs to the point that broke, not to the eye or the next crest.

use super::{Ocean, WaveSystem, block};
use crate::particles::InternalSystem;
use crate::systems::water::{extent, prepare::nearest_sea};
use crate::{
    Burst, ColorCurve, Curve, EmitterShape, FxLook, ParticleAlign, ParticleEmitter, RenderScene,
    SeaForm, SimulationSpace, WaterBody, WaterForm,
};
use glam::{Mat4, Vec2, Vec3, Vec3Swizzles};
use og_core::hash::{pcg, unit24};
use og_core::math::{sin_cos, smoothstep};
use og_env::ocean::{GRAVITY, OCEAN_WAVES, Shoaling};
use std::f32::consts::{FRAC_PI_2, PI, TAU};
use std::sync::Arc;

// Eight surveys per second, each kept through its last particle's flight. A
// seek rebuilds only this window.
const HZ: u64 = 8;
const WINDOW: usize = 13;
/// The most bursts of a survey: under a wind that only tumbles crests over,
/// and in a gale, which tears them off.
const BURSTS: [f32; 2] = [3.0, 6.0];
/// The winds (m/s) spindrift sets in at and streams off every crest from
/// (Beaufort 5 and 8).
const SPINDRIFT: [f32; 2] = [8.0, 19.0];
/// The crests of a survey, the nearest, that trail a veil of the finest drops.
const VEILS: usize = 3;
/// The emission cycle (s), longer than the window.
const CYCLE: f64 = 2.0;
const ID_TAG: u64 = 0x5ea0 << 48;

#[derive(Default)]
pub(super) struct Spray {
    scene: Option<(u64, usize)>,
    slots: [Option<Survey>; WINDOW],
}

struct Survey {
    index: u64,
    origin: Vec3,
    bursts: Vec<InternalSystem>,
}

impl WaveSystem {
    pub(in crate::systems::water) fn spray(
        &mut self,
        scene: &RenderScene,
        eye: Vec3,
        share: f32,
        out: &mut Vec<InternalSystem>,
    ) {
        let bodies = &scene.world.water;
        let Some(i) = nearest_sea(bodies, eye).filter(|_| share > 0.0) else {
            self.spray = Spray::default();
            return;
        };
        let body = &bodies[i];
        let WaterForm::Sea(sea) = &body.form else {
            return;
        };
        let Some((ocean, _)) = self.ocean(&sea.state).filter(|_| sea.mist > 0.0) else {
            self.spray = Spray::default();
            return;
        };
        let key = (scene.id(), i);
        if self.spray.scene != Some(key) {
            self.spray = Spray {
                scene: Some(key),
                ..Default::default()
            };
        }
        let origin = scene.frame.origin;
        let now = (extent::seconds(scene) * HZ as f64).floor() as u64;
        for index in now.saturating_sub(WINDOW as u64 - 1)..=now {
            let slot = &mut self.spray.slots[index as usize % WINDOW];
            if slot.as_ref().is_none_or(|s| s.index != index) {
                let mut survey = Survey {
                    index,
                    origin,
                    bursts: Vec::new(),
                };
                survey.sample(body, sea, &ocean, eye, scene.frame.camera.target, share);
                *slot = Some(survey);
            }
            if let Some(s) = slot {
                let age = (now - index) as f32 / HZ as f32;
                let flying = s.bursts.iter().filter(|b| b.emitter.lifetime[1] > age);
                out.extend(flying.cloned().map(|mut b| {
                    b.transform.w_axis += (s.origin - origin).extend(0.0);
                    body.throws(b)
                }));
            }
        }
    }
}

// water_foam.wgsl foam_crest's instantaneous threshold and gain. As
// with the surface without history, use FOAM_NOW_SHARE: the only caps
// we see are those breaking now, with sigma from the waves we resolve.
fn whitecaps(ocean: &Ocean, speed: f32) -> (f32, f32) {
    let share = (3.84e-6 * speed.powf(3.41)).min(0.5);
    let sigma = block::gerstner_moments(ocean).1.sqrt() as f32;
    if share <= 1e-7 || sigma <= 1e-5 {
        return (0.0, 0.0);
    }
    let probit = |q: f32| {
        let t = (-2.0 * q.ln()).sqrt();
        (2.515517 + t * (0.802853 + t * 0.010328))
            / (1.0 + t * (1.432788 + t * (0.189269 + t * 0.001308)))
            - t
    };
    let z = probit(share);
    (
        (1.0 + sigma * z).min(0.95),
        (sigma * (z - probit(0.5 * share))).recip().clamp(1.0, 16.0),
    )
}

/// Displacement and horizontal Jacobian at a rest point, then the
/// breaking roller on the pitched face (water_waves.wgsl shore_surf).
fn crest(
    ocean: &Ocean,
    phases: &[f32; OCEAN_WAVES],
    p: Vec2,
    sh: &Shoaling,
    (under, gain): (f32, f32),
) -> (Vec3, f32) {
    let mut d = Vec3::ZERO;
    let mut j = Vec3::new(1.0, 1.0, 0.0);
    for ((w, &phase), &f) in ocean.waves.iter().zip(phases).zip(&sh.open) {
        let dir = w.direction;
        let (s, c) = sin_cos(w.k * dir.dot(p) + phase);
        let lean = w.lean * f;
        d += (dir * (lean * c)).extend(w.amplitude * f * s).xzy();
        j -= Vec3::new(dir.x * dir.x, dir.y * dir.y, dir.x * dir.y) * (w.k * lean * s);
    }
    let det = j.x * j.y - j.z * j.z;
    let cap = ((under - det) * gain)
        .min(2.0 * (1.0 - det))
        .clamp(0.0, 1.0);
    let (s, c) = sin_cos(sh.phase);
    let sweep = sh.inshore * (sh.lean * c + sh.skew * s);
    d += sweep.extend(sh.amplitude * s).xzy();
    let x = (sh.phase - FRAC_PI_2 + PI).rem_euclid(TAU) - PI;
    let surf = sh.breaking * smoothstep(-0.25, 0.05, x) * (1.0 - smoothstep(0.3, 0.8, x));
    (d, surf.max(cap * (1.0 - sh.breaking)))
}

impl Survey {
    fn sample(
        &mut self,
        body: &WaterBody,
        sea: &SeaForm,
        ocean: &Ocean,
        eye: Vec3,
        target: Vec3,
        share: f32,
    ) {
        let seconds = self.index as f64 / HZ as f64;
        let forward = (target - eye).xz().normalize_or_zero();
        let centre = eye.xz() + 30.0 * forward;
        let world = self.origin.xz().as_dvec2() + centre.as_dvec2();
        let anchor = (world / 3.0).floor() * 3.0;
        let base = centre + (anchor - world).as_vec2();
        let phases = ocean.phases(seconds, anchor);
        let wind = sea.state.wind;
        let threshold = whitecaps(ocean, wind.length());
        let torn = smoothstep(SPINDRIFT[0], SPINDRIFT[1], wind.length());
        let trains = sea
            .shore
            .as_ref()
            .map_or(0.0, |s| Ocean::train_phase(&s.trains, seconds));
        // No crest breaks where a hull lies in the water.
        let cuts = body
            .wakes
            .iter()
            .filter_map(|w| Some((w.place, &w.ticks.last()?.1)));
        let hulls: Vec<_> = cuts
            .flat_map(|(place, cuts)| cuts.iter().map(move |c| (place + c.centre, c)))
            .filter(|(_, c)| c.stir.is_none())
            .map(|(centre, c)| {
                move |at: Vec2| {
                    let off = at - centre;
                    let off = Vec2::new(off.dot(c.axis), off.dot(c.axis.perp()));
                    off.abs().cmplt(c.half + 0.6).all()
                }
            })
            .collect();
        let sample = |p: Vec2| {
            let rest = base + p;
            let sh = sea.shore.as_ref().map_or(Shoaling::OPEN, |s| {
                ocean.shoaling(
                    s.field.sample(rest - (s.origin - s.field.origin)),
                    &s.trains,
                    trains,
                )
            });
            let (d, strength) = crest(ocean, &phases, p, &sh, threshold);
            let at = rest + d.xz();
            if strength <= 0.0 || hulls.iter().any(|h| h(at)) {
                return None;
            }
            let level = extent::rest_height(body, at)?;
            let pos = at.extend(level + d.y).xzy();
            let heading = wind * (0.18 + 0.27 * torn) + sh.inshore * (sh.breaking * 1.5);
            let velocity = heading.extend(1.5 + 2.0 * strength.sqrt()).xzy();
            let across = wind.normalize_or_zero().lerp(sh.inshore, sh.breaking);
            Some((pos, velocity, strength, across.normalize_or(Vec2::X).perp()))
        };
        let mut sites = Vec::new();
        for i in 0..24 * 24 {
            let h = pcg(i ^ pcg(self.index as u32));
            let p = (Vec2::new((i % 24) as f32, (i / 24) as f32) - Vec2::splat(12.0)
                + Vec2::new(unit24(h), unit24(pcg(h))))
                * 3.0;
            let rest = base + p;
            let delta = rest - eye.xz();
            if delta.dot(forward) < 0.55 * delta.length() && forward != Vec2::ZERO {
                continue;
            }
            let Some((pos, velocity, strength, tangent)) = sample(p) else {
                continue;
            };
            let score = strength / (100.0 + pos.distance_squared(eye));
            sites.push((score, p, pos, velocity, strength, tangent));
        }
        sites.sort_unstable_by(|a, b| b.0.total_cmp(&a.0));
        let most = BURSTS[0] + (BURSTS[1] - BURSTS[0]) * torn;
        let sites = sites.into_iter().take(most.round() as usize);
        for (k, (_, p, pos, velocity, strength, tangent)) in sites.enumerate() {
            let count = (192.0 * strength * share * sea.mist).round() as u32;
            if count == 0 {
                continue;
            }
            let seed = self.index.wrapping_mul(16) | k as u64;
            // Walk both ways while the same roller is breaking. Points closes
            // its loop, so retrace the interior rather than chord the wave.
            let mut ridge = vec![(Vec3::ZERO, velocity.normalize())];
            for sign in [-1.0, 1.0] {
                let (mut q, mut along) = (p, tangent);
                for _ in 0..10 {
                    q += along * (0.35 * sign);
                    let Some((at, v, power, next)) = sample(q) else {
                        break;
                    };
                    if power < 0.1 * strength || next.dot(along) < 0.5 {
                        break;
                    }
                    ridge.push((at - pos, v.normalize()));
                    along = next;
                }
                if sign < 0.0 {
                    ridge.reverse();
                }
            }
            let radius = ridge.iter().map(|(p, _)| p.length()).fold(0.0, f32::max);
            let back = ridge.iter().skip(1).rev().skip(1);
            let points: Arc<[_]> = ridge
                .iter()
                .chain(back)
                .flat_map(|(p, v)| [p.extend(1.0).to_array(), v.extend(0.0).to_array()])
                .collect();
            let shape = EmitterShape::Points { radius };
            self.bursts.push(InternalSystem {
                start: 0,
                points: Some(points.clone()),
                id: ID_TAG | (seed & 0x0000_ffff_ffff_ffff),
                seed,
                transform: Mat4::from_translation(pos),
                emitter: ParticleEmitter {
                    shape,
                    spread_degrees: 24.0,
                    ..emitter((seconds % CYCLE) as f32, count, velocity.length(), torn)
                },
            });
            // Off a crest torn by the wind streams a veil of drops too fine to tell apart.
            let veil = (220.0 * torn * strength.sqrt() * share * sea.mist).round() as u32;
            if k < VEILS && veil > 0 {
                let seed = seed | 8;
                self.bursts.push(InternalSystem {
                    start: 0,
                    points: Some(points),
                    id: ID_TAG | (seed & 0x0000_ffff_ffff_ffff),
                    seed,
                    transform: Mat4::from_translation(pos),
                    emitter: ParticleEmitter {
                        shape,
                        spread_degrees: 16.0,
                        ..spindrift((seconds % CYCLE) as f32, veil, wind.length())
                    },
                });
            }
        }
    }
}

// Scene-time phase in a cycle longer than the whole survey window. The
// particle system can replay the burst even on a cold frame. `torn` (0..1):
// how much of it the wind tears off as fine drops it carries along.
fn emitter(time: f32, count: u32, speed: f32, torn: f32) -> ParticleEmitter {
    ParticleEmitter {
        max_particles: count,
        rate: 0.0,
        duration: CYCLE as f32,
        bursts: vec![Burst::once(time, count)],
        lifetime: [0.32 + 0.18 * torn, 0.68 + 0.87 * torn],
        speed: [speed * 0.35, speed * 1.55],
        // A drop stretches along its flight during the exposure. It breaks
        // into smaller drops as it flies, never inflates like a smoke puff.
        size: [0.004, 0.05 - 0.014 * torn],
        size_over_life: Curve::new(&[(0.0, 1.0), (1.0, 0.55)]),
        color: [1.0, 1.0, 1.0, 0.85],
        color_over_life: ColorCurve::new(&[
            (0.0, [1.0, 1.0, 1.0, 0.0]),
            (0.12, [1.0; 4]),
            (1.0, [1.0, 1.0, 1.0, 0.0]),
        ]),
        gravity: -Vec3::Y * (GRAVITY * (1.0 - 0.5 * torn)),
        drag: 1.2,
        wind: 0.45 + 0.4 * torn,
        look: Some(FxLook::Medium {
            phase: 0.55,
            thick: 0.8,
            torn: 0.0,
        }),
        space: SimulationSpace::World,
        align: ParticleAlign::Velocity {
            stretch: 1.0 / 48.0,
        },
        soft_distance: 0.05,
        ..ParticleEmitter::default()
    }
}

// The veil a wind of `wind` m/s tears off a crest at `time` of the cycle: `count`
// fine drops that stream along it in streaks and sink into the troughs. Each is a
// drop, not a puff of them: a cloud a metre wide is smoke.
pub(super) fn spindrift(time: f32, count: u32, wind: f32) -> ParticleEmitter {
    ParticleEmitter {
        shape: EmitterShape::Cone {
            angle_degrees: 16.0,
            radius: 1.1,
        },
        speed: [0.12 * wind, 0.55 * wind],
        size: [0.012, 0.075],
        size_over_life: Curve::new(&[(0.0, 0.7), (1.0, 1.8)]),
        color: [1.0, 1.0, 1.0, 0.32],
        look: Some(FxLook::MEDIUM),
        soft_distance: 0.2,
        gravity: -Vec3::Y * (0.2 * GRAVITY),
        wind: 0.9,
        align: ParticleAlign::Velocity { stretch: 0.03 },
        ..emitter(time, count, 0.0, 1.0)
    }
}
