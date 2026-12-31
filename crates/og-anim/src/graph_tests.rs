use crate::*;
use og_core::Str64;
use og_core::glam::{Mat4, Quat, Vec3};
use og_ecs::transform::Parent;
use og_ecs::{Entity, SystemContext, World, WorldDesc};
use std::sync::{Arc, Mutex};

#[test]
fn cooked_graph_tracks_blended_distance_and_fixed_action_window() {
    let mut definition: GraphDefinition = serde_json::from_value(serde_json::json!({
        "params":["speed"],
        "motions":{
            "walk":{"kind":"clip","clip":"walk"},
            "run":{"kind":"clip","clip":"run","speed":2},
            "move":{"kind":"blend1d","param":"speed","children":[
                {"motion":"walk","threshold":1}, {"motion":"run","threshold":5}
            ]}
        },
        "layers":[{"name":"body","entry":"move","states":[
            {"name":"move","motion":"move","gait":true},
            {"name":"dodge","motion":"run","duration":0.4}
        ],"transitions":[]}]
    }))
    .unwrap();
    let sprite = SpriteGraph::new(&definition).unwrap();
    let bytes = GraphSource {
        asset: sprite.asset,
        clips: sprite.clips,
        bindings: vec![],
        sprite: true,
    }
    .to_bytes();
    let graph = GraphSource::from_bytes(&bytes).unwrap().asset;
    let period = |i: usize, speed: f32| {
        let mut leaves = Vec::new();
        let state = &graph.layers[0].states[i];
        let mut values = [0.; MAX_GRAPH_PARAMS];
        values[0] = speed;
        graph.leaves(state.motion, &values, 1., &mut leaves);
        graph.period(state, &values, &leaves, |_| Ok(2.)).unwrap()
    };
    // Walk covers 2 m, run covers 5 m. At 3 m/s a cycle covers 3.5 m.
    assert!((period(0, 3.) - 3.5 / 3.).abs() < 1e-6);
    assert_eq!(period(0, 0.), 2.);
    assert_eq!(period(0, 10.), 0.5);
    assert_eq!(period(1, 3.), 0.4);
    definition.layers[0].states[0].duration = Some(1.);
    assert!(SpriteGraph::new(&definition).is_err());
}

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
        morph_names: Vec::new(),
        constraints: Vec::new(),
        follows: Vec::new(),
        joint_shapes: Vec::new(),
        shape_samples: Vec::new(),
        human_bones: Vec::new(),
    }
}

fn make_dummy_clip(name: &str) -> ClipAsset {
    ClipAsset {
        name: name.into(),
        duration: 1.0,
        rate: 10.0,
        source_rate: 10.0,
        placement: Default::default(),
        frames: ClipAsset::frames_for(1.0, 10.0),
        channels: Vec::new(),
        events: Vec::new(),
    }
}

fn idle_walk_graph(anim: &AnimationSystem) {
    anim.add_clip(1, make_dummy_clip("idle")).unwrap();
    anim.add_clip(2, make_dummy_clip("move")).unwrap();
    let definition: GraphDefinition = serde_json::from_value(serde_json::json!({
        "params":["speed"], "motions":{
            "idle":{"kind":"clip","clip":"idle"}, "move":{"kind":"clip","clip":"move"},
            "stride":{"kind":"blend1d","param":"speed","children":[
                {"motion":"idle","threshold":0}, {"motion":"move","threshold":2}
            ]}
        }, "layers":[{"name":"body","entry":"go","states":[
            {"name":"go","motion":"stride","gait":true}
        ],"transitions":[]}]
    }))
    .unwrap();
    anim.add_graph(
        1,
        definition
            .build(&|name| Some(if name == "idle" { 1 } else { 2 }))
            .unwrap(),
    )
    .unwrap();
}

#[test]
fn standing_half_turn_alternates_support_and_returns_feet_to_their_own_sides() {
    let (mut world, anim) = new_world();
    idle_walk_graph(&anim);
    let mut legs = make_chain_skeleton(1.);
    legs.nodes[0].rest.translation = Vec3::new(0.15, 0.8, 0.);
    legs.nodes[1].rest.translation = Vec3::new(0., -0.4, 0.3);
    legs.nodes[2].rest.translation = Vec3::new(0., -0.4, -0.3);
    for mut node in legs.nodes.clone() {
        node.name.push('R');
        if node.parent == NONE {
            node.rest.translation.x *= -1.;
        } else {
            node.parent += 3;
        }
        legs.nodes.push(node);
    }
    legs.skins[0].joints.extend([3, 4, 5]);
    legs.skins[0].inverse_bind.extend([Mat4::IDENTITY; 3]);
    anim.add_skeleton(1, legs).unwrap();
    let actor = world
        .spawn((
            Transform::default(),
            Skeleton {
                asset: 1,
                ..Default::default()
            },
            AnimationGraph {
                asset: 1,
                ..Default::default()
            },
        ))
        .unwrap();
    let feet = [2, 5].map(|foot| {
        world
            .spawn((FootLock {
                skeleton: actor.to_bits(),
                foot,
                max_distance: 0.,
                release: 0.2,
                ..Default::default()
            },))
            .unwrap()
    });
    let mut lifted = [false; 2];
    for tick in 0..50 {
        let yaw = (tick as f32 - 5.).clamp(0., 18.) * std::f32::consts::PI / 18.;
        world
            .insert(
                actor,
                Transform {
                    quaternion: og_core::facing::from_heading(yaw),
                    ..Default::default()
                },
            )
            .unwrap();
        world.step().unwrap();
        if tick < 5 {
            continue;
        }
        let contact = feet.map(|f| anim.foot_contact(f).unwrap());
        assert!(contact.iter().any(|c| c.anchor.is_some()));
        for (i, c) in contact.iter().enumerate() {
            let p = c.solved_model.unwrap()[0];
            if !lifted[i] && p.y > 0.02 {
                // Branch from mid-step. Walking must inherit the swing's
                // full correction, including lift, even after a restore.
                let saved = world.snapshot();
                let mut graph = world.get::<AnimationGraph>(actor).unwrap();
                graph.set_param(0, 1.);
                world.insert(actor, graph).unwrap();
                for frame in 0..12 {
                    world.step().unwrap();
                    let foot = anim.foot_contact(feet[i]).unwrap();
                    let shown = foot.solved_model.unwrap()[0];
                    let expected = p.lerp(legs_rest(i), frame as f32 / 12.);
                    // Low and near its place it lands where it is, rather
                    // than being dragged the rest of the way.
                    if foot.anchor.is_some() {
                        assert!(frame > 2 && shown.distance(expected) < 0.03);
                        break;
                    }
                    assert!(shown.distance(expected) < 1e-4);
                }
                world.restore(&saved).unwrap();
            }
            lifted[i] |= p.y > 0.02;
            assert!(if i == 0 { p.x > 0. } else { p.x < 0. });
            if tick == 49 {
                assert!(c.anchor.is_some());
            }
        }
    }
    assert_eq!(lifted, [true, true]);

    fn legs_rest(side: usize) -> Vec3 {
        Vec3::X * if side == 0 { 0.15 } else { -0.15 }
    }
}

#[test]
fn gait_blend_keeps_the_last_low_footprint_until_the_leg_runs_out_of_reach() {
    let (mut world, anim) = new_world();
    let mut leg = make_chain_skeleton(1.);
    leg.nodes[0].rest.translation = Vec3::Y * 0.8;
    leg.nodes[1].rest.translation = Vec3::new(0., -0.4, 0.3);
    leg.nodes[2].rest.translation = Vec3::new(0., -0.4, -0.3);
    anim.add_skeleton(1, leg).unwrap();
    idle_walk_graph(&anim);
    let mut graph = AnimationGraph {
        asset: 1,
        ..Default::default()
    };
    graph.set_param(0, 1.);
    let actor = world
        .spawn((
            Transform::default(),
            Skeleton {
                asset: 1,
                ..Default::default()
            },
            graph,
        ))
        .unwrap();
    let foot = world
        .spawn((FootLock {
            skeleton: actor.to_bits(),
            foot: 2,
            max_distance: 0.,
            ..Default::default()
        },))
        .unwrap();
    world.step().unwrap();
    let step = |w: &mut World, x| {
        w.insert(
            actor,
            Transform {
                position: Vec3::X * x,
                ..Default::default()
            },
        )
        .unwrap();
        w.step().unwrap();
        anim.foot_contact(foot).unwrap().anchor
    };
    // 0.6 m/s exceeds the clip-only limit. The blend lands, then drags its
    // raw foot at twice that. The 1 m leg, kept just short of
    // straight, can reach 0.57 m horizontally.
    assert_eq!(step(&mut world, 0.01), Some(Vec3::ZERO));
    let saved = world.snapshot();
    let drag = |w: &mut World| {
        for i in 1..=28 {
            assert_eq!(step(w, 0.01 + 0.02 * i as f32), Some(Vec3::ZERO));
        }
        assert_eq!(step(w, 0.59), None);
        w.snapshot()
    };
    let released = drag(&mut world);
    world.restore(&saved).unwrap();
    assert!(drag(&mut world) == released);

    // A foot far faster than the body is swinging, however low it skims.
    world.restore(&saved).unwrap();
    assert_eq!(step(&mut world, 0.11), None);

    // When braking, keep the reachable footprint even if the idle shoe
    // sweeps away. Beyond reach the foot must lift before it replants.
    world.restore(&saved).unwrap();
    graph.set_param(0, 0.);
    world.insert(actor, graph).unwrap();
    // A 1 cm rise in one tick trips the lift threshold, though both
    // source clips still report support and the same anchor is reachable.
    world
        .insert(
            actor,
            Transform {
                position: Vec3::new(0.55, 0.01, 0.),
                ..Default::default()
            },
        )
        .unwrap();
    world.step().unwrap();
    assert_eq!(anim.foot_contact(foot).unwrap().anchor, Some(Vec3::ZERO));
    assert_eq!(step(&mut world, 0.61), None);
    let mut peak = 0_f32;
    for _ in 0..30 {
        let before = world.snapshot();
        step(&mut world, 0.61);
        let after = world.snapshot();
        world.restore(&before).unwrap();
        step(&mut world, 0.61);
        assert!(world.snapshot() == after);
        let sole = anim.foot_contact(foot).unwrap().solved_model.unwrap()[0];
        peak = peak.max(sole.y);
    }
    assert!(peak > 0.08);
    assert!(anim.foot_contact(foot).unwrap().anchor.is_some());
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
fn eyes_converge_on_a_near_target_without_turning_the_head() {
    let (mut world, anim) = new_world();
    let mut asset = make_chain_skeleton(1.0);
    for (node, (name, x)) in asset.nodes[1..]
        .iter_mut()
        .zip([("LeftEye", 0.03), ("RightEye", -0.03)])
    {
        node.name = name.into();
        node.parent = 0;
        node.rest.translation = Vec3::X * x;
    }
    anim.add_skeleton(1, asset).unwrap();
    let actor = world
        .spawn((
            Skeleton {
                asset: 1,
                ..Default::default()
            },
            Transform::default(),
        ))
        .unwrap();
    world
        .spawn((LookAt {
            skeleton: actor.to_bits(),
            eyes: true,
            target: Vec3::Z * 0.4,
            ..Default::default()
        },))
        .unwrap();
    world.step().unwrap();
    let first = anim.output(actor).unwrap().nodes;
    assert_eq!(first[0], Mat4::IDENTITY);
    assert!(first[1].z_axis.x < -0.06 && first[2].z_axis.x > 0.06);
    for _ in 0..40 {
        world.step().unwrap();
    }
    let next = anim.output(actor).unwrap().nodes;
    assert!(next[1].z_axis.distance(first[1].z_axis) > 0.001);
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

/// Setting off again while a stride still fades out picks that stride up:
/// a fresh first step would drop the fading pose in one tick.
#[test]
fn a_transition_back_to_the_fading_state_goes_before_the_others() {
    let (mut world, anim) = new_world();
    anim.add_skeleton(1, make_chain_skeleton(1.)).unwrap();
    anim.add_clip(1, make_dummy_clip("idle")).unwrap();
    anim.add_clip(2, make_dummy_clip("move")).unwrap();
    let go = serde_json::json!([{"param":"speed","op":"gt","value":0}]);
    let definition: GraphDefinition = serde_json::from_value(serde_json::json!({
        "params":["speed"], "motions":{
            "idle":{"kind":"clip","clip":"idle"}, "first":{"kind":"clip","clip":"move","looping":false},
            "move":{"kind":"clip","clip":"move"}
        }, "layers":[{"name":"body","entry":"move","states":[
            {"name":"idle","motion":"idle"}, {"name":"first","motion":"first"}, {"name":"move","motion":"move"}
        ],"transitions":[
            {"from":"idle","to":"first","conditions":go,"fade":0.1},
            {"from":"idle","to":"move","conditions":go,"fade":0.1},
            {"from":"move","to":"idle","conditions":[{"param":"speed","op":"le","value":0}],"fade":0.1}
        ]}]
    }))
    .unwrap();
    let graph = definition
        .build(&|name| Some(if name == "idle" { 1 } else { 2 }))
        .unwrap();
    anim.add_graph(1, graph.clone()).unwrap();
    let actor = world
        .spawn((
            Skeleton {
                asset: 1,
                ..Default::default()
            },
            AnimationGraph::new(1),
        ))
        .unwrap();
    // Three ticks into the fade the stride still shows; after ten it is gone.
    for (stopped, next) in [(3, "move"), (10, "first")] {
        let mut go = |speed: f32, ticks: u32| {
            let mut g: AnimationGraph = world.get(actor).unwrap();
            g.set_param(0, speed);
            world.insert(actor, g).unwrap();
            for _ in 0..ticks {
                world.step().unwrap();
            }
            state_name(&graph, &world.get(actor).unwrap()).map(str::to_owned)
        };
        assert_eq!(go(0., stopped).as_deref(), Some("idle"));
        assert_eq!(go(1., 1).as_deref(), Some(next));
    }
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
                    duration: None,
                    gait: false,
                    sync: None,
                },
                State {
                    name: "Attack".into(),
                    motion: 1,
                    speed: 1.0,
                    duration: None,
                    gait: false,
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
                inertialize: false,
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

#[test]
fn morph_index_lookup_resolves_names() {
    let (_world, anim) = new_world();
    let mut skel = make_chain_skeleton(1.0);
    skel.morph_names = vec!["jawOpen".into(), "smile".into()];
    assert_eq!(skel.morph_index("jawOpen"), Some(0));
    assert_eq!(skel.morph_index("smile"), Some(1));
    assert_eq!(skel.morph_index("missing"), None);
    anim.add_skeleton(77, skel).unwrap();
    assert_eq!(anim.morph_index(77, "smile"), Some(1));
    assert_eq!(anim.morph_index(77, "missing"), None);
}

/// [`SlopedGround`] under a skeleton, whether its controller walks it, and
/// the prints told.
struct Walked(SlopedGround, bool, Arc<Mutex<Vec<Footprint>>>);

impl AnimationEnvironment for Walked {
    fn with_rays(
        &self,
        ctx: &SystemContext<'_>,
        run: &mut dyn FnMut(&GroundRay<'_>),
    ) -> og_core::Result<()> {
        self.0.with_rays(ctx, run)
    }
    fn walks(&self, _: &SystemContext<'_>, _: Entity) -> og_core::Result<Option<f32>> {
        Ok(self.1.then_some(0.3))
    }
    fn tell_prints(
        &self,
        _: &SystemContext<'_>,
        _: &[Entity],
        prints: &[Footprint],
    ) -> og_core::Result<()> {
        self.2.lock().unwrap().extend(prints);
        Ok(())
    }
    fn cast_sphere(
        &self,
        from: Vec3,
        to: Vec3,
        radius: f32,
        mask: u32,
        exclude: Entity,
    ) -> og_core::Result<Option<SurfaceHit>> {
        self.0.cast_sphere(from, to, radius, mask, exclude)
    }
    fn wind_at(&self, point: Vec3) -> Vec3 {
        self.0.wind_at(point)
    }
    fn move_controller(
        &self,
        ctx: &mut SystemContext<'_>,
        entity: Entity,
        displacement: Vec3,
    ) -> og_core::Result<()> {
        self.0.move_controller(ctx, entity, displacement)
    }
}

struct SlopedGround(Option<Entity>);
impl AnimationEnvironment for SlopedGround {
    fn with_rays(
        &self,
        ctx: &SystemContext<'_>,
        run: &mut dyn FnMut(&GroundRay<'_>),
    ) -> og_core::Result<()> {
        let gone = self.0.is_some_and(|body| !ctx.is_alive(body));
        run(&|origin, _, _, _| {
            Ok(if origin.x < 0.0 {
                Some(SurfaceHit {
                    body: None,
                    point: Vec3::new(origin.x, -0.15, origin.z),
                    normal: Vec3::new(0.25, 0.968_245_8, 0.0).normalize(),
                })
            } else if gone {
                None
            } else {
                Some(SurfaceHit {
                    body: self.0,
                    point: Vec3::new(origin.x, if origin.z > 0.26 { 0.09 } else { 0. }, origin.z),
                    normal: Vec3::Y,
                })
            })
        });
        Ok(())
    }
    fn cast_sphere(
        &self,
        _from: Vec3,
        _to: Vec3,
        _radius: f32,
        _mask: u32,
        _exclude: Entity,
    ) -> og_core::Result<Option<SurfaceHit>> {
        Ok(None)
    }
    fn wind_at(&self, _point: Vec3) -> Vec3 {
        Vec3::ZERO
    }
    fn move_controller(
        &self,
        _ctx: &mut SystemContext<'_>,
        _entity: Entity,
        _displacement: Vec3,
    ) -> og_core::Result<()> {
        Ok(())
    }
}

fn shoe_skeleton() -> SkeletonAsset {
    let n = |name: &str, parent: u32, t: [f32; 3]| SkeletonNode {
        name: name.into(),
        parent,
        rest: Trs::new(Vec3::from(t), Quat::IDENTITY, Vec3::ONE),
        mesh: NONE,
    };
    SkeletonAsset {
        nodes: vec![
            n("root", NONE, [0.0, 0.0, 0.0]),
            n("hips", 0, [0.0, 1.0, 0.0]),
            n("thigh.L", 1, [-0.2, 0.0, 0.0]),
            n("shin.L", 2, [0.0, -0.45, 0.0]),
            n("foot.L", 3, [0.0, -0.45, 0.0]),
            n("thigh.R", 1, [0.2, 0.0, 0.0]),
            n("shin.R", 5, [0.0, -0.45, 0.0]),
            n("foot.R", 6, [0.0, -0.45, 0.0]),
            n("toe.R", 7, [0., -0.08, 0.15]),
            n("tip.R", 8, [0., 0., 0.10]),
        ],
        skins: vec![Skin {
            name: "s".into(),
            joints: (0..8).collect(),
            inverse_bind: vec![Mat4::IDENTITY; 8],
        }],
        ..Default::default()
    }
}

#[test]
fn standing_turn_holds_the_shoe_and_recovers_a_trailing_foot_without_snapping() {
    let (mut world, anim) = new_world();
    anim.add_skeleton(1, shoe_skeleton()).unwrap();
    idle_walk_graph(&anim);
    let actor = world
        .spawn((
            Transform::default(),
            Skeleton {
                asset: 1,
                ..Default::default()
            },
            AnimationGraph {
                asset: 1,
                ..Default::default()
            },
        ))
        .unwrap();
    for foot in [4, 7] {
        world
            .spawn((FootLock {
                skeleton: actor.to_bits(),
                foot,
                pelvis_drop: 0.06,
                max_distance: 0.55,
                max_plant_speed: 1.4,
                release: 0.2,
                ..Default::default()
            },))
            .unwrap();
    }
    for _ in 0..3 {
        world.step().unwrap();
    }
    let toe = || anim.node_matrix(actor, 1, 8).unwrap().w_axis.truncate();
    let before = toe();
    let rotation = og_core::facing::from_heading(0.1);
    world
        .insert(
            actor,
            Transform {
                quaternion: rotation,
                ..Default::default()
            },
        )
        .unwrap();
    world.step().unwrap();
    assert!((rotation * toe() - before).with_y(0.).length() < 0.001);

    // Brake with the right foot a quarter metre behind its rest position,
    // then turn away from it. Check the same toe even across unlock/relock.
    let mut last = rotation * toe();
    for tick in 1..=90 {
        let position = Vec3::Z * (tick as f32 * 0.0125).min(0.25);
        let yaw = (tick as f32 - 40.).clamp(0., 45.) * 2_f32.to_radians();
        let quaternion = og_core::facing::from_heading(yaw);
        world
            .insert(
                actor,
                Transform {
                    position,
                    quaternion,
                    ..Default::default()
                },
            )
            .unwrap();
        world.step().unwrap();
        let now = position + quaternion * toe();
        if tick == 40 {
            assert!(
                (toe() - before).with_y(0.).length() < 0.01,
                "trailing foot did not recover"
            );
        }
        assert!(
            now.distance(last) < 0.08,
            "tick {tick}: {last:?} -> {now:?}"
        );
        last = now;
    }
}

#[test]
fn walking_support_rolls_from_heel_to_bending_toe_then_releases() {
    for speed in [1.2, 1.6, 2.] {
        check_walking_support(speed, false, false);
    }
    check_walking_support(1.6, false, true);
}

#[test]
fn blended_stride_can_plant_the_bending_toe_without_a_heel_strike() {
    check_walking_support(1.6, true, false);
    check_walking_support(1.6, true, true);
}

fn check_walking_support(speed: f32, forefoot_first: bool, skinned: bool) {
    let (mut world, anim) = new_world();
    anim.set_environment(SlopedGround(None));
    let mut skel = shoe_skeleton();
    // The shoe extends past the toe marker. Its material point must stay
    // planted even as the toe bends independently of the ankle.
    let tip = Vec3::new(0., -0.02, if skinned { 0.14 } else { 0.10 });
    let rig = skinned.then(|| {
        skel.nodes[0].mesh = 0;
        skel.skins[0].joints.push(8);
        skel.skins[0].inverse_bind.push(Mat4::IDENTITY);
        let mut rig = FootRig::new(HumanoidMap::detect(&skel));
        rig.bind_soles(
            &skel,
            &[0],
            &[cooked::SkinStream {
                primitive: 0,
                mesh: 0,
                wear: cooked::Wear::Painted,
                joints: vec![[7, 0, 0, 0], [8, 0, 0, 0]],
                weights: vec![[1., 0., 0., 0.]; 2],
            }],
            |_| Some([Vec3::new(0., -0.1, -0.04), tip].into_iter()),
        );
        (1, std::sync::Arc::new(rig))
    });
    anim.add_skeleton(1, skel).unwrap();
    idle_walk_graph(&anim);
    let mut clip = make_dummy_clip("move");
    let pitch = if forefoot_first {
        [0., 0.03, 0.06, 0.06, 0.06, 0.06]
    } else {
        [-0.15, -0.12, -0.10, 0., 0., 0.]
    };
    for (node, name, angles) in [
        (7, "foot.R", pitch),
        (8, "toe.R", [0., 0., 0., 0.1, 0.2, 0.3]),
    ] {
        clip.channels.push(Channel {
            node,
            node_name: name.into(),
            path: ChannelPath::Rotation,
            step: false,
            lanes: 4,
            samples: Samples::F32(
                (0..clip.frames as usize)
                    .flat_map(|i| {
                        og_core::math::quat_from_axis_angle(Vec3::X, angles[i.min(5)]).to_array()
                    })
                    .collect(),
            ),
        });
    }
    clip.channels.push(Channel {
        node: 5,
        node_name: "thigh.R".into(),
        path: ChannelPath::Translation,
        step: false,
        lanes: 3,
        samples: Samples::F32(
            (0..clip.frames)
                .flat_map(|i| [0.2, if i >= 7 { 0.12 } else { 0. }, 0.])
                .collect(),
        ),
    });
    anim.add_clip_with_rig(2, clip, rig).unwrap();
    let mut graph = AnimationGraph {
        asset: 1,
        speed: 6.,
        ..Default::default()
    };
    graph.set_param(0, speed);
    let e = world
        .spawn((
            Transform::default(),
            Skeleton {
                asset: 1,
                ..Default::default()
            },
            graph,
        ))
        .unwrap();
    let foot = world
        .spawn((FootLock {
            skeleton: e.to_bits(),
            foot: 7,
            ground_reach: 0.3,
            pelvis_drop: 0.1,
            ..Default::default()
        },))
        .unwrap();
    let step = |world: &mut World, z| {
        world
            .insert(
                e,
                Transform {
                    position: Vec3::Z * z,
                    ..Default::default()
                },
            )
            .unwrap();
        world.step().unwrap();
        anim.foot_contact(foot).unwrap()
    };
    step(&mut world, 0.);
    let landing = step(&mut world, 0.005);
    assert_eq!(landing.forefoot, forefoot_first);
    assert!(landing.anchor.is_some());
    let snap = world.snapshot();
    let roll = |world: &mut World| {
        let mut last = None;
        for i in 2..=5 {
            let z = i as f32 * 0.005;
            let contact = step(world, z);
            assert!(i < 3 || contact.forefoot);
            if contact.forefoot {
                let tip = anim.output(e).unwrap().nodes[8].transform_point3(tip);
                assert!(contact.anchor.is_some());
                let at = tip.z + z;
                assert!((at - *last.get_or_insert(at)).abs() < 0.0001);
            }
        }
        assert!(last.is_some());
        step(world, 0.03);
        assert!(step(world, 0.035).anchor.is_none());
        world.snapshot()
    };
    let after = roll(&mut world);
    world.restore(&snap).unwrap();
    assert_eq!(roll(&mut world), after);
}

/// A walked humanoid's feet are held as by an og.FootLock on each, one named
/// lock takes both over, and a restore goes on alike.
#[test]
fn a_controller_locks_its_humanoid_s_feet_unless_a_foot_lock_names_them() {
    let lock = |e: Entity, foot: u32| FootLock {
        skeleton: e.to_bits(),
        foot,
        step_height: 0.3,
        max_plant_speed: 1.4,
        max_distance: 0.55,
        release: 0.2,
        ..FootLock::default()
    };
    let steps = |walked: bool, named: &[u32], restored: bool| {
        let (mut world, anim) = new_world();
        let prints = Arc::new(Mutex::new(Vec::new()));
        anim.set_environment(Walked(SlopedGround(None), walked, prints.clone()));
        anim.add_skeleton(1, shoe_skeleton()).unwrap();
        anim.add_clip(2, make_dummy_clip("stand")).unwrap();
        let player = AnimationPlayer {
            clip: 2,
            ..Default::default()
        };
        let skeleton = Skeleton {
            asset: 1,
            ..Skeleton::default()
        };
        let e = world
            .spawn((Transform::default(), player, skeleton))
            .unwrap();
        for &foot in named {
            world.spawn((lock(e, foot),)).unwrap();
        }
        let poses = (0..12)
            .map(|k| {
                let at = Transform::at(Vec3::Z * (0.004 * k as f32));
                world.insert(e, at).unwrap();
                world.step().unwrap();
                if restored && k == 5 {
                    let held = world.snapshot();
                    world.step().unwrap();
                    world.restore(&held).unwrap();
                }
                anim.output(e).unwrap().nodes
            })
            .collect::<Vec<_>>();
        let prints = prints.lock().unwrap().clone();
        (poses, prints)
    };
    let walked = steps(true, &[], false);
    assert_eq!(walked.1.len(), 2, "each foot comes down once");
    assert_eq!(walked, steps(false, &[4, 7], false));
    assert_ne!(walked, steps(false, &[], false));
    assert_eq!(walked, steps(true, &[], true));
    assert_eq!(steps(true, &[4], false), steps(false, &[4], false));
    assert_ne!(walked, steps(true, &[4], false));
}

#[test]
fn foot_lock_two_pass_shared_pelvis_drop_ankle_height_and_normal_tilt() {
    let (mut world, anim) = new_world();
    let platform = world.spawn((Transform::default(),)).unwrap();
    anim.set_environment(SlopedGround(None));
    let mut skel = shoe_skeleton();
    // The right shoe extends 3 cm below the rig's nominal sole. The left
    // foot uses the explicit ankle height even with the same shoe.
    skel.nodes[0].mesh = 0;
    let mut rig = FootRig::new(HumanoidMap::detect(&skel));
    let shoe = Vec3::new(0.03, -0.13, 0.18);
    rig.bind_soles(
        &skel,
        &[0],
        &[cooked::SkinStream {
            primitive: 0,
            mesh: 0,
            wear: cooked::Wear::Painted,
            joints: vec![[4, 0, 0, 0], [7, 0, 0, 0]],
            weights: vec![[1., 0., 0., 0.]; 2],
        }],
        |_| Some([shoe, shoe].into_iter()),
    );
    anim.add_skeleton(1, skel).unwrap();
    anim.add_clip_with_rig(
        2,
        make_dummy_clip("stand"),
        Some((1, std::sync::Arc::new(rig))),
    )
    .unwrap();
    let e = world
        .spawn((
            Transform::default(),
            AnimationPlayer {
                clip: 2,
                ..Default::default()
            },
            Skeleton {
                asset: 1,
                ..Skeleton::default()
            },
        ))
        .unwrap();
    world
        .spawn((FootLock {
            skeleton: e.to_bits(),
            foot: 4,
            pelvis_drop: 0.4,
            ground_reach: 1.0,
            ankle_height: 0.08,
            always_ground: true,
            ..FootLock::default()
        },))
        .unwrap();
    let right = world
        .spawn((FootLock {
            skeleton: e.to_bits(),
            foot: 7,
            pelvis_drop: 0.4,
            ground_reach: 1.0,
            always_ground: true,
            ..FootLock::default()
        },))
        .unwrap();

    world.step().unwrap();
    let out = anim.output(e).unwrap();
    // The sole stays on the hit; the ankle lies along the normal, not world up.
    let contact = Vec3::new(-0.2, -0.15, 0.);
    let ankle = contact + Vec3::new(0.25, 0.968_245_8, 0.) * 0.08;
    let hips_y = out.nodes[1].w_axis.y;
    assert!(out.nodes[7].transform_point3(shoe).y.abs() < 0.001);
    assert!((hips_y - (0.9 + ankle.y)).abs() < 0.001);
    assert!(out.nodes[4].w_axis.truncate().distance(ankle) < 0.001);
    assert!(
        out.nodes[4]
            .transform_point3(-Vec3::Y * 0.08)
            .distance(contact)
            < 0.001
    );
    // Left foot +Y axis should tilt toward the sloped surface normal (x > 0.2).
    let left_up = out.nodes[4].y_axis.truncate().normalize();
    assert!(
        left_up.x > 0.2,
        "left foot should align to slope normal, got up={left_up:?}"
    );
    // The heel is the pivot, not the offset mesh vertex used for clearance.
    let heel = -Vec3::Y * 0.13;
    // Descending a slope moves the root down faster than a planted sole
    // drifts horizontally. A subsequent lift must still release the foot.
    let standing = world.snapshot();
    let mut lock = world.get::<FootLock>(right).unwrap();
    lock.always_ground = false;
    lock.max_plant_speed = 1.4;
    world.insert(right, lock).unwrap();
    for (x, height, locked) in [
        (0.015, -0.025, true),
        (0.015, -0.01, false),
        (0.05, -0.01, false),
    ] {
        world
            .insert(
                e,
                Transform {
                    position: Vec3::new(x, height, 0.),
                    ..Default::default()
                },
            )
            .unwrap();
        world.step().unwrap();
        assert_eq!(world.get::<FootLock>(right).unwrap().locked, locked);
    }
    world.restore(&standing).unwrap();
    // When a platform replaces the floor, plant under the current pose,
    // not at the anchor that belonged to the floor.
    anim.set_environment(SlopedGround(Some(platform)));
    let stride = Vec3::Z * 0.06;
    world
        .insert(
            e,
            Transform {
                position: stride,
                ..Default::default()
            },
        )
        .unwrap();
    world.step().unwrap();
    let out = anim.output(e).unwrap();
    let initial = out.nodes[7].transform_point3(heel);
    assert!(initial.z.abs() < 0.001, "stale floor anchor: {initial:?}");
    let moved = Transform {
        position: Vec3::new(0.05, 0., -0.02),
        quaternion: og_core::math::quat_from_axis_angle(Vec3::Y, 0.2),
        ..Default::default()
    };
    let snapshot = world.snapshot();
    let advance = |world: &mut World| {
        world.insert(platform, moved).unwrap();
        world.step().unwrap();
        let foot = anim.output(e).unwrap().nodes[7];
        assert!(foot.transform_point3(shoe).y.abs() < 0.001);
        let sole = foot.transform_point3(heel);
        let contact = anim.foot_contact(right).unwrap();
        assert_eq!(contact.body, Some(platform));
        // The animation samples the rig's 10 cm heel; mesh clearance adds 3 cm.
        let nominal = foot.transform_point3(-Vec3::Y * 0.10);
        assert!(contact.solved_model.unwrap()[0].distance(nominal) < 0.001);
        assert!(
            moved
                .matrix()
                .inverse()
                .transform_point3(sole + stride)
                .distance(initial + stride)
                < 0.001,
            "{initial:?} -> {sole:?}"
        );
        world.snapshot()
    };
    let after = advance(&mut world);
    world.restore(&snapshot).unwrap();
    assert_eq!(advance(&mut world), after);
    world.despawn(platform).unwrap();
    for _ in 0..3 {
        world.step().unwrap();
        assert!(!world.get::<FootLock>(right).unwrap().locked);
    }

    // A native clip has no solved shoe mesh. Bending only the toes still
    // has to lift the ankle, even when both lock pivots are level.
    anim.set_environment(SlopedGround(None));
    let mut bent = make_dummy_clip("toe roll");
    bent.channels.push(Channel {
        node: 8,
        node_name: "toe.R".into(),
        path: ChannelPath::Rotation,
        step: false,
        lanes: 4,
        samples: Samples::F32(
            og_core::math::quat_from_axis_angle(Vec3::X, 0.5)
                .to_array()
                .repeat(bent.frames as usize),
        ),
    });
    anim.add_clip(2, bent).unwrap();
    world.step().unwrap();
    let toe = anim.output(e).unwrap().nodes[8];
    assert!(toe.transform_point3(Vec3::new(0., -0.02, 0.10)).y.abs() < 0.001);
    // The heel stays on the lower tread's side of the edge, but the bent
    // toe extends over it. A rise outside the controller's budget is a wall.
    for (step_height, expected) in [(0.08, 0.), (0.10, 0.09)] {
        let mut lock = world.get::<FootLock>(right).unwrap();
        lock.step_height = step_height;
        world.insert(right, lock).unwrap();
        world.step().unwrap();
        let tip = anim.output(e).unwrap().nodes[8].transform_point3(Vec3::new(0., -0.02, 0.10));
        assert!(
            tip.z > 0.2 && (-0.001..0.01).contains(&(tip.y - expected)),
            "{tip:?}"
        );
    }
}

#[test]
fn node_constraints_drive_both_sockets_and_skin_after_ik() {
    use og_bundle::format::{NodeConstraintRow, node_constraint::AIM};
    let (mut world, anim) = new_world();
    let mut asset = make_chain_skeleton(1.0);
    asset.constraints.push(NodeConstraintRow {
        node: 2,
        source: 0,
        kind: AIM,
        axis: 1,
        weight: 1.0,
    });
    anim.add_skeleton(1, asset).unwrap();
    let e = world
        .spawn((
            Transform::default(),
            Skeleton {
                asset: 1,
                ..Default::default()
            },
        ))
        .unwrap();
    world
        .spawn((IkChain {
            skeleton: e.to_bits(),
            tip: 2,
            bones: 2,
            target: Vec3::new(1.0, 1.0, 0.0),
            target_rotation: Quat::IDENTITY,
            rotation_weight: 1.0,
            weight: 1.0,
            space: IK_MODEL,
            ..Default::default()
        },))
        .unwrap();
    world.step().unwrap();
    let out = anim.output(e).unwrap();
    let tip = out.nodes[2];
    assert!(tip.w_axis.x > 0.9);
    assert!(
        tip.transform_vector3(Vec3::X)
            .distance(-tip.w_axis.truncate().normalize())
            < 0.0001
    );
    assert_eq!(out.palette[2], tip);
}

#[test]
fn ik_chain_origin_moves_the_target_without_turning_or_scaling_the_offset() {
    let (mut world, anim) = new_world();
    let mut rig = make_chain_skeleton(0.5);
    let shoulder = Vec3::new(-0.3, 1.35, 0.2);
    rig.nodes[0].rest.translation = shoulder;
    rig.nodes[0].rest.rotation = og_core::math::quat_from_axis_angle(Vec3::Y, 0.8);
    anim.add_skeleton(1, rig).unwrap();
    let actor = world
        .spawn((
            Transform::default(),
            Skeleton {
                asset: 1,
                ..Skeleton::default()
            },
        ))
        .unwrap();
    let offset = Vec3::new(0.25, -0.3, 0.45);
    world
        .spawn((IkChain {
            skeleton: actor.to_bits(),
            tip: 2,
            origin_bone: Str64::new("Root").unwrap(),
            space: IK_MODEL,
            target: offset,
            pole: Vec3::X,
            ..IkChain::default()
        },))
        .unwrap();
    world.step().unwrap();
    let tip = anim.output(actor).unwrap().nodes[2].w_axis.truncate();
    assert!(tip.distance(shoulder + offset) < 1e-4, "{tip:?}");
}

#[test]
fn ik_axis_turns_the_grip_and_wrist_together_without_tilting_or_scaling() {
    let (mut world, anim) = new_world();
    let mut rig = make_chain_skeleton(0.5);
    let origin = Vec3::new(-0.3, 1.35, 0.2);
    rig.nodes[0].rest.translation = origin;
    rig.nodes.push(SkeletonNode {
        name: "Across".into(),
        parent: NONE,
        rest: Trs::new(origin + Vec3::new(0.0, 0.1, 0.4), Quat::IDENTITY, Vec3::ONE),
        mesh: NONE,
    });
    anim.add_skeleton(1, rig).unwrap();
    let actor = world
        .spawn((
            Transform::default(),
            Skeleton {
                asset: 1,
                ..Default::default()
            },
        ))
        .unwrap();
    world
        .spawn((IkChain {
            skeleton: actor.to_bits(),
            tip: 2,
            space: IK_MODEL,
            origin_bone: Str64::new("Root").unwrap(),
            axis_bone: Str64::new("Across").unwrap(),
            target: Vec3::new(0.25, -0.3, 0.45),
            pole: Vec3::X,
            target_rotation: Quat::IDENTITY,
            rotation_weight: 1.0,
            ..Default::default()
        },))
        .unwrap();
    world.step().unwrap();
    let hand = anim.output(actor).unwrap().nodes[2];
    assert!(
        hand.w_axis
            .truncate()
            .distance(origin + Vec3::new(-0.45, -0.3, 0.25))
            < 1e-4
    );
    assert!(hand.x_axis.truncate().distance(Vec3::Z * 0.5) < 1e-4);
}

#[test]
fn ik_chain_rotates_tip_to_target_rotation() {
    let (mut world, anim) = new_world();
    anim.add_skeleton(1, make_chain_skeleton(1.0)).unwrap();
    let e = world
        .spawn((
            Transform::default(),
            Skeleton {
                asset: 1,
                ..Skeleton::default()
            },
        ))
        .unwrap();
    let want_rot = og_core::math::quat_from_axis_angle(Vec3::Y, 1.0);
    world
        .spawn((IkChain {
            skeleton: e.to_bits(),
            tip: 2,
            bones: 2,
            target: Vec3::new(0.0, 2.0, 0.0),
            target_rotation: want_rot,
            rotation_weight: 1.0,
            weight: 1.0,
            space: IK_MODEL,
            ..IkChain::default()
        },))
        .unwrap();

    world.step().unwrap();
    let out = anim.output(e).unwrap();
    let (_, tip_rot, _) = out.nodes[2].to_scale_rotation_translation();
    assert!(
        tip_rot.angle_between(want_rot) < 1e-3,
        "tip rotation {tip_rot:?} did not match target {want_rot:?}"
    );
}

#[test]
fn recorded_velocity_reaches_the_controller_without_also_moving_the_transform() {
    let (mut world, anim) = new_world();
    anim.set_environment(SlopedGround(None));
    anim.add_skeleton(1, make_chain_skeleton(1.)).unwrap();
    let mut clip = make_dummy_clip("in place");
    clip.placement.scale = 1.;
    clip.placement.velocity_z = 6.;
    anim.add_clip(10, clip).unwrap();
    let e = world
        .spawn((
            Transform::default(),
            Skeleton {
                asset: 1,
                root_motion: ROOT_MOTION_PLANAR,
                root_motion_mode: 1,
                ..Default::default()
            },
            AnimationPlayer {
                clip: 10,
                speed: 1.5,
                weight: 0.5,
                ..Default::default()
            },
        ))
        .unwrap();
    world.step().unwrap();
    let delta = world.get::<Skeleton>(e).unwrap().root_delta;
    assert!(delta.distance(Vec3::Z * 0.075) < 1e-6);
    assert_eq!(world.get::<Transform>(e).unwrap().position, Vec3::ZERO);
}

#[test]
fn motion_warp_converges_root_motion_to_target() {
    let (mut world, anim) = new_world();
    anim.add_skeleton(1, make_chain_skeleton(1.0)).unwrap();
    // Clip moving root node 0 along +Z by 1.0m over 1.0s (31 frames @ 30 Hz).
    let mut samples = Vec::new();
    for i in 0..31 {
        let z = i as f32 / 30.0;
        samples.extend_from_slice(&[0.0, 0.0, z]);
    }
    let clip = ClipAsset {
        name: "lunge".into(),
        duration: 1.0,
        rate: 30.0,
        source_rate: 30.0,
        placement: Default::default(),
        frames: 31,
        channels: vec![Channel {
            node: 0,
            node_name: "Root".into(),
            path: ChannelPath::Translation,
            step: false,
            lanes: 3,
            samples: Samples::F32(samples),
        }],
        events: Vec::new(),
    };
    anim.add_clip(10, clip).unwrap();

    let e = world
        .spawn((
            Transform::default(),
            Skeleton {
                asset: 1,
                root_motion: ROOT_MOTION_PLANAR,
                ..Skeleton::default()
            },
            AnimationPlayer {
                clip: 10,
                looping: false,
                ..AnimationPlayer::default()
            },
        ))
        .unwrap();
    world
        .spawn((MotionWarp {
            skeleton: e.to_bits(),
            target: Vec3::new(0.0, 0.0, 3.0),
            target_rotation: Quat::IDENTITY,
            start_time: 0.0,
            end_time: 1.0,
            weight: 1.0,
            warp_rotation: false,
            active: true,
        },))
        .unwrap();

    for _ in 0..60 {
        world.step().unwrap();
    }
    let tf = world.get::<Transform>(e).unwrap();
    assert!(
        (tf.position.z - 3.0).abs() < 0.05,
        "motion warp should converge entity to z=3.0, got {}",
        tf.position.z
    );
}

#[test]
fn inertialize_transition_decays_c1_and_roundtrips_snapshot() {
    let (mut world, anim) = new_world();
    anim.add_skeleton(1, make_chain_skeleton(1.0)).unwrap();
    let const_rot_clip = |name: &str, angle: f32| {
        let q = og_core::math::quat_from_axis_angle(Vec3::Z, angle).to_array();
        let mut samples = Vec::new();
        for _ in 0..31 {
            samples.extend_from_slice(&q);
        }
        ClipAsset {
            name: name.into(),
            duration: 1.0,
            rate: 30.0,
            source_rate: 30.0,
            placement: Default::default(),
            frames: 31,
            channels: vec![Channel {
                node: 1,
                node_name: "Upper".into(),
                path: ChannelPath::Rotation,
                step: false,
                lanes: 4,
                samples: Samples::F32(samples),
            }],
            events: Vec::new(),
        }
    };
    anim.add_clip(10, const_rot_clip("idle", 0.0)).unwrap();
    anim.add_clip(11, const_rot_clip("swing", 1.2)).unwrap();

    let graph = GraphAsset {
        params: vec!["go".into()],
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
                name: "swing".into(),
                motion: Motion::Clip {
                    clip: 11,
                    speed: 1.0,
                    looping: true,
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
                    name: "idle".into(),
                    motion: 0,
                    speed: 1.0,
                    duration: None,
                    gait: false,
                    sync: None,
                },
                State {
                    name: "swing".into(),
                    motion: 1,
                    speed: 1.0,
                    duration: None,
                    gait: false,
                    sync: None,
                },
            ],
            entry: 0,
            transitions: vec![Transition {
                from: Some(0),
                to: 1,
                conditions: vec![Condition {
                    param: 0,
                    op: Op::Gt,
                    value: 0.5,
                }],
                exit: None,
                fade: 0.5,
                interrupt: Interrupt::Any,
                inertialize: true,
            }],
            mask: Vec::new(),
        }],
        sync_groups: Vec::new(),
    };
    anim.add_graph(20, graph).unwrap();

    let e = world
        .spawn((
            Transform::default(),
            Skeleton {
                asset: 1,
                ..Skeleton::default()
            },
            AnimationGraph::new(20),
        ))
        .unwrap();

    world.step().unwrap();
    // Trigger inertialized transition to state 1 (1.2 rad).
    let mut g = world.get::<AnimationGraph>(e).unwrap();
    let _ = g.params.push(1.0);
    world.insert(e, g).unwrap();
    world.step().unwrap();

    let q_start = anim.output(e).unwrap().nodes[1]
        .to_scale_rotation_translation()
        .1;
    let target_q = og_core::math::quat_from_axis_angle(Vec3::Z, 1.2);
    // Immediately after transition, inertialization holds pose close to prior state.
    assert!(
        q_start.angle_between(Quat::IDENTITY) < 0.25,
        "inertialized pose should start near old pose, got angle {}",
        q_start.angle_between(Quat::IDENTITY)
    );

    // Snapshot mid-decay and verify exact roundtrip determinism.
    for _ in 0..5 {
        world.step().unwrap();
    }
    let snap = world.snapshot();
    for _ in 0..10 {
        world.step().unwrap();
    }
    let after = world.snapshot();
    world.restore(&snap).unwrap();
    for _ in 0..10 {
        world.step().unwrap();
    }
    assert_eq!(
        world.snapshot(),
        after,
        "inertialize state must roundtrip bit-for-bit"
    );

    // Finish decay past 0.5s: pose must settle at target_q.
    for _ in 0..30 {
        world.step().unwrap();
    }
    let q_end = anim.output(e).unwrap().nodes[1]
        .to_scale_rotation_translation()
        .1;
    assert!(
        q_end.angle_between(target_q) < 0.02,
        "inertialized pose should settle at target, diff={}",
        q_end.angle_between(target_q)
    );
}

#[test]
fn skeleton2d_bone_frame_drives_bone_attachment() {
    let mut world = World::new(&WorldDesc::default()).unwrap();
    let s2d = install_skeleton2d(&mut world).unwrap();
    let anim = install(&mut world).unwrap();
    anim.set_skeleton2d(s2d.clone());

    let rig = Rig2dAsset {
        texture: "atlas.png".into(),
        size: [64, 64],
        filter: SheetFilter::Nearest,
        unit: 10.0,
        bones: vec![
            Bone2d {
                name: "root".into(),
                parent: None,
                x: 0.0,
                y: 0.0,
                rotation: 0.0,
                skew: 0.0,
                scale: [1.0, 1.0],
                length: 10.0,
            },
            Bone2d {
                name: "hand".into(),
                parent: Some(0),
                x: 10.0,
                y: 5.0,
                rotation: 0.0,
                skew: 0.0,
                scale: [1.0, 1.0],
                length: 5.0,
            },
        ],
        slots: Vec::new(),
        attachments: Vec::new(),
        iks: Vec::new(),
        transforms: Vec::new(),
        paths: Vec::new(),
        clips: Vec::new(),
        skins: Vec::new(),
        armatures: Vec::new(),
    };
    s2d.add_rig(50, rig).unwrap();

    let skel = world
        .spawn((
            Transform {
                position: Vec3::new(2.0, 3.0, 0.0),
                ..Transform::default()
            },
            Skeleton2D {
                rig: 50,
                ..Skeleton2D::default()
            },
        ))
        .unwrap();
    let sword = world
        .spawn((
            Transform::default(),
            Parent {
                entity: skel.to_bits(),
            },
            BoneAttachment {
                bone: Str64::new("hand").unwrap(),
                ..BoneAttachment::default()
            },
        ))
        .unwrap();

    world.step().unwrap();
    let frame = s2d
        .bone_frame(&world, skel, "hand", 0, true)
        .unwrap()
        .expect("2D bone_frame should resolve");
    assert!((frame.w_axis.x - 1.0).abs() < 1e-4);
    assert!((frame.w_axis.y - 0.5).abs() < 1e-4);

    let frames = anim.attachment_frames(&world).unwrap();
    let bone_mat = frames
        .get(&sword.to_bits())
        .copied()
        .expect("BoneAttachment on Skeleton2D must register parent_frame");
    assert!(
        (bone_mat.w_axis.truncate() - Vec3::new(1.0, 0.5, 0.0)).length() < 1e-4,
        "expected sword bone frame at (1.0, 0.5, 0.0), got {:?}",
        bone_mat.w_axis
    );
}
