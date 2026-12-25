//! `og.Fan`'s contract: a row between two bones shares their turn evenly, in
//! model space whatever its own parents do, and spreads as far as it is asked.

use crate::support;

use og_anim::*;
use og_core::Str64;
use og_core::glam::{Quat, Vec3};
use og_core::math::quat_from_axis_angle;
use og_ecs::World;

const ROW: usize = 5;

/// An arm of two bones along +x, and a row of quills pointing back: the
/// first two on the inner one, the others on the outer.
fn wing() -> SkeletonAsset {
    let node = |name: &str, parent, at| SkeletonNode {
        name: name.into(),
        parent,
        rest: Trs::new(at, Quat::IDENTITY, Vec3::ONE),
        mesh: NONE,
    };
    let mut nodes = vec![
        node("root", NONE, Vec3::ZERO),
        node("arm", 0, Vec3::ZERO),
        node("hand", 1, Vec3::X),
    ];
    for k in 0..ROW {
        let on = if k < 2 { 1 } else { 2 };
        nodes.push(node(&format!("quill{k}"), on, Vec3::X * 0.2));
    }
    let mut s = SkeletonAsset {
        nodes,
        ..Default::default()
    };
    let model = s.model_matrices(&s.rest_pose());
    let joints: Vec<u32> = (0..model.len() as u32).collect();
    s.skins.push(Skin {
        name: "wing".into(),
        inverse_bind: model.iter().map(|m| m.inverse()).collect(),
        joints,
    });
    s
}

/// Which way each quill points once the arm is turned by `arm` and the hand,
/// on it, by `hand`.
fn quills(arm: Quat, hand: Quat, fan: Fan) -> Vec<Vec3> {
    let mut world = World::new(&Default::default()).unwrap();
    let anim = install(&mut world).unwrap();
    anim.add_skeleton(support::SKELETON, wing()).unwrap();
    let on = Skeleton {
        asset: support::SKELETON,
        ..Default::default()
    };
    let body = world.spawn((Transform::default(), on)).unwrap();
    let name = |n: &str| Str64::new(n).unwrap();
    for (bone, turn) in [("arm", arm), ("hand", hand)] {
        let (axis, bend) = turn.to_axis_angle();
        let held = Stroke {
            skeleton: body.to_bits(),
            bone: name(bone),
            axis,
            bend,
            swing: 0.0,
            ..Default::default()
        };
        world.spawn((held,)).unwrap();
    }
    let row = Fan {
        skeleton: body.to_bits(),
        bone: name("quill0"),
        bones: ROW as u32,
        from: name("arm"),
        to: name("hand"),
        ..fan
    };
    world.spawn((row,)).unwrap();
    world.step().unwrap();
    let nodes = anim.output(body).unwrap().nodes;
    (nodes[3..].iter())
        .map(|m| m.transform_vector3(Vec3::NEG_Z))
        .collect()
}

#[test]
fn a_fans_row_shares_the_turn_between_its_two_bones() {
    // The arm is raised; the hand, folded on it, turns the quills on it too.
    let raised = quat_from_axis_angle(Vec3::Z, 0.5);
    let folded = quat_from_axis_angle(Vec3::Y, 1.2);
    let got = quills(raised, folded, Fan::default());
    for (k, way) in got.iter().enumerate() {
        let share = quat_from_axis_angle(Vec3::Y, 1.2 * k as f32 / 4.0);
        let want = raised * share * Vec3::NEG_Z;
        assert!(way.abs_diff_eq(want, 1e-4), "quill {k}: {way} not {want}");
    }
}

#[test]
fn a_fan_spreads_about_its_middle_and_gives_way_by_its_weight() {
    let open = Fan {
        spread: 0.8,
        ..Default::default()
    };
    let half = Fan {
        weight: 0.5,
        ..open
    };
    for (fan, share) in [(open, 1.0), (half, 0.5)] {
        let got = quills(Quat::IDENTITY, Quat::IDENTITY, fan);
        for (k, way) in got.iter().enumerate() {
            let turn = share * 0.8 * (k as f32 / 4.0 - 0.5);
            let want = quat_from_axis_angle(Vec3::Y, turn) * Vec3::NEG_Z;
            assert!(way.abs_diff_eq(want, 1e-4), "quill {k}: {way} not {want}");
        }
    }
}
