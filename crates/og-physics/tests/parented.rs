//! A body under a parent moves as the same body at the top level does when
//! the parent's frame is the identity: physics steps it in world space and
//! writes its pose back in its parent's frame, and that written pose is not
//! a move of the game's.

use crate::support;

use og_core::IdMap;
use og_core::glam::{Mat4, Quat, Vec3};
use og_ecs::transform::ParentFrameSource;
use og_ecs::{Entity, World};
use og_physics::*;
use std::sync::{Arc, Mutex};
use support::*;

/// A default car at full throttle on flat ground, at the top level or under
/// a plain entity at the origin; its og.Transform and og.Vehicle after 3 s.
fn drive(parented: bool) -> (Transform, Vehicle, bool) {
    let (mut w, _p) = world(Physics::default(), 7);
    spawn_static(
        &mut w,
        at(0.0, -0.5, 0.0),
        Collider::cuboid(Vec3::new(400.0, 1.0, 400.0)),
    );
    let root = w.spawn((Transform::default(),)).unwrap();
    let car = w
        .spawn((
            at(5.0, 1.0, 0.0),
            RigidBody {
                mass: 1000.0,
                ..RigidBody::dynamic()
            },
            Collider::cuboid(Vec3::new(1.6, 0.3, 4.0)),
            Vehicle {
                throttle: 1.0,
                ..Vehicle::default()
            },
        ))
        .unwrap();
    if parented {
        w.insert(
            car,
            Parent {
                entity: root.to_bits(),
            },
        )
        .unwrap();
    }
    run(&mut w, 180);
    // Then brake and wait: it stops, and sleeps or not, as the top-level car does.
    let mut v = w.get::<Vehicle>(car).unwrap();
    v.throttle = 0.0;
    v.brake = 1.0;
    w.insert(car, v).unwrap();
    run(&mut w, 600);
    let asleep = w.get::<RigidBody>(car).unwrap().sleeping;
    (transform(&w, car), w.get::<Vehicle>(car).unwrap(), asleep)
}

#[test]
fn a_body_under_an_identity_parent_moves_as_a_top_level_one() {
    let (free, child) = (drive(false), drive(true));
    assert!(
        free.0.position.z > 5.0,
        "the top-level car drove: {:?}",
        free.0.position
    );
    assert_eq!(child.0.position, free.0.position, "where each car is");
    assert_eq!(
        child.0.quaternion, free.0.quaternion,
        "how each car is turned"
    );
    assert_eq!(child.1.speed, free.1.speed);
    assert_eq!(child.2, free.2, "whether each car sleeps");
}

/// A door spun about its hinge, at the top level or under a plain entity at
/// the origin: the panel's og.Transform and the hinge's og.Joint.value.
fn swing(parented: bool) -> (Transform, f32) {
    let (mut w, _p) = world(Physics::default(), 7);
    let root = w.spawn((Transform::default(),)).unwrap();
    let post = spawn_body(
        &mut w,
        at(5.0, 1.0, 0.0),
        RigidBody::fixed(),
        Collider::cuboid(Vec3::new(0.2, 2.0, 0.2)),
    );
    let panel = spawn_body(
        &mut w,
        at(6.5, 1.0, 0.0),
        RigidBody {
            mass: 10.0,
            gravity_scale: 0.0,
            ..RigidBody::dynamic()
        },
        Collider::cuboid(Vec3::new(3.0, 1.0, 0.1)),
    );
    w.insert(
        panel,
        Velocity {
            linear: Vec3::ZERO,
            angular: Vec3::Y,
        },
    )
    .unwrap();
    if parented {
        for e in [post, panel] {
            w.insert(
                e,
                Parent {
                    entity: root.to_bits(),
                },
            )
            .unwrap();
        }
    }
    let hinge = w
        .spawn((Joint {
            body: post.to_bits(),
            other_anchor: Vec3::new(-1.5, 0.0, 0.0),
            axis: Vec3::Y,
            ..Joint::new(JOINT_REVOLUTE, panel.to_bits())
        },))
        .unwrap();
    run(&mut w, 60);
    (transform(&w, panel), w.get::<Joint>(hinge).unwrap().value)
}

#[test]
fn a_hinge_between_parented_bodies_reads_as_a_top_level_one() {
    let (free, child) = (swing(false), swing(true));
    assert!(free.1.abs() > 0.2, "the top-level door turned: {}", free.1);
    assert_eq!(child.0.position, free.0.position, "where each panel is");
    assert_eq!(
        child.0.quaternion, free.0.quaternion,
        "how each panel is turned"
    );
    assert_eq!(child.1, free.1, "each hinge's value");
}

/// Posed bones by hand: a count of their edits, and the frame of each child.
#[derive(Clone, Default)]
struct Bones(Arc<Mutex<(u64, IdMap<u64, Mat4>)>>);

impl ParentFrameSource for Bones {
    fn serial(&self) -> u64 {
        self.0.lock().unwrap().0
    }

    fn frames(&self, _: &World) -> og_core::Result<IdMap<u64, Mat4>> {
        Ok(self.0.lock().unwrap().1.clone())
    }
}

/// The world hash after each tick of a level under random edits: statics
/// spawned, removed, moved, reshaped, hung from a plain entity, a body or a
/// bone, let go, and made bodies. With `rewritten` every static is written
/// over with what it holds before each tick, so that none can be passed over.
fn edited(profile: u32, seed: u32, rewritten: bool) -> Vec<u64> {
    let settings = Physics {
        profile,
        ..Default::default()
    };
    let (mut w, p) = world(settings, seed);
    let bones = Bones::default();
    w.set_parent_frames(Vec::new(), bones.clone());
    let mut state = seed;
    let mut pick = move |n: u32| {
        state = state.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        (state >> 12) % n
    };
    let floor = spawn_static(
        &mut w,
        at(0.0, -0.5, 0.0),
        Collider::cuboid(Vec3::new(60.0, 1.0, 60.0)),
    );
    let root = w.spawn((at(0.0, 0.0, 4.0),)).unwrap();
    let bodies: Vec<Entity> = (0..4)
        .map(|i| {
            let t = at(i as f32 * 2.0 - 3.0, 4.0, 0.0);
            spawn_body(&mut w, t, RigidBody::dynamic(), Collider::sphere(0.4))
        })
        .collect();
    let mut statics: Vec<Entity> = (0..12)
        .map(|i| spawn_static(&mut w, at(i as f32 - 6.0, 0.3, 0.0), Collider::sphere(0.4)))
        .collect();
    let mut hashes = Vec::new();
    for tick in 0..240 {
        // Half the ticks are quiet: what is skipped is skipped in those.
        for _ in 0..pick(4).saturating_sub(1) {
            let at_random = pick(statics.len() as u32) as usize;
            let e = statics[at_random];
            let place = at(pick(12) as f32 - 6.0, pick(5) as f32 * 0.5, 0.0);
            let hang = |w: &mut World, from: Entity| {
                let entity = from.to_bits();
                w.insert(e, Parent { entity }).unwrap();
            };
            let framed = |e: Entity| bones.0.lock().unwrap().1.contains_key(&e.to_bits());
            match pick(10) {
                0 => statics.push(spawn_static(&mut w, place, Collider::sphere(0.4))),
                1 if statics.len() > 4 => {
                    statics.swap_remove(at_random);
                    w.despawn(e).unwrap();
                }
                2 => w.insert(e, place).unwrap(),
                3 => {
                    let radius = 0.2 + pick(3) as f32 * 0.1;
                    w.insert(e, Collider::sphere(radius)).unwrap();
                }
                4 => hang(&mut w, root),
                5 => hang(&mut w, bodies[pick(4) as usize]),
                6 => {
                    let _ = w.remove::<Parent>(e);
                }
                7 => w.insert(root, at(0.0, pick(4) as f32 * 0.25, 0.0)).unwrap(),
                8 => {
                    let mut bones = bones.0.lock().unwrap();
                    bones.0 += 1;
                    if bones.1.remove(&e.to_bits()).is_none() {
                        let turn = Quat::from_xyzw(0.0, 0.0, 0.6, 0.8);
                        let m = Mat4::from_rotation_translation(turn, place.position);
                        bones.1.insert(e.to_bits(), m);
                    }
                }
                9 if statics.len() > 4 && !framed(e) && w.get::<Parent>(e).is_err() => {
                    statics.swap_remove(at_random);
                    w.insert(e, RigidBody::dynamic()).unwrap();
                }
                _ => {}
            }
        }
        if rewritten {
            for &e in statics.iter().chain([&floor]) {
                let (t, c) = (transform(&w, e), w.get::<Collider>(e).unwrap());
                w.insert(e, t).unwrap();
                w.insert(e, c).unwrap();
            }
        }
        run(&mut w, 1);
        hashes.push(w.world_hash());
        if tick % 20 == 0 {
            // Each is where its transform, its parents and its bone put it.
            let query = p.query(&w).unwrap();
            for &e in &statics {
                let point = w.matrix_world(e).unwrap().w_axis.truncate();
                let filter = QueryFilter::default();
                let found = query.overlap_point(&PointOverlapDesc { point, filter });
                assert!(found.unwrap().contains(&e), "tick {tick}: {e} at {point}");
            }
        }
    }
    hashes
}

#[test]
fn statics_passed_over_beside_linked_ones_are_as_if_read_every_tick() {
    for profile in [PROFILE_3D, PROFILE_2D] {
        for seed in 1..=4 {
            let (kept, read) = (edited(profile, seed, false), edited(profile, seed, true));
            let parted = kept.iter().zip(&read).position(|(a, b)| a != b);
            assert_eq!(parted, None, "{profile}D, seed {seed}: parted at this tick");
        }
    }
}
