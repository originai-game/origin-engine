//! What the move solve promises the move cook: the weapon's node stands on
//! its goal, the other hand on its grip and the feet where they are asked
//! to, a goal out of reach is missed by what is left, and the clip of the
//! solved poses plays back what was asked. A solved limb's twist bone takes
//! its share of the limb's twist unless the move keys it.

use crate::support::skeleton;
use og_anim::*;
use og_core::glam::{Quat, Vec3};
use og_core::math::quat_from_axis_angle;

const HIPS: usize = 1;
const LEFT_LEG: Limb = [4, 5, 6];
const RIGHT_LEG: Limb = [7, 8, 9];
const LEFT_ARM: Limb = [10, 11, 12];
/// Carried by the left hand, off its joint and turned against it.
const SOCKET: u32 = 13;
const RIGHT_ARM: Limb = [14, 15, 16];

/// The walker with a socket under its left hand and a right arm.
fn fighter() -> SkeletonAsset {
    let mut s = skeleton();
    let mut node = |name: &str, parent: u32, t: [f32; 3], rotation: Quat| {
        s.nodes.push(SkeletonNode {
            name: name.into(),
            parent,
            rest: Trs::new(Vec3::from(t), rotation, Vec3::ONE),
            mesh: NONE,
        });
    };
    node(
        "socket.L",
        LEFT_ARM[2],
        [0.05, -0.03, 0.02],
        quat_from_axis_angle(Vec3::new(0.3, 1.0, 0.2).normalize(), 0.7),
    );
    node("arm.R", 2, [-0.25, 0.3, 0.0], Quat::IDENTITY);
    node("forearm.R", RIGHT_ARM[0], [-0.3, 0.0, 0.0], Quat::IDENTITY);
    node("hand.R", RIGHT_ARM[1], [-0.3, 0.0, 0.0], Quat::IDENTITY);
    s
}

fn rig() -> MoveRig {
    MoveRig {
        arms: [Some((LEFT_ARM, SOCKET)), Some((RIGHT_ARM, RIGHT_ARM[2]))],
        limits: Default::default(),
        legs: [Some(LEFT_LEG), Some(RIGHT_LEG)],
        twists: MoveTwists::default(),
    }
}

fn goal(at: Vec3, rotation: Quat) -> MoveGoal {
    MoveGoal {
        hands: [Some((at, Some(rotation))), None],
        swivel: [None; 2],
        knees: [None; 2],
        poles: [None; 2],
        feet: [None; 2],
    }
}

fn near(a: Vec3, b: Vec3, tolerance: f32) {
    assert!(a.distance(b) <= tolerance, "{a} is not {b} ± {tolerance}");
}

fn same_turn(a: Quat, b: Quat) {
    assert!(a.dot(b).abs() > 1.0 - 1e-5, "{a} is not turned as {b}");
}

#[test]
fn humanoid_hinges_reject_backwards_bends_on_both_sides() {
    let s = fighter();
    let map = HumanoidMap::detect(&s);
    let limits = map.joint_limits(&s.model_space(&s.rest_pose()));
    for (limb, axis, end) in [
        (LEFT_ARM, -Vec3::Y, 145f32),
        (RIGHT_ARM, Vec3::Y, 145.),
        (LEFT_LEG, Vec3::X, 130.),
        (RIGHT_LEG, Vec3::X, 130.),
    ] {
        let limit = &limits[&limb[1]];
        let bend = |degrees: f32| quat_from_axis_angle(axis, degrees.to_radians());
        same_turn(limit.clamp(Quat::IDENTITY, bend(-20.)), Quat::IDENTITY);
        same_turn(limit.clamp(Quat::IDENTITY, bend(45.)), bend(45.));
        same_turn(limit.clamp(Quat::IDENTITY, bend(165.)), bend(end));
    }
}

#[test]
fn automatic_elbow_shares_a_grip_turn_without_moving_the_wrist() {
    let s = fighter();
    let map = HumanoidMap::detect(&s);
    let rig = MoveRig::humanoid(&s, &map, [Some(SOCKET), None]).unwrap();
    let wrist = Vec3::new(0.85, 1.6, 0.);
    let turn = quat_from_axis_angle(Vec3::X, 105f32.to_radians());
    let socket = s.nodes[SOCKET as usize].rest;
    let mut g = goal(wrist + turn * socket.translation, turn * socket.rotation);
    let mut pose = s.rest_pose();
    solve_move_tick(&s, &rig, &mut pose, &g);
    assert!(s.model_space(&pose)[12].rotation.angle_between(turn) > 0.4);
    let mut last = 0.;
    for _ in 0..10 {
        g.swivel[0] = Some(last);
        pose = s.rest_pose();
        let miss = solve_move_tick(&s, &rig, &mut pose, &g);
        near(s.model_space(&pose)[12].translation, wrist, 1e-5);
        assert!((miss.swivel[0] - last).abs() < 0.18);
        last = miss.swivel[0];
    }
    assert!(s.model_space(&pose)[12].rotation.angle_between(turn) < 0.03);
    for n in LEFT_ARM {
        let q = pose[n as usize].rotation;
        same_turn(q, rig.limits[&n].clamp(Quat::IDENTITY, q));
    }
}

#[test]
fn the_weapons_node_stands_on_its_goal_and_the_other_hand_on_its_grip() {
    let s = fighter();
    let mut pose = s.rest_pose();
    // In front of the chest, off to the left, the weapon turned on all axes.
    let at = Vec3::new(0.08, 1.42, 0.33);
    let rotation = quat_from_axis_angle(Vec3::new(1.0, -0.4, 0.6).normalize(), 1.1);
    let grip = Vec3::new(0.0, -0.11, 0.02);
    let turned = quat_from_axis_angle(Vec3::new(0.2, 0.1, 1.0).normalize(), 2.0);
    let mut g = goal(at, rotation);
    g.hands[1] = Some((at + rotation * grip, Some(rotation * turned)));
    let miss = solve_move_tick(&s, &rig(), &mut pose, &g);
    let model = s.model_space(&pose);
    near(model[SOCKET as usize].translation, at, 1e-4);
    same_turn(model[SOCKET as usize].rotation, rotation);
    let hand = model[RIGHT_ARM[2] as usize];
    near(hand.translation, at + rotation * grip, 1e-4);
    same_turn(hand.rotation, rotation * turned);
    assert!(miss.hands.iter().all(|&d| d < 1e-4), "{miss:?}");
    // Only joints turn: every bone keeps its length.
    for (i, n) in s.nodes.iter().enumerate() {
        near(pose[i].translation, n.rest.translation, 0.0);
    }
}

#[test]
fn a_goal_out_of_reach_is_missed_by_what_is_left() {
    let mut s = fighter();
    // The weapon on the hand's own joint: the arm is 0.6 long from a
    // shoulder at x 0.25, so a goal 2 m out along x is 1.4 short.
    s.nodes[SOCKET as usize].rest = Trs::IDENTITY;
    let mut pose = s.rest_pose();
    let at = Vec3::new(2.25, 1.6, 0.0);
    let miss = solve_move_tick(&s, &rig(), &mut pose, &goal(at, Quat::IDENTITY));
    assert!((miss.hands[0] - 1.4).abs() < 1e-3, "{miss:?}");
}

#[test]
fn planted_feet_stay_as_the_hips_drop_and_shift() {
    let s = fighter();
    let mut pose = s.rest_pose();
    let rest = s.model_space(&pose);
    let feet = [LEFT_LEG, RIGHT_LEG].map(|leg| rest[leg[2] as usize]);
    pose[HIPS].translation = Vec3::new(0.05, 0.88, 0.04);
    pose[HIPS].rotation = quat_from_axis_angle(Vec3::Y, 0.3);
    let mut g = goal(Vec3::new(0.3, 1.3, 0.3), Quat::IDENTITY);
    g.feet = feet.map(|f| Some((f.translation, pose[HIPS].rotation)));
    let miss = solve_move_tick(&s, &rig(), &mut pose, &g);
    let model = s.model_space(&pose);
    for (leg, foot) in [LEFT_LEG, RIGHT_LEG].iter().zip(feet) {
        near(model[leg[2] as usize].translation, foot.translation, 1e-4);
        // Turned as the hips' yaw posed it, not back to rest.
        same_turn(
            model[leg[2] as usize].rotation,
            quat_from_axis_angle(Vec3::Y, 0.3),
        );
    }
    assert!(miss.feet[0] < 1e-4 && miss.feet[1] < 1e-4, "{miss:?}");
}

/// The left hand rolls 0.8 rad about its forearm. A twist bone half way
/// along the forearm takes half of that; a keyed one is left as posed, and
/// so is one on a limb the tick does not solve.
#[test]
fn a_twist_bone_takes_its_share_of_a_solved_limbs_twist() {
    let mut s = fighter();
    let mut twist = |name: &str, parent: u32, t: [f32; 3]| {
        s.nodes.push(SkeletonNode {
            name: name.into(),
            parent,
            rest: Trs::new(Vec3::from(t), Quat::IDENTITY, Vec3::ONE),
            mesh: NONE,
        });
        s.nodes.len() as u32 - 1
    };
    let forearm = twist("forearm_twist.L", LEFT_ARM[1], [0.15, 0.0, 0.0]);
    let shin = twist("shin_twist.R", RIGHT_LEG[1], [0.0, -0.2, 0.0]);
    let twists = MoveTwists::humanoid(&s, &HumanoidMap::detect(&s));
    let mut nodes: Vec<u32> = twists.nodes().collect();
    nodes.sort();
    assert_eq!(nodes, [forearm, shin]);
    let hand_rig = |twists: &MoveTwists| MoveRig {
        arms: [Some((LEFT_ARM, LEFT_ARM[2])), None],
        twists: twists.clone(),
        ..rig()
    };
    // The elbow bends to reach; the arm's solve does not depend on how the
    // hand is turned, so the forearm's frame is read off a first solve.
    let at = Vec3::new(0.6, 1.45, 0.25);
    let mut pose = s.rest_pose();
    solve_move_tick(&s, &hand_rig(&twists), &mut pose, &goal(at, Quat::IDENTITY));
    let lower = s.model_space(&pose)[LEFT_ARM[1] as usize].rotation;
    let rolled = goal(at, lower * quat_from_axis_angle(Vec3::X, 0.8));
    let posed = quat_from_axis_angle(Vec3::Z, 0.3);

    let mut pose = s.rest_pose();
    pose[shin as usize].rotation = posed;
    let miss = solve_move_tick(&s, &hand_rig(&twists), &mut pose, &rolled);
    assert!(miss.hands[0] < 1e-4, "{miss:?}");
    let model = s.model_space(&pose);
    same_turn(model[LEFT_ARM[1] as usize].rotation, lower);
    same_turn(
        model[forearm as usize].rotation,
        lower * quat_from_axis_angle(Vec3::X, 0.4),
    );
    // The right leg has no goal: its twist bone stays as the pose has it.
    same_turn(pose[shin as usize].rotation, posed);

    let mut keyed = twists.clone();
    keyed.keep(forearm);
    let mut pose = s.rest_pose();
    pose[forearm as usize].rotation = posed;
    solve_move_tick(&s, &hand_rig(&keyed), &mut pose, &rolled);
    same_turn(pose[forearm as usize].rotation, posed);
}

/// The weapon follows a curve that is not symmetric in time or space; the
/// clip of the solved poses, tracked as `og inspect move` tracks any clip,
/// has the weapon's node where each tick asked.
#[test]
fn the_clip_of_a_solved_move_plays_back_what_each_tick_asked() {
    let s = fighter();
    let asked: Vec<(Vec3, Quat)> = (0..=24)
        .map(|k| {
            let u = k as f32 / 24.0;
            (
                // Within the arm's 0.6 of the shoulder at (0.25, 1.6, 0) throughout.
                Vec3::new(0.3 - 0.25 * u * u, 1.75 - 0.5 * u, 0.15 + 0.2 * u),
                quat_from_axis_angle(Vec3::new(1.0, 0.2, 0.0).normalize(), 0.2 + 1.7 * u * u),
            )
        })
        .collect();
    let poses: Vec<Vec<Trs>> = asked
        .iter()
        .map(|&(at, rotation)| {
            let mut pose = s.rest_pose();
            let miss = solve_move_tick(&s, &rig(), &mut pose, &goal(at, rotation));
            assert!(miss.hands[0] < 1e-4, "{miss:?}");
            pose
        })
        .collect();
    let clip = move_clip("cut", &s, &poses);
    clip.validate().unwrap();
    assert_eq!(clip.frames, 25);
    // The legs and the right arm never left rest: they have no channels.
    assert!(clip.channels.iter().all(|c| LEFT_ARM.contains(&c.node)));
    let probe = MoveProbe {
        hand: SOCKET,
        blade: [Vec3::ZERO, Vec3::Y],
        edge: Vec3::Z,
        off_hand: None,
        feet: [NONE; 2],
        arms: [[NONE; 4]; 2],
        root: HIPS as u32,
    };
    let track = track_move(&s, &clip, &probe);
    assert_eq!(track.ticks.len(), asked.len());
    for (tick, &(at, rotation)) in track.ticks.iter().zip(&asked) {
        near(tick.hand, at, 1e-4);
        same_turn(tick.hand_rotation, rotation);
        near(tick.blade_tip, at + rotation * Vec3::Y, 1e-4);
    }
}
