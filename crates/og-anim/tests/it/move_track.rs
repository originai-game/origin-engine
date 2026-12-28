//! What `track_move` promises `og inspect move` and the move cook: a
//! blade's speed, turn and edge, the other hand's grip, foot plants and
//! slip with and without the root's travel, elbow flips and wrist bend.

use crate::support::{ChannelFn, clip, skeleton};
use og_anim::*;
use og_core::glam::Vec3;
use og_core::math::{acos, cos, quat_from_axis_angle, sin};

const HIPS: u32 = 1;
const HEAD: u32 = 3;
/// No finger: the wrist is measured from rest.
const ARM: [u32; 4] = [10, 11, 12, NONE];

fn probe() -> MoveProbe {
    MoveProbe {
        hand: ARM[2],
        // One metre of blade along the arm, the edge the way it swings.
        blade: [Vec3::ZERO, Vec3::X],
        edge: Vec3::Y,
        off_hand: Some((HEAD, Vec3::ZERO)),
        feet: [6, 9],
        arms: [ARM, [NONE; 4]],
        root: HIPS,
    }
}

fn turn(node: u32, name: &'static str, axis: Vec3, angle: fn(f32) -> f32) -> ChannelFn<'static> {
    (
        node,
        name,
        ChannelPath::Rotation,
        4,
        Box::new(move |t| quat_from_axis_angle(axis, angle(t)).to_array().to_vec()),
    )
}

fn near(a: f32, b: f32, tolerance: f32) {
    assert!((a - b).abs() <= tolerance, "{a} is not {b} ± {tolerance}");
}

/// The straight arm swings 90° about Z from 0.2 s to 0.5 s, 10° per 30 Hz
/// frame, so 5° per tick over ticks 13..=30, the tip 1.6 m from the
/// shoulder. The hips, the root here, carry the legs 0.3 m along Z.
#[test]
fn a_swing_reads_as_its_speed_turn_window_and_edge() {
    let s = skeleton();
    let c = clip(
        "swing",
        1.0,
        &[],
        vec![
            turn(ARM[0], "arm.L", Vec3::Z, |t| {
                ((t - 0.2) / 0.3).clamp(0.0, 1.0) * std::f32::consts::FRAC_PI_2
            }),
            (
                HIPS,
                "hips",
                ChannelPath::Translation,
                3,
                Box::new(|t| vec![0.0, 1.0, 0.3 * t]),
            ),
        ],
    );
    let track = track_move(&s, &c, &probe());
    let f = track.facts();
    assert_eq!(f.ticks, 60);
    assert_eq!(track.ticks.len(), 61);
    let swing = 2.0 * 1.6 * sin(2.5f32.to_radians()) * 60.0;
    let speed = (swing * swing + 0.3 * 0.3).sqrt();
    near(f.tip_speed_peak, speed, 1e-3);
    near(f.turn_peak, 5.0, 1e-3);
    near(f.turn_change, 5.0, 1e-3);
    assert_eq!(f.window, Some([13, 30]));
    // The edge is square to the blade: 2.5° off the chord in the swing's
    // plane, then tilted by the travel across it.
    let off = acos(cos(2.5f32.to_radians()) * swing / speed).to_degrees();
    near(f.window_edge_off, off, 1e-2);
    assert!(f.still.is_empty(), "{:?}", f.still);
    // A turn goes nowhere along the blade.
    near(f.thrust_peak, 0.0, 1e-3);
    assert!(!f.loops);
    // Head (0, 1.7, 0) to the hand at rest (0.85, 1.6, 0).
    near(f.off_hand_peak, (0.85f32 * 0.85 + 0.01).sqrt(), 1e-5);
    assert_eq!(f.off_hand_peak_tick, 0);
    near(f.root_peak, 0.3, 1e-5);
    near(f.root_net, 0.3, 1e-5);
    for foot in f.feet {
        assert_eq!(foot.planted, 61);
        near(foot.slip, 0.3, 1e-5);
        near(foot.slip_in_place, 0.0, 1e-5);
    }
    // The other edge first: the back leads.
    let back = MoveProbe {
        edge: -Vec3::Y,
        ..probe()
    };
    near(
        track_move(&s, &c, &back).facts().window_edge_off,
        180.0 - off,
        1e-2,
    );
}

/// The elbow bends through straight to the other side, the wrist swings to
/// 40° while it twists, and the left thigh lifts its foot 0.01 rad per tick from tick 30:
/// 0.9 m of leg is 4.5 mm up at 0.10 rad and 5.4 mm at 0.11.
#[test]
fn a_body_reads_as_its_elbow_wrist_and_plants() {
    let s = skeleton();
    let c = clip(
        "body",
        1.0,
        &[],
        vec![
            turn(ARM[1], "forearm.L", Vec3::Z, |t| 0.5 - t),
            (
                ARM[2],
                "hand.L",
                ChannelPath::Rotation,
                4,
                // Twisting about the arm as it swings: only the swing counts.
                Box::new(|t| {
                    (quat_from_axis_angle(Vec3::Y, t * 40f32.to_radians())
                        * quat_from_axis_angle(Vec3::X, t))
                    .to_array()
                    .to_vec()
                }),
            ),
            turn(4, "thigh.L", Vec3::X, |t| (t - 0.5).max(0.0) * 0.6),
        ],
    );
    let f = track_move(&s, &c, &probe()).facts();
    assert_eq!(f.arms[0].elbow_flips, 1);
    near(f.arms[0].wrist_peak, 40.0, 1e-2);
    assert_eq!(f.arms[0].wrist_peak_tick, 60);
    assert_eq!(f.arms[1], ArmFacts::default());
    assert_eq!(f.feet[0].planted, 41);
    assert_eq!(
        (f.feet[0].slip_tick, f.feet[0].slip_in_place_tick),
        (40, 40)
    );
    near(f.feet[0].slip, 0.9 * sin(0.1), 1e-4);
    near(f.feet[0].slip_in_place, f.feet[0].slip, 1e-6);
    assert_eq!(f.feet[1].planted, 61);
    near(f.feet[1].slip, 0.0, 1e-6);
    near(f.root_peak, 0.0, 1e-6);
}

/// The hips carry the level blade 0.4 m point first from 0.2 s to 0.4 s,
/// 2 m/s over ticks 13..=24, hold it there until 0.6 s, and bring it back
/// by the end at half that speed.
#[test]
fn a_thrust_reads_along_the_blade_and_ends_where_it_began() {
    let s = skeleton();
    let c = clip(
        "thrust",
        1.0,
        &[],
        vec![(
            HIPS,
            "hips",
            ChannelPath::Translation,
            3,
            Box::new(|t| {
                let out = ((t - 0.2) / 0.2).clamp(0.0, 1.0);
                let back = ((t - 0.6) / 0.4).clamp(0.0, 1.0);
                vec![0.4 * (out - back), 1.0, 0.0]
            }),
        )],
    );
    let f = track_move(&s, &c, &probe()).facts();
    near(f.thrust_peak, 2.0, 1e-4);
    assert_eq!(f.thrust_window, Some([13, 24]));
    near(f.tip_speed_peak, 2.0, 1e-4);
    assert_eq!(f.window, Some([13, 24]));
    near(f.turn_peak, 0.0, 1e-4);
    // The wait before it starts is not in the move; the hold is.
    assert_eq!(f.still, vec![[25, 36]]);
    near(f.root_peak, 0.4, 1e-5);
    near(f.root_net, 0.0, 1e-5);
    assert!(f.loops);
}
