use crate::support::{clip, skeleton};
use og_anim::*;
use og_core::glam::{Quat, Vec3};
use og_core::math::quat_from_axis_angle;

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
