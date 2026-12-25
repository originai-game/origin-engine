//! Simulation time: a plain value the world advances once per fixed tick.
//!
//! Game code never reads the wall clock; it reads `Time`. The tick rate is
//! the integer the game declared, and every length of time is computed from
//! it and the tick count (never accumulated, never rebuilt from a rounded
//! `dt`), so it carries no drift and is identical on every host.

use crate::Reflect;

/// The fixed-tick clock: which tick is running and the tick rate. Every
/// time is a function of the two: [`Time::dt`] for a tick's length in the
/// f32 arithmetic of a system, [`Time::seconds`] and [`Time::elapsed`] for
/// clocks, exact to f64.
#[derive(Clone, Copy, Debug, PartialEq, Reflect)]
#[reflect(name = "og.Time")]
pub struct Time {
    /// Ticks completed before the current one (0 during the first tick).
    pub tick: u64,
    /// Ticks per second, at least 1 (`GameDesc.tick`).
    #[reflect(unit = "hz", min = 1)]
    pub rate: u32,
}

impl Default for Time {
    /// 60 Hz, tick 0.
    fn default() -> Self {
        Time::from_rate(60)
    }
}

impl Time {
    /// A clock at `rate` ticks per second, at tick 0. A rate of 0 is taken as 1.
    pub fn from_rate(rate: u32) -> Self {
        Time {
            tick: 0,
            rate: rate.max(1),
        }
    }

    /// Moves to the next tick.
    pub fn advance(&mut self) {
        self.tick += 1;
    }

    /// Seconds per tick, `1 / rate` rounded once to f32: the step a system
    /// integrates by. A rate is never rebuilt from it; read `rate`.
    pub fn dt(&self) -> f32 {
        self.seconds(1) as f32
    }

    /// The length of `ticks` ticks in seconds, `ticks / rate` rounded once
    /// to f64.
    pub fn seconds(&self, ticks: u64) -> f64 {
        ticks as f64 / f64::from(self.rate.max(1))
    }

    /// Seconds of simulation before the current tick: `seconds(tick)`.
    pub fn elapsed(&self) -> f64 {
        self.seconds(self.tick)
    }
}

/// Global slow motion and hit stop: how much simulation time the modules
/// that honour it (physics, animation, flipbooks, tweens) advance per tick.
///
/// The tick itself never changes: every tick still runs every system, so the
/// UI, input and the probe keep their pace. A module reads [`TimeScale::dt`]
/// instead of [`Time::dt`]. During a hit stop (`hit_stop` ticks left) that is
/// 0; otherwise `Time::dt() * scale * pace`. The world counts `hit_stop` down and adds
/// the tick's scaled `dt` to `elapsed` after the tick's last system, so a hit
/// stop of `n` started during tick N freezes ticks N to N + n - 1.
#[derive(Clone, Copy, Debug, PartialEq, Reflect)]
#[reflect(name = "og.TimeScale")]
pub struct TimeScale {
    /// The rate of scaled time: 1 is normal, 0.5 half speed, 0 stopped.
    #[reflect(default = 1, min = 0, max = 10)]
    pub scale: f32,
    /// Ticks of hit stop left: while above 0, scaled time does not advance.
    #[reflect(name = "hitStop", unit = "ticks")]
    pub hit_stop: u32,
    /// What the slow-motion elements of the effects playing (og.Vfx) make of
    /// it: og.vfx writes it each tick, 1 while none plays. Scaled time runs at
    /// `scale * pace`; particles and effects at `scale`, as through a hit stop.
    #[reflect(default = 1, min = 0, max = 10)]
    pub pace: f32,
    /// Scaled seconds since load: the sum of every finished tick's scaled `dt`.
    #[reflect(unit = "s")]
    pub elapsed: f64,
}

/// The largest [`TimeScale::scale`].
pub const MAX_TIME_SCALE: f32 = 10.0;

impl Default for TimeScale {
    fn default() -> Self {
        TimeScale {
            scale: 1.0,
            hit_stop: 0,
            pace: 1.0,
            elapsed: 0.0,
        }
    }
}

impl TimeScale {
    /// The scaled length of the tick: 0 during a hit stop, else
    /// `time.dt() * scale * pace`.
    pub fn dt(&self, time: &Time) -> f32 {
        self.seconds(time) as f32
    }

    /// The scaled length of the tick in f64: 0 during a hit stop, else
    /// `scale * pace / rate`.
    pub fn seconds(&self, time: &Time) -> f64 {
        if self.hit_stop > 0 {
            0.0
        } else {
            f64::from(self.scale) * f64::from(self.pace) / f64::from(time.rate.max(1))
        }
    }

    /// After the tick's last system: adds its scaled length, counts the hit stop down.
    pub fn end_tick(&mut self, time: &Time) {
        self.elapsed += self.seconds(time);
        self.hit_stop = self.hit_stop.saturating_sub(1);
    }
}

/// How many time groups there are (og.TimeGroups).
pub const TIME_GROUPS: usize = 16;

/// Which time group an entity is in (og.TimeGroup): og.anim, flipbooks, 2D
/// skeletons, tweens on it and its og.nav agent advance by the global scaled
/// `dt` times its group's pace. Physics stays on the global scale.
/// Registered with a world only once a game uses it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Reflect)]
#[reflect(name = "og.TimeGroup")]
pub struct TimeGroup {
    /// The group, 0 to 15.
    #[reflect(max = 15)]
    pub group: u32,
}

/// Each time group's own slow motion and hit stop on top of the global ones
/// (og.TimeGroups), set with `og.time.setGroupScale`, `og.time.hitStop` for
/// some groups, and effects kept to them (og.Vfx.timeGroups). Registered with a world only once a game uses it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Reflect)]
#[reflect(name = "og.TimeGroups")]
pub struct TimeGroups {
    /// Per group, its scale; past the list's length 1.
    pub scales: crate::List<f32, TIME_GROUPS>,
    /// Per group, its ticks of hit stop left; past the list's length 0.
    #[reflect(name = "hitStop")]
    pub hit_stop: crate::List<u32, TIME_GROUPS>,
    /// Per group, what the slow-motion elements kept to it make of its pace
    /// ([`TimeScale::pace`]); past the list's length 1.
    pub paces: crate::List<f32, TIME_GROUPS>,
}

fn in_group<T: Copy>(list: &[T], group: u32) -> Option<T> {
    list.get(group as usize).copied()
}

/// `list` with `group` set to `value`, as the shortest list that keeps every
/// value: trailing ones equal to `rest` are implied.
fn with_group<T: crate::ListElement + Copy + PartialEq>(
    list: &crate::List<T, TIME_GROUPS>,
    group: u32,
    value: T,
    rest: T,
) -> crate::Result<crate::List<T, TIME_GROUPS>> {
    if group as usize >= TIME_GROUPS {
        return Err(crate::Error::new(
            crate::ErrorKind::Invalid,
            format!("time group {group} is outside 0..15"),
        ));
    }
    let mut all: Vec<T> = (0..TIME_GROUPS as u32)
        .map(|g| in_group(list.as_slice(), g).unwrap_or(rest))
        .collect();
    all[group as usize] = value;
    while all.last() == Some(&rest) {
        all.pop();
    }
    crate::List::from_slice(&all)
}

impl TimeGroups {
    /// Group `group`'s scale (1 past the list, and for a group past 15).
    pub fn scale(&self, group: u32) -> f32 {
        in_group(self.scales.as_slice(), group)
            .filter(|s| s.is_finite() && *s >= 0.0)
            .unwrap_or(1.0)
    }

    /// How fast group `group` moves against the global pace: 0 during its
    /// hit stop, else its scale times its slow-motion elements' pace.
    pub fn pace(&self, group: u32) -> f32 {
        if in_group(self.hit_stop.as_slice(), group).unwrap_or(0) > 0 {
            return 0.0;
        }
        self.scale(group) * in_group(self.paces.as_slice(), group).unwrap_or(1.0)
    }

    /// Starts or extends group `group`'s hit stop: it never shortens one in
    /// progress. Refused for a group past 15.
    pub fn stop(&mut self, group: u32, ticks: u32) -> crate::Result<()> {
        let left = in_group(self.hit_stop.as_slice(), group).unwrap_or(0);
        self.hit_stop = with_group(&self.hit_stop, group, left.max(ticks), 0)?;
        Ok(())
    }

    /// Sets what the slow-motion elements kept to each group make of its pace.
    pub fn set_paces(&mut self, paces: &[f32; TIME_GROUPS]) -> crate::Result<()> {
        let kept = paces.iter().rposition(|p| *p != 1.0).map_or(0, |i| i + 1);
        self.paces = crate::List::from_slice(&paces[..kept])?;
        Ok(())
    }

    /// Whether any group is in a hit stop.
    pub fn stopped(&self) -> bool {
        self.hit_stop.as_slice().iter().any(|t| *t > 0)
    }

    /// After the tick's last system: counts every group's hit stop down.
    pub fn end_tick(&mut self) {
        let mut all: Vec<u32> = self
            .hit_stop
            .as_slice()
            .iter()
            .map(|t| t.saturating_sub(1))
            .collect();
        while all.last() == Some(&0) {
            all.pop();
        }
        self.hit_stop = crate::List::from_slice(&all).unwrap_or_default();
    }

    /// Sets group `group`'s scale: refused for a group past 15 or a scale
    /// outside 0..10.
    pub fn set(&mut self, group: u32, scale: f32) -> crate::Result<()> {
        if !(scale.is_finite() && (0.0..=MAX_TIME_SCALE).contains(&scale)) {
            return Err(crate::Error::new(
                crate::ErrorKind::Invalid,
                format!("time group scale {scale} is outside 0..10"),
            ));
        }
        self.scales = with_group(&self.scales, group, scale, 1.0)?;
        Ok(())
    }
}
