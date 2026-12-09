//! The feet og.motion plants (`motion::soma::Planter`), on one leg: hips,
//! thigh, shin and ankle, the knee bent forward over flat ground.

use glam::{Quat, Vec3};
use og_anim::motion::soma::{Leg, Planter};
use og_anim::{NONE, SkeletonAsset, SkeletonNode, Trs};
use og_core::math::{cos, quat_from_axis_angle};

const DT: f32 = 1.0 / 60.0;
/// The ankle's height over the ground at rest.
const REST: f32 = 0.1;
const BEND: f32 = 0.3;

fn leg() -> SkeletonAsset {
    let node = |name: &str, parent: u32, at: [f32; 3]| SkeletonNode {
        name: name.into(),
        parent,
        rest: Trs::new(Vec3::from_array(at), Quat::IDENTITY, Vec3::ONE),
        mesh: NONE,
    };
    SkeletonAsset {
        nodes: vec![
            node("hips", NONE, [0.0, 0.0, 0.0]),
            node("thigh", 0, [0.1, 0.0, 0.0]),
            node("shin", 1, [0.0, -0.4, 0.0]),
            node("ankle", 2, [0.0, -0.4, 0.0]),
        ],
        ..Default::default()
    }
}

/// The pose with the hips at `x`: the ankle under the hip, on the ground.
fn pose(skeleton: &SkeletonAsset, x: f32) -> Vec<Trs> {
    let mut p: Vec<Trs> = skeleton.nodes.iter().map(|n| n.rest).collect();
    p[0].translation = Vec3::new(x, 0.8 * cos(BEND) + REST, 0.0);
    p[1].rotation = quat_from_axis_angle(Vec3::X, -BEND);
    p[2].rotation = quat_from_axis_angle(Vec3::X, 2.0 * BEND);
    p
}

#[test]
fn a_foot_touching_down_is_planted_where_it_was_drawn() {
    let skeleton = leg();
    let mut planter = Planter::new(vec![Leg {
        chain: [1, 2, 3],
        contact: 0,
        rest: REST,
    }]);
    // A swing slower than one is lifted at, on the ground, then the heel's
    // contact as the pose carries the foot on 8 mm in a frame.
    let mut drawn = Vec::new();
    for (x, heel) in [(0.0, 0.0), (0.002, 0.0), (0.010, 1.0), (0.016, 1.0)] {
        let mut p = pose(&skeleton, x);
        planter.step(
            &skeleton,
            &mut p,
            &Trs::IDENTITY,
            &[heel, 0.0, 0.0, 0.0],
            Some(0.0),
            DT,
        );
        drawn.push(skeleton.model_space(&p)[3].translation);
    }
    let stood = drawn[1];
    assert!(
        (stood.y - REST).abs() < 1e-3,
        "the slow swing is drawn on the ground: {drawn:?}"
    );
    for at in &drawn[2..] {
        let across = Vec3::new(at.x - stood.x, 0.0, at.z - stood.z).length();
        assert!(
            across < 1e-3,
            "the foot touching down stays where it stood: {drawn:?}"
        );
    }
}
