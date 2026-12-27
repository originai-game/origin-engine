//! og.Buoyancy: a swimmer and a floating ragdoll in a gale's sea run the
//! same twice and through a restore.
//!
//! Ways this could fail: buoyancy or swimming state kept outside the world,
//! or an iteration order that is not fixed: a second run or a restored run
//! diverges.

use crate::support;

use og_core::glam::{DVec3, Quat, Vec2, Vec3};
use og_ecs::{Entity, World};
use og_env::ocean::{Ocean, SeaState};
use og_physics::*;
use support::*;

fn world(seed: u32) -> (World, PhysicsSystem) {
    let (w, p) = support::world(Physics::default(), seed);
    (w, p)
}

/// A flat lake 200 m across, its surface at y 0.
fn lake() -> WaterBody {
    WaterBody {
        entity: 1 << 40,
        sub_id: 0,
        position: Vec3::ZERO,
        depth: 200.0,
        shape: WaterShape::Plane {
            extent: Some((Vec2::splat(200.0), Quat::IDENTITY)),
            shore: None,
        },
        stirred: Default::default(),
    }
}

/// A gale's sea 6 km across (the storm frame's) centred on the absolute
/// world's zero, seen with og.WorldOrigin's zero at `zero` (the water's
/// entity moved by it, as every place in the world is).
fn sea(zero: DVec3) -> WaterBody {
    WaterBody {
        position: -zero.as_vec3(),
        shape: WaterShape::Sea {
            extent: Some((Vec2::splat(6000.0), Quat::IDENTITY)),
            ocean: std::sync::Arc::new(
                Ocean::of(&SeaState {
                    wind: Vec2::new(7.0, -18.7),
                    fetch: 0.0,
                    swell: None,
                    choppiness: 1.0,
                })
                .unwrap(),
            ),
            zero,
            shore: None,
        },
        ..lake()
    }
}

/// Hips, a 0.5 m spine and a 0.3 m neck, straight up from the entity.
fn rig() -> RagdollRig {
    let bone = |parent: Option<u32>, y: f32, length: f32| RagdollBone {
        parent,
        rest: (Vec3::new(0.0, y, 0.0), Quat::IDENTITY),
        length,
        axis: Vec3::Y,
        ..Default::default()
    };
    RagdollRig {
        joints: Vec::new(),
        bones: vec![
            bone(None, 0.0, 0.3),
            bone(Some(0), 0.3, 0.5),
            bone(Some(1), 0.8, 0.3),
        ],
    }
}

/// A limp ragdoll dropped from `y` over the lake at `x`.
fn limp(w: &mut World, p: &PhysicsSystem, x: f32, y: f32) -> Entity {
    let ragdoll = Ragdoll {
        weight: 1.0,
        bone_mask: og_core::List::from_slice(&[0, 1, 2]).unwrap(),
        layers: 1,
        mask: u32::MAX,
        ..Ragdoll::default()
    };
    let e = w.spawn((at(x, y, 0.0), ragdoll)).unwrap();
    p.set_ragdoll_rig(e, rig()).unwrap();
    e
}

fn mean_height(p: &PhysicsSystem, e: Entity) -> f32 {
    let pose = p.ragdoll_pose(e).unwrap();
    pose.iter().map(|b| b.0.y).sum::<f32>() / pose.len() as f32
}

/// A capsule character (0.4 radius, 1.8 m tall) with its middle at `y`.
fn swimmer(w: &mut World, x: f32, y: f32, b: Option<Buoyancy>) -> Entity {
    let e = w
        .spawn((
            at(x, y, 0.0),
            Collider::capsule(0.4, 1.0),
            CharacterController {
                up: Vec3::Y,
                ..CharacterController::default()
            },
        ))
        .unwrap();
    if let Some(b) = b {
        w.insert(e, b).unwrap();
    }
    e
}

#[test]
fn a_hull_floats_where_its_water_stands_over_the_waters_place() {
    let raised = [Vec3::new(-9.0, 3.0, -9.0), Vec3::new(9.0, 3.0, -9.0)];
    let mesh = WaterMesh::new([[raised[0], raised[1], Vec3::new(0.0, 3.0, 9.0)]]).unwrap();
    let course = [Vec3::new(-20.0, 3.0, 0.0), Vec3::new(20.0, 3.0, 0.0)];
    let river = og_env::river::River::new(&course, 8.0, 1.0).unwrap();
    let tilted = Some((
        Vec2::splat(200.0),
        og_core::math::quat_from_axis_angle(Vec3::Z, 0.3),
    ));
    let shapes = [
        sea(DVec3::ZERO).shape,
        WaterShape::Mesh(std::sync::Arc::new(mesh)),
        WaterShape::River(std::sync::Arc::new(river)),
        WaterShape::Plane {
            extent: tilted,
            shore: None,
        },
    ];
    for shape in shapes {
        let (mut w, p) = world(1);
        let water = WaterBody { shape, ..lake() };
        // Where the water stands highest along a line over its place.
        let height = |x: f32| water.height(f64::from(x), 0.0, 0.0).unwrap_or(0.0);
        let x = (-600..600).map(|i| i as f32 * 0.1);
        let x = x.max_by(|a, b| height(*a).total_cmp(&height(*b))).unwrap();
        assert!(height(x) > 1.0, "{water:?}");
        let b = spawn_body(
            &mut w,
            at(x, height(x), 0.0),
            RigidBody::dynamic(),
            Collider::cuboid(Vec3::splat(0.5)),
        );
        w.insert(b, Buoyancy::default()).unwrap();
        p.set_waters(vec![water.clone()]);
        w.step().unwrap();
        let under = w.get::<Buoyancy>(b).unwrap().submerged;
        assert!(under > 0.1, "{under} under {water:?}");
    }
}

/// Turned a quarter to face +x, so an axis read in the world's frame fails.
#[test]
fn a_boat_glides_ahead_and_holds_sideways_by_its_own_axes() {
    let (mut w, p) = world(1);
    let turn = og_core::math::quat_from_axis_angle(Vec3::Y, std::f32::consts::FRAC_PI_2);
    let b = spawn_body(
        &mut w,
        Transform {
            quaternion: turn,
            ..at(0.0, 0.0, 0.0)
        },
        RigidBody::dynamic(),
        Collider::cuboid(Vec3::splat(0.5)),
    );
    let drag_axes = Vec3::new(1.0, 1.0, 0.0);
    w.insert(
        b,
        Buoyancy {
            drag_axes,
            ..Buoyancy::default()
        },
    )
    .unwrap();
    w.insert(
        b,
        Velocity {
            linear: Vec3::new(3.0, 0.0, 3.0),
            angular: Vec3::ZERO,
        },
    )
    .unwrap();
    p.set_waters(vec![lake()]);
    run(&mut w, 60);
    let v = velocity(&w, b).linear;
    assert!((v.x - 3.0).abs() < 0.1, "ahead it keeps its way: {v}");
    // Half under at 4 a second: e^-2 of 3 m/s is 0.41.
    assert!(v.z > 0.2 && v.z < 0.6, "sideways the water holds it: {v}");
}

/// Held against rising and falling alone, it pitches no more but keeps
/// turning. Adrift well under, where nothing rights it, and faced along +x, so
/// a turn read in the world's frame fails.
#[test]
fn a_boat_held_against_heaving_still_turns() {
    let turned = |spin: Vec3| {
        let (mut w, p) = world(1);
        let b = spawn_body(
            &mut w,
            Transform {
                quaternion: og_core::math::quat_from_axis_angle(
                    Vec3::Y,
                    std::f32::consts::FRAC_PI_2,
                ),
                ..at(0.0, -20.0, 0.0)
            },
            RigidBody::dynamic(),
            Collider::cuboid(Vec3::new(2.0, 1.0, 8.0)),
        );
        let floats = Buoyancy {
            water_density: 1.0,
            drag: 14.0,
            drag_axes: Vec3::Y,
            angular_drag: 0.0,
            ..Buoyancy::default()
        };
        w.insert(b, floats).unwrap();
        let (linear, angular) = (Vec3::ZERO, spin);
        w.insert(b, Velocity { linear, angular }).unwrap();
        p.set_waters(vec![lake()]);
        run(&mut w, 30);
        velocity(&w, b).angular
    };
    let helm = turned(Vec3::Y * 0.5);
    assert!((helm.y - 0.5).abs() < 0.01, "it answers its helm: {helm}");
    // Its own x lies along the world's -z.
    let pitch = turned(Vec3::Z * 0.5);
    assert!(
        pitch.z.abs() < 0.01,
        "the water stops its pitching: {pitch}"
    );
}

#[test]
fn water_that_stands_uneven_starts_to_move_when_waves_can_travel() {
    let (mut w, p) = world(1);
    let held = WaterSurface {
        wave_speed: 0.0,
        damping: 100.0,
        ..WaterSurface::default()
    };
    let pool = w.spawn((at(0.0, 0.0, 0.0), held)).unwrap();
    let body = RigidBody::dynamic();
    let b = spawn_body(&mut w, at(0.0, 1.0, 0.0), body, Collider::cuboid(Vec3::ONE));
    run(&mut w, 60);
    w.despawn(b).unwrap();
    run(&mut w, 120);
    let level = |p: &PhysicsSystem| {
        p.water_ripple(pool, Vec3::ZERO, 1.0, 0.0, 0.0)
            .unwrap()
            .abs()
    };
    let hollow = level(&p);
    assert!(hollow > 1e-3, "{hollow}");
    // So slow that no height gathers 0.01 mm/s in a tick.
    let slow = WaterSurface {
        wave_speed: 0.02,
        damping: 0.0,
        ..WaterSurface::default()
    };
    w.insert(pool, slow).unwrap();
    run(&mut w, 3600);
    assert!(level(&p) < 0.5 * hollow, "{} of {hollow}", level(&p));
}

#[test]
fn river_drag_balances_the_hull_on_the_selected_sub_body_each_substep() {
    use std::sync::{Arc, Mutex};
    let mut w = World::new(&og_ecs::WorldDesc {
        tick_rate: 60,
        seed: 13,
    })
    .unwrap();
    w.register::<Transform>().unwrap();
    let p = PhysicsSystem::register(
        &mut w,
        Physics {
            substeps: 4,
            ..Physics::default()
        },
    )
    .unwrap();
    let received = Arc::new(Mutex::new(Vec::new()));
    let sink = received.clone();
    p.schedule_with_river_drag(&mut w, move |samples| {
        sink.lock().unwrap().extend_from_slice(samples);
    })
    .unwrap();
    let body = WaterBody {
        sub_id: 3,
        shape: WaterShape::River(Arc::new(
            og_env::river::River::new(&[-Vec3::X * 8., Vec3::ZERO, Vec3::Z * 8.], 4., 1.).unwrap(),
        )),
        ..lake()
    };
    p.set_waters(vec![
        WaterBody {
            sub_id: 4,
            ..body.clone()
        },
        body.clone(),
    ]);
    let e = w
        .spawn((
            at(-4., -0.6, 0.),
            RigidBody {
                mass: 3.,
                ..RigidBody::dynamic()
            },
            Collider::cuboid(Vec3::splat(0.5)),
            Velocity {
                linear: Vec3::Z,
                angular: Vec3::ZERO,
            },
            Buoyancy {
                samples: 2,
                drag: 5.,
                water_density: 2.,
                ..Buoyancy::default()
            },
        ))
        .unwrap();
    run(&mut w, 1);
    let samples = std::mem::take(&mut *received.lock().unwrap());
    assert_eq!(samples.len(), 8 * 4);
    assert!(samples.iter().all(|s| s.water == body.key()));
    assert!(samples.iter().any(|s| s.point.x < -4.));
    assert!(samples.iter().any(|s| s.point.x > -4.));
    let fluid = samples.iter().map(|s| s.impulse).sum::<Vec2>() * 2.;
    let dv = velocity(&w, e).linear - Vec3::Z;
    assert!((fluid + Vec2::new(dv.x, dv.z) * 3.).length() < 1e-5);
    // A higher lake wins the sample; nothing should be sent to the river.
    p.set_waters(vec![
        body,
        WaterBody {
            position: Vec3::Y,
            ..lake()
        },
    ]);
    run(&mut w, 1);
    assert!(received.lock().unwrap().is_empty());
}

/// What a hull presses the drawn water with is what the water bears of it,
/// where it lies in it: its own weight afloat, its low end's alone as it
/// comes down on a wave, nothing once it is clear.
#[test]
fn a_hull_weighs_on_the_water_what_the_water_bears() {
    let cut = |y: f32, tilt: f32, ticks: u32| {
        let (mut w, p) = world(3);
        let turn = og_core::math::quat_from_axis_angle(Vec3::Y, 0.6)
            * og_core::math::quat_from_axis_angle(Vec3::Z, tilt);
        let pose = Transform {
            quaternion: turn,
            ..at(5.0, y, 0.0)
        };
        let body = RigidBody {
            mass: 3000.0,
            ..RigidBody::dynamic()
        };
        let e = spawn_body(
            &mut w,
            pose,
            body,
            Collider::cuboid(Vec3::new(8.0, 1.0, 2.0)),
        );
        let floats = Buoyancy {
            water_density: 1000.0,
            samples: 8,
            ..Buoyancy::default()
        };
        w.insert(e, floats).unwrap();
        p.set_waters(vec![lake()]);
        run(&mut w, ticks);
        let wakes = p.water_wakes(Entity::from_bits(lake().entity)).unwrap();
        wakes.ticks.back().unwrap().1.first().copied()
    };
    let afloat = cut(0.3, 0.0, 600).unwrap();
    let borne = afloat.draft.volume(afloat.half) * 1000.0;
    assert!((borne - 3000.0).abs() < 30.0, "{borne}");
    // Its middle 1.2 m up, the end its own -x points to in the water.
    let tipped = cut(1.2, 0.3, 1).unwrap();
    let columns = usize::from(tipped.draft.count()[0]);
    for row in tipped.draft.heads().chunks(columns) {
        assert!(row[0] > 0.0 && row[columns / 2..].iter().all(|h| *h == 0.0));
    }
    assert_eq!(cut(3.0, 0.3, 1), None);
}

#[test]
fn a_fast_drop_crossing_between_ticks_leaves_one_splash_and_one_cut() {
    let (mut w, p) = world(13);
    p.set_waters(vec![lake()]);
    let drop = w
        .spawn((
            at(0.0, 0.25, 0.0),
            RigidBody::dynamic(),
            Collider::sphere(0.04),
            Velocity {
                linear: Vec3::NEG_Y * 30.0,
                angular: Vec3::ZERO,
            },
        ))
        .unwrap();
    let mut splashes = 0;
    for _ in 0..6 {
        run(&mut w, 1);
        splashes += w
            .pending_events::<Splash>()
            .unwrap()
            .iter()
            .filter(|s| s.entity == drop.to_bits())
            .count();
    }
    assert_eq!(splashes, 1);
    let wakes = p.water_wakes(Entity::from_bits(lake().entity)).unwrap();
    assert_eq!(
        wakes
            .ticks
            .iter()
            .flat_map(|(_, cuts)| cuts)
            .filter(|c| c.entity == drop.to_bits())
            .count(),
        1
    );
}

/// What the renderer throws up by: how a thing went in, not what it is. A heavy
/// one goes on down where the water stops a light one of the same size.
#[test]
fn what_falls_in_is_told_once_by_how_it_went_down() {
    let radius = 0.5;
    let whole = 4.0 / 3.0 * std::f32::consts::PI * radius * radius * radius;
    let plunge = |mass: f32| {
        let (mut w, p) = world(13);
        p.set_waters(vec![lake()]);
        let ball = w
            .spawn((
                at(3.0, 2.0, -4.0),
                RigidBody {
                    mass,
                    ..RigidBody::dynamic()
                },
                Collider::sphere(radius),
                Velocity {
                    linear: Vec3::new(2.0, -8.0, 0.0),
                    angular: Vec3::ZERO,
                },
                Buoyancy {
                    water_density: 1000.0,
                    samples: 6,
                    ..Default::default()
                },
            ))
            .unwrap();
        // Long enough for the light one to come up and lie there bobbing.
        run(&mut w, 150);
        let wakes = p.water_wakes(Entity::from_bits(lake().entity)).unwrap();
        assert_eq!(wakes.plunges.len(), 1);
        let told = wakes.plunges[0].clone();
        assert_eq!(told.entity, ball.to_bits());
        assert!(told.foot.y.abs() < 0.05, "{told:?}");
        assert!((told.through.x - 2.0).abs() < 0.3, "{told:?}");
        told
    };
    let (heavy, light) = (plunge(4000.0 * whole), plunge(150.0 * whole));
    let speeds = |p: &og_env::stir::Plunge| {
        let last = p.strokes.last().unwrap().speed;
        (p.strokes[0].speed, last)
    };
    let ((first, last), (_, stopped)) = (speeds(&heavy), speeds(&light));
    assert!(
        (8.0..11.0).contains(&first) && last > 0.8 * first,
        "{first} {last}"
    );
    // Its lift is some seven times its weight, over the tenth of a second it
    // takes to go under.
    assert!(stopped < last - 1.0, "{last} {stopped}");
    assert!(heavy.under && heavy.back.is_none());
    assert!(!light.under || light.back.is_some(), "{light:?}");
    let aside: f32 = heavy.strokes.iter().map(|s| s.volume).sum();
    assert!((0.6..1.1).contains(&(aside / whole)), "{aside} of {whole}");
    // Each tick has where it was by then: it goes on at some 2 m/s.
    let (from, to) = (heavy.strokes[0].foot, heavy.strokes.last().unwrap().foot);
    let went = 2.0 * (heavy.strokes.len() - 1) as f32 / 60.0;
    assert!((to.x - from.x - went).abs() < 0.3 * went, "{from} {to}");
}

/// A long box let down by its corner is seconds about it: all it pushes aside is
/// told, and that its low end was in first.
#[test]
fn a_box_that_slides_in_is_told_to_the_end() {
    let (mut w, p) = world(13);
    p.set_waters(vec![lake()]);
    let size = Vec3::new(6.0, 2.4, 2.4);
    w.spawn((
        Transform {
            quaternion: og_core::math::quat_from_axis_angle(Vec3::Z, 0.8),
            ..at(0.0, 3.2, 0.0)
        },
        RigidBody {
            mass: 45_000.0,
            ..RigidBody::dynamic()
        },
        Collider::cuboid(size),
        Velocity {
            linear: Vec3::new(0.0, -2.0, 0.0),
            angular: Vec3::ZERO,
        },
        Buoyancy {
            water_density: 1000.0,
            samples: 6,
            ..Default::default()
        },
    ))
    .unwrap();
    run(&mut w, 240);
    let wakes = p.water_wakes(Entity::from_bits(lake().entity)).unwrap();
    let told = &wakes.plunges[0];
    assert!(told.under && told.strokes.len() > 24, "{told:?}");
    let aside: f32 = told.strokes.iter().map(|s| s.volume).sum();
    let whole = size.element_product();
    assert!((0.7..1.1).contains(&(aside / whole)), "{aside} of {whole}");
    // Turned about z by 0.8, its low end is towards -x.
    assert!(
        told.first.x < -0.3 && told.first.y.abs() < 0.1,
        "{}",
        told.first
    );
    // It drives water out from that end alone, and from all of it by the end.
    let (one, all) = (told.strokes[0], told.strokes[told.strokes.len() - 1]);
    assert!(one.half.x < 0.6 * all.half.x, "{one:?} {all:?}");
    assert!(one.foot.x < all.foot.x - 0.5, "{one:?} {all:?}");
}

#[test]
fn a_swimmer_and_a_floating_ragdoll_run_the_same_twice_and_through_a_restore() {
    let build = || {
        let (mut w, p) = world(11);
        p.set_waters(vec![sea(DVec3::ZERO)]);
        let c = swimmer(&mut w, 2.0, 2.0, Some(Buoyancy::default()));
        let r = limp(&mut w, &p, -3.0, 2.0);
        w.insert(
            r,
            Buoyancy {
                water_density: 1000.0,
                ..Buoyancy::default()
            },
        )
        .unwrap();
        (w, p, c, r)
    };
    let state = |w: &World, p: &PhysicsSystem, c: Entity, r: Entity| {
        let t = transform(w, c).position;
        let mut bits = vec![t.x.to_bits(), t.y.to_bits(), t.z.to_bits()];
        for (at, _) in p.ragdoll_pose(r).unwrap() {
            bits.extend([at.x.to_bits(), at.y.to_bits(), at.z.to_bits()]);
        }
        bits.push(w.get::<Buoyancy>(c).unwrap().submerged.to_bits());
        bits.push(w.get::<Buoyancy>(r).unwrap().submerged.to_bits());
        bits
    };
    let (mut a, pa, c, r) = build();
    run(&mut a, 120);
    let saved = a.snapshot();
    run(&mut a, 240);
    let first = state(&a, &pa, c, r);
    // In a gale's sea they ride the waves: in the water, not flung or sunk.
    let t = transform(&a, c).position;
    assert!(t.y.abs() < 8.0, "{t}");
    assert!(mean_height(&pa, r).abs() < 8.0);
    let (mut b, pb, ..) = build();
    run(&mut b, 360);
    assert_eq!(state(&b, &pb, c, r), first);
    let (mut d, pd, ..) = build();
    d.restore(&saved).unwrap();
    run(&mut d, 240);
    assert_eq!(state(&d, &pd, c, r), first);

    // A canal cannot capture a point below its floor. Overlapping volumes
    // choose the highest *enclosing* level, not the highest in xz alone.
    let canal = WaterBody {
        entity: 2 << 40,
        position: Vec3::Y * 10.0,
        depth: 2.0,
        ..lake()
    };
    let overlap = WaterBody {
        entity: 3 << 40,
        position: Vec3::Y,
        depth: 3.0,
        ..lake()
    };
    let waters = [lake(), canal, overlap];
    assert_eq!(
        pa.water_at(&waters, &[], Vec3::new(0.0, -1.0, 0.0), 0.0)
            .unwrap()
            .water,
        3 << 40
    );
    assert_eq!(
        pa.water_at(&waters, &[], Vec3::new(0.0, 9.0, 0.0), 0.0)
            .unwrap()
            .water,
        2 << 40
    );
    assert!(
        pa.water_at(&waters, &[], Vec3::new(0.0, 5.0, 0.0), 0.0)
            .is_none()
    );
    assert!(
        pa.water_at(
            &[WaterBody {
                depth: 0.0,
                ..lake()
            }],
            &[],
            -Vec3::Y,
            0.0
        )
        .is_none()
    );
    let rotated = WaterBody {
        shape: WaterShape::Plane {
            extent: Some((
                Vec2::new(8.0, 2.0),
                og_core::math::quat_from_axis_angle(Vec3::Y, std::f32::consts::FRAC_PI_2),
            )),
            shore: None,
        },
        ..lake()
    };
    assert!(
        pa.water_at(
            std::slice::from_ref(&rotated),
            &[],
            Vec3::new(0.0, -1.0, 3.0),
            0.0
        )
        .is_some()
    );
    assert!(
        pa.water_at(&[rotated], &[], Vec3::new(3.0, -1.0, 0.0), 0.0)
            .is_none()
    );

    // Multi-body terrain water (a lake mesh + a river sharing one entity ID
    // with distinct sub_ids): water_at must find every body and Splash events
    // must fire independently without clobbering earlier bodies' state.
    let terrain_water_entity = 9 << 40;
    let lake_mesh = std::sync::Arc::new(
        WaterMesh::new([
            [
                Vec3::new(-4.0, 2.0, -4.0),
                Vec3::new(4.0, 2.0, -4.0),
                Vec3::new(4.0, 2.0, 4.0),
            ],
            [
                Vec3::new(-4.0, 2.0, -4.0),
                Vec3::new(4.0, 2.0, 4.0),
                Vec3::new(-4.0, 2.0, 4.0),
            ],
        ])
        .unwrap(),
    );
    let river = std::sync::Arc::new(
        og_env::river::River::new(
            &[Vec3::new(20.0, 5.0, 0.0), Vec3::new(40.0, 5.0, 0.0)],
            6.0,
            2.5,
        )
        .unwrap(),
    );
    let terrain_bodies = vec![
        WaterBody {
            stirred: Default::default(),
            entity: terrain_water_entity,
            sub_id: 0,
            position: Vec3::ZERO,
            depth: 4.0,
            shape: WaterShape::Mesh(lake_mesh),
        },
        WaterBody {
            stirred: Default::default(),
            entity: terrain_water_entity,
            sub_id: 1,
            position: Vec3::ZERO,
            depth: 3.0,
            shape: WaterShape::River(river),
        },
    ];
    let hit_lake = pa
        .water_at(&terrain_bodies, &[], Vec3::new(0.0, 1.0, 0.0), 0.0)
        .unwrap();
    assert_eq!(hit_lake.water, terrain_water_entity);
    assert!((hit_lake.height - 2.0).abs() < 1e-4);
    let hit_river = pa
        .water_at(&terrain_bodies, &[], Vec3::new(30.0, 4.0, 0.0), 0.0)
        .unwrap();
    assert_eq!(hit_river.water, terrain_water_entity);
    assert!((hit_river.height - 5.0).abs() < 1e-4);
    assert!(hit_river.velocity.x > 2.0);
    // Two bodies falling simultaneously into the lake and the river must both
    // emit Splash events, and survive snapshot/restore identically.
    let (mut mw, mp) = world(31);
    mp.set_waters(terrain_bodies.clone());
    let drop_lake = mw
        .spawn((
            at(0.0, 2.5, 0.0),
            RigidBody::dynamic(),
            Collider::sphere(0.3),
        ))
        .unwrap();
    let drop_river = mw
        .spawn((
            at(30.0, 5.5, 0.0),
            RigidBody::dynamic(),
            Collider::sphere(0.3),
        ))
        .unwrap();
    let mut splashed_lake = 0;
    let mut splashed_river = 0;
    for _ in 0..40 {
        run(&mut mw, 1);
        for s in mw.pending_events::<Splash>().unwrap() {
            if s.water == terrain_water_entity && s.entity == drop_lake.to_bits() {
                splashed_lake += 1;
            }
            if s.water == terrain_water_entity && s.entity == drop_river.to_bits() {
                splashed_river += 1;
            }
        }
    }
    assert_eq!(splashed_lake, 1);
    assert_eq!(splashed_river, 1);

    // A seabed attached to a planar sea clamps dry land out of the volume and
    // honors deep seabed depths.
    let mut depths = vec![-2.0; 24 * 24];
    for z in 0..24 {
        for x in 12..24 {
            depths[z * 24 + x] = 25.0;
        }
    }
    let shore = std::sync::Arc::new(
        og_env::ocean::Shore::new(Vec2::splat(-12.0), 1.0, 24, 24, &depths).unwrap(),
    );
    let coastal = WaterBody {
        stirred: Default::default(),
        entity: 10 << 40,
        sub_id: 0,
        position: Vec3::ZERO,
        depth: 10.0,
        shape: WaterShape::Plane {
            extent: None,
            shore: Some(shore),
        },
    };
    assert!(
        pa.water_at(
            std::slice::from_ref(&coastal),
            &[],
            Vec3::new(-4.0, -0.5, 0.0),
            0.0,
        )
        .is_none(),
        "dry shore should not report underwater"
    );
    assert!(
        pa.water_at(&[coastal], &[], Vec3::new(4.0, -20.0, 0.0), 0.0)
            .is_some(),
        "deep seabed basin should stay wet below default depth"
    );

    // A fully immersed 2×1×3 hull displaces 6 m³ regardless of its OBB's
    // rotation. Two identical pools must not double that lift. At mass
    // 3 kg, lift 9.81 N/m³ gives net acceleration +9.81 m/s².
    let pool_velocity = |copies: u32, rotation: Quat, substeps| {
        let (mut w, _) = support::world(
            Physics {
                substeps,
                ..Physics::default()
            },
            7,
        );
        for _ in 0..copies {
            w.spawn((
                at(0.0, 0.0, 0.0),
                WaterSurface {
                    depth: 10.0,
                    drag: 0.0,
                    ..WaterSurface::default()
                },
            ))
            .unwrap();
        }
        let e = w
            .spawn((
                Transform {
                    quaternion: rotation,
                    ..at(0.0, -3.0, 0.0)
                },
                RigidBody {
                    mass: 3.0,
                    ..RigidBody::dynamic()
                },
                Collider::cuboid(Vec3::new(2.0, 1.0, 3.0)),
            ))
            .unwrap();
        run(&mut w, 1);
        velocity(&w, e).linear.y
    };
    for substeps in [1, 4] {
        let single = pool_velocity(1, Quat::IDENTITY, substeps);
        assert!((single - 9.81 / 60.0).abs() < 1e-4, "{single}");
        assert_eq!(single, pool_velocity(2, Quat::IDENTITY, substeps));
        let tilted = pool_velocity(
            1,
            og_core::math::quat_from_axis_angle(Vec3::Z, 0.7),
            substeps,
        );
        assert!((tilted - single).abs() < 1e-4, "{single} {tilted}");
    }

    // The same Buoyancy component lifts a 2D hull, not the pool's own
    // lift (explicitly disabled). Fully under: density 2 yields +g.
    let (mut w, _) = support::world(
        Physics {
            profile: PROFILE_2D,
            substeps: 4,
            ..Physics::default()
        },
        17,
    );
    w.spawn((
        at(0.0, 0.0, 0.0),
        WaterLine {
            depth: 10.0,
            buoyancy: 0.0,
            drag: 0.0,
            ..WaterLine::default()
        },
    ))
    .unwrap();
    let e = w
        .spawn((
            at(0.0, -3.0, 0.0),
            RigidBody::dynamic(),
            Collider::cuboid(Vec3::new(2.0, 1.0, 1.0)),
            Buoyancy {
                drag: 0.0,
                angular_drag: 0.0,
                ..Buoyancy::default()
            },
        ))
        .unwrap();
    run(&mut w, 1);
    assert!((velocity(&w, e).linear.y - 9.81 / 60.0).abs() < 1e-4);
    assert_eq!(w.get::<Buoyancy>(e).unwrap().submerged, 1.0);
    // However many cells it is cut into, it is never more than all under.
    for samples in 1..=12 {
        let b = w.get::<Buoyancy>(e).unwrap();
        w.insert(e, Buoyancy { samples, ..b }).unwrap();
        run(&mut w, 1);
        let submerged = w.get::<Buoyancy>(e).unwrap().submerged;
        assert!((0.999..=1.0).contains(&submerged), "{samples}: {submerged}");
    }

    // The same finite pool clips at both its side and its floor. Only
    // one quarter of this collider is inside; counting its whole box or
    // clipping only at the surface gives a different acceleration.
    for profile in [PROFILE_2D, PROFILE_3D] {
        let (mut w, _) = support::world(
            Physics {
                profile,
                substeps: 1,
                ..Physics::default()
            },
            19,
        );
        if profile == PROFILE_2D {
            w.spawn((
                at(0.0, 0.0, 0.0),
                WaterLine {
                    width: 2.0,
                    depth: 1.0,
                    buoyancy: 9.81,
                    drag: 0.0,
                    ..WaterLine::default()
                },
            ))
            .unwrap();
        } else {
            w.spawn((
                at(0.0, 0.0, 0.0),
                WaterSurface {
                    size: 2.0,
                    depth: 1.0,
                    buoyancy: 9.81,
                    drag: 0.0,
                    ..WaterSurface::default()
                },
            ))
            .unwrap();
        }
        let e = w
            .spawn((
                at(1.0, -1.0, 0.0),
                RigidBody::dynamic(),
                Collider::cuboid(Vec3::splat(2.0)),
            ))
            .unwrap();
        run(&mut w, 1);
        let vy = velocity(&w, e).linear.y;
        assert!((vy + 0.75 * 9.81 / 60.0).abs() < 1e-4, "{profile}: {vy}");
    }

    // Active waves, including shallow-water momentum, survive a restore
    // exactly. A horizontal hull excites the 3D field without a crossing.
    for profile in [PROFILE_2D, PROFILE_3D] {
        let gravity = if profile == PROFILE_3D {
            Vec3::ZERO
        } else {
            Physics::default().gravity
        };
        let (mut w, p) = support::world(
            Physics {
                profile,
                gravity,
                ..Physics::default()
            },
            23,
        );
        let pool = if profile == PROFILE_2D {
            w.spawn((
                at(0.0, 0.0, 0.0),
                WaterLine {
                    width: 6.0,
                    depth: 2.0,
                    splash: 4.0,
                    buoyancy: 0.0,
                    drag: 0.0,
                    ..WaterLine::default()
                },
            ))
            .unwrap()
        } else {
            w.spawn((
                at(0.0, 0.0, 0.0),
                WaterSurface {
                    size: 6.0,
                    depth: 2.0,
                    wave_speed: 20.0,
                    splash: 4.0,
                    buoyancy: 0.0,
                    drag: 0.0,
                    ..WaterSurface::default()
                },
            ))
            .unwrap()
        };
        w.spawn((
            at(-1.0, 0.2, 0.0),
            RigidBody::dynamic(),
            Collider::cuboid(Vec3::splat(0.8)),
            Velocity {
                linear: Vec3::new(2.0, if profile == PROFILE_3D { 0.0 } else { -1.0 }, 0.0),
                angular: Vec3::ZERO,
            },
        ))
        .unwrap();
        let heights = |p: &PhysicsSystem| {
            p.water_line(pool)
                .or_else(|| p.water_heights(pool).map(|h| h.heights))
                .unwrap()
        };
        run(&mut w, 20);
        assert!(heights(&p).iter().any(|h| h.abs() > 1e-5));
        let saved = w.snapshot();
        run(&mut w, 30);
        let expected = heights(&p);
        let hash = w.world_hash();
        w.restore(&saved).unwrap();
        run(&mut w, 30);
        assert_eq!(heights(&p), expected);
        assert_eq!(w.world_hash(), hash);
    }

    // Swimming 3D CharacterController with Buoyancy must emit WaterCut wakes.
    {
        let (mut w, p) = world(31);
        let pool = lake();
        let pool_entity = Entity::from_bits(pool.entity);
        p.set_waters(vec![pool]);
        let c = swimmer(&mut w, 0.0, 0.2, Some(Buoyancy::default()));
        let mut cc = w.get::<CharacterController>(c).unwrap();
        cc.movement = Vec3::new(3.0, 0.0, 0.0);
        w.insert(c, cc).unwrap();
        run(&mut w, 20);
        let wakes = p.water_wakes(pool_entity).expect("swimming wakes recorded");
        assert!(
            wakes
                .ticks
                .iter()
                .any(|(_, cuts)| cuts.iter().any(|cut| cut.entity == c.to_bits())),
            "swimming CharacterController emitted no WaterCut wake"
        );
    }

    // 2D PlatformerController with Buoyancy floats and swims in WaterLine deterministically.
    {
        let build = || {
            let (mut w, p) = support::world(
                Physics {
                    profile: PROFILE_2D,
                    ..Physics::default()
                },
                37,
            );
            w.spawn((
                at(0.0, 0.0, 0.0),
                WaterLine {
                    width: 40.0,
                    depth: 10.0,
                    ..WaterLine::default()
                },
            ))
            .unwrap();
            let hero = w
                .spawn((
                    at(0.0, 0.5, 0.0),
                    Collider::cuboid(Vec3::new(0.6, 1.0, 0.6)),
                    PlatformerController {
                        run: 1.0,
                        ..PlatformerController::default()
                    },
                    Buoyancy::default(),
                ))
                .unwrap();
            (w, p, hero)
        };
        let (mut w, _p, hero) = build();
        run(&mut w, 60);
        let saved = w.snapshot();
        run(&mut w, 60);
        let pos = transform(&w, hero).position;
        let sub = w.get::<Buoyancy>(hero).unwrap().submerged;
        let hash = w.world_hash();
        assert!(
            pos.x > 2.0 && pos.x < 15.0,
            "2D swimmer slowed by waterSpeed: {pos}"
        );
        assert!(
            pos.y > -2.0 && pos.y < 1.5,
            "2D platformer should float near surface: {pos}"
        );
        assert!(sub > 0.1 && sub < 1.0, "2D platformer submerged: {sub}");
        let (mut w2, _p2, hero2) = build();
        w2.restore(&saved).unwrap();
        run(&mut w2, 60);
        assert_eq!(
            transform(&w2, hero2).position.to_array().map(f32::to_bits),
            pos.to_array().map(f32::to_bits)
        );
        assert_eq!(w2.world_hash(), hash);
    }

    // SoftBody inside WaterBody floats with hydrodynamic buoyancy and restores deterministically.
    {
        let build = || {
            let (mut w, p) = world(41);
            p.set_waters(vec![lake()]);
            let ball = w
                .spawn((
                    at(0.0, 0.6, 0.0),
                    SoftBody {
                        detail: 1,
                        ..SoftBody::default()
                    },
                ))
                .unwrap();
            (w, p, ball)
        };
        let (mut w, _p, ball) = build();
        run(&mut w, 60);
        let saved = w.snapshot();
        run(&mut w, 60);
        let center = w.get::<SoftBody>(ball).unwrap().center;
        let hash = w.world_hash();
        assert!(
            center.y > -1.5 && center.y < 1.5,
            "inflated SoftBody should float near water surface: {center}"
        );
        let (mut w2, _p2, ball2) = build();
        w2.restore(&saved).unwrap();
        run(&mut w2, 60);
        assert_eq!(
            w2.get::<SoftBody>(ball2)
                .unwrap()
                .center
                .to_array()
                .map(f32::to_bits),
            center.to_array().map(f32::to_bits)
        );
        assert_eq!(w2.world_hash(), hash);
    }
}

/// An og.WaterStir marks the water under it for the renderer, only where
/// there is some within reach, and what floats there feels it.
#[test]
fn a_stir_marks_the_water_under_it_and_rocks_what_floats() {
    use og_env::stir::{Stir, StirKind, StirPush};
    let stir = |entity, position| Stir {
        entity,
        position,
        axis: Vec2::X,
        radius: 6.0,
        length: 0.0,
        push: StirPush {
            kind: StirKind::Ring,
            band: 1.0,
            press: Vec3::NEG_Y,
            splash: 1.0,
            ..Default::default()
        },
    };
    // On the shore, its ring half over the lake; over dry land; high above.
    let stirs = vec![
        stir(1, Vec3::new(100.0, 0.5, 0.0)),
        stir(2, Vec3::new(120.0, 0.0, 0.0)),
        stir(3, Vec3::new(0.0, 7.0, 0.0)),
    ];
    let run_with = |stirs: Vec<Stir>| {
        let (mut w, p) = world(5);
        p.set_waters(vec![lake()]);
        let c = swimmer(&mut w, 98.0, 0.2, Some(Buoyancy::default()));
        p.set_stirs(stirs);
        run(&mut w, 30);
        let wakes = p.water_wakes(Entity::from_bits(lake().entity)).unwrap();
        (w.world_hash(), wakes, c)
    };
    let (calm, _, _) = run_with(Vec::new());
    let (stirred, wakes, c) = run_with(stirs);
    assert_ne!(stirred, calm);
    for (_, cuts) in &wakes.ticks {
        let marks: Vec<_> = cuts
            .iter()
            .filter(|cut| cut.entity != c.to_bits())
            .collect();
        assert_eq!(marks.iter().map(|m| m.entity).collect::<Vec<_>>(), [1]);
        let push = marks[0].stir.unwrap();
        // Half a metre over the water it bears a little less.
        assert!(push.press.y < -0.9 && push.press.y > -1.0);
        let wet = push.levels.iter().flatten().count();
        assert_eq!(wet, og_env::stir::PLACES / 2);
    }
}

/// A boat 6 m long and 2 m wide that floats a third under.
fn boat(w: &mut World, at: Transform, velocity: Vec3) -> Entity {
    let hull = Collider {
        density: 330.0,
        ..Collider::cuboid(Vec3::new(2.0, 1.2, 6.0))
    };
    let floats = Buoyancy {
        water_density: 1000.0,
        drag: 0.0,
        angular_drag: 0.3,
        ..Buoyancy::default()
    };
    let e = w.spawn((at, RigidBody::dynamic(), hull, floats)).unwrap();
    let moves = Velocity {
        linear: velocity,
        ..Velocity::default()
    };
    w.insert(e, moves).unwrap();
    e
}

/// What one boat does to the water another feels: its wake rocks the boat it
/// passes, less the less the water takes of it, and the waves are the world's
/// (a second run and a restored one end the same).
#[test]
fn a_wake_rocks_the_boat_beside_it() {
    let run_with = |scale: f32, passes: bool, restores: bool| {
        let (mut w, p) = world(3);
        let mut water = lake();
        water.stirred.scale = scale;
        p.set_waters(vec![water]);
        let e = boat(&mut w, at(0.0, 0.2, 0.0), Vec3::ZERO);
        let speed = if passes { 7.0 } else { 0.0 };
        boat(&mut w, at(6.0, 0.2, -25.0), Vec3::Z * speed);
        let (mut low, mut high) = (f32::MAX, f32::MIN);
        let mut saved = None;
        for tick in 0..480 {
            if tick == 200 {
                saved = Some(w.snapshot());
            }
            run(&mut w, 1);
            if tick > 150 {
                let y = transform(&w, e).position.y;
                (low, high) = (low.min(y), high.max(y));
            }
        }
        if restores {
            let end = w.world_hash();
            w.restore(&saved.unwrap()).unwrap();
            run(&mut w, 280);
            assert_eq!(w.world_hash(), end);
        }
        (high - low, w.world_hash())
    };
    let (rocked, hash) = run_with(1.0, true, true);
    assert_eq!(run_with(1.0, true, false).1, hash);
    let (still, _) = run_with(1.0, false, false);
    let (without, _) = run_with(0.0, true, false);
    assert!(still < 0.02 && without < 0.02, "{still} {without}");
    assert!(rocked > 0.05, "{rocked}");
}

/// Four wheels and a body that drive into the water of a flooded floor.
#[test]
fn a_vehicle_is_held_back_by_the_water_it_drives_through() {
    let drive = |level: Option<f32>, density: f32| {
        let (mut w, p) = world(9);
        if let Some(y) = level {
            p.set_waters(vec![WaterBody {
                position: Vec3::Y * y,
                depth: 2.0,
                ..lake()
            }]);
        }
        let floor = Collider::cuboid(Vec3::new(150.0, 1.0, 150.0));
        spawn_static(&mut w, at(0.0, -0.5, 0.0), floor);
        let car = Vehicle {
            water_density: density,
            ..Vehicle::default()
        };
        let body = Collider {
            density: 200.0,
            ..Collider::cuboid(Vec3::new(1.7, 0.8, 4.0))
        };
        let moves = Velocity {
            linear: Vec3::Z * 12.0,
            ..Velocity::default()
        };
        let e = w
            .spawn((at(0.0, 1.0, -60.0), RigidBody::dynamic(), body, car, moves))
            .unwrap();
        let mut waves = 0;
        for _ in 0..90 {
            run(&mut w, 1);
            waves = waves.max(p.water_waves(Entity::from_bits(lake().entity)).len());
        }
        let v = w.get::<Velocity>(e).unwrap().linear;
        (v.z, waves)
    };
    let (dry, _) = drive(None, 1000.0);
    let (ford, waves) = drive(Some(0.3), 1000.0);
    let (deep, _) = drive(Some(0.7), 1000.0);
    assert!(waves > 0);
    assert!(
        deep < 0.7 * ford && ford < 0.95 * dry,
        "{dry} {ford} {deep}"
    );
    assert_eq!(drive(Some(0.7), 0.0).0, drive(None, 0.0).0);
}

/// The waves a hull raises take its heave from it, though it has no drag of its
/// own: let go over still water it comes to rest.
#[test]
fn a_boat_let_go_comes_to_rest_on_its_own_waves() {
    let (mut w, p) = world(3);
    p.set_waters(vec![lake()]);
    let e = boat(&mut w, at(0.0, 0.35, 0.0), Vec3::ZERO);
    run(&mut w, 900);
    let (mut low, mut high) = (f32::MAX, f32::MIN);
    for _ in 0..120 {
        run(&mut w, 1);
        let y = transform(&w, e).position.y;
        (low, high) = (low.min(y), high.max(y));
    }
    assert!(high - low < 0.04, "{}", high - low);
}
