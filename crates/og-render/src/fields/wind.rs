//! og.Wind's field: what every presentation-only wind (og.CoverBlades, the
//! trees) reads to bend in the same gusts (shaders/wind_common.wgsl): its
//! direction, strength and gust, how far its gusts have come
//! ([`WindDrift`], the tick's own) and a clock, each at the tick drawn and
//! the one before it (motion vectors), all reduced in f64 so frames
//! reproduce and a long session moves as its first minute. The gusts
//! themselves are the air's (`og_env::air::Gusts`), which the tick blows
//! cloth, ropes and bodies by.
//!
//! Ported from bevy_grass v0.20.3 (third_party/bevy-grass). MIT License,
//! Copyright (c) 2026 Gediminas Mikelenas: the full notice is in blades.rs
//! and third_party/bevy-grass/LICENSE.

use glam::{DVec2, Vec2, Vec3};
use og_env::air::{Gusts, WIND_WAVELENGTH};

/// wind_common.wgsl.
pub(crate) const WIND_COMMON_WGSL: &str = wgsl!("wind_common.wgsl");
/// wind_lean.wgsl: the simulated field's lean (after [`WIND_COMMON_WGSL`]).
pub(crate) const WIND_LEAN_WGSL: &str = wgsl!("wind_lean.wgsl");

/// Seconds after which the wind's clock starts again (wind_common.wgsl).
const TIME_PERIOD: f64 = 3600.0;

/// `WindField` in wind_common.wgsl.
#[repr(C)]
#[derive(Clone, Copy, Default, Debug, PartialEq, bytemuck::Pod, bytemuck::Zeroable)]
pub(crate) struct WindFieldGpu {
    pub(crate) dir: [f32; 4],
    pub(crate) travel: [f32; 4],
    pub(crate) time: [f32; 4],
    /// The simulated field's grid (`wind_field.rs` [`crate::wind_field::WindGrid`]).
    pub(crate) grid: [f32; 4],
    pub(crate) grid_outer: [f32; 4],
}

/// How far the wind has carried the air since the world began (m; x and z):
/// the distance travelled, not today's velocity times the whole session, so
/// a turn carries on the gusts there are. World state (og.WindState), which
/// the tick blows its cloth, ropes and bodies by.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct WindDrift {
    /// By the frame's tick.
    pub at: DVec2,
    /// In that tick alone.
    pub step: DVec2,
}

impl WindDrift {
    /// What `wind` has come to by `tick`, blowing steadily since the first.
    pub fn steady(wind: &Wind, tick: u64, tick_rate: f32) -> WindDrift {
        let dir = Vec2::new(wind.direction.x, wind.direction.z).normalize_or(Vec2::X);
        let step = dir.as_dvec2() * f64::from(wind.speed) / f64::from(tick_rate.max(1e-3));
        WindDrift {
            at: step * tick as f64,
            step,
        }
    }

    /// `ticks` before the frame's.
    pub fn before(&self, ticks: f64) -> DVec2 {
        self.at - self.step * ticks
    }
}

/// The wind drawn at one moment.
#[derive(Clone, Copy, Debug)]
pub(crate) struct WindSample {
    pub(crate) wind: Wind,
    time: f64,
    drift: DVec2,
    air: Vec2,
}

impl WindSample {
    /// `wind` at `time` seconds, having come `drift` metres.
    pub(crate) fn at(wind: Wind, time: f64, drift: DVec2, previous: Option<Self>) -> Self {
        let previous = previous.filter(|p| p.time <= time);
        let dir = Vec2::new(wind.direction.x, wind.direction.z).normalize_or(Vec2::X);
        // The coarse grid resolves gusts at the root, after the spring.
        // Project them along the relaxing air (wind_field.wgsl WIND_RELAX),
        // or reversing the target drops the entire old gust in one frame.
        let target = dir * wind.strength;
        let air = previous.map_or(target, |p| {
            target.lerp(p.air, ((p.time - time) / 0.6).exp() as f32)
        });
        Self {
            wind,
            time,
            drift,
            air,
        }
    }

    pub(crate) fn drawn(scene: &crate::RenderScene, previous: Option<Self>) -> Self {
        // Hold the last patch size and amplitude while the air settles.
        let wind = scene.atmosphere.wind.unwrap_or_else(|| Wind {
            strength: 0.0,
            ..previous.map_or_else(Wind::default, |p| p.wind)
        });
        let drift = scene.atmosphere.wind_drift;
        let behind = 1.0 - f64::from(scene.frame.tick_fraction());
        let time = scene.frame.render_time_s();
        Self::at(wind, time, drift.before(behind), previous)
    }

    /// How far the wind has carried the air since the start (m; x and z).
    pub(crate) fn drift(self) -> DVec2 {
        self.drift
    }

    fn travel(self) -> [f32; 4] {
        self.wind.gusts(self.drift).travel
    }
}

/// One state's analytic wind and the simulated field's matching grid.
pub(crate) fn field_gpu_at(
    sample: WindSample,
    origin: Vec3,
    grid: crate::wind_field::WindGrid,
) -> WindFieldGpu {
    let mut gpu = WindFieldGpu {
        time: [
            sample.time.rem_euclid(TIME_PERIOD) as f32,
            1.0,
            origin.x,
            origin.z,
        ],
        grid: grid[0],
        grid_outer: grid[1],
        ..Default::default()
    };
    let w = sample.wind;
    // The solver itself (NO_GRID) still needs the instantaneous target.
    let (dir, strength) = if grid[0][3] > 0.0 {
        (sample.air.normalize_or_zero(), sample.air.length())
    } else {
        (
            Vec2::new(w.direction.x, w.direction.z).normalize_or(Vec2::X),
            w.strength,
        )
    };
    if strength > 0.0 {
        gpu.dir = [dir.x, dir.y, strength, w.gust.clamp(0.0, 1.0)];
        gpu.travel = sample.travel();
        gpu.time[1] = w.gust_size.max(1.0);
    }
    gpu
}

/// The wind the renderer sways vegetation with ([`crate::RenderScene::wind`]):
/// [`ScatterDraw`] copies lean downwind and sway in gusts that sweep
/// across the field (the module's documentation has the shape). Visual
/// only, a function of the tick.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Wind {
    /// The mean lean: how far a copy's tip moves downwind per metre of its
    /// height (0.2: a 1 m stem's tip leans 20 cm); 0 is still.
    pub strength: f32,
    /// Where it blows: its horizontal part, normalised.
    pub direction: Vec3,
    /// How fast the gusts travel downwind (m/s).
    pub speed: f32,
    /// How much the lean varies in the gusts, 0..1: 0 a steady lean, 1
    /// from upright to twice the mean.
    pub gust: f32,
    /// How much the simulated field (`wind_field.rs`) swirls on its own,
    /// 0..1: curl noise of the gusts' size, at this share of the speed.
    pub turbulence: f32,
    /// The gust patches' size (m).
    pub gust_size: f32,
}

impl Wind {
    /// How far a stem's tip leans downwind per metre of its height, for
    /// each m/s the air moves: what og.Wind's speed and an og.WindMotor's
    /// push lean vegetation by.
    pub const LEAN_PER_MPS: f32 = 0.05;

    /// The wind of air moving at `speed` m/s along `direction`, with the
    /// default gusts: vegetation leans by [`Wind::LEAN_PER_MPS`] of it.
    pub fn blowing(direction: Vec3, speed: f32) -> Wind {
        Wind {
            strength: Wind::LEAN_PER_MPS * speed,
            direction,
            speed,
            ..Wind::default()
        }
    }
}

impl Default for Wind {
    fn default() -> Self {
        Wind {
            strength: 0.2,
            direction: Vec3::X,
            speed: 3.0,
            gust: 0.6,
            turbulence: 0.3,
            gust_size: 14.0,
        }
    }
}

impl Wind {
    /// Its gusts, having come `drift` metres.
    pub fn gusts(&self, drift: DVec2) -> Gusts {
        let dir = Vec2::new(self.direction.x, self.direction.z).normalize_or(Vec2::X);
        Gusts::new(self.gust, self.gust_size, dir, drift)
    }

    /// The wind's lean at world point `at` (x, z), having come `drift`
    /// metres, as every tier without the simulated field takes it
    /// (wind_common.wgsl `wind_lean_analytic`, here on the CPU for what is
    /// moved before it is drawn: og.Sprite.sway's parts): downwind by
    /// `strength` times one plus `gust` times the gusts' share, with the
    /// first octave's phase of the travelling wave there (radians) for what
    /// loops in it.
    pub fn lean_at(&self, at: Vec2, drift: DVec2) -> (Vec2, f32) {
        if self.strength <= 0.0 {
            return (Vec2::ZERO, 0.0);
        }
        let gusts = self.gusts(drift);
        let dir = gusts.direction;
        let lean = dir * self.strength * (1.0 + gusts.amount * gusts.share(at));
        let k = std::f32::consts::TAU / WIND_WAVELENGTH;
        let scroll = (drift.dot(dir.as_dvec2()) / f64::from(WIND_WAVELENGTH)).rem_euclid(1.0);
        (
            lean,
            k * at.dot(dir) - std::f32::consts::TAU * scroll as f32,
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn coarse_gust_keeps_its_load_when_the_target_reverses() {
        let at = |wind, time, previous| WindSample::at(wind, time, DVec2::ZERO, previous);
        let first = at(Wind::blowing(Vec3::X, 8.0), 1.0, None);
        let west = Wind::blowing(Vec3::NEG_X, 8.0);
        let turn = at(west, 1.0, Some(first));
        let mut grid = crate::wind_field::NO_GRID;
        let solver = field_gpu_at(turn, Vec3::ZERO, grid);
        assert_eq!(solver.dir[0], -1.0);
        grid[0][3] = 1.0;
        let drawn = |s| field_gpu_at(s, Vec3::ZERO, grid).dir;
        assert_eq!(drawn(turn), drawn(first));
        let [x, _, strength, _] = drawn(at(west, 1.6, Some(turn)));
        // After one relaxation time, 1/e of the original difference remains.
        assert!((x * strength - (0.8 / std::f32::consts::E - 0.4)).abs() < 1e-6);
    }
}
