//! Meta's Momentum Human Rig: its names map to the standard humanoid, its
//! procedural twist joints follow their limb (`ogTwist`), and pose drivers
//! (`ogPoseDrivers`) turn correctives on, on the synthetic MHR skeleton.

use crate::support::mhr::{mhr, mhr_twists};
use crate::support::{clip, skeleton};
use og_anim::*;
use og_bundle::format::{NodeConstraintRow, PoseDriverRow, node_constraint::TWIST};
use og_core::glam::{Quat, Vec3};
use og_core::math::quat_from_axis_angle;
use og_ecs::{World, WorldDesc};

fn node(s: &SkeletonAsset, name: &str) -> usize {
    s.node(name).unwrap() as usize
}

#[test]
fn mhr_names_map_every_standard_bone_at_the_anatomical_joints() {
    let s = mhr();
    let map = RigAsset::default().map(&s).unwrap();
    assert_eq!(map.scheme, "mhr");
    assert_eq!(map.count(), HUMAN_BONE_COUNT);
    assert_eq!(map, HumanoidMap::detect(&s));
    let bones: std::collections::BTreeMap<_, _> = map.bones(&s).into_iter().collect();
    for (bone, name) in [
        ("hips", "root"),
        ("spine", "c_spine1"),
        ("chest", "c_spine2"),
        ("upperChest", "c_spine3"),
        ("neck", "c_neck"),
        ("head", "c_head"),
        ("leftShoulder", "l_clavicle"),
        ("leftUpperArm", "l_uparm"),
        ("leftLowerArm", "l_lowarm"),
        ("leftHand", "l_wrist"),
        ("rightUpperLeg", "r_upleg"),
        ("rightLowerLeg", "r_lowleg"),
        ("rightFoot", "r_talocrural"),
        ("rightToes", "r_ball"),
        ("leftThumbMetacarpal", "l_thumb1"),
        ("leftThumbDistal", "l_thumb3"),
        ("leftLittleProximal", "l_pinky1"),
        ("rightIndexDistal", "r_index3"),
    ] {
        assert_eq!(bones[bone], name, "{bone}");
    }
    // l_ is the character's left: +X, facing +Z.
    let rest = s.model_space(&s.rest_pose());
    assert!(rest[map.node("leftHand").unwrap() as usize].translation.x > 0.5);
}

#[test]
fn a_root_above_another_rigs_hips_is_not_read_as_mhr() {
    let mut s = skeleton();
    s.nodes[0].name = "root".into();
    let map = RigAsset::default().map(&s).unwrap();
    assert_eq!(map.node("hips"), Some(1));
    assert_ne!(map.scheme, "mhr");
}

#[test]
fn mirroring_swaps_mhr_sides_including_unmapped_joints() {
    assert_eq!(
        mirror_name("l_upleg_twist1_proc").as_deref(),
        Some("r_upleg_twist1_proc")
    );
    assert_eq!(mirror_name("r_eye").as_deref(), Some("l_eye"));
    assert_eq!(mirror_name("c_head"), None);
    let s = mhr();
    let pairs = mirror_pairs(&s);
    for (l, r) in [
        ("l_subtalar", "r_subtalar"),
        ("l_wrist_twist", "r_wrist_twist"),
        ("l_pinky0", "r_pinky0"),
    ] {
        assert_eq!(pairs[node(&s, l)], node(&s, r) as u32);
    }
    assert_eq!(pairs[node(&s, "c_jaw")], node(&s, "c_jaw") as u32);
}

#[test]
fn forearm_twist_joints_take_their_share_whichever_joint_carries_it() {
    let mut s = mhr();
    mhr_twists(&mut s);
    s.validate().unwrap();
    // The hand bent 0.5 rad (swing) and turned 1 rad about the forearm.
    let turned = quat_from_axis_angle(Vec3::Z, 0.5) * quat_from_axis_angle(Vec3::X, 1.0);
    for carrier in ["l_wrist", "l_wrist_twist"] {
        let mut pose = s.rest_pose();
        pose[node(&s, carrier)].rotation = turned;
        s.apply_node_constraints(&mut pose);
        for k in 1..=4 {
            let got = pose[node(&s, &format!("l_lowarm_twist{k}_proc"))].rotation;
            let want = quat_from_axis_angle(Vec3::X, 0.2 * k as f32);
            assert!(
                got.angle_between(want) < 1e-4,
                "{carrier} twist{k}: {got:?}"
            );
        }
    }
    // A bend alone turns none of them; nor the other arm's.
    let mut pose = s.rest_pose();
    pose[node(&s, "l_wrist")].rotation = quat_from_axis_angle(Vec3::Z, 0.9);
    s.apply_node_constraints(&mut pose);
    for name in ["l_lowarm_twist4_proc", "r_lowarm_twist4_proc"] {
        assert!(pose[node(&s, name)].rotation.angle_between(Quat::IDENTITY) < 1e-5);
    }
}

#[test]
fn upper_arm_twist_joints_undo_the_bones_own_twist_towards_the_shoulder() {
    let mut s = mhr();
    mhr_twists(&mut s);
    let (uparm, clavicle) = (node(&s, "l_uparm"), node(&s, "l_clavicle"));
    let swing = quat_from_axis_angle(Vec3::Z, 0.5);
    let mut pose = s.rest_pose();
    pose[uparm].rotation =
        s.nodes[uparm].rest.rotation * swing * quat_from_axis_angle(Vec3::X, 0.8);
    s.apply_node_constraints(&mut pose);
    let model = s.model_space(&pose);
    // At the shoulder the arm only swings; halfway it keeps half its twist.
    let untwisted = model[clavicle].rotation * s.nodes[uparm].rest.rotation * swing;
    let at = |k: usize| node(&s, &format!("l_uparm_twist{k}_proc"));
    assert!(model[at(0)].rotation.angle_between(untwisted) < 1e-4);
    let half = untwisted * quat_from_axis_angle(Vec3::X, 0.4);
    assert!(model[at(2)].rotation.angle_between(half) < 1e-4);
    assert!(pose[at(4)].rotation.angle_between(Quat::IDENTITY) < 1e-6);
}

#[test]
fn a_twist_source_must_lie_on_the_limb() {
    let mut s = mhr();
    s.constraints.push(NodeConstraintRow {
        node: s.node("l_lowarm_twist1_proc").unwrap(),
        source: s.node("r_wrist").unwrap(),
        kind: TWIST,
        axis: 1,
        weight: 0.2,
    });
    assert!(s.validate().is_err());
    s.constraints[0].source = s.node("l_wrist").unwrap();
    s.constraints[0].weight = -1.5;
    assert!(s.validate().is_err());
}

fn elbow_driver(s: &SkeletonAsset, target: u32, rotation: Quat) -> PoseDriverRow {
    PoseDriverRow {
        mesh: 0,
        target,
        node: s.node("l_lowarm").unwrap(),
        x: rotation.x,
        y: rotation.y,
        z: rotation.z,
        w: rotation.w,
        cone: std::f32::consts::FRAC_PI_2,
    }
}

#[test]
fn pose_drivers_ease_a_corrective_in_on_top_of_its_weight() {
    let mut s = mhr();
    // The elbow folded a quarter turn, forearm forwards.
    let bent = quat_from_axis_angle(-Vec3::Y, std::f32::consts::FRAC_PI_2);
    s.pose_drivers.push(elbow_driver(&s, 1, bent));
    s.validate().unwrap();
    let elbow = node(&s, "l_lowarm");
    let weights_at = |angle: f32, mesh: u32| {
        let mut pose = s.rest_pose();
        pose[elbow].rotation = quat_from_axis_angle(-Vec3::Y, angle);
        let mut w = [0.25; 3];
        s.drive_morphs(&pose, mesh, &mut w);
        w
    };
    let f = std::f32::consts::FRAC_PI_2;
    assert_eq!(weights_at(0.0, 0), [0.25; 3]);
    let half = weights_at(f * 0.5, 0);
    assert!((half[1] - 0.75).abs() < 1e-4, "{half:?}");
    let full = weights_at(f, ALL_MESHES);
    assert!((full[1] - 1.25).abs() < 1e-4 && full[0] == 0.25, "{full:?}");
    // Past the target the corrective eases out again; another mesh is untouched.
    let past = weights_at(f * 1.5, 0);
    assert!((past[1] - 0.75).abs() < 1e-4, "{past:?}");
    assert_eq!(weights_at(f, 1), [0.25; 3]);
    s.pose_drivers[0].cone = 0.0;
    assert!(s.validate().is_err());
}

#[test]
fn the_tick_twists_and_drives_correctives_without_blendshapes() {
    let mut s = mhr();
    mhr_twists(&mut s);
    // On at rest, so the output carries it without any clip of weights.
    s.pose_drivers.push(elbow_driver(&s, 2, Quat::IDENTITY));
    let (wrist, twist) = (node(&s, "l_wrist"), node(&s, "l_lowarm_twist2_proc"));
    let mut world = World::new(&WorldDesc::default()).unwrap();
    let anim = install(&mut world).unwrap();
    let turn = |t: f32| quat_from_axis_angle(Vec3::X, t).to_array().to_vec();
    let c = clip(
        "turn",
        1.0,
        &[],
        vec![(
            wrist as u32,
            "l_wrist",
            ChannelPath::Rotation,
            4,
            Box::new(turn),
        )],
    );
    anim.add_skeleton(1, s).unwrap();
    anim.add_clip(10, c).unwrap();
    let e = world
        .spawn((
            Transform::default(),
            Skeleton {
                asset: 1,
                ..Default::default()
            },
            AnimationPlayer {
                clip: 10,
                looping: false,
                ..Default::default()
            },
        ))
        .unwrap();
    for _ in 0..30 {
        world.step().unwrap();
    }
    let out = anim.output(e).unwrap();
    assert_eq!((out.mesh, out.weights[2]), (0, 1.0));
    // og.anim hands the forearm's turn to l_wrist_twist (a twist joint
    // the clip does not key); twist2 still has 0.4 of the whole turn.
    let pose = anim.pose(e).unwrap();
    let carrier = node(&anim.skeleton(1).unwrap(), "l_wrist_twist");
    assert!(pose[carrier].rotation.angle_between(Quat::IDENTITY) > 0.3);
    let turned = pose[carrier].rotation * pose[wrist].rotation;
    let angle =
        2.0 * og_core::math::atan2(Vec3::new(turned.x, turned.y, turned.z).length(), turned.w);
    assert!(angle > 0.3);
    let rotation = pose[twist].rotation;
    let want = quat_from_axis_angle(Vec3::X, 0.4 * angle);
    assert!(rotation.angle_between(want) < 1e-3, "{rotation:?} {want:?}");
}

#[test]
fn another_rigs_clip_lands_on_mhr_joints_and_leaves_driven_twists_to_their_drivers() {
    let source = skeleton();
    let mut target = mhr();
    mhr_twists(&mut target);
    // The walker's left forearm turns about its bone (+X) and bends.
    let bend = |t: f32| {
        (quat_from_axis_angle(Vec3::Z, t) * quat_from_axis_angle(Vec3::X, t))
            .to_array()
            .to_vec()
    };
    let c = clip(
        "reach",
        1.0,
        &[],
        vec![(11, "forearm.L", ChannelPath::Rotation, 4, Box::new(bend))],
    );
    let maps = (HumanoidMap::detect(&source), HumanoidMap::detect(&target));
    let out = retarget(
        &source,
        &maps.0,
        &target,
        &maps.1,
        &c,
        &RetargetOptions::default(),
    )
    .unwrap();
    let keyed = |name: &str| out.clip.channels.iter().any(|ch| ch.node_name == name);
    assert!(keyed("l_lowarm") && keyed("l_wrist_twist"));
    assert!(!keyed("l_lowarm_twist2_proc") && !keyed("l_uparm_twist0_proc"));
}
