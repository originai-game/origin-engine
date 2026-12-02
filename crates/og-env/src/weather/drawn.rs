//! The weather drawn: the game's weather followed over og.Weather.change.

use super::kind::{Fall, WeatherFacts, WeatherKind};

/// How long a faded weather's last particles keep falling after it thins to
/// nothing, in seconds: the longest-lived, the snow's 7 s, reach the ground.
pub const SETTLE: f32 = 8.0;

/// The weather drawn and simulated (og.Weather's readonly fields): the kind
/// following the game's, at an intensity following the game's, and the one
/// it replaced, thinning out at the same rate, then its last particles
/// falling for [`SETTLE`] seconds; and the facts drawn, each following the
/// game's weather's on its own (a switch clears the sky as fast as it
/// changes the rain).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct DrawnWeather {
    pub kind: WeatherKind,
    pub intensity: f32,
    pub fading_kind: WeatherKind,
    pub fading_intensity: f32,
    pub settling: f32,
    pub facts: WeatherFacts,
}

/// How far each drawn fact moves in a `change` at least: a moderate swing
/// of each, so a switch arrives in about one `change` (a greater gap moves
/// by itself in a `change`, closing on it).
const UNIT: WeatherFacts = WeatherFacts {
    cover: 1.0,
    // (the extinction of 2 km's visibility, per metre: see `follow`)
    visibility: 1.5e-3,
    precipitation: 4.0,
    wind: 5.0,
    gust: 1.0,
    lightning: 6.0,
};

/// `from` moved towards `to` by `by` of `unit` or of the gap, whichever is
/// the greater, never past it.
fn toward(from: f32, to: f32, unit: f32, by: f32) -> f32 {
    let gap = to - from;
    let step = by * unit.max(gap.abs());
    if gap.abs() <= step {
        to
    } else {
        from + step.copysign(gap)
    }
}

impl DrawnWeather {
    /// `kind` at `intensity` with `overrides` (0: the preset's) at once,
    /// nothing fading.
    pub fn now(kind: WeatherKind, intensity: f32, overrides: &WeatherFacts) -> DrawnWeather {
        let intensity = if kind == WeatherKind::Clear {
            0.0
        } else {
            intensity.clamp(0.0, 2.0)
        };
        DrawnWeather {
            kind,
            intensity,
            facts: kind.facts(intensity).over(overrides),
            ..DrawnWeather::default()
        }
    }

    /// One tick of `dt` towards the game's `kind` at `intensity` with
    /// `overrides`, the intensity moving by 1 every `change` seconds (0: at
    /// once). A new kind starts from nothing and the one drawn so far thins
    /// out; a return to the kind thinning out takes it back where it is. A
    /// third kind while two are drawn drops the fainter of them. Each fact
    /// moves towards the game's weather's by its unit a `change`, or by its
    /// whole gap when that is greater; the visibility as its extinction,
    /// so a fog thickens evenly.
    pub fn follow(
        self,
        kind: WeatherKind,
        intensity: f32,
        overrides: &WeatherFacts,
        change: f32,
        dt: f32,
    ) -> DrawnWeather {
        if change <= 0.0 {
            return DrawnWeather::now(kind, intensity, overrides);
        }
        let target = DrawnWeather::now(kind, intensity, overrides);
        let mut f = self;
        if kind != f.kind {
            if kind == f.fading_kind {
                (f.kind, f.fading_kind) = (f.fading_kind, f.kind);
                (f.intensity, f.fading_intensity) = (f.fading_intensity, f.intensity);
                f.settling = SETTLE;
            } else {
                if f.kind != WeatherKind::Clear
                    && (f.fading_kind == WeatherKind::Clear || f.intensity >= f.fading_intensity)
                {
                    f.fading_kind = f.kind;
                    f.fading_intensity = f.intensity;
                    f.settling = SETTLE;
                }
                f.kind = kind;
                f.intensity = 0.0;
            }
        }
        let by = dt / change;
        f.intensity = toward(f.intensity, target.intensity, 1.0, by).clamp(0.0, 2.0);
        if f.fading_kind == WeatherKind::Clear {
            f.settling = 0.0;
        } else if f.fading_intensity > 0.0 {
            f.fading_intensity = (f.fading_intensity - by).max(0.0);
        } else {
            f.settling -= dt;
            if f.settling <= 0.0 {
                f.fading_kind = WeatherKind::Clear;
                f.settling = 0.0;
            }
        }
        let (a, t) = (f.facts, target.facts);
        let extinction = toward(a.extinction(), t.extinction(), UNIT.visibility, by);
        f.facts = WeatherFacts {
            cover: toward(a.cover, t.cover, UNIT.cover, by),
            visibility: if extinction == t.extinction() {
                t.visibility
            } else {
                3.0 / extinction
            },
            precipitation: toward(a.precipitation, t.precipitation, UNIT.precipitation, by),
            wind: toward(a.wind, t.wind, UNIT.wind, by),
            gust: toward(a.gust, t.gust, UNIT.gust, by),
            lightning: toward(a.lightning, t.lightning, UNIT.lightning, by),
        };
        f
    }

    /// The building kind's share of the two drawn (0..1), by their
    /// intensities; all of it while neither is drawn.
    pub fn weight(&self) -> f32 {
        let both = self.intensity + self.fading_intensity;
        if both > 0.0 {
            self.intensity / both
        } else {
            1.0
        }
    }

    /// The share of what falls that is `fall`, of the two kinds drawn that
    /// have particles (by their intensities); 0 when neither has.
    pub fn share(&self, fall: Fall) -> f32 {
        let w = self.weight();
        let of = |k: WeatherKind, w: f32| -> (f32, f32) {
            let falls = k.fall() != Fall::Nothing;
            (
                if k.fall() == fall { w } else { 0.0 },
                if falls { w } else { 0.0 },
            )
        };
        let (a, at) = of(self.kind, w);
        let (b, bt) = of(self.fading_kind, 1.0 - w);
        if at + bt > 0.0 {
            (a + b) / (at + bt)
        } else {
            0.0
        }
    }

    /// The share of what falls that is `kind`'s (it being the one building
    /// or the one fading), as [`DrawnWeather::share`] counts.
    pub fn share_of(&self, kind: WeatherKind) -> f32 {
        let w = self.weight();
        let falls = |k: WeatherKind, w: f32| if k.fall() != Fall::Nothing { w } else { 0.0 };
        let all = falls(self.kind, w) + falls(self.fading_kind, 1.0 - w);
        if all <= 0.0 {
            return 0.0;
        }
        let mine = if self.kind == kind {
            falls(self.kind, w)
        } else {
            0.0
        } + if self.fading_kind == kind {
            falls(self.fading_kind, 1.0 - w)
        } else {
            0.0
        };
        mine / all
    }
}
