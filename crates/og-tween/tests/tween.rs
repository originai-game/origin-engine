//! Integration tests for `og-tween` write buckets, quaternion relative math,
//! timeline auto-kill / dead-entity GC, and full `f64`/`i32` precision.

use og_core::Reflect;
use og_core::glam::{Quat, Vec3};
use og_ecs::{World, WorldDesc};
use og_tween::{
    Child, Ease, GroupKind, Item, Leaf, Node, SYSTEM_CUSTOM, SYSTEM_TRANSFORM, SYSTEM_VISUAL,
    Target, Timeline, VISUAL_COMPONENTS, grant_custom, install,
};
use std::f32::consts::{FRAC_PI_2, PI};

#[test]
fn three_write_buckets_isolate_writes_and_advance_single_and_mixed_tweens() {
    #[derive(Clone, Copy, Default, Reflect)]
    #[reflect(name = "og.Transform")]
    struct TestTransform {
        position: Vec3,
        rotation: Quat,
        scale: Vec3,
    }

    #[derive(Clone, Copy, Default, Reflect)]
    #[reflect(name = "og.Sprite")]
    struct TestSprite {
        opacity: f32,
    }

    #[derive(Clone, Copy, Default, Reflect)]
    #[reflect(name = "Health")]
    struct Health {
        hp: f32,
    }

    #[derive(Clone, Copy, Default, Reflect)]
    #[reflect(name = "og.RigidBody")]
    struct FakePhysics {
        mass: f32,
    }

    let mut world = World::new(&WorldDesc {
        tick_rate: 10,
        seed: 1,
    })
    .unwrap();
    let tf_id = world.register::<TestTransform>().unwrap();
    let sp_id = world.register::<TestSprite>().unwrap();
    let hp_id = world.register::<Health>().unwrap();
    let _rb_id = world.register::<FakePhysics>().unwrap();

    let tweens = install(&mut world, &["Health".to_string()]).unwrap();

    let info = world.system_info();
    let writes_of = |name: &str| -> Vec<String> {
        info.iter()
            .find(|s| s.name == name)
            .unwrap_or_else(|| panic!("missing system {name}"))
            .writes
            .clone()
    };
    let tf_writes = writes_of(SYSTEM_TRANSFORM);
    let vis_writes = writes_of(SYSTEM_VISUAL);
    let cust_writes = writes_of(SYSTEM_CUSTOM);

    assert!(tf_writes.contains(&"og.Transform".to_string()));
    assert!(!tf_writes.contains(&"og.Sprite".to_string()));
    assert!(!tf_writes.contains(&"Health".to_string()));
    assert!(!tf_writes.contains(&"og.RigidBody".to_string()));

    assert!(vis_writes.contains(&"og.Sprite".to_string()));
    assert!(!vis_writes.contains(&"og.Transform".to_string()));
    assert!(!vis_writes.contains(&"Health".to_string()));
    assert!(!vis_writes.contains(&"og.RigidBody".to_string()));

    assert!(cust_writes.contains(&"Health".to_string()));
    assert!(!cust_writes.contains(&"og.Transform".to_string()));
    assert!(!cust_writes.contains(&"og.Sprite".to_string()));
    assert!(!cust_writes.contains(&"og.RigidBody".to_string()));

    let e1 = world
        .spawn((
            TestTransform {
                position: Vec3::ZERO,
                rotation: Quat::IDENTITY,
                scale: Vec3::ONE,
            },
            TestSprite { opacity: 1.0 },
            Health { hp: 10.0 },
        ))
        .unwrap();

    let e2 = world
        .spawn((
            TestTransform {
                position: Vec3::ZERO,
                rotation: Quat::IDENTITY,
                scale: Vec3::ONE,
            },
            TestSprite { opacity: 0.0 },
        ))
        .unwrap();

    let tf_schema = <TestTransform as Reflect>::schema();
    let sp_schema = <TestSprite as Reflect>::schema();
    let hp_schema = <Health as Reflect>::schema();

    tweens
        .start(
            Node::Leaf(
                Leaf::new(
                    Target::resolve(&tf_schema, tf_id.index(), e1.to_bits(), "position.x").unwrap(),
                    [10.0_f64],
                )
                .duration(0.2)
                .ease(Ease::Linear),
            ),
            false,
            1,
        )
        .unwrap();
    tweens
        .start(
            Node::Leaf(
                Leaf::new(
                    Target::resolve(&sp_schema, sp_id.index(), e1.to_bits(), "opacity").unwrap(),
                    [0.0_f64],
                )
                .duration(0.2)
                .ease(Ease::Linear),
            ),
            false,
            2,
        )
        .unwrap();
    tweens
        .start(
            Node::Leaf(
                Leaf::new(
                    Target::resolve(&hp_schema, hp_id.index(), e1.to_bits(), "hp").unwrap(),
                    [50.0_f64],
                )
                .duration(0.2)
                .ease(Ease::Linear),
            ),
            false,
            3,
        )
        .unwrap();

    let mut mixed = Timeline::default();
    mixed.insert(vec![
        Child::new(
            0.0,
            Item::Tween(
                Leaf::new(
                    Target::resolve(&tf_schema, tf_id.index(), e2.to_bits(), "position.y").unwrap(),
                    [4.0_f64],
                )
                .duration(0.2)
                .ease(Ease::Linear),
            ),
        ),
        Child::new(
            0.0,
            Item::Tween(
                Leaf::new(
                    Target::resolve(&sp_schema, sp_id.index(), e2.to_bits(), "opacity").unwrap(),
                    [1.0_f64],
                )
                .duration(0.2)
                .ease(Ease::Linear),
            ),
        ),
    ]);
    let mixed_h = tweens
        .start(Node::Timeline(Box::new(mixed)), false, 4)
        .unwrap();

    world.step().unwrap();
    assert!((world.get::<TestTransform>(e1).unwrap().position.x - 5.0).abs() < 1e-4);
    assert!((world.get::<TestSprite>(e1).unwrap().opacity - 0.5).abs() < 1e-4);
    assert!((world.get::<Health>(e1).unwrap().hp - 30.0).abs() < 1e-4);
    assert!((world.get::<TestTransform>(e2).unwrap().position.y - 2.0).abs() < 1e-4);
    assert!((world.get::<TestSprite>(e2).unwrap().opacity - 0.5).abs() < 1e-4);

    world.step().unwrap();
    assert!((world.get::<TestTransform>(e1).unwrap().position.x - 10.0).abs() < 1e-4);
    assert!((world.get::<TestSprite>(e1).unwrap().opacity - 0.0).abs() < 1e-4);
    assert!((world.get::<Health>(e1).unwrap().hp - 50.0).abs() < 1e-4);
    assert!((world.get::<TestTransform>(e2).unwrap().position.y - 4.0).abs() < 1e-4);
    assert!((world.get::<TestSprite>(e2).unwrap().opacity - 1.0).abs() < 1e-4);
    assert!(
        !tweens.is_active(mixed_h),
        "mixed timeline should auto-kill on completion"
    );
}

#[test]
fn quat_relative_tween_multiplies_rotations_instead_of_adding_components() {
    #[derive(Clone, Copy, Default, Reflect)]
    #[reflect(name = "og.Transform")]
    struct RotTransform {
        rotation: Quat,
    }

    let mut world = World::new(&WorldDesc {
        tick_rate: 10,
        seed: 1,
    })
    .unwrap();
    let tf_id = world.register::<RotTransform>().unwrap();
    let tweens = install(&mut world, &[]).unwrap();

    let start_q = og_core::math::quat_from_axis_angle(Vec3::Y, FRAC_PI_2);
    let delta_q = og_core::math::quat_from_axis_angle(Vec3::Y, FRAC_PI_2);
    let expected_q = og_core::math::quat_from_axis_angle(Vec3::Y, PI);

    let e = world.spawn((RotTransform { rotation: start_q },)).unwrap();

    let schema = <RotTransform as Reflect>::schema();
    let target = Target::resolve(&schema, tf_id.index(), e.to_bits(), "rotation").unwrap();
    tweens
        .start(
            Node::Leaf(
                Leaf::new(target, delta_q.to_array())
                    .relative(true)
                    .duration(0.2)
                    .ease(Ease::Linear),
            ),
            false,
            0,
        )
        .unwrap();

    world.step().unwrap();
    let mid = world.get::<RotTransform>(e).unwrap().rotation;
    assert!(
        (mid.length() - 1.0).abs() < 1e-5,
        "mid-tween quat must stay unit length: {mid:?}"
    );

    world.step().unwrap();
    let end = world.get::<RotTransform>(e).unwrap().rotation;
    assert!(
        (end.length() - 1.0).abs() < 1e-5,
        "final quat must stay unit length: {end:?}"
    );
    assert!(
        end.dot(expected_q).abs() > 0.9999,
        "relative 90deg + 90deg Y rotation must equal 180deg Y ({expected_q:?}), got {end:?}"
    );
}

#[test]
fn timeline_auto_kills_by_default_and_reaps_dead_entity_targets() {
    #[derive(Clone, Copy, Default, Reflect)]
    #[reflect(name = "Counter")]
    struct Counter {
        value: f32,
    }

    assert!(
        Timeline::default().auto_kill,
        "Timeline::default().auto_kill must default to true"
    );

    let mut world = World::new(&WorldDesc {
        tick_rate: 10,
        seed: 1,
    })
    .unwrap();
    let cid = world.register::<Counter>().unwrap();
    let tweens = install(&mut world, &["Counter".to_string()]).unwrap();
    let schema = <Counter as Reflect>::schema();

    let e1 = world.spawn((Counter { value: 0.0 },)).unwrap();
    let mut tl1 = Timeline::default();
    tl1.insert(vec![Child::new(
        0.0,
        Item::Tween(
            Leaf::new(
                Target::resolve(&schema, cid.index(), e1.to_bits(), "value").unwrap(),
                [5.0_f64],
            )
            .duration(0.1)
            .ease(Ease::Linear),
        ),
    )]);
    let h1 = tweens
        .start(Node::Timeline(Box::new(tl1)), false, 1)
        .unwrap();

    let e2 = world.spawn((Counter { value: 0.0 },)).unwrap();
    let mut tl2 = Timeline::default();
    tl2.auto_kill = false;
    tl2.insert(vec![Child::new(
        0.0,
        Item::Tween(
            Leaf::new(
                Target::resolve(&schema, cid.index(), e2.to_bits(), "value").unwrap(),
                [10.0_f64],
            )
            .duration(1.0)
            .ease(Ease::Linear),
        ),
    )]);
    let h2 = tweens
        .start(Node::Timeline(Box::new(tl2)), false, 2)
        .unwrap();

    let mut tl3 = Timeline::default();
    tl3.insert(vec![Child::new(0.2, Item::Call("ping".to_string()))]);
    let h3 = tweens
        .start(Node::Timeline(Box::new(tl3)), false, 3)
        .unwrap();

    world.step().unwrap();
    assert!(!tweens.is_active(h1), "default timeline must auto-kill");
    assert!(tweens.is_active(h2));
    assert!(tweens.is_active(h3));

    world.despawn(e2).unwrap();
    world.step().unwrap();
    assert!(
        !tweens.is_active(h2),
        "timeline with all target entities dead must be garbage-collected"
    );
    assert!(
        !tweens.is_active(h3),
        "call-only timeline should complete and auto-kill at t=0.2"
    );
    assert_eq!(tweens.count(), 0);
}

#[test]
fn tween_vec_preserves_f64_and_i32_precision_without_f32_truncation() {
    #[derive(Clone, Copy, Default, Reflect)]
    #[reflect(name = "BigNumbers")]
    struct BigNumbers {
        score: i32,
        epoch: f64,
    }

    let mut world = World::new(&WorldDesc {
        tick_rate: 4,
        seed: 1,
    })
    .unwrap();
    let bid = world.register::<BigNumbers>().unwrap();
    let tweens = install(&mut world, &[]).unwrap();
    grant_custom(&mut world, "BigNumbers").unwrap();

    let start_score: i32 = 100_000_000;
    let end_score: i32 = 100_000_004;
    let start_epoch: f64 = 1_000_000_000_000.0;
    let end_epoch: f64 = 1_000_000_000_004.0;
    let e = world
        .spawn((BigNumbers {
            score: start_score,
            epoch: start_epoch,
        },))
        .unwrap();

    let schema = <BigNumbers as Reflect>::schema();
    tweens
        .start(
            Node::Leaf(
                Leaf::new(
                    Target::resolve(&schema, bid.index(), e.to_bits(), "score").unwrap(),
                    [f64::from(end_score)],
                )
                .duration(1.0)
                .ease(Ease::Linear),
            ),
            false,
            0,
        )
        .unwrap();
    tweens
        .start(
            Node::Leaf(
                Leaf::new(
                    Target::resolve(&schema, bid.index(), e.to_bits(), "epoch").unwrap(),
                    [end_epoch],
                )
                .duration(1.0)
                .ease(Ease::Linear),
            ),
            false,
            0,
        )
        .unwrap();

    world.step().unwrap();
    world.step().unwrap();
    let mid = world.get::<BigNumbers>(e).unwrap();
    assert_eq!(
        mid.score, 100_000_002,
        "i32 beyond 2^24 must not lose precision"
    );
    assert_eq!(
        mid.epoch, 1_000_000_000_002.0,
        "f64 beyond f32 precision must not lose precision"
    );

    let snap = world.snapshot();
    world.step().unwrap();
    world.restore(&snap).unwrap();

    world.step().unwrap();
    world.step().unwrap();
    let fin = world.get::<BigNumbers>(e).unwrap();
    assert_eq!(fin.score, end_score);
    assert_eq!(fin.epoch, end_epoch);
}

#[test]
fn visual_components_list_contains_real_visual_types_and_no_phantoms() {
    for expected in [
        "og.Sprite",
        "og.Mesh",
        "og.Model",
        "og.DirectionalLight",
        "og.PointLight",
        "og.SpotLight",
        "og.RectLight",
        "og.VirtualCamera",
    ] {
        assert!(
            VISUAL_COMPONENTS.contains(&expected),
            "expected real visual component '{expected}' in VISUAL_COMPONENTS"
        );
    }
    for bogus in ["og.Light", "og.Material", "og.PostEffects", "og.Camera"] {
        assert!(
            !VISUAL_COMPONENTS.contains(&bogus),
            "phantom/resource name '{bogus}' must not appear in VISUAL_COMPONENTS"
        );
    }
}

#[test]
fn mixed_bucket_sequence_preserves_carry_dt_across_backward_bucket_transition() {
    #[derive(Clone, Copy, Default, Reflect)]
    #[reflect(name = "og.Transform")]
    struct TestTransform {
        position: Vec3,
    }

    #[derive(Clone, Copy, Default, Reflect)]
    #[reflect(name = "og.Sprite")]
    struct TestSprite {
        opacity: f32,
    }

    let mut world = World::new(&WorldDesc {
        tick_rate: 10, // dt = 0.1s
        seed: 7,
    })
    .unwrap();
    let tf_id = world.register::<TestTransform>().unwrap();
    let sp_id = world.register::<TestSprite>().unwrap();
    let tweens = install(&mut world, &[]).unwrap();

    let e = world
        .spawn((
            TestTransform {
                position: Vec3::ZERO,
            },
            TestSprite { opacity: 1.0 },
        ))
        .unwrap();

    let tf_schema = <TestTransform as Reflect>::schema();
    let sp_schema = <TestSprite as Reflect>::schema();

    // Sequence: Visual (0.05s) -> Transform (0.20s).
    // Tick 1 (dt = 0.10s): Visual finishes at 0.05s leaving carry_dt = 0.05s for Transform.
    // Tick 2 (dt = 0.10s): Transform receives 0.05 + 0.10 = 0.15s -> position.x = 7.5 (75% of 10.0).
    // Tick 3 (dt = 0.10s): Transform receives 0.10s -> elapsed 0.25 >= 0.20 -> completes at 10.0.
    let seq = Node::group(
        GroupKind::Sequence,
        vec![
            Leaf::new(
                Target::resolve(&sp_schema, sp_id.index(), e.to_bits(), "opacity").unwrap(),
                [0.0_f64],
            )
            .duration(0.05)
            .ease(Ease::Linear),
            Leaf::new(
                Target::resolve(&tf_schema, tf_id.index(), e.to_bits(), "position.x").unwrap(),
                [10.0_f64],
            )
            .duration(0.20)
            .ease(Ease::Linear),
        ],
        0,
    );
    let handle = tweens.start(seq, false, 0).unwrap();

    // Tick 1: Visual completes, carry_dt (0.05s) preserved across bucket boundary.
    world.step().unwrap();
    assert!((world.get::<TestSprite>(e).unwrap().opacity - 0.0).abs() < 1e-5);
    assert!(tweens.is_active(handle));

    // Snapshot & restore right after Tick 1 to verify carry_dt survives persistence.
    let snap = world.snapshot();
    world.restore(&snap).unwrap();

    // Tick 2: Transform advances by carry_dt (0.05) + dt (0.10) = 0.15 -> 7.5.
    world.step().unwrap();
    let x_after_2 = world.get::<TestTransform>(e).unwrap().position.x;
    assert!(
        (x_after_2 - 7.5).abs() < 1e-4,
        "expected Transform to receive carried 0.05s + 0.10s = 0.15s (x=7.5), got {x_after_2}"
    );
    assert!(tweens.is_active(handle));

    // Tick 3: Transform completes at 10.0.
    world.step().unwrap();
    let x_after_3 = world.get::<TestTransform>(e).unwrap().position.x;
    assert!((x_after_3 - 10.0).abs() < 1e-4, "got {x_after_3}");
    assert!(!tweens.is_active(handle));
}
