//! The weather drawn: the game's weather followed over og.Weather.change.

use super::kind::{Fall, WeatherFacts, WeatherForm};
use og_core::glam::Vec3;

/// How long a faded weather's last particles keep falling after it thins to
/// nothing, in seconds: the longest-lived, the snow's 7 s, reach the ground.
pub const SETTLE: f32 = 8.0;

/// The weather drawn and simulated (og.Weather's readonly fields): the
/// weather following the game's, at an intensity following the game's, and
/// the one it replaced, thinning out at the same rate, then its last
/// particles falling for [`SETTLE`] seconds (clear air, [`WeatherForm::
/// is_clear`], where there is none); and the facts drawn, each following
/// the game's weather's on its own (a switch clears the sky as fast as it
/// changes the rain).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct DrawnWeather {
    pub kind: WeatherForm,
    pub intensity: f32,
    pub fading_kind: WeatherForm,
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
    /// `kind` at `intensity` with `overrides` (0: the weather's own) at
    /// once, nothing fading.
    pub fn now(kind: &WeatherForm, intensity: f32, overrides: &WeatherFacts) -> DrawnWeather {
        let intensity = if kind.is_clear() {
            0.0
        } else {
            intensity.clamp(0.0, 2.0)
        };
        DrawnWeather {
            kind: *kind,
            intensity,
            facts: kind.facts(intensity).over(overrides),
            ..DrawnWeather::default()
        }
    }

    /// One tick of `dt` towards the game's `kind` at `intensity` with
    /// `overrides`, the intensity moving by 1 every `change` seconds (0: at
    /// once). A weather of another id starts from nothing and the one drawn
    /// so far thins out; a return to the one thinning out takes it back
    /// where it is. A third while two are drawn drops the fainter of them.
    /// The weather drawn takes the game's numbers as they are now. Each fact
    /// moves towards the game's weather's by its unit a `change`, or by its
    /// whole gap when that is greater; the visibility as its extinction,
    /// so a fog thickens evenly.
    pub fn follow(
        self,
        kind: &WeatherForm,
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
        if kind.id != f.kind.id {
            if kind.id == f.fading_kind.id && !f.fading_kind.is_clear() {
                (f.kind, f.fading_kind) = (f.fading_kind, f.kind);
                (f.intensity, f.fading_intensity) = (f.fading_intensity, f.intensity);
                f.settling = SETTLE;
            } else {
                if !f.kind.is_clear()
                    && (f.fading_kind.is_clear() || f.intensity >= f.fading_intensity)
                {
                    f.fading_kind = f.kind;
                    f.fading_intensity = f.intensity;
                    f.settling = SETTLE;
                }
                f.intensity = 0.0;
            }
        }
        f.kind = *kind;
        let by = dt / change;
        f.intensity = toward(f.intensity, target.intensity, 1.0, by).clamp(0.0, 2.0);
        if f.fading_kind.is_clear() {
            f.settling = 0.0;
        } else if f.fading_intensity > 0.0 {
            f.fading_intensity = (f.fading_intensity - by).max(0.0);
        } else {
            f.settling -= dt;
            if f.settling <= 0.0 {
                f.fading_kind = WeatherForm::CLEAR;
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

    /// The building weather's and the fading one's weights among those of
    /// the two that have a fall (by their intensities), and their sum; all
    /// 0 when neither has.
    fn falling(&self) -> ([f32; 2], f32) {
        let w = self.weight();
        let of = |k: &WeatherForm, w: f32| if k.fall.is_some() { w } else { 0.0 };
        let (a, b) = (of(&self.kind, w), of(&self.fading_kind, 1.0 - w));
        ([a, b], a + b)
    }

    /// The share of what falls that is the building weather's, and the
    /// fading one's: 0 for one with no fall, and when neither has.
    pub fn shares(&self) -> [f32; 2] {
        let ([a, b], all) = self.falling();
        if all > 0.0 {
            [a / all, b / all]
        } else {
            [0.0, 0.0]
        }
    }

    /// `of` a fall, over what falls in the two weathers drawn by their
    /// shares ([`DrawnWeather::shares`]); 0 when nothing falls.
    pub fn fall(&self, of: impl Fn(&Fall) -> f32) -> f32 {
        let ([a, b], all) = self.falling();
        if all <= 0.0 {
            return 0.0;
        }
        let part = |k: &WeatherForm| k.fall.as_ref().map_or(0.0, &of);
        (a * part(&self.kind) + b * part(&self.fading_kind)) / all
    }

    /// The velocity what falls settles at on `wind`, in m/s
    /// ([`Fall::velocity`]), over the two weathers drawn by their shares;
    /// straight down when nothing falls. What shelters from the weather
    /// stands against it.
    pub fn velocity(&self, wind: Vec3) -> Vec3 {
        let v = [&self.kind, &self.fading_kind]
            .into_iter()
            .zip(self.shares())
            .filter_map(|(form, share)| {
                let fall = form.fall.as_ref()?;
                let unit = form.amount(&form.facts(1.0));
                Some(fall.velocity(form.amount(&self.facts), unit, wind) * share)
            })
            .fold(Vec3::ZERO, |a, b| a + b);
        if v == Vec3::ZERO { Vec3::NEG_Y } else { v }
    }
}
