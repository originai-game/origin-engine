//! A cut in an agent's presentation: a Transform teleported mid-walk.

use super::*;
use og_anim::SkeletonNode;
use og_anim::motion::contract::JOINTS;
use og_core::math::{cos, quat_from_axis_angle};

const DT: f32 = 1.0 / 60.0;
/// The ankle's height over the ground at rest.
const REST: f32 = 0.1;
const BEND: f32 = 0.3;

/// Hips, thigh, shin and ankle, the knee bent forward.
fn leg() -> SkeletonAsset {
    let node = |name: &str, parent: u32, at: [f32; 3]| SkeletonNode {
        name: name.into(),
        parent,
        rest: Trs::new(Vec3::from_array(at), glam::Quat::IDENTITY, Vec3::ONE),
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

fn agent(x: f32, snapped: bool) -> Seen {
    Seen {
        entity: 1,
        settings: Settings::of(&record::MotionAgent::default()),
        position: Vec3::new(x, 0.0, 0.0),
        rotation: glam::Quat::IDENTITY,
        scale: 1.0,
        skeleton: 0,
        skin: 0,
        snapped,
    }
}

/// One drawn frame, its heel on flat ground, measured as `palette` does:
/// the drawn ankle.
fn draw(s: &mut Shown, skeleton: &SkeletonAsset, a: &Seen) -> Vec3 {
    let root = Trs::new(a.position, a.rotation, Vec3::ONE);
    let mut p: Vec<Trs> = skeleton.nodes.iter().map(|n| n.rest).collect();
    p[0].translation = Vec3::new(0.0, 0.8 * cos(BEND) + REST, 0.0);
    p[1].rotation = quat_from_axis_angle(Vec3::X, -BEND);
    p[2].rotation = quat_from_axis_angle(Vec3::X, 2.0 * BEND);
    s.planter.step(
        skeleton,
        &mut p,
        &root,
        &[1.0, 0.0, 0.0, 0.0],
        Some(0.0),
        DT,
    );
    let ankle = root.transform_point(skeleton.model_space(&p)[3].translation);
    let speed = Vec3::new(s.velocity.x, 0.0, s.velocity.z).length();
    let floor = s.planter.floor()[0].unwrap_or(REST);
    let segment = segment_of(None, false, speed);
    s.footing
        .record(0, ankle, floor, (segment, false, false), DT);
    ankle
}

#[test]
fn an_agent_teleported_mid_walk_has_no_planted_foot_away_from_its_ankle() {
    let skeleton = leg();
    let still = Pose {
        positions: [[0.0, 0.9, 0.0]; JOINTS],
        rotations: [[[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]]; JOINTS],
    };
    let mut motion = Motion::default();
    let mut s = Shown::new(motion.add([still; 4]), &agent(0.0, false));
    s.planter = Planter::new(vec![Leg {
        chain: [1, 2, 3],
        contact: 0,
        rest: REST,
    }]);
    s.prev = Some(Frame {
        pose: still,
        contacts: [1.0, 0.0, 1.0, 0.0],
        tag: 0,
        index: 0,
    });
    // A walk at 1.2 m/s, then the Transform put 15 m on (og.render.snap,
    // as the probe's teleport does) and standing there.
    let mut x = 0.0;
    for _ in 0..30 {
        x += 1.2 * DT;
        s.moved(&mut motion, &agent(x, false), DT, 10.0);
        draw(&mut s, &skeleton, &agent(x, false));
    }
    let before = s.footing.segments.clone();
    x += 15.0;
    for k in 0..30 {
        let a = agent(x, k == 0);
        s.moved(&mut motion, &a, DT, 10.0);
        let ankle = draw(&mut s, &skeleton, &a);
        // The pose holds the heel down under the hips: so is it drawn.
        let off = Vec3::new(ankle.x - x, 0.0, ankle.z).length();
        assert!(
            off < 0.2 && (ankle.y - REST).abs() < 0.03,
            "frame {k} after the cut: the ankle is drawn at {ankle}, the agent at x {x}"
        );
        for (_, at) in s.planter.planted() {
            assert!(
                at.distance(ankle) < 0.01,
                "frame {k} after the cut: a foot planted at {at} is drawn at {ankle}"
            );
        }
    }
    assert_eq!(s.footing.held.1, 0, "no foot floats: {:?}", s.footing);
    assert!(
        s.footing.held.2 < 0.03,
        "no foot is held up: {:?}",
        s.footing
    );
    for (name, seg) in &s.footing.segments {
        let was = before.get(name).copied().unwrap_or_default();
        assert_eq!(
            seg.over, was.over,
            "no slide sample of {name} over the limits comes from the cut"
        );
    }
    let hips = s.prev.expect("the drawn frame is kept").pose.positions[0];
    assert!(
        (hips[0] - x).abs() < 1e-4,
        "the drawn frame stands at the Transform: {hips:?}"
    );
    assert_eq!(motion.queued(s.character) + motion.goals(s.character), 0);
}
