//! What the weather and the water leave on a thing that moves (og.Weathered):
//! the ground's rules ([`super::step`]) for one that carries it away.

/// What lies on a thing, each 0 to 1: the wet the rain left all over it, the
/// wet of the water it stood in up to a line, the snow and the dust.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Worn {
    pub rain: f32,
    pub dipped: f32,
    /// How high above its origin the water stood, in metres.
    pub line: f32,
    pub snow: f32,
    pub dust: f32,
}

/// A thing's own settings (og.Weathered's): times in seconds, lengths in
/// metres.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Body {
    pub soak_time: f32,
    pub dry_time: f32,
    pub snow_time: f32,
    pub melt_time: f32,
    pub shake_time: f32,
    pub dust_time: f32,
    pub wash_time: f32,
    /// How much warmer than the air its surface is, in °C.
    pub warmth: f32,
    /// Where it begins above its origin, and how tall it is.
    pub base: f32,
    pub height: f32,
}

/// What a thing meets in a step.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Met {
    /// How hard it rains, snows and blows dust ([`super::falling`]).
    pub falling: (f32, f32, f32),
    /// How much of what falls reaches it, 0 to 1.
    pub open: f32,
    /// The air's temperature, in °C.
    pub air: f32,
    /// How fast it goes, in metres a second.
    pub speed: f32,
}

/// The speed a walk shakes no snow off at, and how much faster shakes it off
/// in shakeTime (a run), in metres a second.
const WALK: f32 = 2.0;
const RUN: f32 = 3.0;
/// The warmth over freezing meltTime is for, in °C.
const MELT_AT: f32 = 10.0;
/// How wet a full cover of snow leaves what it melts on.
const MELT_WETS: f32 = 0.6;
/// How much of the blowing dust gets in under a roof (weather_surface.wgsl).
const DUST_IN: f32 = 0.45;
/// How many times a moderate rain standing in water washes.
const DIP_WASHES: f32 = 10.0;

impl Worn {
    /// `dt` seconds on. What is covered dries, melts and stays dusty as it
    /// does without rain.
    pub fn step(self, body: &Body, met: &Met, dt: f32) -> Worn {
        let share = |seconds: f32| dt / seconds.max(0.1);
        let open = met.open.clamp(0.0, 1.0);
        let (rain, snowing, dusting) = met.falling;
        let [rain, snowing, dusting] = [rain, snowing, dusting].map(|x| x.clamp(0.0, 4.0));

        let settled = (self.snow + open * snowing * share(body.snow_time)).min(1.0);
        // It does not melt while more falls on it, as the ground's.
        let heat = (met.air + body.warmth).max(0.0) / MELT_AT * (1.0 - (open * snowing).min(1.0))
            + 2.0 * rain * open;
        let melted = (heat * share(body.melt_time)).min(settled);
        let shaken = ((met.speed - WALK) / RUN).clamp(0.0, 4.0) * share(body.shake_time);

        let dry = share(body.dry_time);
        let wet = if rain > 0.0 {
            open * rain * share(body.soak_time) - (1.0 - open) * dry
        } else if melted > 0.0 {
            // (What melts keeps it wet.)
            0.0
        } else {
            -dry
        };
        let dipped = (self.dipped - dry).max(0.0);
        let dust = self.dust + (DUST_IN + (1.0 - DUST_IN) * open) * dusting * share(body.dust_time)
            - rain * open * share(body.wash_time);
        Worn {
            rain: (self.rain + wet + melted * MELT_WETS).clamp(0.0, 1.0),
            dipped,
            line: if dipped > 0.0 { self.line } else { 0.0 },
            snow: (settled - melted - shaken).max(0.0),
            dust: dust.clamp(0.0, 1.0),
        }
    }

    /// Standing for `dt` seconds in water whose surface is `surface` metres
    /// above its origin: it soaks to there, and is washed of its snow and dust
    /// as far as it stands in it.
    pub fn dip(self, body: &Body, surface: f32, dt: f32) -> Worn {
        let surface = surface.min(body.base + body.height.max(0.0));
        if surface <= body.base {
            return self;
        }
        let under = (surface - body.base) / body.height.max(1e-3);
        let washed = under * DIP_WASHES * dt / body.wash_time.max(0.1);
        Worn {
            dipped: 1.0,
            line: if self.dipped > 0.0 {
                self.line.max(surface)
            } else {
                surface
            },
            snow: (self.snow - washed).max(0.0),
            dust: (self.dust - washed).max(0.0),
            ..self
        }
    }

    /// How wet it is, the mean over its height.
    pub fn wetness(self, body: &Body) -> f32 {
        let under = if self.dipped > 0.0 {
            ((self.line - body.base) / body.height.max(1e-3)).clamp(0.0, 1.0)
        } else {
            0.0
        };
        under * self.rain.max(self.dipped) + (1.0 - under) * self.rain
    }
}
