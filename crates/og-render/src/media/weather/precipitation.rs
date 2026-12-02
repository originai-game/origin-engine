//! What falls or blows in a weather, as particles over the camera: drizzle,
//! rain, snow and blown dust, as dense, as large and as fast as the drawn
//! precipitation (or dust) makes them. Each kind keeps one emitter whose
//! capacity is set for the kind at its heaviest and never changes (a
//! changed capacity restarts a system): what the weather draws changes
//! the share of it born ([`ParticleEmitter::emission`]), the drops' size
//! and speed, so a weather that builds or clears keeps its particles in the
//! air.

use crate::{
    ColorCurve, Curve, EmitterShape, FxLook, ParticleAlign, ParticleEmitter, ParticleNoise,
    ParticleRender, SimulationSpace,
};
use glam::Vec3;
use og_env::weather::{Fall, WeatherKind};

/// A drawn kind's particles: its emitter and where it sits over the camera.
#[derive(Clone, Debug, PartialEq)]
pub struct Precipitation {
    /// The kind it falls in (its emitter is that kind's).
    pub kind: WeatherKind,
    pub emitter: ParticleEmitter,
    /// Where the emitter sits relative to the camera, before `ahead`.
    pub offset: Vec3,
    /// How far along the camera's level forward direction the region is
    /// centred (what is behind the camera is not seen).
    pub ahead: f32,
}

impl Precipitation {
    /// Where the emitter goes for a camera at `position` looking along
    /// `forward`.
    pub fn origin(&self, position: Vec3, forward: Vec3) -> Vec3 {
        let level = Vec3::new(forward.x, 0.0, forward.z).normalize_or_zero();
        position + self.offset + level * self.ahead
    }
}

/// Raindrops' streaks a cubic metre in a rain of 25 mm an hour. Each
/// stands for many drops and carries their cross-section (a streak 2 mm
/// wide, a quarter metre long, about two thirds of it opaque: 3.4 cm²), so
/// together they carry a heavy rain's, about 14 cm² a cubic metre in
/// Marshall and Palmer's drop sizes (1948); the cross-section, as the
/// rain's extinction, grows as the rate's 0.7th power.
const RAIN_STREAKS: f32 = 4.0;

/// The most particles a 2D layer's weather keeps.
const SPRITES: f32 = 40_000.0;

/// How a kind's particles look and move at `amount` (mm of water an hour;
/// for dust, how thick it blows: a kilometre's visibility over its
/// own, 1), its capacity set for `most`.
struct Kit {
    /// Particles a cubic metre at `amount`, and at `most`.
    count: f32,
    most: f32,
    /// The region's half width, and for dust the half height of the slab
    /// it blows in (falling things fill a column 1.2 times as tall as it
    /// is wide).
    reach: f32,
    slab: f32,
    /// How fast they fall (m/s) and their drag.
    fall: f32,
    drag: f32,
    /// Their width (m), as a range.
    size: [f32; 2],
    color: [f32; 4],
    fade: [f32; 2],
    noise: ParticleNoise,
    phase: f32,
    /// The streak a camera's exposure draws (s; 0: a round particle).
    streak: f32,
    /// How long one lives at most (s).
    life: f32,
}

/// `kind`'s particles at `amount` (mm of water an hour, or for dust and
/// sand how thick it blows: 1 a kilometre's visibility), its capacity for
/// `most` of it, carried by `wind` (m/s), filling `radius` metres round the
/// camera; `sprite_layer`: drawn as 2D sprites in that layer. `None` for a
/// kind with nothing to fall.
pub(crate) fn precipitation(
    kind: WeatherKind,
    amount: f32,
    most: f32,
    wind: Vec3,
    radius: f32,
    sprite_layer: Option<i32>,
) -> Option<Precipitation> {
    let two_d = sprite_layer.is_some();
    let amount = amount.max(0.0);
    let most = most.max(amount).max(1e-3);
    let radius = radius.clamp(1.0, 200.0);
    let kit = match kind.fall() {
        Fall::Nothing => return None,
        Fall::Rain => {
            // The rate's median drop ([`raindrop`]), streaked by a film
            // camera's exposure (a 180 degree shutter at 24 frames a
            // second, 1/48 s).
            let (d, fall) = raindrop(amount);
            let per = |p: f32| RAIN_STREAKS * (p / 25.0).powf(0.7);
            // A storm's larger drops show a little farther.
            let near = if kind == WeatherKind::Storm {
                12.0
            } else {
                10.0
            };
            Kit {
                count: per(amount),
                most: per(most),
                reach: if two_d { radius } else { radius.min(near) },
                slab: 0.0,
                fall,
                drag: 1.0,
                size: [0.0007 * d, 0.0013 * d],
                // A drop is a lens onto everything round it: it shines with
                // the light it stands in (Garg and Nayar, 2006), faint
                // against a bright sky, clear against dark ground, coloured
                // by the lamps it passes at night.
                color: [0.85, 0.88, 0.95, 1.0],
                fade: [0.08, 0.9],
                noise: ParticleNoise::default(),
                phase: 0.8,
                streak: 1.0 / 48.0,
                life: 4.0,
            }
        }
        Fall::Drizzle => {
            // Drops a fifth to under half a millimetre, falling 1.2 m/s
            // (Gunn and Kinzer, 1949): tens of thousands a cubic metre,
            // each streak here standing for many, seen only near (a
            // 0.3 mm drop is a hundredth of a pixel at 4 m), eddying on
            // the air as much as they fall.
            let per = |p: f32| 40.0 * p / 0.3;
            Kit {
                count: per(amount),
                most: per(most),
                reach: if two_d { radius } else { radius.min(4.0) },
                slab: 0.0,
                fall: 1.2,
                drag: 1.0,
                size: [0.0002, 0.00045],
                color: [0.85, 0.88, 0.95, 0.7],
                fade: [0.15, 0.8],
                noise: ParticleNoise {
                    strength: 0.6,
                    frequency: 0.8,
                    scroll: 0.6,
                },
                phase: 0.8,
                streak: 1.0 / 48.0,
                life: 6.0,
            }
        }
        Fall::Snow if kind == WeatherKind::Blizzard => {
            // Fine flakes and ice broken by the gale, flying level in
            // streaks of the exposure, filling the nearest ten metres.
            let per = |p: f32| 3.0 * p;
            Kit {
                count: per(amount),
                most: per(most),
                reach: if two_d { radius } else { radius.min(10.0) },
                slab: 0.0,
                fall: 1.0,
                drag: 0.8,
                size: [0.012, 0.025],
                color: [0.95, 0.95, 0.97, 0.9],
                fade: [0.1, 0.85],
                noise: ParticleNoise {
                    strength: 3.0,
                    frequency: 0.5,
                    scroll: 1.0,
                },
                phase: 0.3,
                streak: 1.0 / 48.0,
                life: 7.0,
            }
        }
        Fall::Snow => {
            // Flakes falling a metre a second, larger aggregates the
            // heavier it snows, drifting on the gusts.
            let per = |p: f32| 0.85 * p;
            let d = 0.06 + 0.03 * amount.min(2.0);
            Kit {
                count: per(amount),
                most: per(most),
                reach: radius,
                slab: 0.0,
                fall: 1.0,
                drag: 0.8,
                size: [0.75 * d, 1.25 * d],
                color: [0.95, 0.95, 0.95, 0.9],
                fade: [0.1, 0.85],
                noise: ParticleNoise {
                    strength: 1.4,
                    frequency: 0.35,
                    scroll: 0.25,
                },
                phase: 0.3,
                streak: 0.0,
                life: 7.0,
            }
        }
        Fall::Dust => {
            // Puffs of dust low over the ground, or a sandstorm's wall of
            // larger, thicker ones some ten metres deep, flying with the
            // wind.
            let sand = kind == WeatherKind::Sandstorm;
            let per = |p: f32| if sand { 0.06 * p } else { 0.25 * p };
            Kit {
                count: per(amount),
                most: per(most),
                reach: radius,
                slab: if sand { 5.0 } else { 1.5 },
                fall: 0.0,
                drag: 0.6,
                size: if sand { [0.4, 1.2] } else { [0.15, 0.45] },
                color: if sand {
                    [0.8, 0.64, 0.45, 0.35]
                } else {
                    [0.78, 0.62, 0.44, 0.22]
                },
                fade: [0.3, 0.3],
                noise: ParticleNoise {
                    strength: 0.8,
                    frequency: 0.2,
                    scroll: 0.4,
                },
                phase: 0.3,
                streak: 0.0,
                life: 4.0,
            }
        }
    };
    Some(emit(kind, kit, wind, two_d, sprite_layer))
}

/// The emitter of `kit` in the region over the camera.
fn emit(
    kind: WeatherKind,
    kit: Kit,
    wind: Vec3,
    two_d: bool,
    sprite_layer: Option<i32>,
) -> Precipitation {
    let r = kit.reach;
    let dust = kit.fall <= 0.0;
    // Falling things fill a column 1.2 times as tall as it is wide; dust a
    // slab of its height.
    let half_up = if dust { kit.slab } else { r * 0.6 };
    let half = if two_d {
        Vec3::new(r, half_up, 0.05)
    } else {
        Vec3::new(r, half_up, r)
    };
    // The 2D layer counts a slab a third of its width deep.
    let depth = if two_d { 0.6 * r } else { 2.0 * r };
    let volume = 2.0 * r * 2.0 * half_up * depth;
    let wind = if two_d {
        Vec3::new(wind.x, wind.y, 0.0)
    } else {
        wind
    };
    // A particle lives no longer than it takes to fall through the column
    // or to blow across the region, so the region stays full upwind.
    let level = Vec3::new(wind.x, 0.0, wind.z).length();
    let mut life = kit.life;
    if !dust {
        life = life.min(2.0 * half_up / kit.fall);
    }
    if level > 0.0 {
        life = life.min(2.0 * r / level);
    }
    let life = life.max(0.3);
    let most = (kit.most * volume).min(if two_d { SPRITES } else { f32::INFINITY });
    let max_particles = most.ceil().max(1.0) as u32;
    let emission = (kit.count / kit.most.max(1e-6)).clamp(0.0, 1.0);
    let (fade_in, fade_out) = (kit.fade[0], kit.fade[1]);
    let render = match sprite_layer {
        Some(layer) => ParticleRender::Sprite { layer },
        None => ParticleRender::Billboard,
    };
    let emitter = ParticleEmitter {
        max_particles,
        emission,
        // Born anywhere in the region, so the view fills at once.
        shape: EmitterShape::Box { half_extents: half },
        rate: most / life,
        lifetime: [life * 0.9, life],
        speed: if dust {
            [-0.2, 0.2]
        } else {
            [-kit.fall, -kit.fall * 0.9]
        },
        spread_degrees: if dust { 180.0 } else { 0.0 },
        // (In 2D a sprite's size is its width on screen in world units.)
        size: if two_d {
            [kit.size[0].max(0.03), kit.size[1].max(0.04)]
        } else {
            kit.size
        },
        size_over_life: if dust {
            Curve::new(&[(0.0, 0.6), (1.0, 1.2)])
        } else {
            Curve::default()
        },
        color: kit.color,
        color_over_life: ColorCurve::new(&[
            (0.0, [1.0, 1.0, 1.0, 0.0]),
            (fade_in, [1.0, 1.0, 1.0, 1.0]),
            (fade_out, [1.0, 1.0, 1.0, 1.0]),
            (1.0, [1.0, 1.0, 1.0, 0.0]),
        ]),
        // A particle with drag d under acceleration g settles at g / d:
        // the fall and the wind are set as that terminal velocity.
        gravity: (wind - Vec3::Y * kit.fall) * kit.drag,
        drag: kit.drag,
        noise: kit.noise,
        rotation_degrees: if kit.streak > 0.0 {
            [0.0, 0.0]
        } else {
            [0.0, 360.0]
        },
        angular_velocity_degrees: if kit.streak > 0.0 || dust {
            [0.0, 0.0]
        } else {
            [-60.0, 60.0]
        },
        // Lit where it falls, as the fog is: grey under the deck, dark at
        // night, lamplit by a lamp. (2D draws it at its colour.)
        look: Some(if two_d {
            FxLook::Emissive {
                opacity: 1.0,
                exposure_weight: 1.0,
            }
        } else {
            FxLook::Medium { phase: kit.phase }
        }),
        space: SimulationSpace::World,
        align: if kit.streak > 0.0 {
            ParticleAlign::Velocity {
                stretch: if two_d { 0.045 } else { kit.streak },
            }
        } else {
            ParticleAlign::Camera
        },
        render,
        ..ParticleEmitter::default()
    };
    let ahead = if two_d { 0.0 } else { r * 0.6 };
    // The region's floor a couple of metres under the eye.
    let offset = if two_d {
        Vec3::ZERO
    } else {
        Vec3::new(0.0, half_up - 2.0, 0.0)
    };
    Precipitation {
        kind,
        emitter,
        offset,
        ahead,
    }
}

/// The velocity `kind`'s particles settle at on `wind`, in m/s: their fall
/// slanted by the level wind; straight down for what does not fall.
pub(crate) fn settling(kind: WeatherKind, amount: f32, wind: Vec3) -> Vec3 {
    let level = Vec3::new(wind.x, 0.0, wind.z);
    let fall = match kind.fall() {
        Fall::Rain => raindrop(amount).1,
        Fall::Drizzle => 1.2,
        Fall::Snow => 1.0,
        Fall::Nothing | Fall::Dust => return Vec3::NEG_Y,
    };
    level - Vec3::Y * fall
}

/// Rain at `rate` mm an hour: its median drop's diameter in millimetres
/// (Marshall and Palmer, 1948) and that drop's terminal speed in m/s
/// (Atlas, Srivastava and Sekhon, 1973): 1.2 mm falling 4.7 m/s at 4 mm an
/// hour, 1.6 mm falling 6 m/s at 16.
fn raindrop(rate: f32) -> (f32, f32) {
    let d = 0.89 * rate.max(0.1).powf(0.21);
    (d, (9.65 - 10.3 * (-0.6 * d).exp()).max(2.0))
}
