//! A model's own table: its collarbone follows its arm up, and shapes are
//! weighed by the pose drawn.
use crate::support::clip;
use glam::{Quat, Vec3};
use og_anim::*;
use og_bundle::format::{FollowRow, JointShapesRow, joint_shapes};
use og_core::math::quat_from_axis_angle;
use og_ecs::{Entity, World, WorldDesc};

const COLLAR: usize = 1;
const ARM: usize = 2;
const HAND: usize = 4;

/// A chest, a collarbone and an arm level along +x, with or without a table.
fn shoulder(table: bool) -> SkeletonAsset {
    let n = |name: &str, parent: u32, x: f32| SkeletonNode {
        name: name.into(),
        parent,
        rest: Trs::new(Vec3::new(x, 0.0, 0.0), Quat::IDENTITY, Vec3::ONE),
        mesh: NONE,
    };
    let mut s = SkeletonAsset {
        nodes: vec![
            n("chest", NONE, 0.0),
            n("collar", 0, 0.03),
            n("arm", 1, 0.15),
            n("fore", 2, 0.28),
            n("hand", 3, 0.26),
        ],
        ..Default::default()
    };
    s.skins.push(Skin {
        name: "body".into(),
        joints: (0..5).collect(),
        inverse_bind: vec![glam::Mat4::IDENTITY; 5],
    });
    if table {
        s.follows.push(FollowRow {
            node: 1,
            source: 2,
            share: 0.33,
            x: 1.0,
            y: 0.0,
            z: 0.0,
            up_x: 0.0,
            up_y: 1.0,
            up_z: 0.0,
        });
        s.joint_shapes.push(JointShapesRow {
            node: 2,
            mesh: 0,
            kind: joint_shapes::DIRECTIONS,
            x: 1.0,
            y: 0.0,
            z: 0.0,
            target_first: 0,
            sample_first: 0,
            sample_count: 2,
        });
        s.shape_samples = vec![[0.0, 1.0, 0.0], [0.0, 0.0, 1.0]];
    }
    s
}

/// The shoulder's pose with its arm `lift` and its collarbone `own` radians
/// up.
fn raised(s: &SkeletonAsset, lift: f32, own: f32) -> Vec<Trs> {
    let mut pose = s.rest_pose();
    pose[COLLAR].rotation = quat_from_axis_angle(Vec3::Z, own);
    pose[ARM].rotation = quat_from_axis_angle(Vec3::Z, lift - own);
    pose
}

fn collar_lift(pose: &[Trs]) -> f32 {
    let d = pose[COLLAR].rotation * Vec3::X;
    og_core::math::atan2(d.y, d.x)
}

#[test]
fn a_collarbone_makes_up_only_what_its_share_is_short_of() {
    let s = shoulder(true);
    let mut last: Option<f32> = None;
    for i in -900..=900 {
        let lift = f32::to_radians(i as f32 * 0.1);
        let mut pose = raised(&s, lift, 0.0);
        s.follow(&mut pose);
        let up = collar_lift(&pose);
        assert!(up >= -1e-5, "pressed down {up} at {lift}");
        assert!((up - 0.33 * lift.max(0.0)).abs() < 1e-3, "{up} at {lift}");
        assert!(
            last.is_none_or(|l| (up - l).abs() < 2e-3),
            "a jump at {lift}"
        );
        last = Some(up);
        let arm = pose[COLLAR].rotation * pose[ARM].rotation;
        assert!(arm.abs_diff_eq(quat_from_axis_angle(Vec3::Z, lift), 1e-5));
    }
    let after = |own: f32| {
        let mut pose = raised(&s, 1.0, own);
        s.follow(&mut pose);
        collar_lift(&pose)
    };
    assert!((after(0.2) - 0.33).abs() < 1e-3);
    assert!((after(0.5) - 0.5).abs() < 1e-5);
}

fn animated(table: bool) -> (World, AnimationSystem, Entity) {
    let mut world = World::new(&WorldDesc::default()).unwrap();
    let anim = install(&mut world).unwrap();
    anim.add_skeleton(1, shoulder(table)).unwrap();
    let raise = clip(
        "raise",
        1.0,
        &[],
        vec![(
            2,
            "arm",
            ChannelPath::Rotation,
            4,
            Box::new(|t| {
                quat_from_axis_angle(Vec3::Z, 2.4 * t - 1.2)
                    .to_array()
                    .to_vec()
            }),
        )],
    );
    anim.add_clip(10, raise).unwrap();
    let e = world
        .spawn((
            Skeleton {
                asset: 1,
                ..Default::default()
            },
            AnimationPlayer {
                fade: 0.0,
                looping: false,
                ..AnimationPlayer::new(10)
            },
        ))
        .unwrap();
    (world, anim, e)
}

#[test]
fn a_hand_with_a_target_reaches_it_from_the_lifted_shoulder() {
    let (mut world, anim, e) = animated(true);
    let target = Vec3::new(0.3, 0.42, 0.1);
    let chain = world
        .spawn((IkChain {
            skeleton: e.to_bits(),
            tip: HAND as u32,
            space: IK_MODEL,
            target,
            ..IkChain::default()
        },))
        .unwrap();
    let mut lifted = 0.0f32;
    for _ in 0..90 {
        world.step().unwrap();
        assert!(world.get::<IkChain>(chain).unwrap().reached);
        let hand = anim.node_matrix(e, 1, HAND as u32).unwrap().w_axis;
        assert!(hand.truncate().distance(target) < 2e-3);
        lifted = lifted.max(collar_lift(&anim.pose(e).unwrap()));
    }
    assert!(lifted > 0.35, "{lifted}");
}

#[test]
fn a_restored_world_draws_the_same_lift_and_shapes() {
    let (mut world, anim, e) = animated(true);
    for _ in 0..50 {
        world.step().unwrap();
    }
    let snapshot = world.snapshot();
    let before = anim.output(e).unwrap();
    assert!(before.weights_for(0)[0] > 0.0);
    world.step().unwrap();
    let next = (world.snapshot(), anim.output(e).unwrap());
    world.restore(&snapshot).unwrap();
    let again = anim.output(e).unwrap();
    assert_eq!((again.nodes, again.driven), (before.nodes, before.driven));
    world.step().unwrap();
    assert_eq!(world.snapshot(), next.0);
    assert_eq!(anim.output(e).unwrap().nodes, next.1.nodes);
    assert_eq!(anim.output(e).unwrap().driven, next.1.driven);
}

#[test]
fn a_model_without_the_table_keeps_its_clips_pose_bit_for_bit() {
    let (mut world, anim, e) = animated(false);
    for _ in 0..70 {
        world.step().unwrap();
        let pose = anim.pose(e).unwrap();
        assert_eq!(pose[COLLAR].rotation, Quat::IDENTITY);
        assert!(anim.output(e).unwrap().driven.is_empty());
    }
}

#[test]
fn a_games_pose_morph_takes_over_the_models_shape() {
    let (mut world, anim, e) = animated(true);
    for _ in 0..70 {
        world.step().unwrap();
    }
    let own = anim.output(e).unwrap().weights_for(0);
    assert!(own[0] > 0.0);
    world
        .spawn((PoseMorph {
            skeleton: e.to_bits(),
            mesh: 0,
            target: 0,
            bone: og_core::Str64::new("arm").unwrap(),
            joint: 0,
            axis: Vec3::X,
            direction: Vec3::X,
            start: 3.0,
            full: 3.1,
            disabled: false,
        },))
        .unwrap();
    world.step().unwrap();
    let out = anim.output(e).unwrap();
    assert_eq!(out.weights_for(0)[0], 0.0);
    assert_eq!(out.driven.len(), 2);
}
