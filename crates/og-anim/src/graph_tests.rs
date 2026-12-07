//! Unit tests for Wave 2.1 Track 2C (`og-anim` Core+2D+`motion` v2).

use crate::*;
use og_core::Str64;
use og_core::glam::{Mat4, Quat, Vec3};
use og_ecs::transform::Parent;
use og_ecs::{World, WorldDesc};

fn new_world() -> (World, AnimationSystem) {
    let mut world = World::new(&WorldDesc::default()).unwrap();
    let anim = install(&mut world).unwrap();
    (world, anim)
}

fn make_chain_skeleton(scale: f32) -> SkeletonAsset {
    SkeletonAsset {
        nodes: vec![
            SkeletonNode {
                name: "Root".into(),
                parent: NONE,
                rest: Trs::new(Vec3::ZERO, Quat::IDENTITY, Vec3::splat(scale)),
                mesh: NONE,
            },
            SkeletonNode {
                name: "Upper".into(),
                parent: 0,
                rest: Trs::new(Vec3::new(0.0, 1.0, 0.0), Quat::IDENTITY, Vec3::ONE),
                mesh: NONE,
            },
            SkeletonNode {
                name: "Tip".into(),
                parent: 1,
                rest: Trs::new(Vec3::new(0.0, 1.0, 0.0), Quat::IDENTITY, Vec3::ONE),
                mesh: NONE,
            },
        ],
        skins: vec![Skin {
            name: "skin0".into(),
            joints: vec![0, 1, 2],
            inverse_bind: vec![Mat4::IDENTITY; 3],
        }],
        hidden: Vec::new(),
    }
}

fn make_dummy_clip(name: &str) -> ClipAsset {
    ClipAsset {
        name: name.into(),
        duration: 1.0,
        rate: 10.0,
        source_rate: 10.0,
        frames: ClipAsset::frames_for(1.0, 10.0),
        channels: Vec::new(),
        events: Vec::new(),
    }
}

#[test]
fn ik_chain_world_space_respects_parent_transform() {
    let (mut world, anim) = new_world();
    anim.add_skeleton(1, make_chain_skeleton(1.0)).unwrap();

    // Parent sits at (10, 0, 0); skeleton child sits at local (0, 0, 0) -> world (10, 0, 0).
    let parent = world.spawn(()).unwrap();
    world
        .insert(
            parent,
            Transform {
                position: Vec3::new(10.0, 0.0, 0.0),
                ..Transform::default()
            },
        )
        .unwrap();

    let skel = world.spawn(()).unwrap();
    world
        .insert(
            skel,
            Parent {
                entity: parent.to_bits(),
            },
        )
        .unwrap();
    world.insert(skel, Transform::default()).unwrap();
    world
        .insert(
            skel,
            Skeleton {
                asset: 1,
                ..Skeleton::default()
            },
        )
        .unwrap();

    // Target in true world space: (11, 1, 0), which is (1, 1, 0) in skeleton model space
    // (reachable by two bones of length 1 each!). Also address tip by unified bone name.
    let ik = world.spawn(()).unwrap();
    world
        .insert(
            ik,
            IkChain {
                skeleton: skel.to_bits(),
                tip: 0, // ignored when `bone` is non-empty
                bone: Str64::new("Tip").unwrap(),
                bones: 2,
                solver: IK_TWO_BONE,
                target: Vec3::new(11.0, 1.0, 0.0),
                pole: Vec3::new(10.0, 1.0, 1.0),
                space: IK_WORLD,
                tolerance: 0.01,
                ..IkChain::default()
            },
        )
        .unwrap();

    world.step().unwrap();
    let solved = world.get::<IkChain>(ik).unwrap();
    assert!(
        solved.reached,
        "IkChain under Parent should reach true world target (err={})",
        solved.error
    );
    let out = anim.output(skel).unwrap();
    let tip_world = Mat4::from_translation(Vec3::new(10.0, 0.0, 0.0)) * out.nodes[2];
    let tip_pos = tip_world.transform_point3(Vec3::ZERO);
    assert!(
        (tip_pos - Vec3::new(11.0, 1.0, 0.0)).length() < 0.01,
        "tip world pos {tip_pos:?} did not reach (11, 1, 0)"
    );
}

#[test]
fn look_at_world_space_respects_parent_transform() {
    let (mut world, anim) = new_world();
    anim.add_skeleton(1, make_chain_skeleton(1.0)).unwrap();

    // Parent at (20, 0, 0), rotated 90 deg around Y (local +Z maps to world +X).
    let parent = world.spawn(()).unwrap();
    world
        .insert(
            parent,
            Transform {
                position: Vec3::new(20.0, 0.0, 0.0),
                ..Transform::default()
            },
        )
        .unwrap();

    let skel = world.spawn(()).unwrap();
    world
        .insert(
            skel,
            Parent {
                entity: parent.to_bits(),
            },
        )
        .unwrap();
    world.insert(skel, Transform::default()).unwrap();
    world
        .insert(
            skel,
            Skeleton {
                asset: 1,
                ..Skeleton::default()
            },
        )
        .unwrap();

    // LookAt target in true world space at (20, 2, -5): directly -Z from the skeleton's tip (20, 2, 0).
    let look = world.spawn(()).unwrap();
    world
        .insert(
            look,
            LookAt {
                skeleton: skel.to_bits(),
                joint: 0,
                bone: Str64::new("Tip").unwrap(),
                bones: 1,
                target: Vec3::new(20.0, 2.0, -5.0),
                space: IK_WORLD,
                ..LookAt::default()
            },
        )
        .unwrap();

    world.step().unwrap();
    let out = anim.output(skel).unwrap();
    let forward = out.nodes[2].transform_vector3(Vec3::Z).normalize();
    assert!(
        forward.z < -0.99,
        "LookAt under Parent should point -Z toward (20, 2, -5), got forward={forward:?}"
    );
}

#[test]
fn hang_world_space_respects_parent_transform() {
    let (mut world, anim) = new_world();
    anim.add_skeleton(1, make_chain_skeleton(1.0)).unwrap();

    // Parent at (5, 3, -2).
    let parent = world.spawn(()).unwrap();
    world
        .insert(
            parent,
            Transform {
                position: Vec3::new(5.0, 3.0, -2.0),
                ..Transform::default()
            },
        )
        .unwrap();

    let skel = world.spawn(()).unwrap();
    world
        .insert(
            skel,
            Parent {
                entity: parent.to_bits(),
            },
        )
        .unwrap();
    world.insert(skel, Transform::default()).unwrap();
    world
        .insert(
            skel,
            Skeleton {
                asset: 1,
                ..Skeleton::default()
            },
        )
        .unwrap();

    let target_point = Vec3::new(8.0, 10.0, 4.0);
    let hang_e = world.spawn(()).unwrap();
    world
        .insert(
            hang_e,
            Hang {
                skeleton: skel.to_bits(),
                grip: 2, // Tip at model (0, 2, 0)
                point: target_point,
                anchor: target_point + Vec3::new(0.0, 3.0, 0.0),
                lay: 1.0,
                weight: 1.0,
                ..Hang::default()
            },
        )
        .unwrap();

    world.step().unwrap();
    let t = world.get::<Transform>(skel).unwrap();
    let parent_m = Mat4::from_translation(Vec3::new(5.0, 3.0, -2.0));
    let skel_world = parent_m * t.matrix();
    let grip_world = skel_world.transform_point3(Vec3::new(0.0, 2.0, 0.0));
    assert!(
        (grip_world - target_point).length() < 1e-4,
        "Hang under Parent placed grip at {grip_world:?}, expected {target_point:?}"
    );
}

#[test]
fn bone_attachment_strips_mixamo_scale_when_inherit_scale_false() {
    let (mut world, anim) = new_world();
    // Mixamo-style 0.01 cm scale on Root node.
    anim.add_skeleton(1, make_chain_skeleton(0.01)).unwrap();

    let skel = world.spawn(()).unwrap();
    world.insert(skel, Transform::default()).unwrap();
    world
        .insert(
            skel,
            Skeleton {
                asset: 1,
                ..Skeleton::default()
            },
        )
        .unwrap();

    // Default inherit_scale is false, resolving by unified bone name "Tip".
    let prop_no_scale = world.spawn(()).unwrap();
    world
        .insert(
            prop_no_scale,
            Parent {
                entity: skel.to_bits(),
            },
        )
        .unwrap();
    world
        .insert(
            prop_no_scale,
            BoneAttachment {
                node: 0,
                bone: Str64::new("Tip").unwrap(),
                inherit_scale: false,
            },
        )
        .unwrap();

    // Explicit inherit_scale = true preserves the 0.01 rig scale.
    let prop_with_scale = world.spawn(()).unwrap();
    world
        .insert(
            prop_with_scale,
            Parent {
                entity: skel.to_bits(),
            },
        )
        .unwrap();
    world
        .insert(
            prop_with_scale,
            BoneAttachment {
                node: 0,
                bone: Str64::new("Tip").unwrap(),
                inherit_scale: true,
            },
        )
        .unwrap();

    world.step().unwrap();
    let frames = anim.attachment_frames(&world).unwrap();

    let m_unit = frames[&prop_no_scale.to_bits()];
    assert!((m_unit.x_axis.truncate().length() - 1.0).abs() < 1e-5);
    assert!((m_unit.y_axis.truncate().length() - 1.0).abs() < 1e-5);
    assert!((m_unit.z_axis.truncate().length() - 1.0).abs() < 1e-5);
    // Translation preserved: Tip is at (0, 2, 0) * 0.01 = (0, 0.02, 0).
    assert!((m_unit.w_axis.truncate() - Vec3::new(0.0, 0.02, 0.0)).length() < 1e-5);

    let m_scaled = frames[&prop_with_scale.to_bits()];
    assert!((m_scaled.x_axis.truncate().length() - 0.01).abs() < 1e-5);
}

#[test]
fn named_params_32_slots_and_auto_consumed_triggers() {
    let (mut world, anim) = new_world();
    anim.add_skeleton(1, make_chain_skeleton(1.0)).unwrap();
    anim.add_clip(10, make_dummy_clip("idle")).unwrap();
    anim.add_clip(11, make_dummy_clip("attack")).unwrap();

    // Build a graph with 20 named parameters (well past the old 8-param limit!).
    let mut params: Vec<String> = (0..19).map(|i| format!("slot_{i}")).collect();
    params.push("attack".into()); // slot 19
    let graph = GraphAsset {
        params,
        nodes: vec![
            MotionNode {
                name: "idle".into(),
                motion: Motion::Clip {
                    clip: 10,
                    speed: 1.0,
                    looping: true,
                    mirror: false,
                },
            },
            MotionNode {
                name: "attack".into(),
                motion: Motion::Clip {
                    clip: 11,
                    speed: 1.0,
                    looping: false,
                    mirror: false,
                },
            },
        ],
        layers: vec![Layer {
            name: "base".into(),
            mode: LayerMode::Override,
            weight: 1.0,
            weight_param: None,
            states: vec![
                State {
                    name: "Idle".into(),
                    motion: 0,
                    speed: 1.0,
                    sync: None,
                },
                State {
                    name: "Attack".into(),
                    motion: 1,
                    speed: 1.0,
                    sync: None,
                },
            ],
            entry: 0,
            transitions: vec![Transition {
                from: Some(0),
                to: 1,
                conditions: vec![Condition {
                    param: 19,
                    op: Op::Gt,
                    value: 0.5,
                }],
                exit: None,
                fade: 0.0,
                interrupt: Interrupt::Any,
            }],
            mask: Vec::new(),
        }],
        sync_groups: Vec::new(),
    };
    anim.add_graph(2, graph.clone()).unwrap();

    let e = world.spawn(()).unwrap();
    world
        .insert(
            e,
            Skeleton {
                asset: 1,
                ..Skeleton::default()
            },
        )
        .unwrap();
    let mut comp = AnimationGraph::new(2);
    apply_named_params(
        &graph,
        &mut comp,
        [
            ("slot_18", ParamValue::Float(3.5)),
            ("attack", ParamValue::Trigger),
        ],
    )
    .unwrap();
    assert_eq!(comp.param(18), 3.5);
    assert_ne!(comp.triggers & (1 << 19), 0);
    world.insert(e, comp).unwrap();

    world.step().unwrap();
    let after = world.get::<AnimationGraph>(e).unwrap();
    assert_eq!(state_name(&graph, &after), Some("Attack"));
    assert_eq!(
        after.triggers, 0,
        "trigger bitmask must be auto-consumed after tick evaluation"
    );

    // Invalid graph rejected by add_graph().
    let bad_graph = GraphAsset {
        params: (0..33).map(|i| format!("p{i}")).collect(),
        nodes: graph.nodes.clone(),
        layers: graph.layers.clone(),
        sync_groups: Vec::new(),
    };
    assert!(anim.add_graph(3, bad_graph).is_err());
}

#[test]
fn flip_clip_o1_frame_at_loop_pingpong_once() {
    let ping = FlipClip {
        name: "wave".into(),
        frames: vec![0, 1, 2, 3],
        durations: vec![0.1, 0.1, 0.1, 0.1],
        mode: FlipMode::PingPong,
        events: Vec::new(),
    };
    // Cycle order: 0, 1, 2, 3, 2, 1 (6 steps, 0.6s total)
    assert_eq!(ping.cycle_len(), 6);
    assert!((ping.duration() - 0.6).abs() < 1e-6);
    assert_eq!(ping.frame_at(0.0), 0);
    assert_eq!(ping.frame_at(0.15), 1);
    assert_eq!(ping.frame_at(0.35), 3);
    assert_eq!(ping.frame_at(0.45), 2);
    assert_eq!(ping.frame_at(0.55), 1);
    assert_eq!(ping.frame_at(0.65), 0); // wrapped to next cycle

    let once = FlipClip {
        name: "hit".into(),
        frames: vec![0, 1, 2],
        durations: vec![0.1, 0.2, 0.1], // non-uniform
        mode: FlipMode::Once,
        events: Vec::new(),
    };
    assert_eq!(once.frame_at(0.05), 0);
    assert_eq!(once.frame_at(0.25), 1);
    assert_eq!(once.frame_at(0.35), 2);
    assert_eq!(once.frame_at(10.0), 2);
}

#[test]
fn anim_scratch_incremental_fk_matches_full_fk() {
    let skel = make_chain_skeleton(1.0);
    let mut pose = skel.rest_pose();
    let mut scratch = AnimScratch::new();
    scratch.begin_skeleton(42, skel.nodes.len());

    let full0 = skel.model_matrices(&pose);
    assert_eq!(scratch.ensure_matrices(&skel, &pose), full0.as_slice());

    // Mutate node 1 and mark only its subtree dirty.
    pose[1].rotation = og_core::math::quat_from_axis_angle(Vec3::Z, 0.5);
    scratch.mark_dirty_subtree(&skel, 1);
    let inc = scratch.ensure_matrices(&skel, &pose).to_vec();
    let full1 = skel.model_matrices(&pose);
    for (a, b) in inc.iter().zip(&full1) {
        for k in 0..16 {
            assert!((a.to_cols_array()[k] - b.to_cols_array()[k]).abs() < 1e-6);
        }
    }
}

#[cfg(feature = "motion")]
#[test]
fn safetensors_rejects_overflow_and_out_of_bounds() {
    use crate::motion::bundle::{BundleError, read_safetensors};

    // 1. Header length overflowing usize::MAX - 8.
    let mut bad_hdr = Vec::new();
    bad_hdr.extend_from_slice(&u64::MAX.to_le_bytes());
    bad_hdr.extend_from_slice(b"{}");
    assert_eq!(
        read_safetensors(&bad_hdr).unwrap_err(),
        BundleError::Truncated
    );

    // 2. Shape product overflowing usize::MAX.
    let json = format!(
        r#"{{"t":{{"dtype":"F32","shape":[{},{}],"data_offsets":[0,4]}}}}"#,
        u64::MAX,
        2u64
    );
    let mut bad_shape = Vec::new();
    bad_shape.extend_from_slice(&(json.len() as u64).to_le_bytes());
    bad_shape.extend_from_slice(json.as_bytes());
    bad_shape.extend_from_slice(&[0u8; 16]);
    assert_eq!(
        read_safetensors(&bad_shape).unwrap_err(),
        BundleError::Truncated
    );

    // 3. Reversed data_offsets [8, 4].
    let json_rev = r#"{"t":{"dtype":"F32","shape":[1],"data_offsets":[8,4]}}"#;
    let mut bad_off = Vec::new();
    bad_off.extend_from_slice(&(json_rev.len() as u64).to_le_bytes());
    bad_off.extend_from_slice(json_rev.as_bytes());
    bad_off.extend_from_slice(&[0u8; 16]);
    assert_eq!(
        read_safetensors(&bad_off).unwrap_err(),
        BundleError::Truncated
    );
}

#[cfg(feature = "motion")]
#[test]
fn gpu_batch_buckets_and_flight_ring_calibration() {
    use crate::motion::gpu::{BATCH_BUCKETS, batch_bucket};
    use crate::motion::runner::{GpuFlightRing, MAX_GPU_IN_FLIGHT};

    assert_eq!(BATCH_BUCKETS, [1, 2, 4, 6, 8, 12, 16, 24, 32]);
    assert_eq!(batch_bucket(1), 1);
    assert_eq!(batch_bucket(3), 4);
    assert_eq!(batch_bucket(5), 6);
    assert_eq!(batch_bucket(9), 12);
    assert_eq!(batch_bucket(17), 24);
    assert_eq!(batch_bucket(25), 32);
    assert_eq!(batch_bucket(33), 48);

    assert_eq!(MAX_GPU_IN_FLIGHT, 3);
    let mut ring = GpuFlightRing::new();
    assert!(ring.has_free_slot());
    assert_eq!(ring.in_flight_count(), 0);
    let initial = ring.measured_gflops_per_ms();
    ring.record_completion(2.0e9, 1.0); // 2 GFLOP/ms sample
    assert!(ring.measured_gflops_per_ms() > initial);
}
