use crate::support::{ChannelFn, clip, skeleton};
use og_anim::*;
use og_core::glam::Vec3;
use og_ecs::{World, WorldDesc};

fn held(path: ChannelPath, value: Vec<f32>) -> ChannelFn<'static> {
    (
        1,
        "hips",
        path,
        value.len() as u32,
        Box::new(move |_| value.clone()),
    )
}

#[test]
fn constant_channels_match_repeated_frames_bit_for_bit() {
    let s = skeleton();
    let mut dense = clip(
        "hold",
        0.1,
        &[],
        vec![
            held(ChannelPath::Translation, vec![-0., 2., -3.]),
            held(ChannelPath::Rotation, vec![0.1, -0.3, 0.4, 0.86]),
            held(ChannelPath::Scale, vec![2., 0.75, 1.]),
        ],
    );
    let mut compact = dense.clone();
    for ch in &mut compact.channels {
        ch.samples = Samples::Constant((0..ch.lanes as usize).map(|k| ch.lane(0, k)).collect());
    }
    let binding = bind(&s, &dense);
    for step in [false, true] {
        for ch in dense.channels.iter_mut().chain(&mut compact.channels) {
            ch.step = step;
        }
        for t in [0., 0.01, 0.045, 0.1] {
            let bits = |c: &ClipAsset| {
                let mut p = Pose::rest(&s);
                sample(&s, c, &binding, t, NONE, &mut p);
                let v = p.nodes[1];
                (
                    v.translation.to_array().map(f32::to_bits),
                    v.rotation.to_array().map(f32::to_bits),
                    v.scale.to_array().map(f32::to_bits),
                )
            };
            assert_eq!(bits(&compact), bits(&dense));
        }
    }
}

#[test]
fn partial_clips_only_overwrite_the_bound_components_of_each_pose() {
    let s = skeleton();
    let mut a = clip(
        "a",
        1.,
        &[],
        vec![
            held(ChannelPath::Translation, vec![1., 2., 3.]),
            (
                1,
                "hips",
                ChannelPath::Scale,
                3,
                Box::new(|t| vec![1. + t, 1., 1.]),
            ),
        ],
    );
    a.channels[0].samples = Samples::Constant(vec![1., 2., 3.]);
    let mut b = a.clone();
    b.channels.truncate(1);
    b.channels[0].samples = Samples::Constant(vec![4., 5., 6.]);
    let mut first = Pose::rest(&s);
    let mut second = Pose::rest(&s);
    sample(&s, &a, &[1, 1], 0.5, NONE, &mut first);
    sample(&s, &a, &[2, NONE], 0.75, NONE, &mut second);
    assert_eq!(second.nodes[1], s.nodes[1].rest);
    assert_eq!(second.nodes[2].translation, Vec3::new(1., 2., 3.));
    sample(&s, &b, &[1], 0.5, NONE, &mut first);
    assert_eq!(first.nodes[1].translation, Vec3::new(4., 5., 6.));
    assert_eq!(first.nodes[1].scale, Vec3::new(1.5, 1., 1.));
    sample(&s, &a, &[1, 1], 0., NONE, &mut first);
    assert_eq!(first.nodes[1].translation, Vec3::new(1., 2., 3.));
    assert_eq!(first.nodes[1].scale, Vec3::ONE);
}

#[test]
fn switching_one_player_resets_missing_tracks_without_touching_its_peer() {
    let mut world = World::new(&WorldDesc::default()).unwrap();
    let anim = install(&mut world).unwrap();
    let s = skeleton();
    let rest = s.nodes[2].rest;
    anim.add_skeleton(1, s).unwrap();
    for (id, path) in [(10, ChannelPath::Translation), (11, ChannelPath::Scale)] {
        let mut c = clip(
            "hold",
            1.,
            &[],
            vec![(2, "spine", path, 3, Box::new(|_| vec![2., 3., 4.]))],
        );
        c.channels[0].samples = Samples::Constant(vec![2., 3., 4.]);
        anim.add_clip(id, c).unwrap();
    }
    let rig = Skeleton {
        asset: 1,
        ..Skeleton::default()
    };
    let player = |clip| AnimationPlayer {
        fade: 0.,
        ..AnimationPlayer::new(clip)
    };
    let a = world.spawn((rig, player(10))).unwrap();
    let b = world.spawn((rig, player(10))).unwrap();
    world.step().unwrap();
    let initial = anim.pose(a).unwrap()[2];
    assert_eq!(initial.translation, Vec3::new(2., 3., 4.));
    world.insert(a, player(11)).unwrap();
    world.step().unwrap();
    assert_eq!(
        anim.pose(a).unwrap()[2],
        Trs {
            scale: initial.translation,
            ..rest
        }
    );
    assert_eq!(anim.pose(b).unwrap()[2], initial);
}

#[test]
fn pose_morph_drives_only_its_slot_even_on_held_ticks() {
    use og_core::math::{quat_from_axis_angle, quat_from_rotation_arc};
    let mut world = World::new(&WorldDesc::default()).unwrap();
    let anim = install(&mut world).unwrap();
    let asset = skeleton();
    anim.add_skeleton(1, asset.clone()).unwrap();
    let a = world
        .spawn((
            Skeleton {
                asset: 1,
                update_every: 10,
                ..Default::default()
            },
            Blendshapes {
                mesh: -1,
                w0: 0.71,
                ..Default::default()
            },
        ))
        .unwrap();
    let d = PoseMorph {
        skeleton: a.to_bits(),
        mesh: 0,
        target: 0,
        bone: og_core::Str64::new("arm.L").unwrap(),
        joint: 99,
        axis: Vec3::X,
        direction: Vec3::Z,
        start: 1.2,
        full: 0.2,
        disabled: false,
    };
    let driver = MorphDriver::bind(&d, &asset).unwrap();
    assert_eq!(driver.node, 10);
    let bind = quat_from_axis_angle(Vec3::Z, 0.4);
    for (aim, expected) in [(Vec3::Z, 1.), (Vec3::Y, 0.), (Vec3::X, 0.)] {
        let local =
            bind * quat_from_rotation_arc(Vec3::X, aim) * quat_from_axis_angle(Vec3::X, 1.7);
        assert_eq!(driver.weight(bind, local), expected);
        assert_eq!(driver.weight(bind, -local), expected);
    }
    let twist = MorphDriver::bind(
        &PoseMorph {
            direction: Vec3::ZERO,
            start: 0.,
            full: -1.,
            ..d
        },
        &asset,
    )
    .unwrap();
    let half = bind * quat_from_axis_angle(Vec3::X, -0.5);
    assert!((twist.weight(bind, half) - 0.5).abs() < 1e-5);
    assert_eq!(twist.weight(bind, half), twist.weight(bind, -half));
    assert_eq!(
        twist.weight(
            bind,
            bind * quat_from_axis_angle(Vec3::Y, std::f32::consts::PI)
        ),
        0.
    );
    assert!(MorphDriver::bind(&PoseMorph { full: d.start, ..d }, &asset).is_err());
    let first = world.spawn((d,)).unwrap();
    world.step().unwrap();
    let out = anim.output(a).unwrap();
    assert_eq!(out.weights_for(0)[0], 0.);
    assert_eq!(out.weights_for(1)[0], 0.71);
    let mut local = asset.rest_pose();
    local[10].rotation = quat_from_rotation_arc(Vec3::X, Vec3::Z);
    let mut driven = vec![];
    anim.drive_nodes(a, 1, &asset.model_matrices(&local), &mut driven);
    assert_eq!(driven[0].weight, 1.);
    let snapshot = world.snapshot();
    world
        .insert(
            first,
            PoseMorph {
                disabled: true,
                ..d
            },
        )
        .unwrap();
    world.step().unwrap();
    assert_eq!(anim.output(a).unwrap().weights_for(0)[0], 0.71);
    world.restore(&snapshot).unwrap();
    assert_eq!(anim.output(a).unwrap().driven, out.driven);
    let second = world.spawn((d,)).unwrap();
    let error = world.step().unwrap_err().to_string();
    for e in [first, second] {
        assert!(error.contains(&e.to_bits().to_string()), "{error}");
    }
}

#[test]
fn sampling_a_weight_prefix_advances_by_the_full_frame_stride() {
    let mut c = clip(
        "morph",
        1.,
        &[],
        vec![(
            3,
            "head",
            ChannelPath::Weights,
            3,
            Box::new(|t| vec![t, 1. - t, 0.25]),
        )],
    );
    let p = c.frame_pos(0.75);
    let mut weights = [0.; 2];
    ClipAsset::weights(&c.channels[0], p, &mut weights);
    assert_eq!(weights, [0.75, 0.25]);
    c.channels[0].samples = Samples::Constant(vec![0.5, 1., 0.]);
    ClipAsset::weights(&c.channels[0], p, &mut weights);
    assert_eq!(weights, [0.5, 1.]);
}
