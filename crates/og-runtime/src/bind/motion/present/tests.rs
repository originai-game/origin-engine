//! A cut in an agent's presentation: a Transform teleported mid-walk.

use super::*;
use og_anim::SkeletonNode;
use og_anim::motion::contract::JOINTS;
use og_core::math::{cos, quat_from_axis_angle};

const DT: f32 = 1.0 / 60.0;
/// The ankle's height over the ground at rest.
const REST: f32 = 0.1;
const BEND: f32 = 0.3;

/// Hips, thigh, shin and ankle, the knee bent forward.
fn leg() -> SkeletonAsset {
    let node = |name: &str, parent: u32, at: [f32; 3]| SkeletonNode {
        name: name.into(),
        parent,
        rest: Trs::new(Vec3::from_array(at), glam::Quat::IDENTITY, Vec3::ONE),
        mesh: NONE,
    };
    SkeletonAsset {
        nodes: vec![
            node("hips", NONE, [0.0, 0.0, 0.0]),
            node("thigh", 0, [0.1, 0.0, 0.0]),
            node("shin", 1, [0.0, -0.4, 0.0]),
            node("ankle", 2, [0.0, -0.4, 0.0]),
        ],
        ..Default::default()
    }
}

fn agent(x: f32, snapped: bool) -> Seen {
    Seen {
        entity: 1,
        settings: Settings::of(&record::MotionAgent::default()),
        position: Vec3::new(x, 0.0, 0.0),
        rotation: glam::Quat::IDENTITY,
        scale: 1.0,
        skeleton: 0,
        skin: 0,
        authored: false,
        snapped,
    }
}

/// One drawn frame, its heel on flat ground, measured as `palette` does:
/// the drawn ankle.
fn draw(s: &mut Shown, skeleton: &SkeletonAsset, a: &Seen) -> Vec3 {
    let root = Trs::new(a.position, a.rotation, Vec3::ONE);
    let mut p: Vec<Trs> = skeleton.nodes.iter().map(|n| n.rest).collect();
    p[0].translation = Vec3::new(0.0, 0.8 * cos(BEND) + REST, 0.0);
    p[1].rotation = quat_from_axis_angle(Vec3::X, -BEND);
    p[2].rotation = quat_from_axis_angle(Vec3::X, 2.0 * BEND);
    s.planter.step(
        skeleton,
        &mut p,
        &root,
        &[1.0, 0.0, 0.0, 0.0],
        Some(0.0),
        DT,
    );
    let ankle = root.transform_point(skeleton.model_space(&p)[3].translation);
    let speed = Vec3::new(s.velocity.x, 0.0, s.velocity.z).length();
    let floor = s.planter.floor()[0].unwrap_or(REST);
    let segment = segment_of(None, false, speed);
    s.footing
        .record(0, ankle, floor, (segment, false, false), DT);
    ankle
}

#[test]
fn an_agent_teleported_mid_walk_has_no_planted_foot_away_from_its_ankle() {
    let skeleton = leg();
    let still = Pose {
        positions: [[0.0, 0.9, 0.0]; JOINTS],
        rotations: [[[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]]; JOINTS],
    };
    let mut motion = Motion::default();
    let mut s = Shown::new(motion.add([still; 4]), &agent(0.0, false));
    s.planter = Planter::new(vec![Leg {
        chain: [1, 2, 3],
        contact: 0,
        rest: REST,
    }]);
    s.prev = Some(Frame {
        pose: still,
        contacts: [1.0, 0.0, 1.0, 0.0],
        tag: 0,
        index: 0,
    });
    // A walk at 1.2 m/s, then the Transform put 15 m on (og.render.snap,
    // as the probe's teleport does) and standing there.
    let mut x = 0.0;
    for _ in 0..30 {
        x += 1.2 * DT;
        s.moved(&mut motion, &agent(x, false), DT, 10.0);
        draw(&mut s, &skeleton, &agent(x, false));
    }
    let before = s.footing.segments.clone();
    x += 15.0;
    for k in 0..30 {
        let a = agent(x, k == 0);
        s.moved(&mut motion, &a, DT, 10.0);
        let ankle = draw(&mut s, &skeleton, &a);
        // The pose holds the heel down under the hips: so is it drawn.
        let off = Vec3::new(ankle.x - x, 0.0, ankle.z).length();
        assert!(
            off < 0.2 && (ankle.y - REST).abs() < 0.03,
            "frame {k} after the cut: the ankle is drawn at {ankle}, the agent at x {x}"
        );
        for (_, at) in s.planter.planted() {
            assert!(
                at.distance(ankle) < 0.01,
                "frame {k} after the cut: a foot planted at {at} is drawn at {ankle}"
            );
        }
    }
    assert_eq!(s.footing.held.1, 0, "no foot floats: {:?}", s.footing);
    assert!(
        s.footing.held.2 < 0.03,
        "no foot is held up: {:?}",
        s.footing
    );
    for (name, seg) in &s.footing.segments {
        let was = before.get(name).copied().unwrap_or_default();
        assert_eq!(
            seg.over, was.over,
            "no slide sample of {name} over the limits comes from the cut"
        );
    }
    let hips = s.prev.expect("the drawn frame is kept").pose.positions[0];
    assert!(
        (hips[0] - x).abs() < 1e-4,
        "the drawn frame stands at the Transform: {hips:?}"
    );
    assert_eq!(motion.queued(s.character) + motion.goals(s.character), 0);
}

fn pose_at(x: f32, z: f32) -> Pose {
    Pose {
        positions: [[x, 0.9, z]; JOINTS],
        rotations: [[[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]]; JOINTS],
    }
}

#[test]
fn non_driven_predict_anchors_to_context_and_never_reverses_on_stop() {
    let goals = Goals::default();
    let mut motion = Motion::default();

    // 1. Context lags 1.2 m behind Transform (e.g. during warmup/trim) at 0 speed,
    //    while Transform walks at 2.4 m/s along +Z.
    let mut a = agent(0.0, false);
    a.settings.drive = false;
    a.position = Vec3::new(0.0, 0.0, 1.2);
    let ctx_lagging = [pose_at(0.0, 0.0); 4];
    let mut s = Shown::new(motion.add(ctx_lagging), &a);
    s.velocity = Vec3::new(0.0, 0.0, 2.4);

    let (at, _h, pose, seconds, velocity) = predict(&goals, &a, &s, &ctx_lagging, 0.5);
    assert_eq!(pose, gait(2.4));
    assert!((seconds - HORIZON).abs() < 1e-5);
    // The run is reached in passing, at the Transform's velocity.
    assert!((velocity - s.velocity).length() < 1e-5, "{velocity}");
    // From standstill with ACCELERATION=4.0 m/s² over 1.2 s:
    // t_acc = 2.4/4.0 = 0.6 s -> delta = 2.4*1.2 - 0.5*2.4*0.6 = 2.16 m (never 1.2 + 2.4*1.7 = 5.28 m).
    assert!(
        (at.z - 2.16).abs() < 1e-3 && at.x.abs() < 1e-4,
        "expected ramped goal 2.16 m ahead of context, got {at}"
    );

    // 2. Context overshot Transform (context at z=7.4 moving +2.4 m/s, Transform stopped at z=6.0).
    //    Stop goal must brake forward from context, never reverse backwards to Transform.
    a.position = Vec3::new(0.0, 0.0, 6.0);
    s.velocity = Vec3::new(0.0, 0.0, 0.05);
    s.issued.push_back(Issued {
        id: 1,
        pose: gait(2.4),
        start: 0.0,
    });
    let step_z = 2.4 / RATE;
    let ctx_moving = [
        pose_at(0.0, 7.4 - 3.0 * step_z),
        pose_at(0.0, 7.4 - 2.0 * step_z),
        pose_at(0.0, 7.4 - step_z),
        pose_at(0.0, 7.4),
    ];
    let (stop_at, _h, stop_pose, _, stop_velocity) = predict(&goals, &a, &s, &ctx_moving, 0.5);
    assert_eq!(stop_pose, 0, "stopped Transform asks for idle");
    assert_eq!(stop_velocity, Vec3::ZERO, "and is reached standing");
    assert!(
        stop_at.z > 7.4 && stop_at.z < 8.5,
        "stop goal must brake forward of context (z=7.4), got {stop_at}"
    );

    // 3. Hysteresis keeps a running agent in run when Crowd nudges speed to 2.45 m/s (< RUN_SPEED=2.5).
    s.issued.clear();
    s.issued.push_back(Issued {
        id: 2,
        pose: gait(RUN_SPEED),
        start: 0.0,
    });
    s.velocity = Vec3::new(0.0, 0.0, RUN_SPEED - 0.05);
    let (_at, _h, kept_pose, _, _) = predict(&goals, &a, &s, &ctx_moving, 0.0);
    assert_eq!(
        kept_pose,
        gait(RUN_SPEED),
        "hysteresis keeps run at 2.45 m/s"
    );
}

#[test]
fn motion_drawn_nodes_drive_bone_attachment_hierarchy_without_touching_world_frames() {
    let mut world = og_ecs::World::new(&og_ecs::WorldDesc {
        tick_rate: 60,
        seed: 1,
    })
    .expect("world");
    world
        .register::<og_ecs::transform::Transform>()
        .expect("register transform");
    world
        .register::<og_ecs::transform::Parent>()
        .expect("register parent");
    let anim = og_anim::install(&mut world).expect("install anim");

    let node = |name: &str, parent: u32, at: [f32; 3]| SkeletonNode {
        name: name.into(),
        parent,
        rest: Trs::new(Vec3::from_array(at), glam::Quat::IDENTITY, Vec3::ONE),
        mesh: NONE,
    };
    let skel_asset = SkeletonAsset {
        nodes: vec![
            node("Hips", NONE, [0.0, 1.0, 0.0]),
            node("RightHand", 0, [0.3, 0.0, 0.0]),
        ],
        ..Default::default()
    };
    anim.add_skeleton(7, skel_asset).expect("add skeleton");

    let knight = world.spawn(()).expect("spawn knight");
    world
        .insert(
            knight,
            og_ecs::transform::Transform {
                position: Vec3::new(1.0, 0.0, 2.0),
                ..Default::default()
            },
        )
        .expect("knight transform");
    world
        .insert(
            knight,
            og_anim::Skeleton {
                asset: 7,
                ..Default::default()
            },
        )
        .expect("knight skeleton");

    let sword = world.spawn(()).expect("spawn sword");
    world
        .insert(
            sword,
            og_ecs::transform::Parent {
                entity: knight.to_bits(),
            },
        )
        .expect("sword parent");
    world
        .insert(
            sword,
            og_ecs::transform::Transform {
                position: Vec3::new(0.0, 0.5, 0.0),
                ..Default::default()
            },
        )
        .expect("sword transform");
    world
        .insert(
            sword,
            og_anim::BoneAttachment {
                node: 0,
                bone: og_core::Str64::new("RightHand").expect("bone name"),
                inherit_scale: false,
            },
        )
        .expect("sword attachment");

    let flame = world.spawn(()).expect("spawn flame");
    world
        .insert(
            flame,
            og_ecs::transform::Parent {
                entity: sword.to_bits(),
            },
        )
        .expect("flame parent");
    world
        .insert(
            flame,
            og_ecs::transform::Transform {
                position: Vec3::new(0.0, 0.4, 0.0),
                ..Default::default()
            },
        )
        .expect("flame transform");

    // Simulation pose from rest puts RightHand at waist height (0.3, 1.0, 0.0).
    let sim_frames = (*world.parent_frames_arc().expect("sim frames")).clone();
    let mut h = crate::present::extract::Hierarchy::of(&world);
    let sim_sword = h.world_of(sword.to_bits()).w_axis.truncate();
    let sim_flame = h.world_of(flame.to_bits()).w_axis.truncate();
    assert!((sim_sword - Vec3::new(1.3, 1.5, 2.0)).length() < 1e-4);
    assert!((sim_flame - Vec3::new(1.3, 1.9, 2.0)).length() < 1e-4);

    // og.motion raises RightHand to y=2.2 with a 0.01 cm rig scale that inherit_scale=false must strip.
    let mut presenter = Presenter::default();
    presenter.nodes.insert(
        knight.to_bits(),
        vec![
            Mat4::from_translation(Vec3::new(0.0, 1.0, 0.0)),
            Mat4::from_scale_rotation_translation(
                Vec3::splat(0.01),
                glam::Quat::IDENTITY,
                Vec3::new(0.4, 2.2, 0.1),
            ),
        ],
    );
    let overrides = presenter.attachment_frames(&world, Some(&anim), |_| None);
    assert_eq!(overrides.len(), 1);
    h.set_frame_overrides(overrides);

    // Sword and its nested flame follow the raised hand at 1:1 metre scale.
    let cheer_sword = h.world_of(sword.to_bits()).w_axis.truncate();
    let cheer_flame = h.world_of(flame.to_bits()).w_axis.truncate();
    assert!(
        (cheer_sword - Vec3::new(1.4, 2.7, 2.1)).length() < 1e-4,
        "expected sword at (1.4, 2.7, 2.1), got {cheer_sword}"
    );
    assert!(
        (cheer_flame - Vec3::new(1.4, 3.1, 2.1)).length() < 1e-4,
        "expected flame at (1.4, 3.1, 2.1), got {cheer_flame}"
    );
    // Simulation parent frames stay untouched.
    assert_eq!(*world.parent_frames_arc().expect("frames"), sim_frames);

    // Clearing overrides cleanly restores the simulation pose on sword and flame.
    h.set_frame_overrides(IdMap::new());
    let restored_sword = h.world_of(sword.to_bits()).w_axis.truncate();
    let restored_flame = h.world_of(flame.to_bits()).w_axis.truncate();
    assert!((restored_sword - sim_sword).length() < 1e-4);
    assert!((restored_flame - sim_flame).length() < 1e-4);
}

/// og.motion's own pose gets the model's collarbone too, before the feet
/// are planted.
#[test]
fn a_generated_pose_lifts_the_collarbone_of_a_raised_arm_and_keeps_its_planted_foot() {
    let mut s = leg();
    for (name, parent, x) in [("collar", 0, 0.03), ("arm", 4, 0.15)] {
        s.nodes.push(SkeletonNode {
            name: name.into(),
            parent,
            rest: Trs {
                translation: Vec3::new(x, 0.0, 0.0),
                ..Trs::default()
            },
            mesh: NONE,
        });
    }
    s.follows.push(og_bundle::format::FollowRow {
        node: 4,
        source: 5,
        share: 0.33,
        x: 1.0,
        y: 0.0,
        z: 0.0,
        up_x: 0.0,
        up_y: 1.0,
        up_z: 0.0,
    });
    let mut world = og_ecs::World::new(&Default::default()).unwrap();
    let sys = og_anim::install(&mut world).unwrap();
    let map = HumanoidMap::detect(&s);
    let mut planter = Planter::new(vec![Leg {
        chain: [1, 2, 3],
        contact: 0,
        rest: REST,
    }]);
    let root = Trs::default();
    for _ in 0..30 {
        let mut p = s.rest_pose();
        p[0].translation.y = 0.8 * cos(BEND) + REST;
        p[1].rotation = quat_from_axis_angle(Vec3::X, -BEND);
        p[2].rotation = quat_from_axis_angle(Vec3::X, 2.0 * BEND);
        p[5].rotation = quat_from_axis_angle(Vec3::Z, 1.2);
        let ground = |_: Vec3| Some((0.0, Vec3::Y));
        let contacts = [1.0, 0.0, 0.0, 0.0];
        perform_and_plant(
            &mut planter,
            None,
            &sys,
            (&s, &map),
            &root,
            &mut p,
            (contacts, Some(&ground), DT),
        );
        let collar = p[4].rotation * Vec3::X;
        let lift = og_core::math::atan2(collar.y, collar.x);
        assert!((lift - 0.33 * 1.2).abs() < 1e-3, "{lift}");
        let ankle = s.model_space(&p)[3].translation;
        assert!((ankle.y - REST).abs() < 1e-3, "{ankle}");
    }
}
