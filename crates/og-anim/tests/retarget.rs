use crate::support::{clip, skeleton};
use og_anim::*;
use og_core::glam::{Quat, Vec3};
use og_core::math::quat_from_axis_angle;
use og_ecs::{World, WorldDesc};

#[test]
fn renamed_legs_use_toe_direction_or_require_a_side_anchor() {
    let mut s = crate::support::tall();
    for (i, node) in s.nodes.iter_mut().enumerate() {
        node.name = format!("joint{i}");
    }
    s.nodes[0].rest.rotation = quat_from_axis_angle(Vec3::Y, 2.8);
    let mut rig = RigAsset::default();
    let map = rig.map(&s).unwrap();
    assert_eq!(map.node("hips"), Some(1));
    assert_eq!(&map.nodes[14..22], &[10, 11, 12, 13, 14, 15, 16, 17]);
    for i in [13, 17] {
        s.nodes[i].rest.translation = Vec3::ZERO;
    }
    let e = rig.map(&s).unwrap_err();
    for hint in ["leftUpperLeg", "joint10", "joint14", "file.rig"] {
        assert!(e.reason().contains(hint));
    }
    assert_eq!(HumanoidMap::detect(&s).node("leftUpperLeg"), None);
    rig.bones.push((14, Some("joint14".into()), 0));
    assert_eq!(rig.map(&s).unwrap().node("leftFoot"), Some(16));
    rig.bones = vec![(16, Some("joint16".into()), 0)];
    assert_eq!(rig.map(&s).unwrap().node("rightUpperLeg"), Some(10));
    rig.bones.push((19, Some("joint15".into()), 0));
    assert!(rig.map(&s).is_err());
}

#[test]
fn mixed_names_resolve_below_the_right_parent_but_not_between_siblings() {
    let mut s = skeleton();
    s.nodes[12].name = "J_Bip_L_Hand".into();
    let mut other = s.nodes[12].clone();
    other.parent = 0;
    other.name = "other:LeftHand".into();
    s.nodes.push(other);
    let mut rig = RigAsset::default();
    assert_eq!(rig.map(&s).unwrap().node("leftHand"), Some(12));
    s.nodes[13].parent = 11;
    assert!(
        rig.map(&s)
            .unwrap_err()
            .reason()
            .contains("ambiguous leftHand")
    );
    rig.bones.push((9, Some("other:LeftHand".into()), 0));
    assert_eq!(rig.map(&s).unwrap().node("leftHand"), Some(13));
}

/// The legs hang from Pelvis and the spine from Waist, both on the Hip; twist
/// helpers lie on their limbs, and the feet have next to no toes.
#[test]
fn tripo_names_map_the_whole_body() {
    let mut s = SkeletonAsset::default();
    for (name, parent, at) in [
        ("Root", NONE, Vec3::ZERO),
        ("Hip", 0, Vec3::new(0., 0.48, 0.)),
        ("Pelvis", 1, Vec3::ZERO),
        ("L_Thigh", 2, Vec3::new(0.06, 0., 0.)),
        ("L_Calf", 3, Vec3::new(0., -0.22, 0.)),
        ("L_Foot", 4, Vec3::new(0., -0.25, 0.)),
        ("L_ToeBase", 5, Vec3::new(0., 0., 0.015)),
        ("L_CalfTwist01", 4, Vec3::ZERO),
        ("R_Thigh", 2, Vec3::new(-0.06, 0., 0.)),
        ("R_Calf", 8, Vec3::new(0., -0.22, 0.)),
        ("R_Foot", 9, Vec3::new(0., -0.25, 0.)),
        ("R_ToeBase", 10, Vec3::new(0., 0., 0.015)),
        ("Waist", 1, Vec3::ZERO),
        ("Spine01", 12, Vec3::new(0., 0.05, 0.)),
        ("Spine02", 13, Vec3::new(0., 0.11, 0.)),
        ("NeckTwist01", 14, Vec3::new(0., 0.09, 0.)),
        ("NeckTwist02", 15, Vec3::new(0., 0.04, 0.)),
        ("Head", 16, Vec3::new(0., 0.03, 0.)),
        ("L_Clavicle", 14, Vec3::new(0.02, 0.09, 0.)),
        ("L_Upperarm", 18, Vec3::new(0.08, 0., 0.)),
        ("L_Forearm", 19, Vec3::new(0.17, 0., 0.)),
        ("L_Hand", 20, Vec3::new(0.14, 0., 0.)),
        ("L_UpperarmTwist01", 19, Vec3::ZERO),
        ("R_Clavicle", 14, Vec3::new(-0.02, 0.09, 0.)),
        ("R_Upperarm", 23, Vec3::new(-0.08, 0., 0.)),
        ("R_Forearm", 24, Vec3::new(-0.17, 0., 0.)),
        ("R_Hand", 25, Vec3::new(-0.14, 0., 0.)),
    ] {
        s.nodes.push(SkeletonNode {
            name: name.into(),
            parent,
            rest: Trs::new(at, Quat::IDENTITY, Vec3::ONE),
            mesh: NONE,
        });
    }
    let map = RigAsset::default().map(&s).unwrap();
    assert_eq!(map.scheme, "tripo");
    assert_eq!(
        map.bones(&s),
        [
            ("hips", "Hip"),
            ("spine", "Spine01"),
            ("chest", "Spine02"),
            ("neck", "NeckTwist01"),
            ("head", "Head"),
            ("leftShoulder", "L_Clavicle"),
            ("leftUpperArm", "L_Upperarm"),
            ("leftLowerArm", "L_Forearm"),
            ("leftHand", "L_Hand"),
            ("rightShoulder", "R_Clavicle"),
            ("rightUpperArm", "R_Upperarm"),
            ("rightLowerArm", "R_Forearm"),
            ("rightHand", "R_Hand"),
            ("leftUpperLeg", "L_Thigh"),
            ("leftLowerLeg", "L_Calf"),
            ("leftFoot", "L_Foot"),
            ("leftToes", "L_ToeBase"),
            ("rightUpperLeg", "R_Thigh"),
            ("rightLowerLeg", "R_Calf"),
            ("rightFoot", "R_Foot"),
            ("rightToes", "R_ToeBase"),
        ]
    );
    let rest = s.model_space(&s.rest_pose());
    assert!(map.inspect_rest(&s, &rest).invalid_chains.is_empty());
}

fn at(s: &SkeletonAsset, c: &ClipAsset, t: f32) -> Vec<Trs> {
    let mut p = Pose::rest(s);
    sample(s, c, &bind(s, c), t, NONE, &mut p);
    s.model_space(&p.nodes)
}

#[test]
fn quadruped_keeps_limb_lengths_and_places_a_detached_paw() {
    let mut s = skeleton();
    s.skins.clear();
    s.nodes.clear();
    for (name, parent, at) in [
        ("animal:Body", NONE, Vec3::Y),
        ("Front.Leg", 0, Vec3::new(0.3, -0.5, 0.4)),
        ("Paw", 1, Vec3::NEG_Y * 0.5),
    ] {
        s.nodes.push(SkeletonNode {
            name: name.into(),
            parent,
            rest: Trs::new(at, Quat::IDENTITY, Vec3::ONE),
            mesh: NONE,
        });
    }
    let mut t = s.clone();
    t.nodes[0].name = "body".into();
    t.nodes[0].rest.translation.y = 2.;
    t.nodes[1].name = "front_leg".into();
    t.nodes[2].name = "IKFoot".into();
    t.nodes[2].parent = 0;
    let c = clip(
        "trot",
        1.,
        &[("land", 0.5)],
        vec![(
            0,
            "animal:Body",
            ChannelPath::Translation,
            3,
            Box::new(|t| vec![0., 1., t]),
        )],
    );
    let options = RetargetOptions {
        bones: vec!["Paw=IKFoot".into()],
        ..Default::default()
    };
    let result = retarget(
        &s,
        &HumanoidMap::detect(&s),
        &t,
        &HumanoidMap::detect(&t),
        &c,
        &options,
    )
    .unwrap();
    assert_eq!(result.clip.events, c.events);
    let m = at(&t, &result.clip, 0.5);
    assert!(m[0].translation.abs_diff_eq(Vec3::new(0., 2., 1.), 1e-5));
    assert!(m[1].translation.abs_diff_eq(Vec3::new(0.3, 1.5, 1.4), 1e-5));
    assert!(m[2].translation.abs_diff_eq(Vec3::new(0.6, 0., 1.8), 1e-5));
}

#[test]
fn natural_stance_keeps_hip_width_without_the_bind_spread() {
    let source = skeleton();
    let mut target = source.clone();
    target.nodes[2].rest.translation.z = -0.08;
    target.nodes[4].rest.translation.x = 0.19;
    target.nodes[5].rest.translation.x = 0.06;
    target.nodes[8].rest.translation.x = -0.04;
    let map = HumanoidMap::detect(&source);
    let hold = clip(
        "stand",
        1.,
        &[],
        vec![(
            1,
            "hips",
            ChannelPath::Rotation,
            4,
            Box::new(|_| Quat::IDENTITY.to_array().to_vec()),
        )],
    );
    for natural_stance in [false, true] {
        let options = RetargetOptions {
            natural_stance,
            ..Default::default()
        };
        let out = retarget(&source, &map, &target, &map, &hold, &options).unwrap();
        let p = at(&target, &out.clip, 0.5);
        let (left, right, spine) = if natural_stance {
            (0.19, -0.15, 0.)
        } else {
            (0.25, -0.19, -0.08)
        };
        for (joint, x) in [(6, left), (9, right)] {
            assert!((p[joint].translation.x - x).abs() < 1e-4);
        }
        assert!((p[2].translation.z - spine).abs() < 1e-5);
    }
}

#[test]
fn palm_roll_uses_the_knuckles_without_moving_the_middle_axis() {
    let mut source = skeleton();
    for (name, z) in [
        ("LeftHandIndex1", 0.03),
        ("LeftHandMiddle1", 0.),
        ("LeftHandPinky1", -0.03),
    ] {
        source.nodes.push(SkeletonNode {
            name: name.into(),
            parent: 12,
            mesh: NONE,
            rest: Trs::new(Vec3::new(0.1, 0., z), Quat::IDENTITY, Vec3::ONE),
        });
    }
    let map = HumanoidMap::detect(&source);
    let hold = clip(
        "hold",
        1.,
        &[],
        vec![(
            12,
            "hand.L",
            ChannelPath::Rotation,
            4,
            Box::new(|_| Quat::IDENTITY.to_array().to_vec()),
        )],
    );
    let rest = source.model_space(&source.rest_pose());
    let report = map.inspect_rest(&source, &rest);
    assert_eq!(report.forward, Some(Vec3::Z));
    assert_eq!(report.palms[9], Some(-Vec3::Y));
    assert!(report.invalid_chains.is_empty());
    for axis in [Vec3::Y, -Vec3::Z] {
        let mut target = source.clone();
        for n in &mut target.nodes[13..] {
            n.rest.translation = Vec3::X * 0.1 + axis * n.rest.translation.z;
        }
        let pose = retarget(
            &source,
            &map,
            &target,
            &map,
            &hold,
            &RetargetOptions::default(),
        )
        .unwrap();
        let posed = at(&target, &pose.clip, 0.5);
        for i in 13..=15 {
            assert!(posed[i].translation.distance(rest[i].translation) < 1e-5);
        }
    }
    source.nodes[13].rest.translation = Vec3::X * 0.14;
    source.nodes[15].rest.translation = Vec3::X * 0.08;
    source.nodes[6].parent = 2;
    let report = map.inspect_rest(&source, &source.model_space(&source.rest_pose()));
    assert_eq!(report.palms[9], None);
    assert_eq!(report.invalid_chains, ["leftFoot"]);
}

#[test]
fn mirrored_stride_swaps_anonymous_shins() {
    let mut s = crate::support::tall();
    for (i, node) in s.nodes.iter_mut().enumerate() {
        node.name = format!("joint{i}");
    }
    let stride = clip(
        "stride",
        1.,
        &[],
        vec![(
            11,
            "joint11",
            ChannelPath::Rotation,
            4,
            Box::new(|t| quat_from_axis_angle(Vec3::X, t).to_array().to_vec()),
        )],
    );
    let rest = s.model_space(&s.rest_pose());
    let pose = at(&s, &mirror(&s, &stride).unwrap(), 0.5);
    assert!(pose[16].translation.distance(rest[16].translation) > 0.1);
    assert!(pose[12].translation.distance(rest[12].translation) < 1e-5);
}

#[test]
fn mirror_preserves_an_asymmetric_bind_and_reflects_the_swing() {
    let mut s = skeleton();
    s.nodes[9].rest.translation = Vec3::new(0., -0.38, -0.27);
    let swing = clip(
        "swing",
        1.,
        &[],
        vec![(
            5,
            "shin.L",
            ChannelPath::Rotation,
            4,
            Box::new(|t| quat_from_axis_angle(Vec3::X, t).to_array().to_vec()),
        )],
    );
    let flip = mirror(&s, &swing).unwrap();
    let original = at(&s, &swing, 0.5);
    let mirrored = at(&s, &flip, 0.5);
    let twice = at(&s, &mirror(&s, &flip).unwrap(), 0.5);
    let rest = s.model_space(&s.rest_pose());
    assert!(
        at(&s, &flip, 0.)[9]
            .translation
            .distance(rest[9].translation)
            < 1e-5
    );
    let offset = mirrored[9].translation - mirrored[8].translation;
    let expected = original[5].rotation * s.nodes[9].rest.translation;
    assert!(offset.distance(expected) < 1e-5);
    assert!(twice[6].translation.distance(original[6].translation) < 1e-5);
    assert!(twice[9].translation.distance(original[9].translation) < 1e-5);
}

#[test]
fn mirrored_ik_keeps_a_low_stride_on_an_asymmetric_leg() {
    let source = skeleton();
    let mut target = skeleton();
    target.nodes[9].rest.translation.z = -0.12;
    let map = HumanoidMap::detect(&target);
    let stride = clip(
        "stride",
        1.,
        &[],
        vec![
            (
                1,
                "hips",
                ChannelPath::Translation,
                3,
                Box::new(|t| vec![0., 1. - 0.15 * t, 0.]),
            ),
            (
                6,
                "foot.L",
                ChannelPath::Translation,
                3,
                Box::new(|t| vec![0.08 * t, -0.45 + 0.15 * t, 0.25 * t]),
            ),
        ],
    );
    let c = retarget(
        &source,
        &map,
        &target,
        &map,
        &stride,
        &RetargetOptions::default(),
    )
    .unwrap()
    .clip;
    let mirrored = mirror_with_foot_ik(&target, &c, &map).unwrap();
    let rest = target.model_space(&target.rest_pose());
    for t in [0.25, 0.5, 0.75, 1.] {
        let pose = at(&target, &mirrored, t);
        let travel = pose[9].translation - rest[9].translation;
        assert!(travel.distance(Vec3::new(-0.08 * t, 0., 0.25 * t)) < 1e-4);
        assert!(
            (pose[9].translation.distance(pose[8].translation)
                - target.nodes[9].rest.translation.length())
            .abs()
                < 1e-5
        );
    }
}

#[test]
fn wider_bind_stance_preserves_the_source_knee_plane() {
    let source = skeleton();
    let mut target = source.clone();
    target.nodes[5].rest.translation.x = 0.08;
    target.nodes[6].rest.translation.x = 0.08;
    let map = HumanoidMap::detect(&source);
    let crouch = clip(
        "crouch",
        1.,
        &[],
        vec![
            (
                4,
                "thigh.L",
                ChannelPath::Rotation,
                4,
                Box::new(|_| quat_from_axis_angle(Vec3::X, -0.4).to_array().to_vec()),
            ),
            (
                5,
                "shin.L",
                ChannelPath::Rotation,
                4,
                Box::new(|_| quat_from_axis_angle(Vec3::X, 0.8).to_array().to_vec()),
            ),
        ],
    );
    let result = retarget(
        &source,
        &map,
        &target,
        &map,
        &crouch,
        &RetargetOptions::default(),
    )
    .unwrap();
    let pose = at(&target, &result.clip, 0.5);
    let [hip, knee, ankle] = [4, 5, 6].map(|i| pose[i].translation);
    let bend = knee - (hip + ankle) * 0.5;
    assert!(bend.z > 0.15 && bend.x.abs() < 0.001, "{bend:?}");
}

#[test]
fn a_collarbone_keeps_its_own_slope_and_takes_the_sources_swing() {
    let source = crate::support::tall();
    let mut target = source.clone();
    let (shoulder, arm) = (6, 7);
    assert_eq!(target.nodes[arm].name, "mixamorig:LeftArm");
    // The target's inner joint sits lower: its collarbone climbs to the arm.
    let along = target.nodes[arm].rest.translation;
    target.nodes[arm].rest.translation = quat_from_axis_angle(Vec3::Z, 0.4) * along;
    let rest = source.nodes[shoulder].rest.rotation;
    let swung = |by: f32| {
        clip(
            "shrug",
            1.,
            &[],
            vec![(
                shoulder as u32,
                "mixamorig:LeftShoulder",
                ChannelPath::Rotation,
                4,
                Box::new(move |_| {
                    (quat_from_axis_angle(Vec3::Z, by) * rest)
                        .to_array()
                        .to_vec()
                }),
            )],
        )
    };
    let map = HumanoidMap::detect(&source);
    let slope = |by: f32| {
        let options = RetargetOptions::default();
        let out = retarget(&source, &map, &target, &map, &swung(by), &options).unwrap();
        let pose = at(&target, &out.clip, 0.5);
        let d = pose[arm].translation - pose[shoulder].translation;
        og_core::math::atan2(d.y, d.x)
    };
    assert!((slope(0.) - 0.4).abs() < 1e-3, "{}", slope(0.));
    assert!((slope(0.2) - 0.6).abs() < 1e-3, "{}", slope(0.2));
}

#[test]
fn airborne_foot_preserves_flexion_without_pulling_down_the_support_hip() {
    let source = skeleton();
    let mut target = source.clone();
    target.nodes[6].rest.translation.z = -0.14;
    let map = HumanoidMap::detect(&source);
    let swing = clip(
        "swing",
        1.,
        &[],
        vec![
            (
                4,
                "thigh.L",
                ChannelPath::Rotation,
                4,
                Box::new(|_| quat_from_axis_angle(Vec3::X, 0.5).to_array().to_vec()),
            ),
            (
                5,
                "shin.L",
                ChannelPath::Rotation,
                4,
                Box::new(|_| quat_from_axis_angle(Vec3::X, 0.6).to_array().to_vec()),
            ),
        ],
    );
    let out = retarget(
        &source,
        &map,
        &target,
        &map,
        &swing,
        &RetargetOptions::default(),
    )
    .unwrap();
    let pose = at(&target, &out.clip, 0.5);
    let [hip, knee, ankle] = [4, 5, 6].map(|i| pose[i].translation);
    assert!((hip.y - 1.).abs() < 0.001, "{hip:?}");
    assert!(((knee - hip).angle_between(ankle - knee) - 0.6).abs() < 0.001);
    assert!((pose[9].translation.y - 0.1).abs() < 0.001);
}

#[test]
fn foot_ik_finishes_horizontal_travel_before_the_heel_lands() {
    let s = skeleton();
    let map = HumanoidMap::detect(&s);
    let c = clip(
        "landing",
        0.2,
        &[],
        vec![(
            6,
            "foot.L",
            ChannelPath::Translation,
            3,
            Box::new(|t| {
                let left = (3. - 30. * t).max(0.);
                vec![0., -0.45 + left * 0.008, -0.037 * left]
            }),
        )],
    );
    let out = retarget(&s, &map, &s, &map, &c, &RetargetOptions::default()).unwrap();
    let contact = at(&s, &out.clip, 0.1)[6].translation;
    let before = at(&s, &out.clip, 2.5 / 30.)[6].translation;
    assert!(before.y > contact.y && before.y <= contact.y + PLANT_HEIGHT);
    assert!((before.z - contact.z).abs() < 0.001);
}

#[test]
fn foot_ik_keeps_the_ball_above_ground_when_the_ankle_turns() {
    let mut s = skeleton();
    s.nodes.push(SkeletonNode {
        name: "toe.L".into(),
        parent: 6,
        rest: Trs::new(Vec3::new(0., -0.06, 0.14), Quat::IDENTITY, Vec3::ONE),
        mesh: NONE,
    });
    let map = HumanoidMap::detect(&s);
    assert_eq!(map.node("leftToes"), Some(13));
    let c = clip(
        "roll",
        1.,
        &[],
        vec![(
            6,
            "foot.L",
            ChannelPath::Rotation,
            4,
            Box::new(|t| quat_from_axis_angle(Vec3::X, t).to_array().to_vec()),
        )],
    );
    let pose = |foot_ik| {
        at(
            &s,
            &retarget(
                &s,
                &map,
                &s,
                &map,
                &c,
                &RetargetOptions {
                    foot_ik,
                    ..Default::default()
                },
            )
            .unwrap()
            .clip,
            0.5,
        )
    };
    let sole = |p: Vec<Trs>| (p[13].translation - p[6].rotation * Vec3::Y * 0.04).y;
    assert!(sole(pose(false)) < -0.04);
    assert!(sole(pose(true)).abs() < 1e-4);
}

#[test]
fn a_bent_toe_can_support_the_foot_after_the_ball_lifts() {
    let mut s = skeleton();
    for (name, parent, y, z) in [("toe.L", 6, -0.1, 0.16), ("tip.L", 13, 0., 0.08)] {
        s.nodes.push(SkeletonNode {
            name: name.into(),
            parent,
            rest: Trs::new(Vec3::new(0., y, z), Quat::IDENTITY, Vec3::ONE),
            mesh: NONE,
        });
    }
    // A 30 degree toe bend lowers the tip by 4 cm. The ankle rises
    // by exactly that much, then by another 2 cm on lift-off.
    let c = clip(
        "roll",
        1.,
        &[],
        vec![
            (
                1,
                "hips",
                ChannelPath::Translation,
                3,
                Box::new(|t| vec![0., 1. + 0.08 * t.min(0.5) + 0.04 * (t - 0.5).max(0.), 0.]),
            ),
            (
                13,
                "toe.L",
                ChannelPath::Rotation,
                4,
                Box::new(|t| {
                    quat_from_axis_angle(Vec3::X, t.min(0.5) * std::f32::consts::FRAC_PI_3)
                        .to_array()
                        .to_vec()
                }),
            ),
        ],
    );
    let plants = FootPlants::new(&s, &c, 6);
    assert!(plants.planted_at(&c, 0.));
    assert!(plants.planted_at(&c, 0.5));
    assert!(!plants.planted_at(&c, 0.95));

    // A shorter toe needs less ankle lift for the same roll.
    let mut short = s.clone();
    short.nodes[14].rest.translation.z = 0.04;
    let out = retarget(
        &s,
        &HumanoidMap::detect(&s),
        &short,
        &HumanoidMap::detect(&short),
        &c,
        &RetargetOptions::default(),
    )
    .unwrap();
    for (t, clearance) in [(0.5, 0.), (1., 0.02)] {
        let tip = at(&short, &out.clip, t)[14].translation;
        assert!((tip.y - clearance).abs() < 0.001, "{t}: {tip:?}");
    }
}

#[test]
fn low_stride_stays_free_but_a_turn_locks_the_ball_not_the_ankle() {
    let mut s = skeleton();
    s.nodes[5].rest.translation.z = 0.16;
    s.nodes[6].rest.translation.z = -0.16;
    s.nodes.push(SkeletonNode {
        name: "toe.L".into(),
        parent: 6,
        rest: Trs::new(Vec3::new(0., -0.1, 0.16), Quat::IDENTITY, Vec3::ONE),
        mesh: NONE,
    });
    let mut world = World::new(&WorldDesc::default()).unwrap();
    let anim = install(&mut world).unwrap();
    anim.add_skeleton(1, s).unwrap();
    let turn = |t: f32| quat_from_axis_angle(Vec3::Y, 3. * (t - 0.2).max(0.));
    let travel = move |t: f32| {
        let stride = t.min(0.2) * 2. + (t - 0.2).max(0.) * 0.05;
        Vec3::Z * stride + (Vec3::Z - turn(t) * Vec3::Z) * 0.16
    };
    let c = clip(
        "step then pivot",
        1.,
        &[],
        vec![
            (
                1,
                "hips",
                ChannelPath::Translation,
                3,
                Box::new(move |t| (Vec3::Y + travel(t)).to_array().to_vec()),
            ),
            (
                6,
                "foot.L",
                ChannelPath::Rotation,
                4,
                Box::new(move |t| turn(t).to_array().to_vec()),
            ),
        ],
    );
    anim.add_clip(10, c).unwrap();
    let e = world
        .spawn((
            Transform::default(),
            Skeleton {
                asset: 1,
                root_motion: ROOT_MOTION_PLANAR,
                ..Default::default()
            },
            AnimationPlayer {
                clip: 10,
                looping: false,
                ..Default::default()
            },
        ))
        .unwrap();
    let f = world
        .spawn((FootLock {
            skeleton: e.to_bits(),
            foot: 5,
            ..Default::default()
        },))
        .unwrap();
    let mut anchor = None;
    for tick in 1..=42 {
        world.step().unwrap();
        let root = world.get::<Transform>(e).unwrap().position;
        assert!(root.distance(travel(tick as f32 / 60.)) < 0.001);
        let foot = world.get::<FootLock>(f).unwrap();
        assert!(
            foot.planted,
            "the clip keeps the sole low throughout the stride"
        );
        if tick <= 12 {
            assert!(!foot.locked);
        }
        if tick >= 15 {
            assert!(foot.locked);
            let pose = anim.output(e).unwrap();
            let toe = root + pose.nodes[13].w_axis.truncate();
            assert!(toe.distance(*anchor.get_or_insert(toe)) < 0.0001);
        }
    }
}

#[test]
fn recorded_travel_uses_leg_length_and_signed_weighted_time() {
    let source = skeleton();
    let mut target = source.clone();
    for i in [5, 6, 8, 9] {
        target.nodes[i].rest.translation *= 0.75;
    }
    let mut c = clip(
        "stride",
        1. / 30.,
        &[],
        vec![(
            1,
            "hips",
            ChannelPath::Translation,
            3,
            Box::new(|_| vec![0., 1., 0.]),
        )],
    );
    c.placement.scale = 1.;
    c.placement.velocity_x = 2.;
    c.placement.velocity_z = 4.;
    c.placement.offset_x = -3.;
    c.placement.offset_z = 5.;
    c.placement.relative_yaw = 0.7;
    let map = HumanoidMap::detect(&source);
    let out = retarget(
        &source,
        &map,
        &target,
        &map,
        &c,
        &RetargetOptions::default(),
    )
    .unwrap();
    let flipped = mirror(&target, &out.clip).unwrap();
    let p = flipped.placement;
    assert!((p.offset_x - 2.25).abs() < 1e-5 && (p.offset_z - 3.75).abs() < 1e-5);
    assert_eq!(p.relative_yaw, -0.7);
    let mut world = World::new(&WorldDesc::default()).unwrap();
    let anim = install(&mut world).unwrap();
    anim.add_skeleton(1, target).unwrap();
    anim.add_clip(10, flipped).unwrap();
    for (root_motion, speed) in [
        (ROOT_MOTION_PLANAR, 6.),
        (ROOT_MOTION_PLANAR, -3.),
        (ROOT_MOTION_OFF, 2.),
    ] {
        let e = world
            .spawn((
                Transform::default(),
                Skeleton {
                    asset: 1,
                    root_motion,
                    ..Default::default()
                },
                AnimationPlayer {
                    clip: 10,
                    speed,
                    weight: 0.4,
                    ..Default::default()
                },
            ))
            .unwrap();
        world.step().unwrap();
        let delta = world.get::<Skeleton>(e).unwrap().root_delta;
        let expected = if root_motion == ROOT_MOTION_OFF {
            Vec3::ZERO
        } else {
            Vec3::new(-1.5, 0., 3.) * speed * 0.4 / 60.
        };
        assert!(delta.distance(expected) < 1e-5, "{delta} vs {expected}");
    }
}

#[test]
fn root_motion_composes_every_turn_when_a_tick_wraps_several_times() {
    let mut world = World::new(&WorldDesc::default()).unwrap();
    let anim = install(&mut world).unwrap();
    anim.add_skeleton(1, skeleton()).unwrap();
    let c = clip(
        "quarter turn",
        1. / 30.,
        &[],
        vec![
            (
                1,
                "hips",
                ChannelPath::Translation,
                3,
                Box::new(|t| vec![0., 1., t * 30.]),
            ),
            (
                1,
                "hips",
                ChannelPath::Rotation,
                4,
                Box::new(|t| {
                    quat_from_axis_angle(Vec3::Y, t * 30. * std::f32::consts::FRAC_PI_2)
                        .to_array()
                        .to_vec()
                }),
            ),
        ],
    );
    anim.add_clip(10, c).unwrap();
    for (speed, expected) in [(6., Vec3::X), (-6., Vec3::Z)] {
        let e = world
            .spawn((
                Transform::default(),
                Skeleton {
                    asset: 1,
                    root_motion: ROOT_MOTION_PLANAR,
                    ..Default::default()
                },
                AnimationPlayer {
                    clip: 10,
                    speed,
                    ..Default::default()
                },
            ))
            .unwrap();
        world.step().unwrap();
        assert!(
            world
                .get::<Skeleton>(e)
                .unwrap()
                .root_delta
                .distance(expected)
                < 1e-4
        );
    }
}

/// An ankle modelled behind the hip is part of the bind pose, not of a step:
/// kept, it sets every footfall back and bends the leg that lands.
#[test]
fn a_step_lands_as_far_ahead_of_the_hip_on_a_leg_that_slants_at_rest() {
    let source = skeleton();
    let mut target = source.clone();
    for shin in [5, 8] {
        target.nodes[shin].rest.translation.z = -0.03;
        target.nodes[shin + 1].rest.translation.z = -0.04;
    }
    let map = HumanoidMap::detect(&source);
    let swing = |a: f32| quat_from_axis_angle(Vec3::X, a).to_array().to_vec();
    // Both legs straight, one ahead and one behind, the hips as low as that
    // takes them.
    let stride = clip(
        "stride",
        1.,
        &[],
        vec![
            (
                1,
                "hips",
                ChannelPath::Translation,
                3,
                Box::new(|_| vec![0., 0.1 + 0.9 * 0.35f32.cos(), 0.]),
            ),
            (
                4,
                "thigh.L",
                ChannelPath::Rotation,
                4,
                Box::new(move |_| swing(-0.35)),
            ),
            (
                7,
                "thigh.R",
                ChannelPath::Rotation,
                4,
                Box::new(move |_| swing(0.35)),
            ),
        ],
    );
    let options = RetargetOptions::default();
    let out = retarget(&source, &map, &target, &map, &stride, &options).unwrap();
    let pose = at(&target, &out.clip, 0.5);
    for (leg, ahead) in [(4, 1.), (7, -1.)] {
        let [hip, knee, ankle] = [leg, leg + 1, leg + 2].map(|i| pose[i].translation);
        let reached = (ankle.z - hip.z) * ahead;
        assert!((reached - 0.9 * 0.35f32.sin()).abs() < 0.01, "{reached}");
        let bend = (knee - hip).angle_between(ankle - knee).to_degrees();
        assert!(bend < 8., "leg {leg} bends {bend}");
    }
}

/// The hips of a clip made in place sway over the planted foot. `off` holds
/// travel, and such a clip has none left.
#[test]
fn root_motion_off_keeps_the_sway_of_a_clip_made_in_place() {
    let mut world = World::new(&WorldDesc::default()).unwrap();
    let anim = install(&mut world).unwrap();
    anim.add_skeleton(1, skeleton()).unwrap();
    for (id, velocity, expected) in [(10, 1.5, 0.04), (11, 0., 0.)] {
        let mut c = clip(
            "walk",
            1.,
            &[],
            vec![(
                1,
                "hips",
                ChannelPath::Translation,
                3,
                Box::new(|_| vec![0., 1., 0.04]),
            )],
        );
        c.placement.velocity_z = velocity;
        anim.add_clip(id, c).unwrap();
        let e = world
            .spawn((
                Transform::default(),
                Skeleton {
                    asset: 1,
                    ..Default::default()
                },
                AnimationPlayer {
                    clip: id,
                    ..Default::default()
                },
            ))
            .unwrap();
        world.step().unwrap();
        let hips = anim.node_matrix(e, 1, 1).unwrap().w_axis;
        assert!((hips.z - expected).abs() < 1e-5, "{hips}");
        assert_eq!(world.get::<Transform>(e).unwrap().position, Vec3::ZERO);
    }
}
