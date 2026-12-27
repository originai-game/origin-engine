use crate::support::{at, run, spawn_body, spawn_static, transform, world};
use og_core::glam::Vec3;
use og_core::math::quat_from_axis_angle;
use og_physics::*;

#[test]
fn sweep_hits_mid_arc_and_respects_filter() {
    for profile in [PROFILE_2D, PROFILE_3D] {
        let (mut w, physics) = world(
            Physics {
                profile,
                ..Default::default()
            },
            1,
        );
        let post = spawn_static(&mut w, at(0., 2., 0.), Collider::cuboid(Vec3::splat(0.2)));
        let query = physics.query(&w).unwrap();
        let mut sweep = MotionCastDesc {
            position: Vec3::X * 2.,
            pivot: -Vec3::X * 2.,
            angular: Vec3::Z * std::f32::consts::PI,
            shape: ShapeDesc {
                shape: SHAPE_SPHERE,
                radius: 0.1,
                ..Default::default()
            },
            ..Default::default()
        };
        let hit = query.motion_cast(&sweep).unwrap().unwrap();
        assert_eq!(hit.entity, post);
        assert!((0.46..0.48).contains(&hit.fraction), "{hit:?}");
        assert!(
            (hit.point.x - 0.1).abs() < 0.002 && hit.normal.x > 0.99,
            "{hit:?}"
        );
        sweep.filter.exclude = Some(post);
        assert!(query.motion_cast(&sweep).unwrap().is_none());
        let ray = RaycastDesc {
            origin: Vec3::X + Vec3::Y * 2.,
            direction: -Vec3::X,
            ..Default::default()
        };
        let face = query.raycast(&ray).unwrap().unwrap().feature;
        assert_eq!(face.0, 3);
        assert_eq!(
            query
                .raycast_all(&RaycastAllDesc { ray, max_hits: 1 })
                .unwrap()[0]
                .feature,
            face
        );
    }
}

#[test]
fn kinematic_target_pushes_then_resumes_velocity() {
    for profile in [PROFILE_2D, PROFILE_3D] {
        let (mut w, _) = world(
            Physics {
                profile,
                gravity: Vec3::ZERO,
                substeps: 4,
                ..Default::default()
            },
            1,
        );
        let mut body = RigidBody {
            kind: BODY_KINEMATIC,
            use_target: true,
            target_position: Vec3::X,
            target_quaternion: quat_from_axis_angle(Vec3::Z, 0.5),
            ..Default::default()
        };
        let mover = spawn_body(&mut w, at(0., 0., 0.), body, Collider::sphere(0.5));
        w.insert(
            mover,
            Velocity {
                linear: -Vec3::X * 6.,
                ..Default::default()
            },
        )
        .unwrap();
        let other = spawn_body(
            &mut w,
            at(1.1, 0., 0.),
            RigidBody::dynamic(),
            Collider::sphere(0.5),
        );
        run(&mut w, 1);
        assert!((transform(&w, mover).position.x - 1.).abs() < 1e-5);
        assert!(transform(&w, mover).quaternion.dot(body.target_quaternion) > 0.9999);
        assert!(transform(&w, other).position.x > 1.5);
        run(&mut w, 1);
        assert!((transform(&w, mover).position.x - 1.).abs() < 1e-5);
        body.use_target = false;
        w.insert(mover, body).unwrap();
        run(&mut w, 1);
        assert!((transform(&w, mover).position.x - 0.9).abs() < 1e-5);
    }
}

#[test]
fn inertia_and_pid_keep_mass_and_explicit_integrals() {
    for profile in [PROFILE_2D, PROFILE_3D] {
        let (mut w, physics) = world(
            Physics {
                profile,
                gravity: Vec3::ZERO,
                ..Default::default()
            },
            1,
        );
        let mut body = RigidBody {
            mass: 5.,
            inertia: Vec3::new(2., 3., 4.),
            ..Default::default()
        };
        let e = spawn_body(&mut w, at(1., 0., 0.), body, Collider::sphere(0.5));
        run(&mut w, 1);
        let mp = physics.mass_properties(e).unwrap();
        assert_eq!((mp.mass, mp.inertia.z), (5., 4.));
        let query = physics.query(&w).unwrap();
        let d = PidDesc {
            dt: 0.25,
            kp: 3.,
            ki: 2.,
            kd: 0.5,
            position: Vec3::X * 3.,
            linear: Vec3::X * 4.,
            linear_integral: Vec3::X,
            rotation: quat_from_axis_angle(Vec3::Z, 0.4),
            ..Default::default()
        };
        let r = query.pid_correction(e, &d).unwrap().unwrap();
        assert_eq!(r.linear_integral, Vec3::X * 1.5);
        assert_eq!(r.linear, Vec3::X * 11.);
        assert!((r.angular.z - 1.4).abs() < 1e-5, "{r:?}");
        assert_eq!(query.pid_correction(e, &d).unwrap(), Some(r));
        body.inertia = Vec3::splat(6.);
        w.insert(e, body).unwrap();
        run(&mut w, 1);
        assert_eq!(physics.mass_properties(e).unwrap().inertia.z, 6.);
    }
}
