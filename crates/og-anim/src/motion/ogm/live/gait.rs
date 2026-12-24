use super::Database;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Gait {
    #[default]
    Auto,
    Walk,
    Run,
    /// Replay a training trace recorded before gait conditioning.
    Unrestricted,
}

impl Gait {
    pub(super) fn select(self, previous: Self, fr: f64) -> Self {
        if self != Self::Auto {
            return self;
        }
        // At Fr 0.55 the fastest walks already lag the command by over
        // 10%. Centre the band at the end of sustained walking coverage.
        match previous {
            Self::Walk if fr < 0.37 => Self::Walk,
            Self::Run if fr > 0.31 => Self::Run,
            _ if fr >= 0.34 => Self::Run,
            _ => Self::Walk,
        }
    }
}

#[derive(Clone, Copy, Default)]
pub(super) struct Label {
    pub actual: Gait,
    pub through: Gait,
    pub enter: Gait,
}

pub(super) fn blocks(labels: &[Label]) -> Vec<u8> {
    labels
        .chunks(super::BLOCK)
        .map(|block| block.iter().fold(0, |bits, l| bits | (1 << l.enter as u8)))
        .collect()
}

pub(super) const IDLE_TICKS: usize = 120;

// Idle labels also include weight shifts and gestures. Find two seconds
// of double support close to the rig's neutral pose, even inside a stop.
pub(super) fn upright(db: &Database, neutral: &[f64]) -> Option<usize> {
    let value = |i, j: usize| f64::from(db.row(i)[j] / db.scale[j]);
    let height = db.z[db.start];
    let floor = height + value(db.start, 14).min(value(db.start, 17));
    let mut ring = [0.; IDLE_TICKS];
    let mut total = 0.;
    let mut count = 0;
    let mut best = f64::INFINITY;
    let mut choice = None;
    for i in 0..db.modes[1] {
        if i > 0 && db.ends[i - 1] == i {
            count = 0;
        }
        let stride = (value(i, 12) - value(i, 15)) / height;
        let rise = db.z[i] / height;
        if db.step[i].length() > 0.15 * super::DT
            || db.yaw[i].abs() > 0.005
            || rise < 0.96
            || stride.abs() > 0.12
            || [14, 17]
                .iter()
                .any(|&j| (db.z[i] + value(i, j) - floor).abs() > 0.025)
            || (18..24).map(|j| value(i, j).powi(2)).sum::<f64>() > 0.09
        {
            count = 0;
            continue;
        }
        let angles = &db.angles[i * db.joints..][..db.joints];
        let distance = angles
            .iter()
            .zip(neutral)
            .map(|(&x, &y)| (f64::from(x) - y).powi(2))
            .sum::<f64>();
        let slot = &mut ring[i % IDLE_TICKS];
        if count == 0 {
            total = 0.;
        } else if count >= IDLE_TICKS {
            total -= *slot;
        }
        *slot = distance + 10. * (stride * stride + 1. - rise);
        total += *slot;
        count += 1;
        if count >= IDLE_TICKS && total < best && db.valid[i + 1 - IDLE_TICKS] {
            best = total;
            choice = Some(i + 1 - IDLE_TICKS);
        }
    }
    choice
}

// A toe's height is relative to the pelvis. Calibrate the floor from the
// standing pose, then count support in a one-second window inside each take.
pub(super) fn classify(db: &Database) -> Vec<Label> {
    let mut labels = vec![Label::default(); db.modes[1]];
    let value = |i, j: usize| f64::from(db.row(i)[j] / db.scale[j]);
    let floor = db.z[db.start] + value(db.start, 14).min(value(db.start, 17));
    let mut start = 0;
    while start < labels.len() {
        let end = db.ends[start];
        let mut sums = [0.; 8];
        let mut ring = [[0.; 8]; 60];
        let mut air = false;
        let mut loose_air = false;
        for k in start..end + 30 {
            let slot = &mut ring[k % 60];
            let mut next = [0.; 8];
            if k < end {
                let mut down = 0;
                let mut airborne = true;
                for j in [0, 3] {
                    let height = db.z[k] + value(k, 14 + j);
                    let speed2 = (18 + j..21 + j).map(|v| value(k, v).powi(2)).sum::<f64>();
                    down += usize::from(height <= floor + 0.015 && speed2 < 0.75 * 0.75);
                    airborne &= !(height <= floor + 0.03 && speed2 < 1.5 * 1.5);
                }
                let stride = (value(k, 12) - value(k, 15)).abs();
                let z = db.z[k];
                next = [
                    down as f64,
                    f64::from(loose_air && airborne),
                    f64::from(air && down == 0),
                    stride,
                    z,
                    z * stride,
                    stride * stride,
                    z * z,
                ];
                air = down == 0;
                loose_air = airborne;
            }
            for j in 0..sums.len() {
                sums[j] += next[j] - slot[j];
            }
            *slot = next;
            if k < start + 30 {
                continue;
            }
            let i = k - 30;
            let n = (end.min(k + 1) - start.max((k + 1).saturating_sub(60))) as f64;
            labels[i].actual = window(sums, n);
        }
        prepare(&mut labels[start..end]);
        start = end;
    }
    labels
}

fn window(sums: [f64; 8], n: f64) -> Gait {
    let [support, loose_flight, flight, stride, z, cross, stride2, z2] = sums;
    let cov = cross * n - stride * z;
    let spread = stride2 * n - stride * stride;
    let rise = z2 * n - z * z;
    // Moments are scaled by n². Ignore sway below 2 mm at the pelvis
    // or 1 cm in foot separation before normalising the correlation.
    if spread <= (0.01 * n).powi(2) || rise <= (0.002 * n).powi(2) {
        Gait::Auto
    } else if loose_flight == 0. && cov < -0.4 * (spread * rise).sqrt() {
        Gait::Walk
    } else if support < n && flight >= n / 30. && cov > 0. {
        Gait::Run
    } else {
        Gait::Auto
    }
}

fn prepare(clip: &mut [Label]) {
    let mut last: Option<usize> = None;
    for i in 0..clip.len() {
        let gait = clip[i].actual;
        if gait == Gait::Auto {
            continue;
        }
        if let Some(j) = last
            && i - j <= 30
            && clip[j].actual == gait
        {
            for l in &mut clip[j + 1..i] {
                l.through = gait;
            }
        }
        clip[i].through = gait;
        last = Some(i);
    }
    // Reject a cut that would play an incompatible pose before the next
    // search. A short ambiguous gap is safe only for continuous playback.
    let mut next = Gait::Auto;
    let mut remaining = 0;
    for label in clip.iter_mut().rev() {
        if label.through != next {
            next = label.through;
            remaining = 0;
        }
        remaining += 1;
        if remaining < 6 {
            label.through = Gait::Auto;
        } else if remaining >= 60 {
            // A planted start can lead into either gait. Require an exit
            // that lasts through the trajectory's prediction horizon.
            label.enter = label.actual;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::{BLOCK, Bounds, Generator, Input, Limits};
    use super::*;
    use Gait::*;
    use glam::{DQuat, DVec2};
    use std::sync::Arc;

    #[test]
    fn walking_requires_motion_and_no_sustained_flight() {
        // Centred signals with equal time on either side of the mean.
        let classify = |stride: f64, z: f64, r: f64, air| {
            window(
                [
                    48.,
                    air,
                    3.,
                    0.,
                    0.,
                    60. * r * stride * z,
                    60. * stride * stride,
                    60. * z * z,
                ],
                60.,
            )
        };
        assert_eq!(classify(0.2, 0.02, -0.41, 0.), Walk);
        assert_eq!(classify(0.2, 0.02, -0.39, 0.), Auto);
        assert_eq!(classify(0.2, 0.02, -0.9, 1.), Auto);
        assert_eq!(classify(0.2, 0.001, -0.9, 0.), Auto);
        assert_eq!(classify(0.005, 0.02, -0.9, 0.), Auto);
        assert_eq!(classify(0.2, 0.02, 0.1, 1.), Run);
    }

    fn database(width: usize) -> Database {
        let features = vec![0.; width * 256];
        let mut labels = [Label::default(); 256];
        for (i, label) in labels.iter_mut().enumerate() {
            label.actual = if i < 128 { Walk } else { Run };
        }
        prepare(&mut labels);
        Database {
            limits: Limits {
                accel: 3.,
                spin: 2.,
                arc: None,
                top: 5.,
                crouch_top: None,
                retry_ticks: None,
            },
            frames: 256,
            joints: 1,
            start: 0,
            idle: None,
            ends: vec![256; 256],
            valid: vec![true; 256],
            z: vec![1.; 256],
            local: vec![DQuat::IDENTITY; 256],
            angles: (0..256).map(|i| i as f32 * 0.001).collect(),
            step: vec![DVec2::X * 0.03; 256],
            yaw: vec![0.; 256],
            bounds: features
                .chunks(BLOCK * width)
                .map(|rows| Bounds::new(rows, width))
                .collect(),
            features,
            labels: labels.to_vec(),
            entry_gaits: blocks(&labels),
            scale: vec![1.; width],
            modes: [0, 256, 256, 256, 256],
            until: vec![0; 256],
            fallen: None,
        }
    }

    #[test]
    fn idle_needs_a_complete_planted_take_and_blends_without_overriding_replay() {
        let mut db = database(24);
        db.step.fill(DVec2::ZERO);
        db.ends[..128].fill(128);
        db.angles[..128].fill(0.6);
        db.angles[128..].fill(0.);
        db.features[135 * 24 + 17] = 0.1;
        assert_eq!(upright(&db, &[0.]), Some(136));
        db.features[136 * 24 + 18] = 1.;
        db.ends[..64].fill(64);
        assert_eq!(upright(&db, &[0.]), None);
        db.features[136 * 24 + 18] = 0.;
        db.idle = upright(&db, &[0.]);
        let db = Arc::new(db);
        let mut g = Generator::new(db.clone());
        g.step(Input::default());
        assert_eq!(g.frame(), 137);
        assert!((g.pose()[7] - 0.6).abs() < 0.01);
        for _ in 0..300 {
            g.step(Input::default());
            assert!((136..256).contains(&g.frame()));
        }
        assert!(g.pose()[7].abs() < 1e-6);
        g.step(Input {
            velocity: DVec2::X,
            gait: Walk,
            ..Input::default()
        });
        assert!(g.frame() < 128);
        let mut replay = Generator::new(db);
        replay.step(Input {
            gait: Unrestricted,
            ..Input::default()
        });
        assert_eq!(replay.frame(), 1);
    }

    #[test]
    fn checkpoint_in_the_band_preserves_the_command_and_every_pose_bit() {
        let mut g = Generator::new(Arc::new(database(12)));
        let input = Input {
            velocity: DVec2::X * 1.87,
            ..Default::default()
        };
        g.step(Input {
            gait: Walk,
            ..input
        });
        g.step(input);
        let checkpoint = g.clone();
        let advance = |g: &mut Generator| {
            (0..36)
                .map(|_| {
                    g.step(input);
                    assert_eq!(g.gait, Walk);
                    (
                        g.frame(),
                        g.pose().into_iter().map(f64::to_bits).collect::<Vec<_>>(),
                    )
                })
                .collect::<Vec<_>>()
        };
        let expected = advance(&mut g);
        g.step(Input { gait: Run, ..input });
        assert!(g.frame() >= 128);
        g = checkpoint;
        assert_eq!(advance(&mut g), expected);
    }

    #[test]
    fn uncertain_frames_are_not_entries_or_bridges_between_gaits() {
        let mut labels = [Label::default(); 150];
        for label in &mut labels[..70] {
            label.actual = Walk;
        }
        for label in &mut labels[75..] {
            label.actual = Run;
        }
        labels[8].actual = Auto;
        prepare(&mut labels);
        assert_eq!(labels[8].enter, Auto);
        assert_eq!(labels[8].through, Walk);
        assert_eq!(labels[10].enter, Walk);
        assert_eq!(labels[11].enter, Auto);
        assert_eq!(labels[64].through, Walk);
        assert_eq!(labels[65].through, Auto);
        assert_eq!(labels[72].through, Auto);
        assert_eq!(labels[75].enter, Run);
    }

    #[test]
    fn auto_keeps_the_last_gait_between_switch_points() {
        assert_eq!(Auto.select(Auto, 0.34), Run);
        assert_eq!(Auto.select(Walk, 0.36), Walk);
        assert_eq!(Auto.select(Walk, 0.37), Run);
        assert_eq!(Auto.select(Run, 0.32), Run);
        assert_eq!(Auto.select(Run, 0.31), Walk);
        assert_eq!(Walk.select(Run, 1.), Walk);
        assert_eq!(Run.select(Walk, 0.1), Run);
    }
}
