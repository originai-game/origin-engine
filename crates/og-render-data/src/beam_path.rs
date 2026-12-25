//! The way a beam takes between its two ends ([`BeamPath`]): straight, or
//! the jagged, forking way of lightning. A pure function of its numbers,
//! its seed and the time.

use crate::particles::{hash_seed, noise1};
use glam::{Quat, Vec3};
use std::f32::consts::{PI, TAU};

/// Forks on one beam at most.
pub const MAX_FORKS: u32 = 16;

/// How a beam gets from its start to its end.
#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct BeamPath {
    /// Straight runs it is made of (1 straight; more to jitter).
    pub segments: u32,
    /// How far it strays sideways, in metres.
    pub jitter: f32,
    /// New paths a second (0 keeps one; at most one a tick).
    pub jitter_rate: f32,
    /// Side branches, which taper to nothing in the air.
    pub forks: u32,
}

impl Default for BeamPath {
    fn default() -> Self {
        BeamPath {
            segments: 1,
            jitter: 0.0,
            jitter_rate: 60.0,
            forks: 0,
        }
    }
}

/// One line of a beam: itself, then its forks.
#[derive(Clone, Debug, PartialEq)]
pub struct BeamLine {
    pub joints: Vec<Vec3>,
    /// Where along the whole beam it runs, root and tip (0 to 1), so a
    /// material that grows by its life reaches a fork when it reaches its root.
    pub life: [f32; 2],
    /// Its width at the root, a share of the beam's.
    pub width: f32,
    /// Whether it narrows to a point at its tip.
    pub tapers: bool,
}

/// The seed's value `n`, 0 to 1.
fn unit(seed: u32, n: u32) -> f32 {
    og_core::hash::unit24(hash_seed(u64::from(seed) << 32 | u64::from(n)))
}

/// Two directions across `dir`.
fn across(dir: Vec3) -> (Vec3, Vec3) {
    let helper = if dir.y.abs() < 0.99 { Vec3::Y } else { Vec3::X };
    let side = dir.cross(helper).normalize();
    (side, dir.cross(side))
}

/// Joints from `start` to `end`, straying up to `jitter` between them.
fn jagged(start: Vec3, end: Vec3, segments: u32, jitter: f32, seed: u32) -> Vec<Vec3> {
    let axis = end - start;
    let (side, up) = across(axis.normalize_or(Vec3::Y));
    (0..=segments)
        .map(|i| {
            let f = i as f32 / segments as f32;
            let mut p = start + axis * f;
            if jitter > 0.0 && i > 0 && i < segments {
                // Zero at the ends, a sine envelope between. Finer kinks
                // come in as there are segments to draw them.
                let (mut a, mut b) = (0.0, 0.0);
                for (waves, share, stream) in [(5.0, 1.0, 0u32), (13.0, 0.45, 1), (31.0, 0.2, 2)] {
                    if stream > 0 && (segments as f32) < waves * 1.5 {
                        break;
                    }
                    let seed = seed ^ stream.wrapping_mul(0x9e37_79b9);
                    a += share * noise1(f * waves, seed);
                    b += share * noise1(f * waves + 17.0, seed);
                }
                p += (side * a + up * b) * (jitter * og_core::math::sin_cos(f * PI).0);
            }
            p
        })
        .collect()
}

impl BeamPath {
    /// What is wrong with its numbers, and what to write instead.
    pub fn wrong(&self) -> Option<&'static str> {
        if !self.jitter.is_finite() || self.jitter < 0.0 {
            Some("a negative jitter: write 0 or more metres")
        } else if !self.jitter_rate.is_finite() || self.jitter_rate < 0.0 {
            Some("a negative jitterRate: write 0 or more new paths a second")
        } else if !(1..=256).contains(&self.segments) {
            Some("too few or too many segments: write 1 to 256")
        } else if self.forks > MAX_FORKS {
            Some("too many forks: write 0 to 16")
        } else if self.forks > 0 && self.segments < 4 {
            Some("forks on a beam with no joints to leave from: write segments of 4 or more")
        } else {
            None
        }
    }

    /// The beam from `start` to `end` at `tick`, itself first.
    pub fn lines(
        &self,
        start: Vec3,
        end: Vec3,
        seed: u64,
        tick: u64,
        tick_rate: f32,
    ) -> Vec<BeamLine> {
        let segments = self.segments.clamp(1, 256);
        let rate = f64::from(self.jitter_rate.clamp(0.0, tick_rate));
        let path = (tick as f64 * rate / f64::from(tick_rate)).floor() as u64;
        let seed = hash_seed(seed) ^ (path as u32).wrapping_mul(0x85eb_ca6b);
        let mut lines = vec![BeamLine {
            joints: jagged(start, end, segments, self.jitter, seed),
            life: [0.0, 1.0],
            width: 1.0,
            tapers: false,
        }];
        let whole = start.distance(end).max(1e-6);
        let forks = if segments < 4 { 0 } else { self.forks };
        for i in 0..forks.min(MAX_FORKS) {
            let seed = seed ^ hash_seed(u64::from(i) + 1);
            // One in three grows from a fork before it, the rest from the beam.
            let from = match lines.len() as u32 - 1 {
                n if n > 0 && unit(seed, 0) < 0.33 => 1 + (unit(seed, 1) * n as f32) as usize,
                _ => 0,
            };
            let parent = &lines[from.min(lines.len() - 1)];
            let last = parent.joints.len() - 1;
            // Spread over the beam rather than bunched where chance puts them.
            let place = if from == 0 {
                (i as f32 + unit(seed, 2)) / forks as f32
            } else {
                unit(seed, 2)
            };
            let k = (1 + (place * 0.85 * last as f32) as usize).min(last - 1);
            let root = parent.joints[k];
            let f = k as f32 / last as f32;
            let life = parent.life[0] + (parent.life[1] - parent.life[0]) * f;
            let dir = (parent.joints[last] - parent.joints[0]).normalize_or(Vec3::Y);
            let (side, up) = across(dir);
            let (s, c) = og_core::math::sin_cos(unit(seed, 3) * TAU);
            let lean = (22.0 + 34.0 * unit(seed, 4)).to_radians();
            let heading = Quat::from_axis_angle(side * c + up * s, lean) * dir;
            let left = whole * (1.0 - life);
            let reach = left.min(whole * 0.6) * (0.3 + 0.45 * unit(seed, 5));
            let share = reach / whole;
            let runs = ((segments as f32 * share).ceil() as u32).max(3);
            lines.push(BeamLine {
                joints: jagged(
                    root,
                    root + heading * reach,
                    runs,
                    self.jitter * (0.25 + 0.75 * share),
                    hash_seed(u64::from(seed)),
                ),
                life: [life, (life + share).min(1.0)],
                width: parent.width * 0.6 * if parent.tapers { 1.0 - f } else { 1.0 },
                tapers: true,
            });
        }
        lines
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const BOLT: BeamPath = BeamPath {
        segments: 32,
        jitter: 0.4,
        jitter_rate: 12.0,
        forks: 6,
    };

    /// What a game aims and a material reads: the bolt ends where it was
    /// told whatever its path, each fork leaves from a line drawn before it,
    /// and its life starts at the share of the beam it leaves from.
    #[test]
    fn a_bolt_keeps_its_ends_and_its_forks_grow_from_it() {
        let (a, b) = (Vec3::new(1.0, 9.0, 0.0), Vec3::new(-2.0, 0.0, 3.0));
        for seed in 0..40 {
            let lines = BOLT.lines(a, b, seed, 0, 60.0);
            assert_eq!(lines.len(), 7);
            assert_eq!((lines[0].joints[0], lines[0].joints[32]), (a, b));
            for (i, fork) in lines.iter().enumerate().skip(1) {
                let root = fork.joints[0];
                assert!(
                    lines[..i].iter().any(|l| l.joints.contains(&root)),
                    "seed {seed}: fork {i} hangs in the air"
                );
                if let Some(k) = lines[0].joints.iter().position(|&p| p == root) {
                    assert!((fork.life[0] - k as f32 / 32.0).abs() < 1e-6);
                }
                assert!(fork.life[0] < fork.life[1] && fork.life[1] <= 1.0);
                assert!(fork.width < 1.0);
            }
        }
    }

    /// 12 paths a second hold for 5 ticks of 60 each; 0 holds for good, and
    /// a rate past the tick's changes every tick.
    #[test]
    fn a_path_holds_for_its_time() {
        let at = |rate, tick| {
            let path = BeamPath {
                jitter_rate: rate,
                ..BOLT
            };
            path.lines(Vec3::ZERO, Vec3::Y, 7, tick, 60.0)
        };
        assert_eq!(at(12.0, 10), at(12.0, 14));
        assert_ne!(at(12.0, 14), at(12.0, 15));
        assert_eq!(at(0.0, 0), at(0.0, 100_000));
        assert_ne!(at(500.0, 3), at(500.0, 4));
    }
}
