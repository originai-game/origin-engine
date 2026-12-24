use super::*;
use og_core::block_form::{BlockForm, Field};
use og_ecs::{World, WorldDesc};

#[test]
fn ogph_header_and_form_report_exact_profile() {
    let profiles: &[u32] = &[
        #[cfg(feature = "dim2")]
        PROFILE_2D,
        #[cfg(feature = "dim3")]
        PROFILE_3D,
    ];
    for &profile in profiles {
        let mut world = World::new(&WorldDesc::default()).unwrap();
        world.register::<Transform>().unwrap();
        world.register::<Parent>().unwrap();
        world.register::<Velocity>().unwrap();
        let physics = crate::install(
            &mut world,
            Physics {
                profile,
                ..Physics::default()
            },
        )
        .unwrap();
        world
            .spawn((
                Transform::default(),
                RigidBody {
                    air_drag: 2.5,
                    can_sleep: false,
                    sleeping: false,
                    ..RigidBody::default()
                },
                Collider::default(),
            ))
            .unwrap();
        world.step().unwrap();

        let block = PhysicsState(physics.shared.clone());
        let mut bytes = Vec::new();
        block.save(&mut bytes).unwrap();
        assert_eq!(&bytes[0..4], &ogph::OGPH_MAGIC);
        assert_eq!(bytes[4], profile as u8);

        let BlockForm::Entities(records) = block.form(&bytes).unwrap() else {
            panic!("expected BlockForm::Entities");
        };
        let reported = records
            .global
            .iter()
            .find(|(k, _)| k == "profile")
            .map(|(_, v)| v.clone());
        assert_eq!(reported, Some(Field::of(&profile)));

        // Verify formerly serde(skip)'d RigidBody fields roundtrip in BlockForm.
        let body_rec = records
            .entities
            .iter()
            .find(|r| r.kind == "body")
            .expect("expected body record");
        let last_body = body_rec
            .fields
            .iter()
            .find(|(k, _)| k == "last.body")
            .map(|(_, v)| v.clone());
        let expected_body = RigidBody {
            air_drag: 2.5,
            can_sleep: false,
            sleeping: false,
            ..RigidBody::default()
        };
        assert_eq!(last_body, Some(Field::of(&expected_body)));
    }
}

#[test]
fn arc_rollback_frame_reproduces_bit_exact_world_hash() {
    let profiles: &[u32] = &[
        #[cfg(feature = "dim2")]
        PROFILE_2D,
        #[cfg(feature = "dim3")]
        PROFILE_3D,
    ];
    for &profile in profiles {
        let mut world = World::new(&WorldDesc::default()).unwrap();
        world.register::<Transform>().unwrap();
        let physics = crate::install(
            &mut world,
            Physics {
                profile,
                ..Physics::default()
            },
        )
        .unwrap();
        world
            .spawn((
                Transform::at(Vec3::new(0.0, -0.5, 0.0)),
                Collider::cuboid(Vec3::new(20.0, 1.0, 20.0)),
            ))
            .unwrap();
        world
            .spawn((
                Transform::at(Vec3::new(0.0, 5.0, 0.0)),
                RigidBody::default(),
                Collider::sphere(0.5),
            ))
            .unwrap();
        // Two wheels in gear on a frame, the driving one let go in the
        // ticks played twice.
        let mut part = |x: f32, body, joint| {
            let at = Transform::at(Vec3::new(x, 9.0, 0.0));
            let shape = Collider::cuboid(Vec3::new(1.0, 1.0, 0.2));
            let e = world.spawn((at, body, shape)).unwrap();
            if let Some(joint) = joint {
                world.insert(e, joint).unwrap();
            }
            e.to_bits()
        };
        let frame = part(0.0, RigidBody::fixed(), None);
        let on = |x: f32| Joint {
            kind: JOINT_REVOLUTE,
            other: frame,
            other_anchor: Vec3::X * x,
            axis: Vec3::Z,
            motor: MOTOR_VELOCITY,
            motor_target: 2.0,
            multibody: true,
            ..Joint::default()
        };
        let drive = part(-3.0, RigidBody::dynamic(), Some(on(-3.0)));
        let follows = Joint {
            motor: 0,
            follow: drive,
            ratio: -0.5,
            ..on(3.0)
        };
        part(3.0, RigidBody::dynamic(), Some(follows));
        for _ in 0..10 {
            world.step().unwrap();
        }
        let go_on = |world: &mut World| {
            for tick in 0..20 {
                if tick == 10 {
                    let drive = Entity::from_bits(drive);
                    let joint = world.get::<Joint>(drive).unwrap();
                    let broken = Joint {
                        broken: true,
                        ..joint
                    };
                    world.insert(drive, broken).unwrap();
                }
                world.step().unwrap();
            }
        };

        let mut block = PhysicsState(physics.shared.clone());
        let snap_ecs = world.snapshot();
        let rb_frame = block.capture_rollback().expect("rollback frame");

        go_on(&mut world);
        let expected_hash = world.world_hash();

        world.restore(&snap_ecs).unwrap();
        assert!(block.restore_rollback(rb_frame.as_ref()));
        go_on(&mut world);
        assert_eq!(
            world.world_hash(),
            expected_hash,
            "Arc PhysicsRollbackFrame must match straight simulation bit-for-bit (profile={profile})"
        );
    }
}

#[test]
fn velocity_op_sets_and_resets_controller_velocity() {
    #[cfg(feature = "dim2")]
    {
        let mut world = World::new(&WorldDesc::default()).unwrap();
        world.register::<Transform>().unwrap();
        let _physics = crate::install(
            &mut world,
            Physics {
                profile: PROFILE_2D,
                ..Physics::default()
            },
        )
        .unwrap();
        let hero = world
            .spawn((
                Transform::at(Vec3::new(0.0, 2.0, 0.0)),
                Collider::cuboid(Vec3::new(0.8, 1.4, 1.0)),
                PlatformerController {
                    velocity_op: VELOCITY_OP_SET,
                    velocity_arg: Vec2::new(5.0, 10.0),
                    ..PlatformerController::default()
                },
            ))
            .unwrap();
        world.step().unwrap();
        let pc = world.get::<PlatformerController>(hero).unwrap();
        assert_eq!(pc.velocity_op, VELOCITY_OP_NONE);
        assert_eq!(pc.velocity_arg, Vec2::ZERO);
        assert!(
            pc.velocity.y > 8.0,
            "expected Set velocity_op to launch upward, got {:?}",
            pc.velocity
        );

        let mut next = pc;
        next.velocity_op = VELOCITY_OP_SET;
        next.velocity_arg = Vec2::ZERO;
        world.insert(hero, next).unwrap();
        world.step().unwrap();
        let stopped = world.get::<PlatformerController>(hero).unwrap();
        assert!(
            stopped.velocity.x.abs() < 1e-3 && stopped.velocity.y <= 0.0,
            "expected Set(0, 0) to zero upward velocity, got {:?}",
            stopped.velocity
        );
    }

    #[cfg(feature = "dim3")]
    {
        let mut world = World::new(&WorldDesc::default()).unwrap();
        world.register::<Transform>().unwrap();
        let _physics = crate::install(
            &mut world,
            Physics {
                profile: PROFILE_3D,
                ..Physics::default()
            },
        )
        .unwrap();
        let actor = world
            .spawn((
                Transform::at(Vec3::new(0.0, 2.0, 0.0)),
                Collider::capsule(0.4, 1.0),
                CharacterController {
                    velocity_op: VELOCITY_OP_SET,
                    velocity_arg: Vec3::new(3.0, 8.0, -2.0),
                    ..CharacterController::default()
                },
            ))
            .unwrap();
        world.step().unwrap();
        let cc = world.get::<CharacterController>(actor).unwrap();
        assert_eq!(cc.velocity_op, VELOCITY_OP_NONE);
        assert_eq!(cc.velocity_arg, Vec3::ZERO);
        assert!(
            cc.velocity.y > 6.0 && (cc.inherited_velocity.x - 3.0).abs() < 1e-3,
            "expected Set velocity_op on 3D CharacterController, got vel={:?}, inherited={:?}",
            cc.velocity,
            cc.inherited_velocity
        );
    }
}
