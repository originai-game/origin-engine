//! The kinds of weather and what each is in physical facts.

/// A kind of weather (og.Weather.kind, in the IDL's order).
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

/// What a kind's particles are: what falls or blows in it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fall {
    /// Nothing: its look is its clouds and its air.
    Nothing,
    /// Drizzle's fine drops.
    Drizzle,
    /// Raindrops.
    Rain,
    /// Snowflakes.
    Snow,
    /// Dust and sand.
    Dust,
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
    /// No overrides: every fact 0, so each is the preset's.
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

impl WeatherKind {
    /// Its index in the IDL's order (og.Weather.kind's packed value).
    pub fn index(self) -> u32 {
        self as u32
    }

    /// What its particles are.
    pub fn fall(self) -> Fall {
        match self {
            WeatherKind::Drizzle => Fall::Drizzle,
            WeatherKind::Rain | WeatherKind::Storm => Fall::Rain,
            WeatherKind::Snow | WeatherKind::Blizzard => Fall::Snow,
            WeatherKind::Dust | WeatherKind::Sandstorm => Fall::Dust,
            _ => Fall::Nothing,
        }
    }

    /// Its facts at `intensity` (0..2; 1 the kind as named, 0 clear air).
    /// Cover closes over the first half of the intensity; precipitation
    /// grows with it, rain's as its square (0.5: a light rain of 1 mm an
    /// hour, 2: a heavy 16); the extinction of rain follows the rate's
    /// 0.7th power (Atlas, 1953), snow's the rate itself, many times
    /// rain's for the same water; fog and blown dust and sand thicken with
    /// the intensity.
    pub fn facts(self, intensity: f32) -> WeatherFacts {
        let i = intensity.clamp(0.0, 2.0);
        let built = (2.0 * i).min(1.0);
        let pow = og_core::math::pow;
        // (cover, precipitation mm/h, extinction per km, wind m/s, gust,
        // lightning a minute)
        let (cover, p, sigma, wind, gust, lightning) = match self {
            WeatherKind::Clear => (0.0, 0.0, 0.0, 0.0, 0.0, 0.0),
            WeatherKind::Fair => (0.3, 0.0, 0.025, i, 0.0, 0.0),
            WeatherKind::Cloudy => (0.7, 0.0, 0.075, 3.0 * i, 0.3, 0.0),
            WeatherKind::Overcast => (1.0, 0.0, 0.225, 3.0 * i, 0.0, 0.0),
            WeatherKind::Fog => (0.6, 0.0, 20.0 * i, 0.0, 0.0, 0.0),
            WeatherKind::Drizzle => (1.0, 0.3 * i, 1.4 * i, 2.0 * i, 0.0, 0.0),
            WeatherKind::Rain => {
                let p = 4.0 * i * i;
                (1.0, p, 0.25 * i + 0.4 * pow(p, 0.7), 2.0 * i, 0.4, 0.0)
            }
            WeatherKind::Storm => {
                let p = 12.0 * i * i;
                (1.0, p, 0.45 * i + 0.4 * pow(p, 0.7), 12.0 * i, 0.9, 6.0 * i)
            }
            WeatherKind::Snow => (1.0, i, 0.1 * i + 3.0 * i, 2.0 * i, 0.0, 0.0),
            WeatherKind::Blizzard => {
                let p = 1.5 * i;
                (1.0, p, 0.1 * i + 3.0 * p + 10.0 * i, 15.0 * i, 0.8, 0.0)
            }
            WeatherKind::Dust => (0.0, 0.0, 1.4 * i, 8.0 * i, 0.6, 0.0),
            WeatherKind::Sandstorm => (0.0, 0.0, 14.6 * i, 16.0 * i, 0.8, 0.0),
        };
        let some = i.min(1.0);
        WeatherFacts {
            cover: cover * built,
            visibility: 3000.0 / (3000.0 / CLEAR_VISIBILITY + sigma),
            precipitation: p,
            wind,
            gust: gust * some,
            lightning,
        }
    }
}
