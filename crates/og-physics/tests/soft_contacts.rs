//! What ropes, cloths and soft bodies do to the solids and the wind they meet,
//! and these to them.

use crate::support;

use og_core::glam::{Vec2, Vec3};
use og_core::math::quat_from_axis_angle;
use og_ecs::{Entity, World};
use og_env::air::{Air, Gusts};
use og_physics::*;
use support::*;

const PROFILES: [u32; 2] = [PROFILE_2D, PROFILE_3D];

fn scene(profile: u32, gravity: f32) -> (World, PhysicsSystem) {
    let settings = Physics {
        profile,
        gravity: Vec3::Y * gravity,
        ..Physics::default()
    };
    world(settings, 1)
}

#[test]
fn points_meet_only_the_solid_side_and_layer_of_a_platform() {
    for profile in PROFILES {
        for thickness in [0.01, 1.0] {
            for (mask, solver, one_way, stops) in [
                (1, 0, Vec3::Y, true),
                (2, 0, Vec3::ZERO, false),
                (1, 2, Vec3::ZERO, false),
                (1, 0, -Vec3::Y, false),
            ] {
                let (mut w, p) = scene(profile, -9.81);
                let mut floor = Collider::cuboid(Vec3::new(20., thickness, 20.));
                floor.mask = mask;
                floor.solver_mask = solver;
                w.spawn((
                    at(0., -thickness * 0.5, 0.),
                    floor,
                    ContactHook {
                        one_way,
                        ..Default::default()
                    },
                ))
                .unwrap();
                let ball = w.spawn((at(-2., 2., 0.), SoftBody::default())).unwrap();
                let cloth = w
                    .spawn((
                        at(0., 2., 0.),
                        Cloth {
                            pins: 0,
                            columns: 4,
                            rows: 4,
                            ..Default::default()
                        },
                    ))
                    .unwrap();
                let fluid = if profile == PROFILE_2D {
                    w.spawn((
                        at(2., 2., 0.),
                        Fluid2D {
                            count: 4,
                            size: Vec2::splat(0.4),
                            ..Default::default()
                        },
                    ))
                    .unwrap()
                } else {
                    w.spawn((
                        at(2., 2., 0.),
                        Fluid3D {
                            count: 4,
                            size: Vec3::splat(0.4),
                            ..Default::default()
                        },
                    ))
                    .unwrap()
                };
                run(&mut w, 60);
                let water = if profile == PROFILE_2D {
                    p.fluid_particles(fluid).unwrap()[0].y
                } else {
                    p.fluid3d_particles(fluid).unwrap()[0].y
                };
                for (kind, y) in [
                    ("ball", soft_points(&p, ball)[0].y),
                    ("cloth", cloth_points(&p, cloth)[0].y),
                    ("water", water),
                ] {
                    assert!(
                        if stops { y >= -0.001 } else { y < -1. },
                        "{kind} {profile}D {thickness} m mask={mask} side={one_way:?} y={y}"
                    );
                }
            }
        }
    }
}

#[test]
fn grouped_particles_obey_individual_ignores_on_a_child_conveyor() {
    for profile in PROFILES {
        let (mut w, p) = scene(profile, -9.81);
        let body = w.spawn((at(0., -0.5, 0.), RigidBody::fixed())).unwrap();
        let child = w
            .spawn((
                at(0., 0., 0.),
                Parent {
                    entity: body.to_bits(),
                },
                Collider::cuboid(Vec3::new(40., 1., 40.)),
            ))
            .unwrap();
        let mut spawn = |x| {
            if profile == PROFILE_2D {
                w.spawn((
                    at(x, 1., 0.),
                    Fluid2D {
                        count: 1,
                        group: 1,
                        size: Vec2::splat(0.1),
                        ..Default::default()
                    },
                ))
                .unwrap()
            } else {
                w.spawn((
                    at(x, 1., 0.),
                    Fluid3D {
                        count: 1,
                        group: 1,
                        size: Vec3::splat(0.1),
                        ..Default::default()
                    },
                ))
                .unwrap()
            }
        };
        let [a, b, c, d] = [-6., -3., 0., 3.].map(&mut spawn);
        let mut belt = ContactHook {
            surface_velocity: Vec3::X * 2.,
            ..Default::default()
        };
        belt.ignore.push(a.to_bits()).unwrap();
        w.insert(body, belt).unwrap();
        for (source, target) in [(b, body), (c, child)] {
            let mut hook = ContactHook::default();
            hook.ignore.push(target.to_bits()).unwrap();
            w.insert(source, hook).unwrap();
        }
        run(&mut w, 35);
        let mid = w.snapshot();
        run(&mut w, 25);
        let (mut resumed, _) = scene(profile, -9.81);
        resumed.restore(&mid).unwrap();
        run(&mut resumed, 25);
        assert_eq!(w.world_hash(), resumed.world_hash());
        let pos = |e| {
            if profile == PROFILE_2D {
                p.fluid_particles(e).unwrap()[0].extend(0.)
            } else {
                p.fluid3d_particles(e).unwrap()[0]
            }
        };
        for e in [a, b, c] {
            assert!(pos(e).y < -1., "{profile}D {e:?} {:?}", pos(e));
        }
        assert!(pos(d).y >= 0. && pos(d).x > 3.2, "{profile}D {:?}", pos(d));
    }
}

/// A rope between two hooks `span` apart about the middle, at `y`.
fn strung(w: &mut World, span: f32, y: f32, length: f32) -> Entity {
    let hook = w.spawn((at(span * 0.5, y, 0.0),)).unwrap();
    let rope = Rope {
        end: hook.to_bits(),
        length,
        coupling: true,
        ..Rope::default()
    };
    w.spawn((at(-span * 0.5, y, 0.0), rope)).unwrap()
}

#[test]
fn rope_damping_controls_air_drag_but_not_its_own_acceleration() {
    let (mut w, physics) = scene(PROFILE_3D, -9.81);
    physics.set_air(Air {
        wind: Vec3::X * 3.,
        ..Default::default()
    });
    let free = w.spawn((at(0., 4., 0.), Rope::default())).unwrap();
    let driven = w
        .spawn((
            at(0., 4., 8.),
            Rope {
                damping: 0.,
                wind: Vec3::Z * 2.,
                ..Default::default()
            },
        ))
        .unwrap();
    run(&mut w, 60);
    let tip = |e| *physics.rope_points(e).unwrap().last().unwrap();
    assert!(tip(free).x > 0.3);
    assert_eq!(tip(driven).x, 0.);
    assert!(tip(driven).z > 8.3);
}

#[test]
fn a_rope_blown_hard_stops_at_a_thin_wall() {
    for profile in PROFILES {
        for (thickness, side) in [
            (0.02, Vec3::ZERO),
            (0.1, Vec3::ZERO),
            (0.01, -Vec3::X),
            (0.01, Vec3::X),
        ] {
            let (mut w, p) = scene(profile, -9.81);
            let wall = Collider::cuboid(Vec3::new(thickness, 20.0, 20.0));
            let wall = spawn_static(&mut w, at(1.5, 2.0, 0.0), wall);
            w.insert(
                wall,
                ContactHook {
                    one_way: side,
                    ..Default::default()
                },
            )
            .unwrap();
            let rope = Rope {
                wind: Vec3::X * 400.0,
                ..Rope::default()
            };
            let rope = w.spawn((at(0.0, 4.0, 0.0), rope)).unwrap();
            for tick in 0..240 {
                run(&mut w, 1);
                let points = p.rope_points(rope).unwrap();
                let far = points.iter().map(|p| p.x).fold(0.0, f32::max);
                if side == Vec3::X {
                    if far > 2.0 {
                        break;
                    }
                    assert!(tick < 239, "rope never crossed the open face");
                    continue;
                }
                assert!(
                    far < 1.5,
                    "profile {profile}, {thickness} m, tick {tick}: {far}"
                );
            }
        }
    }
}

/// A light box at the origin.
fn light(w: &mut World, x: f32) -> Entity {
    let body = RigidBody {
        mass: 0.1,
        ..RigidBody::dynamic()
    };
    spawn_body(w, at(x, 0.0, 0.0), body, Collider::cuboid(Vec3::splat(0.2)))
}

/// Ties `end` to a hook at `(x, 3)`, straight.
fn hung(w: &mut World, x: f32, end: Entity, break_force: f32) {
    let hook = at(x, 3.0, 0.0);
    let rope = Rope {
        end: end.to_bits(),
        length: hook.position.length(),
        coupling: true,
        break_force,
        ..Rope::default()
    };
    w.spawn((hook, rope)).unwrap();
}

#[test]
fn a_box_hangs_still_from_a_rope_tied_inside_it() {
    for profile in PROFILES {
        let (mut w, _p) = scene(profile, -9.81);
        let b = spawn_body(
            &mut w,
            at(0.0, 0.0, 0.0),
            RigidBody::dynamic(),
            Collider::cuboid(Vec3::ONE),
        );
        hung(&mut w, 0.3, b, 0.0);
        run(&mut w, 1200);
        for _ in 0..120 {
            run(&mut w, 1);
            let v = velocity(&w, b).linear.length();
            assert!(v < 0.3, "profile {profile}: {v} m/s");
        }
    }
}

#[test]
fn a_slack_rope_tied_on_top_of_a_box_lies_on_it() {
    for profile in PROFILES {
        let (mut w, p) = scene(profile, -9.81);
        let floor = Collider::cuboid(Vec3::new(20.0, 1.0, 20.0));
        spawn_static(&mut w, at(0.0, -0.5, 0.0), floor);
        let size = Vec3::new(4.0, 1.0, 4.0);
        let b = spawn_body(
            &mut w,
            at(0.0, 0.5, 0.0),
            RigidBody::dynamic(),
            Collider::cuboid(size),
        );
        let hook = w.spawn((at(1.0, 1.05, 0.0),)).unwrap();
        let rope = Rope {
            offset: Vec3::new(-1.0, 0.55, 0.0),
            end: hook.to_bits(),
            length: 3.0,
            coupling: true,
            ..Rope::default()
        };
        w.insert(b, rope).unwrap();
        run(&mut w, 600);
        let low = p
            .rope_points(b)
            .unwrap()
            .iter()
            .map(|p| p.y)
            .fold(9.0, f32::min);
        assert!(low > 1.0, "profile {profile}: {low}");
    }
}

#[test]
fn a_light_box_hangs_still_from_many_ropes() {
    for profile in PROFILES {
        for ropes in [2, 3, 8] {
            let (mut w, _p) = scene(profile, -9.81);
            let b = light(&mut w, 0.0);
            for i in 0..ropes {
                hung(&mut w, i as f32 / (ropes - 1) as f32 * 2.0 - 1.0, b, 0.0);
            }
            run(&mut w, 600);
            for _ in 0..120 {
                run(&mut w, 1);
                let (y, v) = (transform(&w, b).position.y, velocity(&w, b).linear.length());
                assert!(
                    (-0.05..0.3).contains(&y) && v < 0.3,
                    "profile {profile}, {ropes} ropes: y {y}, {v} m/s"
                );
            }
        }
    }
}

#[test]
fn light_boxes_tied_in_a_line_hang_still_between_two_hooks() {
    for profile in PROFILES {
        let (mut w, _p) = scene(profile, -9.81);
        let mut line = vec![w.spawn((at(0.0, 0.0, 0.0),)).unwrap()];
        line.extend([1.0, 2.0, 3.0].map(|x| light(&mut w, x)));
        line.push(w.spawn((at(4.0, 0.0, 0.0),)).unwrap());
        for pair in line.windows(2) {
            let rope = Rope {
                end: pair[1].to_bits(),
                length: 1.2,
                coupling: true,
                ..Rope::default()
            };
            w.insert(pair[0], rope).unwrap();
        }
        run(&mut w, 900);
        for _ in 0..120 {
            run(&mut w, 1);
            for &b in &line[1..4] {
                let (y, v) = (transform(&w, b).position.y, velocity(&w, b).linear.length());
                // The line is 4.8 m long, so it cannot hang lower than this.
                assert!(
                    (-2.0..0.0).contains(&y) && v < 0.5,
                    "profile {profile}: y {y}, {v} m/s"
                );
            }
        }
    }
}

#[test]
fn ropes_that_snapped_leave_the_last_to_hold_the_box() {
    for profile in PROFILES {
        let (mut w, _p) = scene(profile, -9.81);
        let b = light(&mut w, 0.0);
        hung(&mut w, 0.0, b, 0.0);
        for x in [-2.0, -1.5, -1.0, 1.0, 1.5, 2.0] {
            hung(&mut w, x, b, 1e-3);
        }
        run(&mut w, 600);
        for _ in 0..120 {
            run(&mut w, 1);
            let (y, v) = (transform(&w, b).position.y, velocity(&w, b).linear.length());
            assert!(
                (-0.01..0.01).contains(&y) && v < 0.3,
                "profile {profile}: y {y}, {v} m/s"
            );
        }
    }
}

/// How fast the fastest of `after` has gone along x since `before`, a tick ago.
fn fastest(before: &[Vec3], after: &[Vec3]) -> f32 {
    let speeds = before.iter().zip(after).map(|(a, b)| (b.x - a.x) * 60.0);
    speeds.fold(0.0, f32::max)
}

/// Each point and each substep struck a body as if it had not yet moved.
#[test]
fn a_rope_drives_a_body_no_faster_than_it_went_itself() {
    for profile in PROFILES {
        for mass in [0.01, 0.1, 1.0] {
            let (mut w, p) = scene(profile, 0.0);
            let body = RigidBody {
                mass,
                ..RigidBody::dynamic()
            };
            let plank = Collider::cuboid(Vec3::new(0.5, 2.0, 2.0));
            let e = spawn_body(&mut w, at(3.0, 2.0, 0.0), body, plank);
            let blown = Rope {
                wind: Vec3::X * 60.0,
                coupling: true,
                ..Rope::default()
            };
            let rope = w.spawn((at(0.0, 4.0, 0.0), blown)).unwrap();
            run(&mut w, 1);
            // The wind drops before it strikes, so nothing drives it on.
            let (mut speed, mut points) = (0.0, p.rope_points(rope).unwrap());
            while points.iter().all(|p| p.x < 2.0) {
                run(&mut w, 1);
                let before = std::mem::replace(&mut points, p.rope_points(rope).unwrap());
                speed = fastest(&before, &points);
            }
            let calm = Rope {
                wind: Vec3::ZERO,
                ..blown
            };
            w.insert(rope, calm).unwrap();
            for _ in 0..60 {
                run(&mut w, 1);
                let pushed = velocity(&w, e).linear.x;
                if pushed == 0.0 {
                    let before = std::mem::replace(&mut points, p.rope_points(rope).unwrap());
                    speed = fastest(&before, &points);
                }
                // Its tip still gains a little before it strikes.
                assert!(
                    pushed < speed * 1.1,
                    "profile {profile}, {mass} kg: {pushed} m/s by a rope at {speed}"
                );
            }
            assert!(velocity(&w, e).linear.x > 0.2 * speed, "it was struck");
        }
    }
}

#[test]
fn a_strung_rope_catches_a_light_box_and_holds_it() {
    for profile in PROFILES {
        for mass in [0.05, 0.5, 10.0] {
            let (mut w, _p) = scene(profile, -9.81);
            strung(&mut w, 4.0, 2.3, 4.4);
            run(&mut w, 600);
            // One rope cannot keep it level.
            let body = RigidBody {
                mass,
                lock: LOCK_ROTATION_X | LOCK_ROTATION_Y | LOCK_ROTATION_Z,
                ..RigidBody::dynamic()
            };
            let slab = Collider::cuboid(Vec3::new(1.0, 0.5, 1.0));
            let e = spawn_body(&mut w, at(0.0, 2.2, 0.0), body, slab);
            for tick in 0..300 {
                run(&mut w, 1);
                let y = transform(&w, e).position.y;
                assert!(
                    (1.5..2.3).contains(&y),
                    "profile {profile}, {mass} kg, tick {tick}: at {y}"
                );
            }
        }
    }
}

#[test]
fn a_rope_weighs_on_what_it_lies_on() {
    const PLATE: f32 = 1e6;
    for profile in PROFILES {
        let (mut w, _p) = scene(profile, -9.81);
        let body = RigidBody {
            mass: PLATE,
            gravity_scale: 0.0,
            ..RigidBody::dynamic()
        };
        let plate = Collider::cuboid(Vec3::new(20.0, 1.0, 20.0));
        let plate = spawn_body(&mut w, at(0.0, -0.5, 0.0), body, plate);
        strung(&mut w, 6.0, 0.05, 6.02);
        run(&mut w, 300);
        let before = velocity(&w, plate).linear.y;
        run(&mut w, 120);
        let force = (before - velocity(&w, plate).linear.y) * PLATE / 2.0;
        // Its 15 points between the hooks, 0.1 kg each.
        let expected = 15.0 * 0.1 * 9.81;
        assert!(
            (force - expected).abs() < 0.05 * expected,
            "profile {profile}: {force} N, not {expected}"
        );
    }
}

/// Turned to lie flat, its first corner at the entity.
fn laid(t: Transform) -> Transform {
    let q = og_core::math::quat_from_axis_angle(Vec3::X, -std::f32::consts::FRAC_PI_2);
    rotated(t, q)
}

fn cloth_points(p: &PhysicsSystem, e: Entity) -> Vec<Vec3> {
    p.cloth_points(e).unwrap().points
}

/// The air's force over a whole step overshot, further each step.
#[test]
fn a_gale_drives_a_cloth_no_faster_than_it_blows() {
    for lift in [0.0, 1.0] {
        let (mut w, p) = scene(PROFILE_3D, -9.81);
        let cloth = Cloth {
            wind: Vec3::Z * 60.0,
            drag: 2.0,
            lift,
            ..Cloth::default()
        };
        let gusts = cloth.wind.z * (1.0 + cloth.gust);
        let cloth = w.spawn((at(-0.8, 4.0, 0.0), cloth)).unwrap();
        run(&mut w, 1);
        let mut before = cloth_points(&p, cloth);
        for tick in 0..300 {
            run(&mut w, 1);
            let after = cloth_points(&p, cloth);
            let moved = before.iter().zip(&after).map(|(a, b)| (*b - *a).length());
            let speed = moved.fold(0.0, f32::max) * 60.0;
            // A NaN is no speed, so `max` would pass over it.
            let finite = after.iter().all(|p| p.is_finite());
            assert!(
                finite && speed < gusts,
                "lift {lift}, tick {tick}: {speed} m/s in gusts of {gusts}"
            );
            before = after;
        }
    }
}

#[test]
fn a_flag_in_gusts_keeps_its_length() {
    let (columns, spacing) = (20, 0.08);
    for turn in 0..8 {
        let way = quat_from_axis_angle(Vec3::Y, turn as f32 * 0.8) * Vec3::X;
        let (mut w, p) = world(Physics::default(), 1);
        let flag = Cloth {
            columns: columns as u32,
            rows: 13,
            spacing,
            pins: PIN_LEFT,
            density: 0.15,
            wind: way * 9.0,
            gust: 0.8,
            drag: 1.2,
            lift: 0.6,
            ..Cloth::default()
        };
        let e = w.spawn((at(0.0, 4.0, 0.0), flag)).unwrap();
        // It is spread out at first, in the full wind at once.
        run(&mut w, 60);
        for t in 0..600 {
            w.step().unwrap();
            let q = cloth_points(&p, e);
            for i in 0..q.len() {
                let beside = (i % columns + 1 < columns).then_some(i + 1);
                for j in beside
                    .into_iter()
                    .chain([i + columns])
                    .filter(|&j| j < q.len())
                {
                    let length = q[i].distance(q[j]) / spacing;
                    assert!(length < 1.1, "wind {way}, tick {t}: {i} to {j} is {length}");
                }
            }
        }
    }
}

/// The wind blows them against the poles they hang from, and past on both sides.
#[test]
fn flags_blown_against_their_poles_do_not_stay_caught() {
    let (mut w, p) = world(Physics::default(), 1);
    let flag = Cloth {
        columns: 20,
        rows: 13,
        spacing: 0.08,
        pins: PIN_LEFT,
        density: 0.15,
        drag: 1.2,
        lift: 0.6,
        ..Cloth::default()
    };
    let flags: Vec<Entity> = (0..8)
        .map(|i| {
            let x = i as f32 * 7.0;
            let pole = Collider::cuboid(Vec3::new(0.08, 4.2, 0.08));
            spawn_static(&mut w, at(x - 0.05, 2.0, 0.0), pole);
            w.spawn((at(x, 4.0, 0.0), flag)).unwrap()
        })
        .collect();
    let way = Vec2::new(-1.0, -1e-7);
    for t in 0..600 {
        let blown = way.as_dvec2() * (9.0 * f64::from(t) / 60.0);
        p.set_air(Air {
            wind: Vec3::new(way.x, 0.0, way.y) * 9.0,
            gusts: Gusts::new(0.8, 14.0, way, blown),
            ..Air::default()
        });
        w.step().unwrap();
        for (k, &e) in flags.iter().enumerate() {
            let q = cloth_points(&p, e);
            let rows = q.chunks(20).flat_map(|row| row.windows(2));
            let length = rows.map(|l| l[0].distance(l[1])).fold(0.0, f32::max) / 0.08;
            assert!(
                length < 5.0,
                "flag {k}, tick {t}: a link of {length} times its length"
            );
        }
    }
}

#[test]
fn a_cloth_blown_hard_stops_at_a_thin_wall() {
    for thickness in [0.02, 0.1] {
        let (mut w, p) = scene(PROFILE_3D, -9.81);
        let wall = Collider::cuboid(Vec3::new(20.0, 20.0, thickness));
        spawn_static(&mut w, at(0.0, 2.0, 1.0), wall);
        let cloth = Cloth {
            wind: Vec3::Z * 60.0,
            drag: 2.0,
            ..Cloth::default()
        };
        let cloth = w.spawn((at(-0.8, 4.0, 0.0), cloth)).unwrap();
        for tick in 0..240 {
            run(&mut w, 1);
            let points = cloth_points(&p, cloth);
            let far = points.iter().map(|p| p.z).fold(0.0, f32::max);
            assert!(far < 1.0, "{thickness} m, tick {tick}: {far}");
        }
    }
}

/// A sheet dropped on a light plate gives it no more than its own speed.
#[test]
fn a_cloth_drives_a_body_no_faster_than_it_falls() {
    for mass in [0.01, 0.1, 1.0] {
        let (mut w, _p) = scene(PROFILE_3D, -9.81);
        let body = RigidBody {
            mass,
            gravity_scale: 0.0,
            lock: LOCK_ROTATION_X | LOCK_ROTATION_Y | LOCK_ROTATION_Z,
            ..RigidBody::dynamic()
        };
        let plate = Collider::cuboid(Vec3::new(4.0, 0.1, 4.0));
        let e = spawn_body(&mut w, at(0.0, 0.0, 0.0), body, plate);
        let cloth = Cloth {
            pins: 0,
            ..Cloth::default()
        };
        w.spawn((laid(at(-0.8, 1.0, -0.8)), cloth)).unwrap();
        for tick in 1..=60 {
            run(&mut w, 1);
            // Of a free fall from the start.
            let falling = 9.81 * tick as f32 / 60.0;
            let pushed = -velocity(&w, e).linear.y;
            assert!(
                pushed < falling * 1.05,
                "{mass} kg, tick {tick}: {pushed} m/s by a cloth at {falling}"
            );
        }
        assert!(velocity(&w, e).linear.y < -1.0, "it was struck");
    }
}

/// How far a sheet slides down a slope of so many `floors`, one in another.
fn slides(floors: usize) -> f32 {
    let settings = Physics {
        profile: PROFILE_3D,
        gravity: Vec3::new(3.0, -9.81, 0.0),
        ..Physics::default()
    };
    let (mut w, p) = world(settings, 1);
    for _ in 0..floors {
        let floor = Collider::cuboid(Vec3::new(40.0, 1.0, 20.0));
        spawn_static(&mut w, at(0.0, -0.5, 0.0), floor);
    }
    let cloth = Cloth {
        pins: 0,
        friction: 0.05,
        ..Cloth::default()
    };
    let e = w.spawn((laid(at(-0.8, 0.04, -0.8)), cloth)).unwrap();
    run(&mut w, 120);
    let points = cloth_points(&p, e);
    points.iter().map(|p| p.x).sum::<f32>() / points.len() as f32
}

#[test]
fn a_floor_in_pieces_rubs_a_cloth_as_one_floor_does() {
    let one = slides(1);
    assert!(one > 0.3, "it slid {one} m");
    for floors in [2, 4] {
        let other = slides(floors);
        assert!(
            (other - one).abs() < 0.02 * one,
            "{floors} floors: {other} m, not {one}"
        );
    }
}

#[test]
fn a_cloth_weighs_on_what_it_lies_on() {
    const PLATE: f32 = 1e6;
    let (mut w, _p) = scene(PROFILE_3D, -9.81);
    let body = RigidBody {
        mass: PLATE,
        gravity_scale: 0.0,
        ..RigidBody::dynamic()
    };
    let plate = Collider::cuboid(Vec3::new(20.0, 1.0, 20.0));
    let plate = spawn_body(&mut w, at(0.0, -0.5, 0.0), body, plate);
    let cloth = Cloth {
        pins: 0,
        density: 1.0,
        friction: 0.5,
        ..Cloth::default()
    };
    let size = (cloth.columns - 1) as f32 * cloth.spacing * (cloth.rows - 1) as f32 * cloth.spacing;
    w.spawn((laid(at(-0.8, 0.03, -0.8)), cloth)).unwrap();
    run(&mut w, 600);
    let before = velocity(&w, plate).linear.y;
    run(&mut w, 120);
    let force = (before - velocity(&w, plate).linear.y) * PLATE / 2.0;
    let expected = size * cloth.density * 9.81;
    assert!(
        (force - expected).abs() < 0.05 * expected,
        "{force} N, not {expected}"
    );
}

fn soft_points(p: &PhysicsSystem, e: Entity) -> Vec<Vec3> {
    p.soft_body_points(e).unwrap().points
}

#[test]
fn a_soft_ball_drifts_but_stays_supported_in_a_breeze() {
    let (mut w, physics) = scene(PROFILE_3D, -9.81);
    w.spawn((
        at(120., 0., 0.),
        SoftBody {
            pin_top: 2.,
            ..Default::default()
        },
    ))
    .unwrap();
    let ball = w.spawn((at(120., 2., 0.), SoftBody::default())).unwrap();
    // The 3D world's default breeze travels three metres in one second.
    for tick in 1..=60 {
        physics.set_air(Air {
            wind: Vec3::X * 3.,
            gusts: Gusts::new(
                0.6,
                14.,
                Vec2::X,
                Vec2::X.as_dvec2() * (3. * tick as f64 / 60.),
            ),
            ..Default::default()
        });
        w.step().unwrap();
    }
    let center = w.get::<SoftBody>(ball).unwrap().center;
    assert!(center.x > 120.05, "no downwind drift: {center:?}");
    assert!((0.8..1.3).contains(&center.y), "lost support: {center:?}");
}

#[test]
fn a_soft_ball_lands_on_another_and_keeps_its_support_after_restore() {
    for profile in PROFILES {
        let (mut w, p) = scene(profile, -9.81);
        let base = w
            .spawn((
                at(0., 0., 0.),
                SoftBody {
                    pin_top: 2.,
                    ..Default::default()
                },
            ))
            .unwrap();
        let ball = w.spawn((at(0., 2., 0.), SoftBody::default())).unwrap();
        run(&mut w, 60);
        let mid = w.snapshot();
        let (mut other, _) = scene(profile, -9.81);
        other.restore(&mid).unwrap();
        for _ in 0..60 {
            w.step().unwrap();
            other.step().unwrap();
            let y = w.get::<SoftBody>(ball).unwrap().center.y;
            assert!((0.8..1.3).contains(&y), "{profile}D: {y}");
            assert_eq!(w.world_hash(), other.world_hash());
        }
        assert!(soft_points(&p, base).iter().all(|v| v.length() < 0.501));
    }
}

#[test]
fn two_unpinned_soft_boxes_stack_on_the_floor() {
    for profile in PROFILES {
        let (mut w, _) = scene(profile, -9.81);
        floor(&mut w);
        let [low, high] = [0.55, 1.75].map(|y| {
            w.spawn((
                at(0., y, 0.),
                SoftBody {
                    shape: SOFT_BOX,
                    ..Default::default()
                },
            ))
            .unwrap()
        });
        run(&mut w, 150);
        let [a, b] = [low, high].map(|e| w.get::<SoftBody>(e).unwrap().center.y);
        assert!(a > 0.3 && b - a > 0.8 && b < 2., "{profile}D: {a} {b}");
    }
}

#[test]
fn cloth_and_water_land_on_a_soft_box_unless_ignored() {
    for profile in PROFILES {
        for ignore in [false, true] {
            let (mut w, p) = scene(profile, -9.81);
            let base = w
                .spawn((
                    at(0., -0.5, 0.),
                    SoftBody {
                        shape: SOFT_BOX,
                        size: Vec3::new(8., 1., 4.),
                        pin_top: 2.,
                        ..Default::default()
                    },
                ))
                .unwrap();
            let cloth = w
                .spawn((
                    at(-2., 1.5, 0.),
                    Cloth {
                        columns: 4,
                        rows: 4,
                        pins: 0,
                        ..Default::default()
                    },
                ))
                .unwrap();
            let water = if profile == PROFILE_2D {
                w.spawn((
                    at(2., 1., 0.),
                    Fluid2D {
                        count: 1,
                        ..Default::default()
                    },
                ))
                .unwrap()
            } else {
                w.spawn((
                    at(2., 1., 0.),
                    Fluid3D {
                        count: 1,
                        ..Default::default()
                    },
                ))
                .unwrap()
            };
            if ignore {
                let mut hook = ContactHook::default();
                hook.ignore.push(cloth.to_bits()).unwrap();
                hook.ignore.push(water.to_bits()).unwrap();
                w.insert(base, hook).unwrap();
            }
            run(&mut w, 60);
            let y = if profile == PROFILE_2D {
                p.fluid_particles(water).unwrap()[0].y
            } else {
                p.fluid3d_particles(water).unwrap()[0].y
            };
            for h in [cloth_points(&p, cloth)[0].y, y] {
                assert!(
                    if ignore { h < -1. } else { h > 0. },
                    "{profile}D ignore={ignore}: {h}"
                );
            }
        }
    }
}

#[test]
fn a_taut_rope_catches_a_falling_cloth() {
    for profile in PROFILES {
        let (mut w, p) = scene(profile, -9.81);
        strung(&mut w, 4., 0., 4.);
        let cloth = w
            .spawn((
                at(0., 1., 0.),
                Cloth {
                    columns: 4,
                    rows: 4,
                    pins: 0,
                    ..Default::default()
                },
            ))
            .unwrap();
        run(&mut w, 45);
        let high = cloth_points(&p, cloth)
            .iter()
            .map(|p| p.y)
            .fold(f32::MIN, f32::max);
        assert!(high > -0.5, "{profile}D: {high}");
    }
}

#[test]
fn a_soft_body_falling_fast_stops_at_a_thin_floor() {
    for profile in PROFILES {
        for thickness in [0.02, 0.1] {
            let (mut w, p) = scene(profile, -9.81);
            let floor = Collider::cuboid(Vec3::new(20.0, thickness, 20.0));
            spawn_static(&mut w, at(0.0, -thickness * 0.5, 0.0), floor);
            let ball = SoftBody {
                gravity_scale: 10.0,
                ..SoftBody::default()
            };
            let ball = w.spawn((at(0.0, 6.0, 0.0), ball)).unwrap();
            for tick in 0..240 {
                run(&mut w, 1);
                let points = soft_points(&p, ball);
                let low = points.iter().map(|p| p.y).fold(9.0, f32::min);
                assert!(
                    low > 0.0,
                    "profile {profile}, {thickness} m, tick {tick}: {low}"
                );
            }
        }
    }
}

#[test]
fn a_soft_body_drives_a_body_no_faster_than_it_falls() {
    for profile in PROFILES {
        for mass in [0.01, 0.1, 1.0] {
            let (mut w, _p) = scene(profile, -9.81);
            let body = RigidBody {
                mass,
                gravity_scale: 0.0,
                lock: LOCK_ROTATION_X | LOCK_ROTATION_Y | LOCK_ROTATION_Z,
                ..RigidBody::dynamic()
            };
            let plate = Collider::cuboid(Vec3::new(4.0, 0.1, 4.0));
            let e = spawn_body(&mut w, at(0.0, 0.0, 0.0), body, plate);
            w.spawn((at(0.0, 1.5, 0.0), SoftBody::default())).unwrap();
            for tick in 1..=60 {
                run(&mut w, 1);
                // Of a free fall from the start; it springs back a little.
                let falling = 9.81 * tick as f32 / 60.0;
                let pushed = -velocity(&w, e).linear.y;
                assert!(
                    pushed < falling * 1.25,
                    "profile {profile}, {mass} kg, tick {tick}: {pushed} m/s by a ball at {falling}"
                );
            }
            assert!(velocity(&w, e).linear.y < -1.0, "it was struck");
        }
    }
}

#[test]
fn a_soft_body_weighs_on_what_it_lies_on() {
    const PLATE: f32 = 1e6;
    let (mut w, _p) = scene(PROFILE_3D, -9.81);
    let body = RigidBody {
        mass: PLATE,
        gravity_scale: 0.0,
        ..RigidBody::dynamic()
    };
    let plate = Collider::cuboid(Vec3::new(20.0, 1.0, 20.0));
    let plate = spawn_body(&mut w, at(0.0, -0.5, 0.0), body, plate);
    let cube = SoftBody {
        shape: SOFT_BOX,
        damping: 3.0,
        ..SoftBody::default()
    };
    w.spawn((at(0.0, 0.54, 0.0), cube)).unwrap();
    run(&mut w, 600);
    let before = velocity(&w, plate).linear.y;
    run(&mut w, 120);
    let force = (before - velocity(&w, plate).linear.y) * PLATE / 2.0;
    // Six faces of a square metre, 1 kg each.
    let expected = 6.0 * 9.81;
    assert!(
        (force - expected).abs() < 0.05 * expected,
        "{force} N, not {expected}"
    );
}
