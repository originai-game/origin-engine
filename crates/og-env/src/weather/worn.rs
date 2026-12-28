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
    /// The mud thrown up over it, how high above its origin the last of it
    /// lies in metres, and how wet it still is.
    pub mud: f32,
    pub mud_line: f32,
    pub mud_wet: f32,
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
    /// How many metres of going over mud cover it.
    pub mud_distance: f32,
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

/// How many times harder mud is to wash off than dust.
const MUD_HOLDS: f32 = 3.0;
/// How high feet and wheels throw it where they land, in metres, and how much
/// higher for every metre a second.
const THROWN: f32 = 0.15;
const THROWN_FASTER: f32 = 0.12;
/// The water over mud that washes off as much as it throws up, in metres.
const DROWNED: f32 = 0.15;

/// How many times as far as mud what flies up dry goes before it covers a
/// thing: the powder of snow, and dust, of which most hangs behind it.
const POWDER_LASTS: f32 = 2.5;
const DUST_LASTS: f32 = 15.0;

/// A thing's meeting with muddy ground.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Tread {
    /// How soft the ground is, 0 dry to 1 soaked, and the water over it.
    pub wet: f32,
    pub water: f32,
    /// How many metres it went over it, or as many as the blow is worth.
    pub metres: f32,
    /// How fast, in metres a second.
    pub speed: f32,
    /// Where they met, in metres above the thing's origin.
    pub at: f32,
}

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
        let mud = (self.mud - rain * open * share(body.wash_time) / MUD_HOLDS).max(0.0);
        // (Rain keeps it wet, as it does what it lies on.)
        let soaked = (rain * open * share(body.soak_time)
            - if rain * open > 0.0 { 0.0 } else { dry })
            + self.mud_wet;
        Worn {
            rain: (self.rain + wet + melted * MELT_WETS).clamp(0.0, 1.0),
            dipped,
            line: if dipped > 0.0 { self.line } else { 0.0 },
            snow: (settled - melted - shaken).max(0.0),
            dust: dust.clamp(0.0, 1.0),
            ..self.muddied(mud, self.mud_line, soaked)
        }
    }

    fn muddied(self, mud: f32, line: f32, wet: f32) -> Worn {
        let any = f32::from(mud > 0.0);
        Worn {
            mud: mud.min(1.0),
            mud_line: line * any,
            mud_wet: wet.clamp(0.0, 1.0) * any,
            ..self
        }
    }

    /// Going over mud: feet, wheels and falls throw it up, the higher the
    /// faster, over what is dry and what has dried.
    pub fn tread(self, body: &Body, t: &Tread) -> Worn {
        // (Ground under water is soaked, whatever the weather.)
        let wet = if t.water > 0.0 { 1.0 } else { t.wet };
        let thrown =
            wet * (1.0 - t.water / DROWNED).clamp(0.0, 1.0) * t.metres / body.mud_distance.max(0.1);
        if thrown <= 0.0 {
            return self;
        }
        let mud = (self.mud + thrown).min(1.0);
        let fresh = (4.0 * thrown / mud).min(1.0);
        let reach = (t.at + THROWN + THROWN_FASTER * t.speed).min(body.base + body.height.max(0.0));
        // (The highest drops are a few: the line rises to them step by step.)
        let line = match self.mud > 0.0 {
            true => self.mud_line + (reach - self.mud_line).max(0.0) * fresh.max(0.25),
            false => reach,
        };
        self.muddied(mud, line, self.mud_wet + (1.0 - self.mud_wet) * fresh)
    }

    /// Going `metres` over ground that lets go of `loose` (0 to 1) of all the
    /// dust it could, or of its `powder`: some of what flies up settles on it.
    /// Neither lies on what is wet.
    pub fn powdered(self, body: &Body, metres: f32, loose: f32, powder: bool) -> Worn {
        let lasts = if powder { POWDER_LASTS } else { DUST_LASTS };
        let laid = loose.clamp(0.0, 1.0) * metres / (lasts * body.mud_distance.max(0.1));
        match powder {
            true => Worn {
                snow: (self.snow + laid).min(1.0),
                ..self
            },
            false => Worn {
                dust: (self.dust + laid * (1.0 - self.rain.max(self.dipped))).min(1.0),
                ..self
            },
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
        let washing = DIP_WASHES * dt / body.wash_time.max(0.1);
        let washed = under * washing;
        // (Mud lies low: water to its line washes all of it.)
        let muddy = ((surface - body.base) / (self.mud_line - body.base).max(1e-3)).min(1.0);
        let mud = (self.mud - muddy * washing / MUD_HOLDS).max(0.0);
        Worn {
            dipped: 1.0,
            line: if self.dipped > 0.0 {
                self.line.max(surface)
            } else {
                surface
            },
            snow: (self.snow - washed).max(0.0),
            dust: (self.dust - washed).max(0.0),
            ..self.muddied(mud, self.mud_line, 1.0)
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
