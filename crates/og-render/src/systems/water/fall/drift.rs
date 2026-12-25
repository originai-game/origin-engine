//! Where the air has taken a fall's mist. Its droplets fall slower than any
//! air moves, so each has gone just as far as the air has since it left the
//! impact: what hangs `a` seconds after lies where the wind of those `a`
//! seconds blew it, and as they are lost at a steady rate the mist is a plume
//! that thins along that way. A wind that turns bends the plume from its
//! root; what is already out goes back over its own way.

use glam::Vec3;
use std::collections::VecDeque;

/// How far down its plume a mist is drawn, in the times it hangs: what is
/// left of it there is `exp(-AGE)` (water_mist.wgsl `MIST_AGE`).
pub(super) const AGE: f32 = 2.4;
/// The ages it is told at, in the same: the plume bends evenly between.
const NEAR: f32 = 0.8;

/// The way of a mist's plume: what left `a` hanging times ago is at
/// `along a + bend a²` from where it left.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(super) struct Plume {
    pub along: Vec3,
    pub bend: Vec3,
    /// How far the air has gone since the mist was first seen: its billows
    /// go with it.
    pub way: Vec3,
}

impl Plume {
    pub(super) fn at(&self, age: f32) -> Vec3 {
        (self.along + self.bend * age) * age
    }
}

/// How far the air over a fall has gone (m), by when (s).
#[derive(Debug)]
pub(super) struct Drift {
    way: VecDeque<(f64, Vec3)>,
    /// How it blew before the first.
    before: Vec3,
}

impl Drift {
    /// A mist first seen at `now`, in a wind that has blown long.
    pub(super) fn new(now: f64, wind: Vec3) -> Drift {
        Drift {
            way: VecDeque::from([(now, Vec3::ZERO)]),
            before: wind,
        }
    }

    /// The air blows at `wind` until `now`; droplets hang for `hang` seconds.
    pub(super) fn blow(&mut self, now: f64, wind: Vec3, hang: f32) {
        let (last, way) = self.way[self.way.len() - 1];
        if now < last {
            // A world gone back starts again; a frame drawn a little behind
            // the last waits.
            if last - now > 0.25 {
                *self = Drift::new(now, wind);
            }
            return;
        }
        // A frame at a time, kept a sixty-fourth of the hanging time apart.
        let n = self.way.len();
        if n > 1 && now - self.way[n - 2].0 < f64::from(hang) / 64.0 {
            self.way.pop_back();
        }
        self.way.push_back((now, way + wind * (now - last) as f32));
        let oldest = now - f64::from(AGE * hang);
        while self.way.len() > 2 && self.way[1].0 <= oldest {
            self.way.pop_front();
        }
    }

    fn at(&self, time: f64) -> Vec3 {
        let k = self.way.partition_point(|(t, _)| *t <= time);
        let Some(&(from, a)) = k.checked_sub(1).and_then(|k| self.way.get(k)) else {
            let (first, way) = self.way[0];
            return way - self.before * (first - time) as f32;
        };
        let Some(&(to, b)) = self.way.get(k) else {
            return a;
        };
        a.lerp(b, ((time - from) / (to - from)) as f32)
    }

    pub(super) fn plume(&self, hang: f32) -> Plume {
        let (now, way) = self.way[self.way.len() - 1];
        let mean = |age: f32| (way - self.at(now - f64::from(age * hang))) / age;
        let (near, far) = (mean(NEAR), mean(AGE));
        let bend = (far - near) / (AGE - NEAR);
        Plume {
            along: near - bend * NEAR,
            bend,
            way,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The plume at every age, `seconds` of a wind that turns about at 0
    /// after blowing long.
    fn after(seconds: f32) -> Vec<Vec3> {
        let (hang, step) = (3.0, 1.0 / 60.0);
        let mut drift = Drift::new(0.0, Vec3::X * 8.0);
        for k in 1..=(seconds / step).round() as i32 {
            drift.blow(f64::from(k) * f64::from(step), Vec3::X * -8.0, hang);
        }
        let plume = drift.plume(hang);
        (0..=24).map(|k| plume.at(0.1 * k as f32)).collect()
    }

    #[test]
    fn a_plume_turns_with_the_wind_and_never_jumps() {
        let steady = after(0.0);
        assert!((steady[24].x - 8.0 * 3.0 * AGE).abs() < 1e-2);
        let mut last = steady;
        for k in 1..=600 {
            let now = after(k as f32 / 60.0);
            for (a, b) in last.iter().zip(&now) {
                // No faster than four times the air between two frames.
                assert!(a.distance(*b) < 4.0 * 8.0 / 60.0, "frame {k}: {a} to {b}");
            }
            last = now;
        }
        assert!((last[24].x + 8.0 * 3.0 * AGE).abs() < 1e-2);
    }

    #[test]
    fn still_air_leaves_the_mist_where_it_is() {
        let mut drift = Drift::new(1.0, Vec3::ZERO);
        for k in 0..100 {
            drift.blow(1.0 + 0.1 * f64::from(k), Vec3::ZERO, 2.0);
        }
        assert_eq!(drift.plume(2.0), Plume::default());
    }
}
