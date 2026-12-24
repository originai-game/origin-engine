//! `og.Stroke`'s contract: a chain beats as its sweep and speed ask at any
//! size, whichever way up it goes; it bends into the curve it swims; chains
//! that keep time do; and a restored one goes on the same.

use crate::support;

use og_anim::*;
use og_core::Str64;
use og_core::glam::{Quat, Vec3};
use og_core::math::{cos, quat_from_axis_angle, sin};
use og_ecs::{Entity, World};
use std::f32::consts::{FRAC_PI_2, TAU};

const DT: f32 = 1.0 / 60.0;
/// How long the spine is, and its bones.
const LENGTH: f32 = 0.4;
const BONES: usize = 8;

/// A straight spine from the snout back.
fn spine() -> SkeletonAsset {
    let mut nodes = vec![SkeletonNode {
        name: "Rig".into(),
        parent: NONE,
        rest: Trs::default(),
        mesh: NONE,
    }];
    for i in 0..BONES {
        let back = if i == 0 { 0.0 } else { LENGTH / BONES as f32 };
        nodes.push(SkeletonNode {
            name: format!("spine{i}"),
            parent: i as u32,
            rest: Trs::new(Vec3::NEG_Z * back, Quat::IDENTITY, Vec3::ONE),
            mesh: NONE,
        });
    }
    let mut s = SkeletonAsset {
        nodes,
        ..Default::default()
    };
    let model = s.model_matrices(&s.rest_pose());
    let joints: Vec<u32> = (1..=BONES as u32).collect();
    let inverse_bind = joints.iter().map(|&j| model[j as usize].inverse());
    s.skins.push(Skin {
        name: "spine".into(),
        inverse_bind: inverse_bind.collect(),
        joints,
    });
    s
}

struct Swimmer {
    world: World,
    anim: AnimationSystem,
    body: Entity,
    stroke: Entity,
    size: f32,
}

impl Swimmer {
    fn new(size: f32, stroke: Stroke) -> Swimmer {
        let mut world = World::new(&Default::default()).unwrap();
        let anim = install(&mut world).unwrap();
        anim.add_skeleton(support::SKELETON, spine()).unwrap();
        let body = world
            .spawn((
                Transform::default(),
                Skeleton {
                    asset: support::SKELETON,
                    ..Default::default()
                },
            ))
            .unwrap();
        let stroke = world
            .spawn((Stroke {
                skeleton: body.to_bits(),
                bone: Str64::new("spine7").unwrap(),
                bones: BONES as u32,
                tail_offset: Vec3::NEG_Z * LENGTH / BONES as f32,
                ..stroke
            },))
            .unwrap();
        Swimmer {
            world,
            anim,
            body,
            stroke,
            size,
        }
    }

    /// Poses it there and answers its tail's end in its own frame, in metres.
    fn step(&mut self, position: Vec3, rotation: Quat) -> Vec3 {
        let at = Transform {
            position,
            quaternion: rotation,
            scale: Vec3::splat(self.size),
        };
        self.world.insert(self.body, at).unwrap();
        self.world.step().unwrap();
        self.tail()
    }

    fn tail(&self) -> Vec3 {
        let nodes = self.anim.output(self.body).unwrap().nodes;
        let end = nodes[BONES].transform_point3(Vec3::NEG_Z * LENGTH / BONES as f32);
        assert!(end.is_finite(), "{end}");
        end * self.size
    }

    fn stroke(&self) -> Stroke {
        self.world.get::<Stroke>(self.stroke).unwrap()
    }
}

/// A trout's.
fn wave() -> Stroke {
    Stroke {
        swing: 0.5,
        waves: 0.6,
        ..Default::default()
    }
}

/// Swims for eight seconds the way `rotation` faces; answers the beats a
/// second its tail made in the last four and how far it swept.
fn swims(size: f32, speed: f32, rotation: Quat, stroke: Stroke) -> (f32, f32) {
    let mut s = Swimmer::new(size, stroke);
    let way = rotation * Vec3::Z * speed;
    let (mut low, mut high, mut crossed, mut last) = (0.0f32, 0.0f32, 0, 0.0);
    for tick in 0..480 {
        let x = s.step(way * tick as f32 * DT, rotation).x;
        if tick >= 240 {
            (low, high) = (low.min(x), high.max(x));
            crossed += i32::from(last < 0.0 && x >= 0.0);
        }
        last = x;
    }
    (crossed as f32 / 4.0, high - low)
}

#[test]
fn a_tail_beats_as_often_as_its_sweep_asks_at_its_speed() {
    let up = quat_from_axis_angle(Vec3::X, -FRAC_PI_2);
    // Four beats a second or more, for four seconds: a beat is 6 % at most.
    for (size, speed, rotation) in [
        (1.0, 1.0, Quat::IDENTITY),
        (1.0, 2.0, Quat::IDENTITY),
        (0.25, 0.6, Quat::IDENTITY),
        (1.0, 1.0, up),
        (1.0, 1.0, quat_from_axis_angle(Vec3::Y, 2.0)),
    ] {
        let (rate, sweep) = swims(size, speed, rotation, wave());
        let strouhal = rate * sweep / speed;
        assert!(
            (strouhal - 0.3).abs() < 0.035,
            "size {size} at {speed} m/s: {rate} beats of {sweep} m a second, {strouhal}"
        );
    }
}

#[test]
fn it_beats_for_the_water_going_by_and_not_at_rest() {
    let (rate, sweep) = swims(1.0, 0.0, Quat::IDENTITY, wave());
    assert!(rate == 0.0 && sweep < 1e-4, "{rate} beats of {sweep} m");
    let stream = Stroke {
        flow: Vec3::NEG_Z,
        ..wave()
    };
    let (rate, sweep) = swims(1.0, 0.0, Quat::IDENTITY, stream);
    let strouhal = rate * sweep;
    assert!((strouhal - 0.3).abs() < 0.035, "{strouhal}");
}

#[test]
fn a_tail_follows_the_curve_its_body_swims() {
    // To the left, then to the right, round a circle as wide as it is long.
    for side in [1.0, -1.0] {
        let radius = 2.0 * LENGTH;
        let steers = Stroke {
            swing: 0.0,
            steer: 20.0,
            ..Default::default()
        };
        let mut s = Swimmer::new(1.0, steers);
        let mut tail = Vec3::ZERO;
        for tick in 0..240 {
            let angle = side * tick as f32 * DT;
            let at = Vec3::new(1.0 - cos(angle), 0.0, sin(angle)) * side * radius;
            tail = s.step(at, quat_from_axis_angle(Vec3::Y, angle));
        }
        // Where its snout was as far back along the circle.
        let back = LENGTH / radius;
        let there = Vec3::new(side * (1.0 - cos(back)), 0.0, -sin(back)) * radius;
        assert!(
            tail.distance(there) < 0.05 * LENGTH,
            "{side}: {tail}, not {there}"
        );
    }
}

#[test]
fn turning_on_the_spot_beats_and_bends_no_farther_than_it_may() {
    let mut s = Swimmer::new(
        1.0,
        Stroke {
            steer: 0.6,
            ..wave()
        },
    );
    for tick in 0..240 {
        s.step(
            Vec3::ZERO,
            quat_from_axis_angle(Vec3::Y, 3.0 * tick as f32 * DT),
        );
    }
    let now = s.stroke();
    assert!(now.rate > 0.5, "{now:?}");
    assert!((now.turn - 3.0).abs() < 0.01, "{now:?}");
    // The last bone turns as the chain does: the beat's and the curve's share.
    let nodes = s.anim.output(s.body).unwrap().nodes;
    let ahead = nodes[BONES].transform_vector3(Vec3::Z);
    let most = 0.6 + 0.5 * now.effort;
    assert!(ahead.x.abs() <= sin(most) + 1e-3, "{ahead} beyond {most}");
}

#[test]
fn a_placement_is_no_speed() {
    let mut s = Swimmer::new(
        1.0,
        Stroke {
            teleport_distance: 1.0,
            ..wave()
        },
    );
    for tick in 0..60 {
        s.step(Vec3::Z * tick as f32 * DT, Quat::IDENTITY);
    }
    let was = s.stroke();
    s.step(Vec3::X * 500.0, Quat::IDENTITY);
    let now = s.stroke();
    assert!(
        now.speed <= was.speed && now.velocity == Vec3::ZERO,
        "{now:?}"
    );
}

#[test]
fn a_chain_keeps_time_with_its_leader_and_folds_as_it_swings_back() {
    let mut s = Swimmer::new(
        1.0,
        Stroke {
            idle: 2.0,
            quiet: 1.0,
            waves: 0.0,
            root: 1.0,
            ..wave()
        },
    );
    let folds = Stroke {
        skeleton: s.body.to_bits(),
        bone: Str64::new("spine7").unwrap(),
        axis: Vec3::X,
        swing: 0.0,
        fold: 1.0,
        leader: s.stroke.to_bits(),
        ..Default::default()
    };
    let follower = s.world.spawn((folds,)).unwrap();
    let (mut back, mut out) = (0.0f32, 0.0f32);
    let mut last = 0.0;
    for _ in 0..120 {
        let x = s.step(Vec3::ZERO, Quat::IDENTITY).x;
        let nodes = s.anim.output(s.body).unwrap().nodes;
        // How far the last bone is turned about the other axis.
        let bent = nodes[BONES].transform_vector3(Vec3::Z).y.abs();
        // Midway through either half of the beat. A turn about up takes what
        // lies behind to -x.
        if x.abs() < 0.02 {
            let of = if x > last { &mut back } else { &mut out };
            *of = of.max(bent);
        }
        last = x;
        let led = s.world.get::<Stroke>(follower).unwrap();
        assert_eq!(led.phase, s.stroke().phase);
    }
    assert!(back > 0.7 && out < 0.05, "back {back}, out {out}");
}

#[test]
fn a_restored_stroke_goes_on_the_same() {
    let run = |s: &mut Swimmer, from: i32, to: i32| {
        for tick in from..to {
            let t = tick as f32 * DT;
            let turn = quat_from_axis_angle(Vec3::Y, sin(t * TAU * 0.5));
            s.step(Vec3::new(sin(t), 0.0, t * t), turn);
        }
    };
    let steers = Stroke {
        steer: 1.0,
        phase: 0.3,
        ..wave()
    };
    let mut s = Swimmer::new(1.0, steers);
    run(&mut s, 0, 50);
    let mut again = Swimmer::new(1.0, steers);
    again.world.restore(&s.world.snapshot()).unwrap();
    run(&mut s, 50, 100);
    run(&mut again, 50, 100);
    assert_eq!(s.tail(), again.tail());
    assert_eq!(s.world.world_hash(), again.world.world_hash());
}
