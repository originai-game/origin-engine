use crate::support::{clip, skeleton};
use og_anim::*;
use og_core::glam::{Quat, Vec3};
use og_core::math::quat_from_axis_angle;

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

fn at(s: &SkeletonAsset, c: &ClipAsset, t: f32) -> Vec<Trs> {
    let mut p = Pose::rest(s);
    sample(s, c, &bind(s, c), t, NONE, &mut p);
    s.model_space(&p.nodes)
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
            &retarget(&s, &map, &s, &map, &c, &RetargetOptions { foot_ik })
                .unwrap()
                .clip,
            0.5,
        )
    };
    let sole = |p: Vec<Trs>| (p[13].translation - p[6].rotation * Vec3::Y * 0.04).y;
    assert!(sole(pose(false)) < -0.04);
    assert!(sole(pose(true)).abs() < 1e-4);
}
