//! What a weather is in physical facts ([`WeatherForm`]: numbers a game
//! writes), and the weathers the engine names ([`WeatherKind`]): presets
//! that fill them.

use og_core::glam::Vec3;

/// What falls or blows in a weather, as the tick needs it: what it adds to
/// the air and what it leaves on the ground.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Fall {
    /// The extinction per kilometre of what falls at 1 mm an hour: at a
    /// rate R it hides `veil` times R to the `veil_power`.
    pub veil: f32,
    /// The power of the rate its extinction grows by: rain's 0.7 (Atlas,
    /// 1953), snow's 1.
    pub veil_power: f32,
    /// The share of it that wets the ground (rain, drizzle: 1).
    pub wet: f32,
    /// The share of it that lies as snow.
    pub snow: f32,
    /// The share of it that settles as dust, as thick as its air.
    pub dust: f32,
    /// How fast it falls (m/s) at the weather's intensity 1, and the power
    /// of the amount ([`WeatherForm::amount`]) that grows by. 0: it does not
    /// fall but blows level over the ground.
    pub speed: f32,
    pub speed_power: f32,
}

impl Fall {
    /// How fast it falls at `amount` of what falls, `unit` the amount at the
    /// weather's intensity 1 (m/s): no slower than in a fortieth of the
    /// weather's own rate.
    pub fn speed_at(&self, amount: f32, unit: f32) -> f32 {
        let unit = unit.max(1e-6);
        self.speed * grown(amount.max(0.025 * unit) / unit, self.speed_power)
    }

    /// The velocity it settles at on `wind` (m/s): its fall slanted by the
    /// level wind; straight down for what does not fall.
    pub fn velocity(&self, amount: f32, unit: f32, wind: Vec3) -> Vec3 {
        if self.speed <= 0.0 {
            return Vec3::NEG_Y;
        }
        Vec3::new(wind.x, 0.0, wind.z) - Vec3::Y * self.speed_at(amount, unit)
    }
}

/// The way (unit) shelter is looked for against what settles at `velocity`
/// ([`Fall::velocity`]): slanted by the wind at most 45 degrees, since what
/// drifts flatter eddies round a roof, not under it. The drawn shelter map
/// and og.atmosphere.exposureAt both look along it.
pub fn shelter_fall(velocity: Vec3) -> Vec3 {
    let down = (-velocity.y).max(0.0);
    let drift = Vec3::new(velocity.x, 0.0, velocity.z).clamp_length_max(down);
    (drift - Vec3::Y * down).normalize_or(Vec3::NEG_Y)
}

/// Rain at `rate` mm an hour: its median drop's diameter in millimetres
/// (Marshall and Palmer, 1948) and that drop's terminal speed in m/s
/// (Atlas, Srivastava and Sekhon, 1973): 1.2 mm falling 4.7 m/s at 4 mm an
/// hour, 1.6 mm falling 6 m/s at 16.
pub fn raindrop(rate: f32) -> (f32, f32) {
    let d = 0.89 * og_core::math::pow(rate.max(0.1), 0.21);
    (d, (9.65 - 10.3 * og_core::math::exp(-0.6 * d)).max(2.0))
}

/// What a weather is, at intensity 1: a set of physical facts and how they
/// grow with the intensity ([`WeatherForm::facts`]).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WeatherForm {
    /// Which weather this is to who declared it. The weather drawn builds a
    /// weather of another id as the one before thins out; the same id with
    /// other numbers is the same weather, changed.
    pub id: u32,
    /// The share of the sky its low clouds cover, 0..1.
    pub cover: f32,
    /// The extinction of its air per kilometre, whatever its intensity.
    pub haze: f32,
    /// The extinction per kilometre its air gains per unit of intensity (a
    /// fog's 20, blown sand's 14.6).
    pub murk: f32,
    /// What falls, in millimetres of water an hour.
    pub precipitation: f32,
    /// The power of the intensity the precipitation grows by: 1, or rain's
    /// 2 (0.5 a light rain of a quarter the rate, 2 a heavy one of four
    /// times).
    pub growth: f32,
    /// The wind it brings, in m/s.
    pub wind: f32,
    /// How gusty that wind is, 0..1.
    pub gust: f32,
    /// Lightning strikes a minute.
    pub lightning: f32,
    /// What falls or blows in it; none: its look is its clouds and its air.
    pub fall: Option<Fall>,
}

/// A weather's physical facts (og.Weather's overrides and drawn fields).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WeatherFacts {
    /// The share of the sky its low clouds cover, 0..1.
    pub cover: f32,
    /// How far one sees in it, in metres (the meteorological visibility:
    /// where a dark object keeps 5 % of its contrast).
    pub visibility: f32,
    /// What falls, in millimetres of water an hour.
    pub precipitation: f32,
    /// The wind it brings, in m/s, added to og.Wind's along its direction.
    pub wind: f32,
    /// How gusty that wind is, 0..1 (og.Wind.gust's scale).
    pub gust: f32,
    /// Lightning strikes a minute.
    pub lightning: f32,
}

/// The visibility of clear air, in metres.
pub const CLEAR_VISIBILITY: f32 = 40_000.0;

impl Default for WeatherFacts {
    /// Clear air, still.
    fn default() -> Self {
        WeatherFacts {
            cover: 0.0,
            visibility: CLEAR_VISIBILITY,
            precipitation: 0.0,
            wind: 0.0,
            gust: 0.0,
            lightning: 0.0,
        }
    }
}

impl WeatherFacts {
    /// No overrides: every fact 0, so each is the weather's own.
    pub const PRESET: WeatherFacts = WeatherFacts {
        cover: 0.0,
        visibility: 0.0,
        precipitation: 0.0,
        wind: 0.0,
        gust: 0.0,
        lightning: 0.0,
    };

    /// These facts with each of `overrides` that is above 0 in its place.
    pub fn over(self, overrides: &WeatherFacts) -> WeatherFacts {
        let pick = |own: f32, o: f32| if o > 0.0 { o } else { own };
        WeatherFacts {
            cover: pick(self.cover, overrides.cover).min(1.0),
            visibility: pick(self.visibility, overrides.visibility),
            precipitation: pick(self.precipitation, overrides.precipitation),
            wind: pick(self.wind, overrides.wind),
            gust: pick(self.gust, overrides.gust).min(1.0),
            lightning: pick(self.lightning, overrides.lightning),
        }
    }

    /// The extinction per metre its visibility stands for (Koschmieder:
    /// 3 / V).
    pub fn extinction(&self) -> f32 {
        3.0 / self.visibility.max(1.0)
    }
}

/// `x` to the `power`: itself at 1, its square at 2 (the bits a product
/// gives), og-core's deterministic power otherwise.
fn grown(x: f32, power: f32) -> f32 {
    if power == 1.0 {
        x
    } else if power == 2.0 {
        x * x
    } else {
        og_core::math::pow(x, power)
    }
}

impl Default for WeatherForm {
    /// Clear air.
    fn default() -> Self {
        WeatherForm::CLEAR
    }
}

impl WeatherForm {
    /// Clear air: nothing of its own.
    pub const CLEAR: WeatherForm = WeatherForm {
        id: 0,
        cover: 0.0,
        haze: 0.0,
        murk: 0.0,
        precipitation: 0.0,
        growth: 1.0,
        wind: 0.0,
        gust: 0.0,
        lightning: 0.0,
        fall: None,
    };

    /// Whether it is nothing at all: no cloud, air, wind, lightning or fall
    /// of its own. The weather drawn keeps no place for it: what was drawn
    /// before thins out into clear air.
    pub fn is_clear(&self) -> bool {
        self.cover <= 0.0
            && self.haze <= 0.0
            && self.murk <= 0.0
            && self.precipitation <= 0.0
            && self.wind <= 0.0
            && self.lightning <= 0.0
            && self.fall.is_none()
    }

    /// Its facts at `intensity` (0..2; 1 the weather as declared, 0 clear
    /// air but for its haze). Cover closes over the first half of the
    /// intensity; precipitation grows as the intensity's `growth`th power;
    /// its air's extinction is its haze, its murk times the intensity and
    /// what its fall hides at that rate ([`Fall::veil`]); wind and
    /// lightning grow with the intensity, and the gusts build over its
    /// first unit.
    pub fn facts(&self, intensity: f32) -> WeatherFacts {
        let i = intensity.clamp(0.0, 2.0);
        let built = (2.0 * i).min(1.0);
        let p = if self.growth == 2.0 {
            self.precipitation * i * i
        } else {
            self.precipitation * grown(i, self.growth)
        };
        let veil = match &self.fall {
            Some(fall) if fall.veil > 0.0 => fall.veil * grown(p, fall.veil_power),
            _ => 0.0,
        };
        // (Extinction per kilometre.)
        let sigma = self.haze + self.murk * i + veil;
        let some = i.min(1.0);
        WeatherFacts {
            cover: self.cover * built,
            visibility: 3000.0 / (3000.0 / CLEAR_VISIBILITY + sigma),
            precipitation: p,
            wind: self.wind * i,
            gust: self.gust * some,
            lightning: self.lightning * i,
        }
    }

    /// How much of it there is in `facts` to draw as particles: what falls
    /// in millimetres an hour, or for a weather with no precipitation of
    /// its own (dust, sand, smoke) how thick its air is, a kilometre's
    /// visibility over the one drawn.
    pub fn amount(&self, facts: &WeatherFacts) -> f32 {
        if self.precipitation > 0.0 {
            facts.precipitation
        } else {
            1000.0 / facts.visibility.max(1.0)
        }
    }
}

/// A weather the engine names (in the IDL's order): each a preset of
/// [`WeatherForm`] ([`WeatherKind::form`]).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum WeatherKind {
    /// Clear air: no cloud of its own, some 40 km to see.
    #[default]
    Clear,
    /// Fair-weather cumulus over a third of the sky, a light breeze.
    Fair,
    /// Broken stratocumulus over most of the sky.
    Cloudy,
    /// A closed grey deck of stratus: no sun, flat light.
    Overcast,
    /// A fog lying in the lowest tens of metres, 150 m to see in it,
    /// under low stratus.
    Fog,
    /// Fine drops under a low deck, drifting more than falling: a fifth
    /// of a millimetre and slower than a walk, a misty 2 km to see.
    Drizzle,
    /// Rain from nimbostratus: 4 mm an hour, a moderate rain.
    Rain,
    /// A thunderstorm: 12 mm an hour under cumulonimbus, gale gusts and
    /// lightning six times a minute.
    Storm,
    /// Snowfall from nimbostratus: a millimetre of water an hour (about a
    /// centimetre of snow), some 900 m to see.
    Snow,
    /// Snow driven on a gale: fine flakes flying level, 200 m to see.
    Blizzard,
    /// Dust blowing near the ground on a fresh wind, 2 km to see.
    Dust,
    /// A wall of sand on a gale: 200 m to see, the sun dim and brown.
    Sandstorm,
}

impl WeatherKind {
    /// Every kind, in the IDL's order.
    pub const ALL: [WeatherKind; 12] = [
        WeatherKind::Clear,
        WeatherKind::Fair,
        WeatherKind::Cloudy,
        WeatherKind::Overcast,
        WeatherKind::Fog,
        WeatherKind::Drizzle,
        WeatherKind::Rain,
        WeatherKind::Storm,
        WeatherKind::Snow,
        WeatherKind::Blizzard,
        WeatherKind::Dust,
        WeatherKind::Sandstorm,
    ];

    /// Its index in the IDL's order (og.Weather.kind's packed value): its
    /// form's id.
    pub fn index(self) -> u32 {
        self as u32
    }

    /// The weather of this name. The extinction of rain follows the rate's
    /// 0.7th power (Atlas, 1953), snow's the rate itself, many times rain's
    /// for the same water; fog and blown dust and sand thicken with the
    /// intensity.
    pub fn form(self) -> WeatherForm {
        // What falls: water (rain's veil, or drizzle's, which its murk
        // counts), snow, dust. Drizzle's drops fall 1.2 m/s (Gunn and
        // Kinzer, 1949), rain's as its median drop, growing by a power of
        // the rate that keeps to it within a fiftieth from a quarter of the
        // rate to four times it; flakes a metre a second.
        let water = |veil: f32, speed: f32, speed_power: f32| Fall {
            veil,
            veil_power: 0.7,
            wet: 1.0,
            speed,
            speed_power,
            ..Fall::default()
        };
        let drizzle = water(0.0, 1.2, 0.0);
        let rain = water(0.4, raindrop(4.0).1, 0.164);
        let storm = water(0.4, raindrop(12.0).1, 0.145);
        let snow = Fall {
            veil: 3.0,
            veil_power: 1.0,
            snow: 1.0,
            speed: 1.0,
            ..Fall::default()
        };
        let dust = Fall {
            veil_power: 1.0,
            dust: 1.0,
            ..Fall::default()
        };
        // (cover, haze and murk per km, precipitation mm/h and its growth,
        // wind m/s, gust, lightning a minute, what falls)
        let (cover, haze, murk, precipitation, growth, wind, gust, lightning, fall) = match self {
            WeatherKind::Clear => (0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, None),
            WeatherKind::Fair => (0.3, 0.025, 0.0, 0.0, 1.0, 1.0, 0.0, 0.0, None),
            WeatherKind::Cloudy => (0.7, 0.075, 0.0, 0.0, 1.0, 3.0, 0.3, 0.0, None),
            WeatherKind::Overcast => (1.0, 0.225, 0.0, 0.0, 1.0, 3.0, 0.0, 0.0, None),
            WeatherKind::Fog => (0.6, 0.0, 20.0, 0.0, 1.0, 0.0, 0.0, 0.0, None),
            WeatherKind::Drizzle => (1.0, 0.0, 1.4, 0.3, 1.0, 2.0, 0.0, 0.0, Some(drizzle)),
            WeatherKind::Rain => (1.0, 0.0, 0.25, 4.0, 2.0, 2.0, 0.4, 0.0, Some(rain)),
            WeatherKind::Storm => (1.0, 0.0, 0.45, 12.0, 2.0, 12.0, 0.9, 6.0, Some(storm)),
            WeatherKind::Snow => (1.0, 0.0, 0.1, 1.0, 1.0, 2.0, 0.0, 0.0, Some(snow)),
            WeatherKind::Blizzard => (1.0, 0.0, 10.1, 1.5, 1.0, 15.0, 0.8, 0.0, Some(snow)),
            WeatherKind::Dust => (0.0, 0.0, 1.4, 0.0, 1.0, 8.0, 0.6, 0.0, Some(dust)),
            WeatherKind::Sandstorm => (0.0, 0.0, 14.6, 0.0, 1.0, 16.0, 0.8, 0.0, Some(dust)),
        };
        WeatherForm {
            id: self.index(),
            cover,
            haze,
            murk,
            precipitation,
            growth,
            wind,
            gust,
            lightning,
            fall,
        }
    }
}
