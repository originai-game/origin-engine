//! What falls or blows in a weather, as particles over the camera: drizzle,
//! rain, snow, blown dust or whatever a weather's [`Fall`] makes them, as
//! dense, as large and as fast as the drawn precipitation (or the air's
//! thickness) makes them. Each layer keeps an emitter whose capacity is
//! set for it at its heaviest and never changes (a changed capacity
//! restarts a system): what the weather draws changes the share of it born
//! ([`ParticleEmitter::emission`]), the drops' size and speed, so a weather
//! that builds or clears keeps its particles in the air.

use super::preset::Fall;
use crate::{
    ColorCurve, Curve, EmitterShape, FxLook, ParticleAlign, ParticleEmitter, ParticleNoise,
    ParticleRender, SimulationSpace,
};
use glam::Vec3;
use og_render_data::PrecipitationLayer;

/// A drawn weather's particles: its emitter and where it sits over the
/// camera.
#[derive(Clone, Debug, PartialEq)]
pub struct Precipitation {
    /// The low word is WeatherForm::id; the high word separates its layers.
    pub id: u64,
    pub emitter: ParticleEmitter,
    /// Where the emitter sits relative to the camera, before `ahead`.
    pub offset: Vec3,
    /// How far along the camera's level forward direction the region is
    /// centred (what is behind the camera is not seen).
    pub ahead: f32,
}

impl Precipitation {
    /// A second, world-space population beyond the individual close streaks.
    /// Each particle is several drops with the same wind and fall, scattered
    /// round it wider than particles lie apart (particle_billboard.wgsl).
    pub(super) fn distant_rain(&self) -> Self {
        let mut far = self.clone();
        far.id |= 1 << 32;
        far.ahead = 36.0;
        far.offset.y = 14.0;
        let e = &mut far.emitter;
        e.precipitation = PrecipitationLayer::DistantRain;
        let volume = |shape| match shape {
            EmitterShape::Box { half_extents } => 8.0 * half_extents.element_product(),
            _ => unreachable!("rain falls from a box"),
        };
        let near = e.max_particles as f32 / volume(e.shape);
        e.shape = EmitterShape::Box {
            half_extents: Vec3::new(56., 24., 56.),
        };
        // One full emitter holds fewer particles a cubic metre than the
        // near rain. Its drops make up all but the last of the difference
        // and their width the rest, so the rain hides as much of what is
        // behind it at every range. Keep the same birth fraction as the near
        // rain across rate changes.
        e.max_particles = og_render_data::particles::MAX_EMITTER_PARTICLES;
        e.rate = e.max_particles as f32 / e.lifetime[1];
        let drops = near * volume(e.shape) / e.max_particles as f32;
        let wider = drops / e.precipitation.drops() as f32;
        e.size = e.size.map(|width| width * wider);
        far
    }

    /// Where the emitter goes for a camera at `position` looking along
    /// `forward`.
    pub fn origin(&self, position: Vec3, forward: Vec3) -> Vec3 {
        let level = Vec3::new(forward.x, 0.0, forward.z).normalize_or_zero();
        position + self.offset + level * self.ahead
    }
}

/// The most particles a 2D layer's weather keeps.
const SPRITES: f32 = 40_000.0;

/// How a weather's particles look and move at an amount, its capacity set
/// for `most`.
struct Kit {
    /// Particles a cubic metre at the amount, and at `most`.
    count: f32,
    most: f32,
    /// The region's half width, and for what does not fall the half height
    /// of the slab it blows in (falling things fill a column 1.2 times as
    /// tall as it is wide).
    reach: f32,
    slab: f32,
    /// How fast they fall (m/s) and their drag.
    fall: f32,
    nominal_speed: f32,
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

/// `x` to the `power`: 1 at power 0, itself at 1.
fn grown(x: f32, power: f32) -> f32 {
    if power == 0.0 {
        1.0
    } else if power == 1.0 {
        x
    } else {
        x.powf(power)
    }
}

impl Fall {
    /// How fast its particles fall at `amount` of what falls, `unit` the
    /// amount at the weather's intensity 1 (m/s).
    fn speed_at(&self, amount: f32, unit: f32) -> f32 {
        self.speed * grown(amount.max(0.025 * unit) / unit, self.speed_power)
    }
}

/// The particles of the weather `id` whose fall is `fall`, at `amount` of
/// what falls (mm of water an hour, or how thick its air is:
/// `og_env::weather::WeatherForm::amount`), `unit` the amount at its
/// intensity 1 and `most` the most it is drawn at (its capacity), carried by
/// `wind` (m/s), filling `radius` metres round the camera; `sprite_layer`:
/// drawn as 2D sprites in that layer.
#[allow(clippy::too_many_arguments)]
pub(crate) fn precipitation(
    id: u32,
    fall: &Fall,
    amount: f32,
    unit: f32,
    most: f32,
    wind: Vec3,
    radius: f32,
    sprite_layer: Option<i32>,
) -> Precipitation {
    let two_d = sprite_layer.is_some();
    let amount = amount.max(0.0);
    // An override can take any precipitation to 200 mm/h. The drawn
    // amount must never move the end of the ring during a transition.
    let most = if fall.speed > 0.0 {
        most.max(200.0)
    } else {
        most.max(1e-3)
    };
    let unit = unit.max(1e-6);
    let radius = radius.clamp(1.0, 200.0);
    let per = |amount: f32| fall.count * grown(amount / unit, fall.count_power);
    // (A drop no smaller than the lightest rain's: a fortieth of the
    // weather's own rate.)
    let size = grown(amount.max(0.025 * unit) / unit, fall.size_power);
    let kit = Kit {
        count: per(amount),
        most: per(most),
        reach: if two_d || fall.reach <= 0.0 {
            radius
        } else {
            radius.min(fall.reach)
        },
        slab: fall.slab,
        fall: fall.speed_at(amount, unit),
        nominal_speed: fall.speed,
        drag: fall.drag,
        size: [fall.size[0] * size, fall.size[1] * size],
        color: fall.color,
        fade: fall.fade,
        noise: fall.noise,
        phase: fall.phase,
        streak: fall.streak,
        life: fall.life,
    };
    emit(id, kit, wind, two_d, sprite_layer)
}

/// The emitter of `kit` in the region over the camera.
fn emit(id: u32, kit: Kit, wind: Vec3, two_d: bool, sprite_layer: Option<i32>) -> Precipitation {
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
    // The scheduler multiplies the rate by absolute time. Use the
    // nominal crossing time so changes in fall or wind cannot reindex
    // particles still in flight.
    let life = if dust {
        kit.life
    } else {
        kit.life.min(2.0 * half_up / kit.nominal_speed)
    }
    .max(0.3);
    let limit = if two_d {
        SPRITES
    } else {
        og_render_data::particles::MAX_EMITTER_PARTICLES as f32
    };
    let most = (kit.most * volume).min(limit);
    let max_particles = most.ceil().max(1.0) as u32;
    let emission = (kit.count * volume / most.max(1e-6)).clamp(0.0, 1.0);
    let (fade_in, fade_out) = (kit.fade[0], kit.fade[1]);
    let render = match sprite_layer {
        Some(layer) => ParticleRender::Sprite { layer },
        None => ParticleRender::Billboard,
    };
    let emitter = ParticleEmitter {
        max_particles,
        precipitation: if dust || two_d {
            PrecipitationLayer::None
        } else {
            PrecipitationLayer::Snow
        },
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
        id: id.into(),
        emitter,
        offset,
        ahead,
    }
}

/// The velocity the particles of `fall` settle at on `wind` at `amount` of
/// what falls (`unit` the amount at the weather's intensity 1), in m/s:
/// their fall slanted by the level wind; straight down for what does not
/// fall.
pub(crate) fn settling(fall: &Fall, amount: f32, unit: f32, wind: Vec3) -> Vec3 {
    if fall.speed <= 0.0 {
        return Vec3::NEG_Y;
    }
    let level = Vec3::new(wind.x, 0.0, wind.z);
    level - Vec3::Y * fall.speed_at(amount, unit.max(1e-6))
}

#[test]
fn changing_rain_keeps_the_spawn_clock_and_large_snow_is_drawable() {
    use super::{WeatherBody, WeatherKind};
    let rain = WeatherBody::of(WeatherKind::Rain).fall.unwrap();
    let make =
        |amount, wind| precipitation(1, &rain, amount, 4., 16., Vec3::X * wind, 18., None).emitter;
    let light = make(4., 0.);
    let heavy = make(40., 30.);
    assert_eq!(light.max_particles, heavy.max_particles);
    assert_eq!(light.rate, heavy.rate);
    assert!(light.emission < heavy.emission);
    assert!(heavy.emission < make(200., 0.).emission);
    let far = precipitation(1, &rain, 40., 4., 16., Vec3::ZERO, 18., None)
        .distant_rain()
        .emitter;
    far.validate().unwrap();
    assert_eq!(far.emission, heavy.emission);
    // A 10° vertical lens at 80 m sees about 174 m³ in the last half
    // metre before a wall. Allow for fading newborn and dying streaks.
    let visible = far.emission * far.max_particles as f32 * 174.0 / (112.0 * 48.0 * 112.0);
    assert!(visible > 60.0);
    let snow = WeatherBody::of(WeatherKind::Snow).fall.unwrap();
    for r in [50., 52., 200.] {
        precipitation(2, &snow, 2., 1., 2., Vec3::ZERO, r, None)
            .emitter
            .validate()
            .unwrap();
    }
}
