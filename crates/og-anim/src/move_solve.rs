//! A move solved from independent targets for each hand and foot. The
//! pose a tick starts from carries everything else (the root's travel, the
//! hips, the spine), keyed as any clip's channels are.
//!
//! Model space, the skeleton's units. Only the two limbs' joints turn, so
//! bone lengths are kept; a goal out of a limb's reach is missed and the
//! distance left is in [`MoveMiss`], for the pose under it to close. The
//! twist bones of a solved limb then take their share of its twist, as a
//! retargeted clip's and an unkeyed twist bone's at run time do.

use crate::JointLimit;
use crate::asset::{Channel, ChannelPath, ClipAsset, NONE, SkeletonAsset};
use crate::ik::two_bone;
use crate::move_track::MOVE_RATE;
use crate::retarget::{HumanoidMap, TwistBone, share_twist, twist_bones};
use crate::samples::Samples;
use crate::xform::{Trs, unit};
use og_core::glam::{Quat, Vec3};
use std::collections::BTreeMap;

/// A limb that reaches: its upper joint, its middle joint and its end (a
/// hand or a foot), each the parent of the next.
pub type Limb = [u32; 3];

/// What a move's solve turns, and what each limb holds.
#[derive(Clone, Debug, PartialEq)]
pub struct MoveRig {
    /// Each arm and the hand or socket it places, in goal order.
    pub arms: [Option<(Limb, u32)>; 2],
    pub limits: BTreeMap<u32, JointLimit>,
    /// The left and right leg.
    pub legs: [Option<Limb>; 2],
    /// The twist bones that follow the solved limbs.
    pub twists: MoveTwists,
}

/// The twist bones of a skeleton's arms and legs and the rest they twist
/// from. The default has none.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct MoveTwists {
    bones: Vec<TwistBone>,
    /// The rest pose in model space.
    rest: Vec<Trs>,
}

impl MoveTwists {
    /// The twist bones [`HumanoidMap`] leaves unmapped on the arm and leg
    /// segments of `skeleton`.
    pub fn humanoid(skeleton: &SkeletonAsset, map: &HumanoidMap) -> MoveTwists {
        let rest = skeleton.model_space(&skeleton.rest_pose());
        let bones = twist_bones(skeleton, map, &rest);
        MoveTwists { bones, rest }
    }

    /// The twist bones' nodes.
    pub fn nodes(&self) -> impl Iterator<Item = u32> + '_ {
        self.bones.iter().map(|t| t.node as u32)
    }

    /// Leaves `node` as each tick's pose has it: its turn is keyed.
    pub fn keep(&mut self, node: u32) {
        self.bones.retain(|t| t.node != node as usize);
    }
}

/// One tick's goals.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MoveGoal {
    /// Omit orientation to carry the wrist with its forearm.
    pub hands: [Option<(Vec3, Option<Quat>)>; 2],
    /// A point each elbow bends towards (the weapon's arm, then the other);
    /// `None` keeps the bend plane the arm is posed in.
    pub poles: [Option<Vec3>; 2],
    /// For automatic poles, the previous tick's roll around shoulder to wrist.
    pub swivel: [Option<f32>; 2],
    /// Where each foot's joint stands, turned as it is posed; `None` leaves
    /// the leg as posed.
    pub feet: [Option<(Vec3, Quat)>; 2],
    pub knees: [Option<Vec3>; 2],
}

/// How far each goal was missed by.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct MoveMiss {
    pub hands: [f32; 2],
    pub feet: [f32; 2],
    pub swivel: [f32; 2],
}

impl MoveRig {
    /// Resolve each requested node to a distinct arm.
    pub fn humanoid(
        skeleton: &SkeletonAsset,
        map: &HumanoidMap,
        targets: [Option<u32>; 2],
    ) -> Result<MoveRig, String> {
        let limb = |side: &str, bones: [&str; 3]| -> Result<Limb, String> {
            let mut out = [NONE; 3];
            for (slot, bone) in out.iter_mut().zip(bones) {
                let name = format!("{side}{bone}");
                *slot = map
                    .node(&name)
                    .ok_or_else(|| format!("the skeleton has no {name}"))?;
            }
            for pair in out.windows(2) {
                if skeleton.nodes[pair[1] as usize].parent != pair[0] {
                    return Err(format!(
                        "'{}' is not a child of '{}': a limb is solved over two bones",
                        skeleton.nodes[pair[1] as usize].name,
                        skeleton.nodes[pair[0] as usize].name
                    ));
                }
            }
            Ok(out)
        };
        let arm = |node: u32| -> Result<Limb, String> {
            for side in ["left", "right"] {
                let hand = map.node(&format!("{side}Hand"));
                let mut n = node;
                while n != NONE {
                    if Some(n) == hand {
                        return limb(side, ["UpperArm", "LowerArm", "Hand"]);
                    }
                    n = skeleton.nodes[n as usize].parent;
                }
            }
            Err(format!(
                "'{}' is not under a hand",
                skeleton.nodes[node as usize].name
            ))
        };
        let mut arms = [None; 2];
        for (slot, node) in arms.iter_mut().zip(targets) {
            if let Some(n) = node {
                *slot = Some((arm(n)?, n));
            }
        }
        if let [Some((a, _)), Some((b, _))] = arms
            && a == b
        {
            return Err("both hands' nodes are under the same hand".into());
        }
        let leg = |side: &str| limb(side, ["UpperLeg", "LowerLeg", "Foot"]).ok();
        let twists = MoveTwists::humanoid(skeleton, map);
        Ok(MoveRig {
            arms,
            limits: map.joint_limits(&twists.rest),
            legs: [leg("left"), leg("right")],
            twists,
        })
    }
}

/// Puts `node`, the end of `limb` or a node it carries, at `position`
/// turned as `rotation`, and returns how far from `position` it is left.
fn place(
    skeleton: &SkeletonAsset,
    pose: &mut [Trs],
    limb: Limb,
    node: u32,
    (position, rotation): (Vec3, Option<Quat>),
    (pole, previous): (Option<Vec3>, Option<f32>),
    limits: &BTreeMap<u32, JointLimit>,
) -> (f32, f32) {
    let model = skeleton.model_space(pose);
    let (end, held) = (model[limb[2] as usize], model[node as usize]);
    // The node against the end joint: what the end must do for the node
    // to stand as asked.
    let turned = unit(end.rotation.conjugate() * held.rotation);
    let offset = end.rotation.conjugate() * (held.translation - end.translation);
    let end_rotation = unit(rotation.unwrap_or(held.rotation) * turned.conjugate());
    two_bone(
        skeleton,
        pose,
        &limb,
        position - end_rotation * offset,
        pole,
        1.0,
        &limb.map(|n| limits.get(&n).copied()),
    );
    let mut swivel = 0.;
    if rotation.is_some() {
        let solved = skeleton.model_space(pose);
        let middle = solved[limb[1] as usize].rotation;
        let local = unit(middle.conjugate() * end_rotation);
        let tip = limb[2] as usize;
        pose[tip].rotation = limits
            .get(&limb[2])
            .map_or(local, |l| l.clamp(skeleton.nodes[tip].rest.rotation, local));
        let root = limb[0] as usize;
        if let Some(last) = previous
            && (last != 0. || pose[tip].rotation != local)
            && let (Some(shoulder), Some(wrist)) = (limits.get(&limb[0]), limits.get(&limb[2]))
            && let Some(axis) = (solved[tip].translation - solved[root].translation).try_normalize()
        {
            // Swivelling the whole arm about its endpoints preserves both
            // the reach and the elbow hinge. Stay on the same branch across
            // ticks: the globally closest grip can require flipping the elbow.
            let upper = pose[root].rotation;
            let arm_axis = solved[root].rotation.conjugate() * axis;
            let mut best = f32::INFINITY;
            // Half-degree grid, at most 10° per tick and 45° from the
            // automatic pole. Include exact zero for a clean return to rest.
            let center = (last.to_degrees() * 2.).round() as i32;
            for step in (center - 20).max(-90)..=(center + 20).min(90) {
                let angle = (step as f32 * 0.5).to_radians();
                let arm = unit(upper * og_core::math::quat_from_axis_angle(arm_axis, angle));
                if shoulder.clamp(skeleton.nodes[root].rest.rotation, arm) != arm {
                    continue;
                }
                let roll = og_core::math::quat_from_axis_angle(axis, angle);
                let wanted = unit((roll * middle).conjugate() * end_rotation);
                let hand = wrist.clamp(skeleton.nodes[tip].rest.rotation, wanted);
                let error = (hand.conjugate() * wanted).xyz().length_squared();
                // Prefer the original pole when two grips fit about as well.
                let cost = 4. * error + 0.015 * angle * angle;
                if cost < best {
                    best = cost;
                    swivel = angle;
                    pose[root].rotation = arm;
                    pose[tip].rotation = hand;
                }
            }
        }
    }
    let miss = skeleton.model_space(pose)[node as usize]
        .translation
        .distance(position);
    (miss, swivel)
}

/// Solves one tick of a move over `pose` (local), which already has the
/// tick's root, hips and spine.
pub fn solve_move_tick(
    skeleton: &SkeletonAsset,
    rig: &MoveRig,
    pose: &mut [Trs],
    goal: &MoveGoal,
) -> MoveMiss {
    let mut miss = MoveMiss::default();
    let mut solved = Vec::new();
    for side in 0..2 {
        if let (Some((limb, node)), Some(target)) = (rig.arms[side], goal.hands[side]) {
            (miss.hands[side], miss.swivel[side]) = place(
                skeleton,
                pose,
                limb,
                node,
                target,
                (goal.poles[side], goal.swivel[side]),
                &rig.limits,
            );
            solved.push(limb);
        }
        if let (Some(limb), Some((at, rotation))) = (rig.legs[side], goal.feet[side]) {
            miss.feet[side] = place(
                skeleton,
                pose,
                limb,
                limb[2],
                (at, Some(rotation)),
                (goal.knees[side], None),
                &rig.limits,
            )
            .0;
            solved.push(limb);
        }
    }
    follow(skeleton, &rig.twists, &solved, pose);
    miss
}

/// Turns the twist bones of the `solved` limbs to their share of each
/// segment's twist. What a twist bone carries keeps its model rotation.
fn follow(skeleton: &SkeletonAsset, twists: &MoveTwists, solved: &[Limb], pose: &mut [Trs]) {
    let driven: Vec<&TwistBone> = twists
        .bones
        .iter()
        .filter(|t| solved.iter().any(|l| l[..2].contains(&(t.a as u32))))
        .collect();
    if driven.is_empty() {
        return;
    }
    // Nodes are in topological order.
    let mut below = vec![false; skeleton.nodes.len()];
    for n in 0..below.len() {
        let p = skeleton.nodes[n].parent;
        below[n] = p != NONE && (below[p as usize] || driven.iter().any(|t| t.node == p as usize));
    }
    let model = skeleton.model_space(pose);
    share_twist(skeleton, &driven, &twists.rest, &model, pose, |n| below[n]);
}

/// A run of local poses, one per tick from tick 0, as a clip at
/// [`MOVE_RATE`]: a channel for each translation and rotation that leaves
/// the skeleton's rest at any tick.
pub fn move_clip(name: &str, skeleton: &SkeletonAsset, poses: &[Vec<Trs>]) -> ClipAsset {
    assert!(!poses.is_empty(), "a move has a tick");
    let mut channels = Vec::new();
    for (i, n) in skeleton.nodes.iter().enumerate() {
        let moved = poses
            .iter()
            .any(|p| p[i].translation.distance_squared(n.rest.translation) > 1e-12);
        let turned = poses
            .iter()
            .any(|p| p[i].rotation.dot(n.rest.rotation).abs() < 1.0 - 1e-7);
        let mut channel = |path: ChannelPath, lanes: u32, samples: Vec<f32>| {
            channels.push(Channel {
                node: i as u32,
                node_name: n.name.clone(),
                path,
                step: false,
                lanes,
                samples: Samples::F32(samples),
            });
        };
        if moved {
            let samples = poses.iter().flat_map(|p| p[i].translation.to_array());
            channel(ChannelPath::Translation, 3, samples.collect());
        }
        if turned {
            let samples = poses.iter().flat_map(|p| p[i].rotation.to_array());
            channel(ChannelPath::Rotation, 4, samples.collect());
        }
    }
    let duration = (poses.len() - 1) as f32 / MOVE_RATE;
    ClipAsset {
        name: name.into(),
        duration,
        rate: MOVE_RATE,
        source_rate: MOVE_RATE,
        placement: Default::default(),
        frames: ClipAsset::frames_for(duration, MOVE_RATE),
        channels,
        events: Vec::new(),
    }
}
