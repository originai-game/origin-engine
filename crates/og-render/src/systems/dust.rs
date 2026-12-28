//! What wheels raise off dry loose ground ([`Raised`]): dust, or the powder of
//! snow. Each wheel's emitters go along with it: what its tread tears up, thick
//! and quick behind the tyre, and the trail that leaves, which the vehicle's
//! air drags along low over the ground, rolls up and lets go, and which the
//! wind then thins out. Dust is puffs that face the eye, wider than high, so
//! each is torn by its turbulence and lit as a piece of one cloud, in the shade
//! of the others before it. Powder is heavier: thin mist drawn into threads the
//! way it flies, and in it the grains themselves, each a glint.

use crate::particles::InternalSystem;
use crate::water::surface_height;
use crate::{
    ColorCurve, Curve, EmitterShape, FxLook, ParticleAlign, ParticleEmitter, ParticleNoise, Raised,
    RenderScene, SimulationSpace,
};
use glam::{Mat4, Quat, Vec3, Vec3Swizzles};
use og_core::hash::splitmix64;

const ID_TAG: u64 = 0xd057 << 48;
/// The most wheels at once, and how far from the eye any raise it (m).
const MOST: usize = 32;
const FAR: f32 = 220.0;
/// How fast a tread goes over the ground when it raises all it can, and where
/// it begins to (m/s).
const FULL: f32 = 17.0;
const BEGINS: f32 = 1.5;
/// The longest any hangs in the air (s).
const HANGS: f32 = 9.5;
/// Ground no higher than this over water is wet (m).
const SHORE: f32 = 0.4;
/// How long a tyre out of the water lays the dust (s).
const DRIPS: f32 = 2.0;
/// Snow in the air (linear): what is left of the sky's light in it is blue.
const SNOW: Vec3 = Vec3::new(0.8, 0.87, 1.0);

#[derive(Default)]
pub(crate) struct Dust {
    scene: u64,
    wheels: Vec<Wheel>,
}

struct Wheel {
    key: (u64, u32, bool),
    /// When it last raised any, and was last in the wet (s).
    at: f64,
    wet: f64,
    /// How much of what it raised still shows: spray beats it down.
    shows: f32,
    systems: Vec<InternalSystem>,
}

impl Dust {
    /// Adds the emitters of this frame's wheels to `out`.
    pub(crate) fn raise(&mut self, scene: &RenderScene, eye: Vec3, out: &mut Vec<InternalSystem>) {
        let now = crate::water::seconds(scene);
        if self.scene != scene.id() {
            *self = Dust {
                scene: scene.id(),
                wheels: Vec::new(),
            };
        }
        let weather = scene.atmosphere.surface_weather.unwrap_or_default();
        let dry = (1.0 - 2.2 * weather.wetness).clamp(0.0, 1.0);
        for r in &scene.world.raised {
            let key = (r.entity, r.wheel, r.powder);
            let known = self.wheels.iter().position(|w| w.key == key);
            if known.is_none()
                && (self.wheels.len() >= MOST || r.at.distance_squared(eye) > FAR * FAR)
            {
                continue;
            }
            let colour = if r.powder { SNOW } else { weather.dust_color };
            let share = share(r) * if r.powder { 1.0 } else { dry };
            let at = Mat4::from_rotation_translation(leaves(r), r.at + Vec3::Y * 0.12);
            let emitters = if r.powder {
                vec![shreds(share), veil(share), grains(share)]
            } else {
                vec![torn(colour, share), trail(colour, share)]
            };
            let i = known.unwrap_or_else(|| {
                if share > 0.0 {
                    self.wheels
                        .push(Wheel::new(key, at, scene.frame.tick, emitters.len()));
                }
                self.wheels.len().wrapping_sub(1)
            });
            let Some(w) = self.wheels.get_mut(i).filter(|w| w.key == key) else {
                continue;
            };
            if !r.powder && in_wet(scene, r.at, now) {
                w.wet = now;
            }
            for (s, emitter) in w.systems.iter_mut().zip(emitters) {
                (s.emitter, s.transform) = (emitter, at);
            }
            w.at = now;
        }
        self.wheels.retain_mut(|w| {
            let since = now - w.at;
            let wet = (now - w.wet) as f32;
            let lies = if wet < DRIPS { 0.0 } else { 1.0 };
            let step = scene.frame.frame_dt_s.max(0.0);
            w.shows += (lies - w.shows).clamp(-step, 2.0 * step);
            for s in &mut w.systems {
                if since != 0.0 || lies == 0.0 {
                    s.emitter.emission = 0.0;
                }
                s.emitter.color[3] *= w.shows;
            }
            (0.0..f64::from(HANGS)).contains(&since)
        });
        out.extend(self.wheels.iter().flat_map(|w| w.systems.iter().cloned()));
    }
}

impl Wheel {
    fn new(key: (u64, u32, bool), at: Mat4, tick: u64, emitters: usize) -> Wheel {
        let seed = splitmix64(key.0 ^ (u64::from(key.1) << 40 | u64::from(key.2) << 56));
        let system = |k: u64| InternalSystem {
            id: ID_TAG | (splitmix64(seed ^ k) & 0x0000_ffff_ffff_ffff),
            seed: seed ^ k,
            transform: at,
            emitter: ParticleEmitter::default(),
            // It has raised nothing before the tick it first does in.
            start: tick,
            points: None,
        };
        Wheel {
            key,
            at: 0.0,
            wet: f64::NEG_INFINITY,
            shows: 1.0,
            systems: (1..=emitters as u64).map(system).collect(),
        }
    }
}

/// How much of all it can a wheel raises: by how fast its tread goes over the
/// ground, whether it rolls or slides.
fn share(r: &Raised) -> f32 {
    let pace = r.goes.length() + r.slides.length();
    r.dust * ((pace - BEGINS) / (FULL - BEGINS)).clamp(0.0, 1.0)
}

/// Which way it leaves the ground, from +y: up, and back off the tread, which
/// throws it the way it slides.
fn leaves(r: &Raised) -> Quat {
    let back = (r.slides.with_y(0.0) - 0.4 * r.goes.with_y(0.0)).clamp_length_max(1.2);
    Quat::from_rotation_arc(Vec3::Y, (Vec3::Y + back).normalize())
}

/// Whether the ground at `at` stands in water or is its shore.
fn in_wet(scene: &RenderScene, at: Vec3, now: f64) -> bool {
    (scene.world.water.iter())
        .filter_map(|b| surface_height(b, at.xz(), now, scene.frame.origin))
        .any(|level| level > at.y - SHORE && level < at.y + 3.0)
}

/// The dust the tread tears up.
fn torn(colour: Vec3, share: f32) -> ParticleEmitter {
    ParticleEmitter {
        max_particles: 1500,
        rate: 30.0,
        rate_over_distance: 26.0,
        shape: EmitterShape::Sphere {
            radius: 0.14,
            surface: false,
        },
        spread_degrees: 34.0,
        speed: [0.8, 6.0],
        inherit_velocity: 0.22,
        lifetime: [0.4, 1.3],
        size: [0.22, 0.7],
        size_over_life: Curve::new(&[(0.0, 0.6), (0.2, 1.7), (1.0, 4.2)]),
        height_over_life: Some(Curve::new(&[(0.0, 0.6), (0.2, 1.4), (1.0, 3.0)])),
        gravity: Vec3::Y * -0.8,
        drag: 2.2,
        noise: ParticleNoise {
            strength: 3.0,
            frequency: 0.9,
            scroll: 0.6,
        },
        color: colour.extend(0.44).to_array(),
        color_over_life: fades(0.04, 0.55),
        ..puffs(share)
    }
}

/// The trail that leaves behind.
fn trail(colour: Vec3, share: f32) -> ParticleEmitter {
    ParticleEmitter {
        max_particles: 2400,
        rate: 8.0,
        rate_over_distance: 10.0,
        shape: EmitterShape::Sphere {
            radius: 0.35,
            surface: false,
        },
        spread_degrees: 60.0,
        speed: [0.3, 2.6],
        inherit_velocity: 0.34,
        lifetime: [3.5, HANGS],
        size: [0.55, 1.2],
        size_over_life: Curve::new(&[(0.0, 0.5), (0.1, 1.5), (0.35, 3.2), (1.0, 6.4)]),
        height_over_life: Some(Curve::new(&[
            (0.0, 0.4),
            (0.1, 1.0),
            (0.35, 1.7),
            (1.0, 2.9),
        ])),
        gravity: Vec3::Y * -0.06,
        drag: 1.4,
        noise: ParticleNoise {
            strength: 1.4,
            frequency: 0.4,
            scroll: 0.35,
        },
        color: colour.extend(0.42).to_array(),
        color_over_life: fades(0.08, 0.56),
        ..puffs(share)
    }
}

/// The powder the tread throws: many small shreds, quick and heavy, longer
/// than wide the way they fly.
fn shreds(share: f32) -> ParticleEmitter {
    ParticleEmitter {
        max_particles: 4200,
        rate: 16.0,
        rate_over_distance: 72.0,
        shape: EmitterShape::Sphere {
            radius: 0.14,
            surface: false,
        },
        spread_degrees: 28.0,
        speed: [1.5, 7.5],
        inherit_velocity: 0.16,
        lifetime: [0.35, 1.2],
        size: [0.12, 0.36],
        size_over_life: Curve::new(&[(0.0, 0.5), (0.2, 1.3), (1.0, 3.2)]),
        height_over_life: Some(Curve::new(&[(0.0, 0.6), (0.2, 1.7), (1.0, 4.0)])),
        gravity: Vec3::Y * -4.2,
        drag: 1.9,
        noise: ParticleNoise {
            strength: 3.2,
            frequency: 1.6,
            scroll: 0.6,
        },
        color: SNOW.extend(0.24).to_array(),
        color_over_life: fades(0.05, 0.38),
        align: ParticleAlign::Velocity { stretch: 0.035 },
        ..powder(share)
    }
}

/// The mist that leaves: a thin veil dragged along low over the snow.
fn veil(share: f32) -> ParticleEmitter {
    ParticleEmitter {
        max_particles: 2000,
        rate: 7.0,
        rate_over_distance: 14.0,
        shape: EmitterShape::Sphere {
            radius: 0.3,
            surface: false,
        },
        spread_degrees: 75.0,
        speed: [0.3, 2.2],
        inherit_velocity: 0.42,
        lifetime: [0.9, 2.8],
        size: [0.4, 0.9],
        size_over_life: Curve::new(&[(0.0, 0.5), (0.2, 1.4), (1.0, 3.0)]),
        height_over_life: Some(Curve::new(&[(0.0, 0.7), (0.2, 2.2), (1.0, 5.0)])),
        gravity: Vec3::Y * -0.7,
        drag: 0.9,
        noise: ParticleNoise {
            strength: 1.2,
            frequency: 0.5,
            scroll: 0.35,
        },
        color: SNOW.extend(0.13).to_array(),
        color_over_life: fades(0.1, 0.5),
        align: ParticleAlign::Velocity { stretch: 0.08 },
        ..powder(share)
    }
}

/// The grains too heavy to hang in it.
fn grains(share: f32) -> ParticleEmitter {
    ParticleEmitter {
        max_particles: 9000,
        rate: 30.0,
        rate_over_distance: 220.0,
        shape: EmitterShape::Sphere {
            radius: 0.16,
            surface: false,
        },
        spread_degrees: 36.0,
        speed: [1.5, 9.0],
        inherit_velocity: 0.16,
        lifetime: [0.3, 1.3],
        size: [0.014, 0.04],
        gravity: Vec3::Y * -7.0,
        drag: 1.1,
        noise: ParticleNoise {
            strength: 2.4,
            frequency: 1.6,
            scroll: 0.6,
        },
        color: Vec3::ONE.extend(1.0).to_array(),
        color_over_life: fades(0.02, 0.8),
        align: ParticleAlign::Velocity { stretch: 0.008 },
        look: Some(FxLook::Medium {
            phase: 0.15,
            thick: 1.0,
            torn: 0.0,
        }),
        ..powder(share)
    }
}

/// Shown whole from `rises` of its life, half gone at `half`.
fn fades(rises: f32, half: f32) -> ColorCurve {
    ColorCurve::new(&[
        (0.0, [1.0, 1.0, 1.0, 0.0]),
        (rises, [1.0; 4]),
        (half, [1.0, 1.0, 1.0, 0.5]),
        (0.5 + 0.5 * half, [1.0, 1.0, 1.0, 0.16]),
        (1.0, [1.0, 1.0, 1.0, 0.0]),
    ])
}

fn puffs(share: f32) -> ParticleEmitter {
    ParticleEmitter {
        emission: share,
        look: Some(FxLook::Medium {
            phase: 0.35,
            thick: 0.5,
            torn: 0.0,
        }),
        space: SimulationSpace::World,
        wind: 0.7,
        rotation_degrees: [-16.0, 16.0],
        angular_velocity_degrees: [-9.0, 9.0],
        soft_distance: 0.35,
        ..ParticleEmitter::default()
    }
}

/// Light goes on and on between grains of snow, so a cloud of it is white.
fn powder(share: f32) -> ParticleEmitter {
    ParticleEmitter {
        look: Some(FxLook::Medium {
            phase: 0.15,
            thick: 1.0,
            torn: 0.4,
        }),
        ..puffs(share)
    }
}
