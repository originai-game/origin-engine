//! The determinism contract of `og.anim`: 20 walkers
//! with state machines, an additive layer, cross-fading players, planar root
//! motion, blendshapes, 60 IK chains, 60 joint limits, 20 look-ats, 40
//! foot locks and 20 spring bones for
//! 3600 ticks give the same
//! `world_hash` twice, and a snapshot taken at tick 1800 and restored into a
//! fresh world continues to the same hash and the same palettes.
//!
//! What would fail it: iteration in hash-map order, a wall clock or host
//! `sin`/`cos` inside the tick, player or graph state kept outside the state
//! block (a restore then replays from the wrong place), a pose or phase not
//! saved, or a palette derived from something the snapshot does not hold.
//! The walk also has to *do* something: walkers travel by root motion, the
//! state machine visits both states, footstep markers fire, feet reach,
//! heads follow their targets and are held at their angles when the target
//! goes behind.

use crate::support;

use og_anim::*;
use og_core::glam::{Quat, Vec3};
use og_ecs::{Entity, World};
use std::collections::BTreeSet;
use support::walk::{WALKERS, build};

/// Ground whose height and normal at a place `0` tells.
struct Ground(fn(Vec3) -> (f32, Vec3));

impl AnimationEnvironment for Ground {
    fn with_rays(
        &self,
        _ctx: &og_ecs::SystemContext<'_>,
        run: &mut dyn FnMut(&GroundRay<'_>),
    ) -> og_core::Result<()> {
        run(&|origin, _, _, _| {
            // As physics refuses it.
            assert!(origin.is_finite(), "a ray from {origin}");
            let (height, normal) = self.0(origin);
            Ok(Some(SurfaceHit {
                body: None,
                point: origin.with_y(height),
                normal,
            }))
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
        _ctx: &mut og_ecs::SystemContext<'_>,
        _entity: Entity,
        _delta: Vec3,
    ) -> og_core::Result<()> {
        Ok(())
    }
}

/// A walker with a gait on two feet over `ground`: the feet's legs and nodes.
fn gaited(
    ground: fn(Vec3) -> (f32, Vec3),
) -> (World, AnimationSystem, Entity, [(Entity, usize); 2]) {
    gaited_as(support::skeleton(), [("foot.L", 6), ("foot.R", 9)], ground)
}

/// One with a gait on `feet`, its bones by name and node.
fn gaited_as<const N: usize>(
    skeleton: SkeletonAsset,
    feet: [(&str, usize); N],
    ground: fn(Vec3) -> (f32, Vec3),
) -> (World, AnimationSystem, Entity, [(Entity, usize); N]) {
    let mut world = World::new(&Default::default()).unwrap();
    let anim = install(&mut world).unwrap();
    anim.add_skeleton(support::SKELETON, skeleton).unwrap();
    anim.set_environment(Ground(ground));
    let walker = world
        .spawn((
            Transform::default(),
            Skeleton {
                asset: support::SKELETON,
                ..Default::default()
            },
            Gait::default(),
        ))
        .unwrap();
    let feet = feet.map(|(bone, node)| {
        let leg = world
            .spawn((GaitLeg {
                skeleton: walker.to_bits(),
                bone: og_core::Str64::new(bone).unwrap(),
                ..Default::default()
            },))
            .unwrap();
        (leg, node)
    });
    (world, anim, walker, feet)
}

#[test]
fn a_gait_steps_up_a_slope_and_its_standing_feet_stay_put() {
    const RISE: f32 = 0.2;
    let (mut world, anim, walker, feet) =
        gaited(|at| (RISE * at.z, Vec3::new(0.0, 1.0, -RISE).normalize()));
    let mut landed: [Option<Vec3>; 2] = [None; 2];
    let mut steps = [0; 2];
    for tick in 0..360 {
        let z = 0.9 * tick as f32 / 60.0;
        let mut at = world.get::<Transform>(walker).unwrap();
        at.position = Vec3::new(0.0, RISE * z, z);
        world.insert(walker, at).unwrap();
        world.step().unwrap();
        let nodes = anim.output(walker).unwrap().nodes;
        for (k, (leg, node)) in feet.into_iter().enumerate() {
            // The rig's ankles rest 0.1 above the ground.
            let sole = at.position + nodes[node].transform_point3(Vec3::NEG_Y * 0.1);
            if !world.get::<GaitLeg>(leg).unwrap().planted {
                landed[k] = None;
                continue;
            }
            let first = *landed[k].get_or_insert_with(|| {
                steps[k] += 1;
                sole
            });
            assert!(
                sole.distance(first) < 0.005,
                "tick {tick}: foot {k} slid {} m",
                sole.distance(first)
            );
            assert!(
                (sole.y - RISE * sole.z).abs() < 0.005,
                "tick {tick}: foot {k} stands {} m off the ground",
                sole.y - RISE * sole.z
            );
        }
    }
    assert!(steps.iter().all(|&n| n > 4), "stepped {steps:?} times");
}

#[test]
fn a_gait_turns_back_takes_stairs_and_runs_over_hollows_without_a_jolt() {
    // Stairs 0.16 high and 0.4 deep: the entity goes up or down each at once.
    let stairs = |at: Vec3| (0.16 * (at.z / 0.4).floor().max(0.0), Vec3::Y);
    let down = |at: Vec3| (-0.16 * (at.z / 0.4).floor().max(0.0), Vec3::Y);
    // Hollows deeper than a running leg reaches down.
    let rough = |at: Vec3| {
        let sin = og_core::math::sin;
        (0.12 * (sin(at.z / 0.55) + 0.6 * sin(at.z / 0.36)), Vec3::Y)
    };
    for (what, ground, speed, turns) in [
        ("turning", (|_| (0.0, Vec3::Y)) as fn(Vec3) -> _, 0.9, 1.6),
        ("climbing", stairs, 0.9, 0.0),
        ("going down", down, 0.9, 0.0),
        ("over rough ground", rough, 2.6, 0.0),
    ] {
        let (mut world, anim, walker, feet) = gaited(ground);
        let (mut at, mut yaw) = (Vec3::ZERO, 0.0f32);
        let mut last = None;
        for tick in 0..420 {
            yaw += if tick < 210 { turns } else { -turns } / 60.0;
            let ahead = og_core::math::quat_from_axis_angle(Vec3::Y, yaw);
            at += ahead * Vec3::Z * (speed / 60.0);
            at.y = ground(at).0;
            let mut place = world.get::<Transform>(walker).unwrap();
            (place.position, place.quaternion) = (at, ahead);
            world.insert(walker, place).unwrap();
            world.step().unwrap();
            let nodes = anim.output(walker).unwrap().nodes;
            for (_, node) in feet {
                let sole = nodes[node].transform_point3(Vec3::NEG_Y * 0.1);
                let sole = at + ahead * sole;
                let under = ground(sole).0 - sole.y;
                assert!(
                    under < 0.06,
                    "{what}, tick {tick}: a foot is {under} m in the ground"
                );
            }
            // The hips' height, and how each leg's joints are bent.
            let hips = at.y + nodes[1].w_axis.y;
            let turn = |n: usize| nodes[n].to_scale_rotation_translation().1;
            let bent = [(4, 1), (5, 4), (6, 5), (7, 1), (8, 7), (9, 8)]
                .map(|(n, parent)| turn(parent).conjugate() * turn(n));
            if let Some((height, was)) = last.replace((hips, bent)) {
                let rose = (hips - height).abs();
                assert!(rose < 0.06, "{what}, tick {tick}: the hips jumped {rose} m");
                for (k, (now, was)) in bent.iter().zip(was).enumerate() {
                    let by = now.angle_between(was).to_degrees();
                    assert!(
                        by < 30.0,
                        "{what}, tick {tick}: joint {k} turned {by} degrees"
                    );
                }
            }
        }
    }
}

#[test]
fn a_gait_gallops_on_all_four_feet() {
    // A trunk 0.7 long on four legs of 0.6, a little bent.
    let mut defs: Vec<support::NodeDef> = vec![
        ("Rig", NONE, Vec3::ZERO, Quat::IDENTITY),
        ("pelvis", 0, Vec3::new(0.0, 0.6, -0.35), Quat::IDENTITY),
        ("chest", 1, Vec3::new(0.0, 0.6, 0.1), Quat::IDENTITY),
    ];
    for (trunk, z, knee, names) in [
        (
            1,
            -0.35,
            0.06,
            [
                ["thigh.L", "shin.L", "hind.L"],
                ["thigh.R", "shin.R", "hind.R"],
            ],
        ),
        (
            2,
            0.35,
            -0.06,
            [["arm.L", "fore.L", "hand.L"], ["arm.R", "fore.R", "hand.R"]],
        ),
    ] {
        for (x, [top, middle, foot]) in [0.1, -0.1].into_iter().zip(names) {
            let at = defs.len() as u32;
            defs.push((top, trunk, Vec3::new(x, 0.6, z), Quat::IDENTITY));
            defs.push((middle, at, Vec3::new(x, 0.32, z + knee), Quat::IDENTITY));
            defs.push((foot, at + 1, Vec3::new(x, 0.05, z), Quat::IDENTITY));
        }
    }
    let (neck, head) = (defs.len(), defs.len() + 1);
    defs.push(("neck", 2, Vec3::new(0.0, 0.7, 0.4), Quat::IDENTITY));
    defs.push(("head", 15, Vec3::new(0.0, 0.9, 0.55), Quat::IDENTITY));
    // Straight on, and round a bend.
    for turns in [0.0, 0.7] {
        gallops(&defs, [neck, head], turns);
    }
    // Down stairs at a gallop, and up them at a trot.
    let down = |at: Vec3| (-0.15 * (at.z / 0.3).floor().max(0.0), Vec3::Y);
    let up = |at: Vec3| (0.1 * (at.z / 0.3).floor().max(0.0), Vec3::Y);
    takes_stairs(&defs, down, 6.0);
    takes_stairs(&defs, up, 2.6);
    stands_on_a_slope(&defs);
    leans_as_its_slope_lies(&defs);
}

/// Runs a creature of `defs` in a bend over a slope: it knows how that lies
/// ahead of it and beside it.
fn leans_as_its_slope_lies(defs: &[support::NodeDef]) {
    const RISE: f32 = 0.2;
    let slope = |at: Vec3| (RISE * at.z, Vec3::new(0.0, 1.0, -RISE).normalize());
    let feet = [("hind.L", 5), ("hind.R", 8), ("hand.L", 11), ("hand.R", 14)];
    let (mut world, _, walker, _) = gaited_as(support::skeleton_from_model(defs, 1.0), feet, slope);
    let mut yaw = 0.0;
    for tick in 0..240 {
        let mut at = world.get::<Transform>(walker).unwrap();
        yaw += 0.7 / 60.0;
        at.quaternion = og_core::math::quat_from_axis_angle(Vec3::Y, yaw);
        at.position += at.quaternion * Vec3::Z * (6.0 / 60.0);
        at.position.y = slope(at.position).0;
        world.insert(walker, at).unwrap();
        world.step().unwrap();
        if tick < 60 {
            continue;
        }
        let lean = world.get::<Gait>(walker).unwrap().lean;
        let lies = |axis: Vec3| (at.quaternion * axis).z * RISE;
        let off = [lean.x - lies(Vec3::Z), lean.z - lies(Vec3::X)];
        assert!(
            off.iter().all(|o| o.abs() < 0.05),
            "tick {tick}: it leans {off:?} radians off its slope"
        );
    }
}

/// Sets a creature of `defs` down on a slope: it stands there and does not rise
/// off its feet.
fn stands_on_a_slope(defs: &[support::NodeDef]) {
    let slope = |at: Vec3| (0.2 * at.z, Vec3::new(0.0, 1.0, -0.2).normalize());
    let feet = [("hind.L", 5), ("hind.R", 8), ("hand.L", 11), ("hand.R", 14)];
    let (mut world, anim, walker, feet) =
        gaited_as(support::skeleton_from_model(defs, 1.0), feet, slope);
    let mut hips = [f32::MAX, f32::MIN];
    for tick in 0..60 {
        world.step().unwrap();
        for (k, (leg, _)) in feet.into_iter().enumerate() {
            let leg = world.get::<GaitLeg>(leg).unwrap();
            assert!(leg.planted, "tick {tick}: foot {k} left the ground");
        }
        let high = anim.output(walker).unwrap().nodes[1].w_axis.y;
        hips = [hips[0].min(high), hips[1].max(high)];
    }
    let moved = hips[1] - hips[0];
    assert!(moved < 0.001, "the hips moved {moved} m");
}

/// Runs a creature of `defs` over `stairs`: its feet stay out of them and on
/// them for their time, and its joints do not shake.
fn takes_stairs(defs: &[support::NodeDef], stairs: fn(Vec3) -> (f32, Vec3), speed: f32) {
    let feet = [("hind.L", 5), ("hind.R", 8), ("hand.L", 11), ("hand.R", 14)];
    let (mut world, anim, walker, feet) =
        gaited_as(support::skeleton_from_model(defs, 1.0), feet, stairs);
    let mut poses: Vec<Vec<Quat>> = Vec::new();
    let mut deepest = 0.0f32;
    let mut stood = [0; 4];
    for tick in 0..420 {
        let mut at = world.get::<Transform>(walker).unwrap();
        at.position.z += speed / 60.0;
        at.position.y = stairs(at.position).0;
        world.insert(walker, at).unwrap();
        world.step().unwrap();
        if tick < 60 {
            continue;
        }
        let nodes = anim.output(walker).unwrap().nodes;
        for (k, (leg, node)) in feet.into_iter().enumerate() {
            stood[k] += i32::from(world.get::<GaitLeg>(leg).unwrap().planted);
            let sole = at.position + nodes[node].transform_point3(Vec3::NEG_Y * 0.05);
            deepest = deepest.max(stairs(sole).0 - sole.y);
        }
        let turn = |n: usize| nodes[n].to_scale_rotation_translation().1;
        let parent = |n: usize| defs[n].1 as usize;
        poses.push(
            (3..15)
                .map(|n| turn(parent(n)).conjugate() * turn(n))
                .collect(),
        );
    }
    // A joint shakes when it turns one way, back and on again in three ticks.
    let shakes = |joint: usize| {
        let bent = |i: usize| {
            let by = poses[i][joint].conjugate() * poses[i + 1][joint];
            2.0 * og_core::math::atan2(by.x * by.w.signum(), by.w.abs()).to_degrees()
        };
        (0..poses.len() - 3)
            .map(|i| [bent(i), bent(i + 1), bent(i + 2)])
            .filter(|b| b.iter().all(|x| x.abs() > 8.0) && b[0] * b[1] < 0.0 && b[1] * b[2] < 0.0)
            .count()
    };
    let shaken: usize = (0..12).map(shakes).sum();
    assert!(deepest < 0.01, "a foot is {deepest} m in a stair");
    assert!(shaken < 4, "joints shook {shaken} times");
    let (share, stand) = (
        stood.map(|n| n as f32 / 360.0),
        world.get::<Gait>(walker).unwrap().stand,
    );
    assert!(
        share.iter().all(|&s| s > 0.8 * stand),
        "at {speed} m/s feet stood {share:?} of {stand}"
    );
}

/// Gallops a creature of `defs`, turning `turns` radians a second.
fn gallops(defs: &[support::NodeDef], [neck, head]: [usize; 2], turns: f32) {
    let feet = [("hind.L", 5), ("hind.R", 8), ("hand.L", 11), ("hand.R", 14)];
    let (mut world, anim, walker, feet) =
        gaited_as(support::skeleton_from_model(defs, 1.0), feet, |_| {
            (0.0, Vec3::Y)
        });
    let head_bone = Gait {
        head: og_core::Str64::new("head").unwrap(),
        neck: 1,
        ..Default::default()
    };
    world.insert(walker, head_bone).unwrap();
    let mut landed: [Option<Vec3>; 4] = [None; 4];
    let (mut stood, mut steps) = ([0; 4], [0; 4]);
    let (mut cycles, mut last) = (0, 0.0);
    let mut gait = Gait::default();
    // How often a foot in the air began its step over again.
    let (mut swung, mut anew) = ([0.0; 4], 0);
    // The lowest and highest that the neck and head look.
    let mut looks = [(f32::MAX, f32::MIN); 2];
    let mut yaw = 0.0;
    for tick in 0..360 {
        let mut at = world.get::<Transform>(walker).unwrap();
        yaw += turns / 60.0;
        at.quaternion = og_core::math::quat_from_axis_angle(Vec3::Y, yaw);
        at.position += at.quaternion * Vec3::Z * (6.0 / 60.0);
        world.insert(walker, at).unwrap();
        world.step().unwrap();
        gait = world.get::<Gait>(walker).unwrap();
        if tick < 120 {
            continue;
        }
        cycles += i32::from(gait.phase < last);
        last = gait.phase;
        let nodes = anim.output(walker).unwrap().nodes;
        for (look, node) in looks.iter_mut().zip([neck, head]) {
            let up = nodes[node].transform_vector3(Vec3::Z).y;
            *look = (look.0.min(up), look.1.max(up));
        }
        for (k, (leg, node)) in feet.into_iter().enumerate() {
            let sole = nodes[node].transform_point3(Vec3::NEG_Y * 0.05);
            let sole = at.position + at.quaternion * sole;
            assert!(sole.y > -0.01, "tick {tick}: foot {k} is at {}", sole.y);
            let leg = world.get::<GaitLeg>(leg).unwrap();
            anew += i32::from(!leg.planted && leg.swing < swung[k]);
            swung[k] = leg.swing;
            if !leg.planted {
                landed[k] = None;
                continue;
            }
            stood[k] += 1;
            let first = *landed[k].get_or_insert_with(|| {
                steps[k] += 1;
                sole
            });
            let slid = sole.distance(first);
            assert!(slid < 0.01, "tick {tick}: foot {k} slid {slid} m");
        }
    }
    assert_eq!(gait.pattern, 2.0);
    let [neck, head] = looks.map(|(low, high)| high - low);
    assert!(
        neck > 1.5 * head,
        "the neck nods through {neck}, the head {head}"
    );
    assert!(
        10 * anew < steps.iter().sum(),
        "turning {turns}, {anew} of {steps:?} steps began anew"
    );
    let share = stood.map(|n| n as f32 / 240.0);
    assert!(
        steps.iter().all(|n: &i32| (n - cycles).abs() <= 1)
            && share.iter().all(|&s| s > 0.7 * gait.stand),
        "in {cycles} cycles feet landed {steps:?} times, and stood {share:?} of {}",
        gait.stand
    );
}

#[test]
fn a_gait_lifted_off_the_ground_where_it_stands_lands_again() {
    // Legs far longer than it stands high, as an insect's.
    let mut defs: Vec<support::NodeDef> = vec![
        ("Rig", NONE, Vec3::ZERO, Quat::IDENTITY),
        ("body", 0, Vec3::new(0.0, 0.3, 0.0), Quat::IDENTITY),
    ];
    for (side, [top, middle, foot]) in [
        (1.0, ["thigh.L", "shin.L", "foot.L"]),
        (-1.0, ["thigh.R", "shin.R", "foot.R"]),
    ] {
        let at = defs.len() as u32;
        defs.push((top, 1, Vec3::new(0.1 * side, 0.3, 0.0), Quat::IDENTITY));
        defs.push((middle, at, Vec3::new(0.4 * side, 0.5, 0.0), Quat::IDENTITY));
        defs.push((
            foot,
            at + 1,
            Vec3::new(0.7 * side, 0.02, 0.0),
            Quat::IDENTITY,
        ));
    }
    let skeleton = support::skeleton_from_model(&defs, 1.0);
    let feet = [("foot.L", 4), ("foot.R", 7)];
    let (mut world, anim, walker, feet) = gaited_as(skeleton, feet, |_| (0.0, Vec3::Y));
    // Stands, rises straight up past its legs' reach, hovers and comes down.
    for tick in 0..240 {
        let up = (tick - 30).min(180 - tick).clamp(0, 60) as f32 / 40.0;
        let mut at = world.get::<Transform>(walker).unwrap();
        at.position = Vec3::Y * up;
        world.insert(walker, at).unwrap();
        world.step().unwrap();
        let nodes = anim.output(walker).unwrap().nodes;
        assert!(
            nodes.iter().all(|n| n.is_finite()),
            "tick {tick}: a bone is nowhere"
        );
        for (k, (leg, _)) in feet.into_iter().enumerate() {
            let leg = world.get::<GaitLeg>(leg).unwrap();
            assert!(leg.at.is_finite(), "tick {tick}: foot {k} is nowhere");
            if tick == 239 {
                assert!(leg.planted && leg.at.y.abs() < 0.005, "foot {k}: {leg:?}");
            }
        }
    }
}

#[test]
fn a_gait_restored_in_mid_step_goes_on_the_same() {
    let ground = |at: Vec3| (0.1 * og_core::math::sin(at.z / 0.4), Vec3::Y);
    let walk = |world: &mut World, walker: Entity, tick: u64| {
        let z = 1.5 * tick as f32 / 60.0;
        let mut at = world.get::<Transform>(walker).unwrap();
        at.position = Vec3::new(0.0, ground(Vec3::Z * z).0, z);
        world.insert(walker, at).unwrap();
        world.step().unwrap();
    };
    let (mut world, _, walker, feet) = gaited(ground);
    let mut tick = 0;
    let lifted = |world: &World| {
        let mut legs = feet.iter().map(|f| world.get::<GaitLeg>(f.0).unwrap());
        legs.any(|l| !l.planted && l.swing > 0.3 && l.swing < 0.6)
    };
    while tick < 60 || !lifted(&world) {
        walk(&mut world, walker, tick);
        tick += 1;
    }
    let (mut again, ..) = gaited(ground);
    again.restore(&world.snapshot()).unwrap();
    for tick in tick..tick + 60 {
        walk(&mut world, walker, tick);
        walk(&mut again, walker, tick);
        assert_eq!(world.world_hash(), again.world_hash(), "tick {tick}");
    }
}

#[test]
fn a_gait_steps_the_same_as_the_worlds_zero_moves() {
    const SHIFT: Vec3 = Vec3::new(-64.0, 32.0, 128.0);
    // Level ground, which lies elsewhere while the zero is moved.
    let ground = |at: Vec3| {
        let moved = at.x < 0.5 * SHIFT.x;
        (if moved { SHIFT.y } else { 0.0 }, Vec3::Y)
    };
    let (mut still, still_anim, walker, feet) = gaited(ground);
    let (mut moved, moved_anim, ..) = gaited(ground);
    // Legs that only hinge: a straight one free to sway folds to either side
    // by a rounding.
    for world in [&mut still, &mut moved] {
        for (joint, twist_min, twist_max) in
            [(3, -1.5, 1.5), (4, 0.0, 2.6), (6, -1.5, 1.5), (7, 0.0, 2.6)]
        {
            let limit = JointLimit {
                skeleton: walker.to_bits(),
                joint,
                axis: Vec3::X,
                swing: 0.0,
                twist_min,
                twist_max,
            };
            world.spawn((limit,)).unwrap();
        }
    }
    let mut fields = Vec::new();
    for schema in moved.schemas() {
        let id = moved.id_by_name(&schema.name).unwrap();
        for (field, f) in schema.fields.iter().enumerate() {
            if let Some(space) = f.space() {
                fields.push(og_ecs::ShiftField {
                    schema: id,
                    field,
                    space,
                });
            }
        }
    }
    // How often a foot coming down began its step over again, as the walker
    // turned back.
    let (mut swung, mut anew) = ([0.0; 2], 0);
    let mut z = 0.0;
    for tick in 0..600 {
        // The zero moves there on one tick and back on the next.
        let there = tick % 2 == 1;
        let off = if there { SHIFT } else { Vec3::ZERO };
        if tick > 0 {
            let by = if there { SHIFT } else { -SHIFT };
            moved.shift(&fields, by.as_dvec3(), None).unwrap();
        }
        z += if tick / 47 % 2 == 0 { 1.5 } else { -1.5 } / 60.0;
        for (world, position) in [(&mut still, Vec3::Z * z), (&mut moved, Vec3::Z * z + off)] {
            let mut at = world.get::<Transform>(walker).unwrap();
            at.position = position;
            world.insert(walker, at).unwrap();
            world.step().unwrap();
        }
        let [a, b] = [&still_anim, &moved_anim].map(|anim| anim.output(walker).unwrap().nodes);
        for (k, (a, b)) in a.iter().zip(b.iter()).enumerate() {
            assert!(
                a.abs_diff_eq(*b, 0.05),
                "tick {tick}: node {k}: {b}, not {a}"
            );
        }
        for (k, (leg, _)) in feet.into_iter().enumerate() {
            let [a, b] = [&still, &moved].map(|w| w.get::<GaitLeg>(leg).unwrap());
            assert_eq!(a.planted, b.planted, "tick {tick}: foot {k}");
            let apart = (b.at - off).distance(a.at);
            assert!(apart < 0.01, "tick {tick}: foot {k} is {apart} m off");
            anew += i32::from(!a.planted && swung[k] > 0.5 && a.swing < swung[k]);
            swung[k] = if a.planted { 0.0 } else { a.swing };
        }
    }
    assert!(anew > 3, "only {anew} steps began anew");
}

#[test]
fn a_gait_gives_its_legs_up_by_its_weight_and_lands_afresh() {
    let (mut world, anim, walker, feet) = gaited(|_| (0.0, Vec3::Y));
    let goes = |world: &mut World, weight: f32, position: Vec3| {
        let gait = world.get::<Gait>(walker).unwrap();
        world.insert(walker, Gait { weight, ..gait }).unwrap();
        let mut at = world.get::<Transform>(walker).unwrap();
        at.position = position;
        world.insert(walker, at).unwrap();
        world.step().unwrap();
        anim.output(walker).unwrap().nodes.to_vec()
    };
    // Off the ground with none of it, its pose is the one it was given.
    let rest = {
        let (mut world, anim, walker, _) = gaited(|_| (0.0, Vec3::Y));
        world.remove::<Gait>(walker).unwrap();
        world.step().unwrap();
        anim.output(walker).unwrap().nodes.to_vec()
    };
    for tick in 0..40 {
        goes(&mut world, 1.0, Vec3::Z * 0.02 * tick as f32);
    }
    let mut flown = Vec::new();
    for tick in 0..30 {
        flown = goes(
            &mut world,
            0.0,
            Vec3::new(0.0, 1.0, 0.8 + 0.1 * tick as f32),
        );
    }
    for (a, b) in flown.iter().zip(&rest) {
        assert!(a.abs_diff_eq(*b, 1e-5));
    }
    for (leg, _) in feet {
        assert!(!world.get::<GaitLeg>(leg).unwrap().planted);
    }
    // It comes down where it is, not where it took off.
    for tick in 1..=6 {
        flown = goes(&mut world, tick as f32 / 6.0, Vec3::Z * 3.7);
    }
    for (leg, node) in feet {
        let sole = flown[node].transform_point3(Vec3::NEG_Y * 0.1);
        assert!(world.get::<GaitLeg>(leg).unwrap().planted);
        assert!(
            sole.y.abs() < 0.005,
            "it stands {} m off the ground",
            sole.y
        );
    }
}

#[test]
fn a_joint_limit_holds_as_it_was_last_written_and_no_longer_than_it_lives() {
    let (mut world, anim, walker, _) = gaited(|_| (0.0, Vec3::Y));
    let knee = |most: f32| JointLimit {
        skeleton: walker.to_bits(),
        joint: support::J_SHIN_L,
        axis: Vec3::X,
        swing: 0.0,
        twist_min: 0.0,
        twist_max: most,
    };
    // The most the left knee bends in a second, half a second on.
    let mut z = 0.0;
    let mut bends = |world: &mut World| {
        let mut most = 0.0f32;
        for tick in 0..90 {
            z += 1.2 / 60.0;
            let mut at = world.get::<Transform>(walker).unwrap();
            at.position = Vec3::Z * z;
            world.insert(walker, at).unwrap();
            world.step().unwrap();
            let nodes = anim.output(walker).unwrap().nodes;
            let along = |n: usize| nodes[n].transform_vector3(Vec3::Y).normalize();
            if tick >= 30 {
                most = most.max(og_core::math::acos(along(4).dot(along(5)).min(1.0)));
            }
        }
        most
    };
    let limit = world.spawn((knee(0.05),)).unwrap();
    let stiff = bends(&mut world);
    assert!(stiff < 0.06, "held to 0.05, bent {stiff}");
    world.insert(limit, knee(2.0)).unwrap();
    let wide = bends(&mut world);
    assert!(wide > 0.3, "let go to 2.0, bent {wide}");
    world.insert(limit, knee(0.05)).unwrap();
    let stiff = bends(&mut world);
    assert!(stiff < 0.06, "held to 0.05 again, bent {stiff}");
    world.despawn(limit).unwrap();
    let free = bends(&mut world);
    assert!(free > 0.3, "without its limit, bent {free}");
}

#[test]
fn gait_blends_the_same_swing_across_different_clip_origins() {
    let mut world = World::new(&Default::default()).unwrap();
    let anim = install(&mut world).unwrap();
    support::register(&anim);
    for (handle, name, offset) in [(support::WALK, "walk", 0.25), (support::RUN, "run", 0.)] {
        let clip = support::clip(
            name,
            1.,
            &[],
            vec![(
                6,
                "foot.L",
                ChannelPath::Translation,
                3,
                Box::new(move |t| {
                    vec![
                        0.,
                        -0.35 + 0.1 * og_core::math::cos(std::f32::consts::TAU * (t - offset)),
                        0.,
                    ]
                }),
            )],
        );
        anim.add_clip(handle, clip).unwrap();
    }
    let mut graph = support::graph_definition()
        .build(&support::resolve)
        .unwrap();
    graph.layers.truncate(1);
    graph.layers[0].entry = 1;
    graph.layers[0].states[1].gait = true;
    anim.add_graph(21, graph).unwrap();
    let mut player = AnimationGraph::new(21);
    player.set_param(0, 2.75);
    let entity = world
        .spawn((
            Transform::default(),
            Skeleton {
                asset: support::SKELETON,
                ..Default::default()
            },
            player,
        ))
        .unwrap();
    world.step().unwrap();
    // A graph without a character controller still owns both soles. A
    // zero-weight lock releases just its foot, by index or by name.
    let count = || {
        anim.output(entity)
            .unwrap()
            .sole_points(og_core::glam::Mat4::IDENTITY)
            .count()
    };
    assert_eq!(count(), 2);
    for (foot, bone, remaining) in [(support::J_FOOT_R, "", 1), (support::J_FOOT_R, "foot.L", 0)] {
        world
            .spawn((FootLock {
                skeleton: entity.to_bits(),
                foot,
                bone: og_core::Str64::new(bone).unwrap(),
                weight: 0.,
                ..Default::default()
            },))
            .unwrap();
        world.step().unwrap();
        assert_eq!(count(), remaining);
    }
    // With both feet free, measure two full cycles of the blend before IK.
    for tick in 4..=123 {
        world.step().unwrap();
        let y = anim.output(entity).unwrap().nodes[6].w_axis.y;
        let expected = 0.2 + 0.1 * og_core::math::cos(std::f32::consts::TAU * tick as f32 / 60.);
        assert!(
            (y - expected).abs() < 0.001,
            "tick {tick}: {y} vs {expected}"
        );
    }
}

#[test]
fn reversing_a_crossfade_keeps_the_current_weights_and_phases() {
    let mut world = World::new(&Default::default()).unwrap();
    let anim = install(&mut world).unwrap();
    support::register(&anim);
    let mut graph = support::graph_definition()
        .build(&support::resolve)
        .unwrap();
    graph.layers[0].transitions[0].interrupt = Interrupt::Any;
    graph.layers[0].transitions[1].conditions.clear();
    graph.layers[0].transitions[1].exit = Some(0.045);
    anim.add_graph(21, graph).unwrap();
    let mut player = AnimationGraph::new(21);
    player.set_param(0, 1.5);
    let e = world
        .spawn((
            Transform::default(),
            Skeleton {
                asset: support::SKELETON,
                ..Default::default()
            },
            player,
        ))
        .unwrap();
    for _ in 0..3 {
        world.step().unwrap();
    }
    assert_eq!(world.get::<AnimationGraph>(e).unwrap().state, 1);
    world.step().unwrap();
    assert_eq!(world.get::<AnimationGraph>(e).unwrap().state, 0);
    // Both clips are four ticks in. Walk peaked at 3/15, then lost
    // one tick of the 18-tick return fade.
    let t = core::f32::consts::PI * 4. / 60.;
    let idle = 1. - 0.01 * og_core::math::sin(t);
    let walk = 1. + 0.03 * og_core::math::cos(4. * t);
    let expected = idle + (walk - idle) * (3. / 15. - 1. / 18.);
    let y = anim.output(e).unwrap().nodes[1].w_axis.y;
    assert!((y - expected).abs() < 1e-5, "expected {expected}, got {y}");
}

/// What swings from a pose is told where it jumps: at a seek and a change of clip
/// or state without a fade, on the tick the pose is evaluated. Not where it
/// plays on, loops, fades, or is played by a time written every tick.
#[test]
fn a_pose_that_does_not_follow_from_the_last_is_a_cut() {
    let mut world = World::new(&Default::default()).unwrap();
    let anim = install(&mut world).unwrap();
    support::register(&anim);
    let mut graph = support::graph_definition()
        .build(&support::resolve)
        .unwrap();
    graph.layers.truncate(1);
    // Into the gait with a fade and out of it at once.
    graph.layers[0].transitions[1].fade = 0.0;
    anim.add_graph(21, graph).unwrap();
    let mut spawn = |update_every| {
        world
            .spawn((
                Transform::default(),
                Skeleton {
                    asset: support::SKELETON,
                    update_every,
                    ..Default::default()
                },
            ))
            .unwrap()
    };
    let (played, slow, driven, graphed) = (spawn(1), spawn(4), spawn(1), spawn(1));
    let player = AnimationPlayer {
        clip: support::WALK,
        fade: 0.0,
        ..Default::default()
    };
    for e in [played, slow, driven] {
        world.insert(e, player).unwrap();
    }
    world.insert(graphed, AnimationGraph::new(21)).unwrap();
    let mut cuts = [played, slow, driven, graphed].map(|e| (e, vec![]));
    for tick in 0..240 {
        for e in [played, slow] {
            let mut p = world.get::<AnimationPlayer>(e).unwrap();
            match tick {
                101 => p.time = 0.4,
                150 => (p.clip, p.fade) = (support::RUN, 0.2),
                201 => (p.clip, p.fade) = (support::IDLE, 0.0),
                _ => continue,
            }
            world.insert(e, p).unwrap();
        }
        if tick >= 50 {
            let mut p = world.get::<AnimationPlayer>(driven).unwrap();
            p.time = tick as f32 / 90.0 % 0.9;
            world.insert(driven, p).unwrap();
        }
        let mut g = world.get::<AnimationGraph>(graphed).unwrap();
        g.set_param(0, if (60..160).contains(&tick) { 1.5 } else { 0.0 });
        world.insert(graphed, g).unwrap();
        world.step().unwrap();
        for (e, cuts) in &mut cuts {
            if anim.cut(*e) {
                cuts.push(tick);
            }
        }
    }
    let [(_, played), (_, slow), (_, driven), (_, graphed)] = cuts;
    assert_eq!(played, [0, 101, 201]);
    // On the ticks its pose is evaluated, within its period.
    assert_eq!(slow.len(), 3, "{slow:?}");
    assert!(slow[0] == 0 && (101..105).contains(&slow[1]) && (201..205).contains(&slow[2]));
    assert_eq!(driven, [0, 50]);
    // The graph's first tick, then its way out of the gait.
    assert_eq!(graphed, [0, 160]);
}

#[test]
fn repeated_interrupts_keep_markers_and_root_travel_at_reduced_pose_rates() {
    let mut world = World::new(&Default::default()).unwrap();
    let anim = install(&mut world).unwrap();
    support::register(&anim);
    let mut graph = support::graph_definition()
        .build(&support::resolve)
        .unwrap();
    for transition in &mut graph.layers[0].transitions {
        transition.interrupt = Interrupt::Any;
    }
    anim.add_graph(21, graph).unwrap();
    let actors = [1, 5].map(|update_every| {
        world
            .spawn((
                Transform::default(),
                Skeleton {
                    asset: support::SKELETON,
                    update_every,
                    root_motion: ROOT_MOTION_PLANAR,
                    ..Default::default()
                },
                AnimationGraph::new(21),
            ))
            .unwrap()
    });
    let mut count = 0;
    for tick in 0..180 {
        for actor in actors {
            let mut graph = world.get::<AnimationGraph>(actor).unwrap();
            graph.set_param(
                0,
                if (18..24).contains(&(tick % 30)) {
                    0.
                } else {
                    1.5
                },
            );
            world.insert(actor, graph).unwrap();
        }
        world.step().unwrap();
        let mut markers = [BTreeSet::new(), BTreeSet::new()];
        for event in world.pending_events::<AnimationEvent>().unwrap() {
            let index = usize::from(event.entity == actors[1].to_bits());
            assert!(markers[index].insert((
                event.clip,
                event.name.as_str().to_owned(),
                event.time.to_bits()
            )));
            count += 1;
        }
        assert_eq!(markers[0], markers[1]);
        assert_eq!(
            world.get::<Transform>(actors[0]).unwrap(),
            world.get::<Transform>(actors[1]).unwrap()
        );
    }
    assert!(count > 0);
    assert!(world.get::<Transform>(actors[0]).unwrap().position.length() > 0.5);
}

struct Run {
    hashes: Vec<(u64, u64)>,
    snapshot_1800: Vec<u8>,
    states_seen: BTreeSet<u32>,
    footsteps: usize,
    /// Look-at evaluations held at their angles, and free.
    looks_clamped: usize,
    looks_free: usize,
    /// Foot-lock evaluations holding a foot.
    feet_locked: usize,
    /// The largest spring lag seen.
    spring_lag: f32,
}

fn skeletons(world: &World) -> Vec<Entity> {
    let mut out = Vec::new();
    for e in world.entities() {
        if world.has::<Skeleton>(e).unwrap_or(false) {
            out.push(e);
        }
    }
    out
}

fn run(world: &mut World, from: u64, to: u64, half_tick: u64) -> Run {
    let mut r = Run {
        hashes: Vec::new(),
        snapshot_1800: Vec::new(),
        states_seen: BTreeSet::new(),
        footsteps: 0,
        looks_clamped: 0,
        looks_free: 0,
        feet_locked: 0,
        spring_lag: 0.0,
    };
    let feet: Vec<Entity> = world
        .entities()
        .into_iter()
        .filter(|&e| world.has::<FootLock>(e).unwrap_or(false))
        .collect();
    let looks: Vec<Entity> = world
        .entities()
        .into_iter()
        .filter(|&e| world.has::<LookAt>(e).unwrap_or(false))
        .collect();
    let springs: Vec<Entity> = world
        .entities()
        .into_iter()
        .filter(|&e| world.has::<SpringBone>(e).unwrap_or(false))
        .collect();
    let sk = skeletons(world);
    for tick in from..to {
        world.step().unwrap();
        r.footsteps += world
            .pending_events::<AnimationEvent>()
            .unwrap()
            .iter()
            .filter(|e| e.name.as_str().starts_with("foot"))
            .count();
        for &e in &sk {
            if let Ok(g) = world.get::<AnimationGraph>(e) {
                r.states_seen.insert(g.state);
            }
        }
        for &f in &feet {
            r.feet_locked += world.get::<FootLock>(f).unwrap().locked as usize;
        }
        for &s in &springs {
            r.spring_lag = r.spring_lag.max(world.get::<SpringBone>(s).unwrap().lag);
        }
        for &l in &looks {
            if world.get::<LookAt>(l).unwrap().clamped {
                r.looks_clamped += 1;
            } else {
                r.looks_free += 1;
            }
        }
        if (tick + 1) % 600 == 0 {
            r.hashes.push((tick + 1, world.world_hash()));
        }
        if tick + 1 == half_tick {
            r.snapshot_1800 = world.snapshot();
        }
    }
    r
}

#[test]
fn a_3600_tick_walk_gives_the_same_hash_twice_and_after_a_restore_at_1800() {
    let full = matches!(std::env::var("OG_GATE_ALL").as_deref(), Ok("1"));
    let ticks: u64 = if full { 3600 } else { 1200 };
    let half_tick = ticks / 2;
    let (mut a, anim_a) = build(7);
    let start: Vec<Transform> = skeletons(&a)
        .iter()
        .map(|&e| a.get::<Transform>(e).unwrap())
        .collect();
    // The second run goes on its own thread (a world is Send); it is the
    // same simulation either way, in about half the wall time.
    let second = std::thread::spawn(move || {
        let (mut b, _) = build(7);
        run(&mut b, 0, ticks, half_tick).hashes
    });
    let ra = run(&mut a, 0, ticks, half_tick);
    let rb_hashes = second.join().unwrap();
    assert_eq!(ra.hashes, rb_hashes, "two runs from one seed diverge");

    // Restore the half-way snapshot into a fresh world and continue.
    let (mut c, anim_c) = build(7);
    c.restore(&ra.snapshot_1800).unwrap();
    assert_eq!(
        c.world_hash(),
        ra.hashes.iter().find(|h| h.0 == half_tick).unwrap().1,
        "the restored world is not the world at tick {half_tick}"
    );
    let rc = run(&mut c, half_tick, ticks, half_tick);
    assert_eq!(
        rc.hashes,
        ra.hashes
            .iter()
            .copied()
            .filter(|h| h.0 > half_tick)
            .collect::<Vec<_>>(),
        "the restored world continues differently"
    );
    let (sa, sc) = (skeletons(&a), skeletons(&c));
    assert_eq!(sa, sc);
    for (&ea, &ec) in sa.iter().zip(&sc) {
        let (oa, oc) = (anim_a.output(ea).unwrap(), anim_c.output(ec).unwrap());
        assert_eq!(oa, oc, "palettes differ after the restore");
        assert_eq!(oa.palette.len(), 12);
    }

    // The walk did something.
    assert_eq!(ra.states_seen, BTreeSet::from([0, 1]), "idle and move");
    let min_footsteps = if full { 200 } else { 60 };
    assert!(
        ra.footsteps > min_footsteps,
        "footstep markers: {} in {ticks} ticks",
        ra.footsteps
    );
    let mut travelled = Vec::new();
    for (i, &e) in sa.iter().enumerate() {
        let t = a.get::<Transform>(e).unwrap();
        travelled.push((t.position - start[i].position).length());
    }
    let min_travel = if full { 3.0 } else { 0.8 };
    assert!(
        travelled.iter().all(|&d| d > min_travel),
        "root motion moved every walker: {travelled:?}"
    );
    let mut reached = 0;
    let mut chains = 0;
    for e in a.entities() {
        if let Ok(c) = a.get::<IkChain>(e) {
            chains += 1;
            reached += c.reached as usize;
        }
    }
    assert_eq!(chains, 3 * WALKERS as usize);
    assert!(
        reached >= 2 * WALKERS as usize,
        "{reached} of {chains} chains reached their targets"
    );
    let min_looks = if full { 10_000 } else { 2_000 };
    assert!(
        ra.looks_clamped > min_looks && ra.looks_free > min_looks,
        "heads held at their angles {} times, free {} times",
        ra.looks_clamped,
        ra.looks_free
    );
    let min_feet_locked = if full { 1000 } else { 250 };
    assert!(
        ra.feet_locked > min_feet_locked,
        "feet held {} times",
        ra.feet_locked
    );
    assert!(
        ra.spring_lag > 0.02,
        "springs lag {} m at most",
        ra.spring_lag
    );

    // Evidence: the hashes and what the walk did.
    let dir = std::env::var_os("OG_EVIDENCE_DIR")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|| std::path::PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("evidence"));
    std::fs::create_dir_all(&dir).unwrap();
    let hashes: Vec<String> = ra
        .hashes
        .iter()
        .map(|(t, h)| format!("{{\"tick\":{t},\"world_hash\":\"{h:016x}\"}}"))
        .collect();
    let restored: Vec<String> = rc
        .hashes
        .iter()
        .map(|(t, h)| format!("{{\"tick\":{t},\"world_hash\":\"{h:016x}\"}}"))
        .collect();
    let report = format!(
        "{{\n  \"walkers\": {WALKERS},\n  \"ik_chains\": {chains},\n  \"ticks\": {ticks},\n  \"profile\": \"{}\",\n  \"run_a\": [{}],\n  \"run_b_equal\": true,\n  \"restored_at_{half_tick}\": [{}],\n  \"graph_states_seen\": {:?},\n  \"footstep_events\": {},\n  \"chains_reached_at_{ticks}\": {reached},\n  \"min_root_motion_travel_m\": {:.3}\n}}\n",
        if cfg!(debug_assertions) {
            "debug"
        } else {
            "release"
        },
        hashes.join(", "),
        restored.join(", "),
        ra.states_seen,
        ra.footsteps,
        travelled.iter().cloned().fold(f32::MAX, f32::min),
    );
    std::fs::write(dir.join("anim-walk-determinism.json"), report).unwrap();
}
