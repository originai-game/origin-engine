//! A move solved from where its weapon goes. Each tick the arm that holds
//! the weapon puts the weapon's node on the weapon's frame, the other hand
//! goes to where it holds the weapon and each foot to where it stands. The
//! pose a tick starts from carries everything else (the root's travel, the
//! hips, the spine), keyed as any clip's channels are.
//!
//! Model space, the skeleton's units. Only the two limbs' joints turn, so
//! bone lengths are kept; a goal out of a limb's reach is missed and the
//! distance left is in [`MoveMiss`], for the pose under it to close. The
//! twist bones of a solved limb then take their share of its twist, as a
//! retargeted clip's and an unkeyed twist bone's at run time do.

use crate::asset::{Channel, ChannelPath, ClipAsset, NONE, SkeletonAsset};
use crate::ik::two_bone;
use crate::move_track::MOVE_RATE;
use crate::retarget::{HumanoidMap, TwistBone, share_twist, twist_bones};
use crate::samples::Samples;
use crate::xform::{Trs, unit};
use og_core::glam::{Quat, Vec3};

/// A limb that reaches: its upper joint, its middle joint and its end (a
/// hand or a foot), each the parent of the next.
pub type Limb = [u32; 3];

/// What a move's solve turns, and what each limb holds.
#[derive(Clone, Debug, PartialEq)]
pub struct MoveRig {
    /// The arm the weapon hangs from and the weapon's node: the arm's hand
    /// or a node the hand carries.
    pub main: (Limb, u32),
    /// The other arm, its node that holds the weapon, the point of the
    /// weapon's frame it holds and how it is turned against that frame.
    pub off: Option<(Limb, u32, Vec3, Quat)>,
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
    /// Where the weapon's node stands and how it is turned.
    pub weapon: (Vec3, Quat),
    /// A point each elbow bends towards (the weapon's arm, then the other);
    /// `None` keeps the bend plane the arm is posed in.
    pub poles: [Option<Vec3>; 2],
    /// Where each foot's joint stands, turned as it is posed; `None` leaves
    /// the leg as posed.
    pub feet: [Option<Vec3>; 2],
}

/// How far each goal was missed by.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct MoveMiss {
    pub weapon: f32,
    pub off: f32,
    pub feet: [f32; 2],
}

impl MoveRig {
    /// The arms and legs of a humanoid map. `weapon` and `off`'s node are
    /// under a hand each; the other hand's node holds a point of the
    /// weapon's frame, turned against that frame as given.
    pub fn humanoid(
        skeleton: &SkeletonAsset,
        map: &HumanoidMap,
        weapon: u32,
        off: Option<(u32, Vec3, Quat)>,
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
        let main = arm(weapon)?;
        let off = off
            .map(|(node, grip, turned)| {
                let other = arm(node)?;
                if other == main {
                    return Err("both hands' nodes are under the same hand".to_string());
                }
                Ok((other, node, grip, unit(turned)))
            })
            .transpose()?;
        let leg = |side: &str| limb(side, ["UpperLeg", "LowerLeg", "Foot"]).ok();
        Ok(MoveRig {
            main: (main, weapon),
            off,
            legs: [leg("left"), leg("right")],
            twists: MoveTwists::humanoid(skeleton, map),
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
    (position, rotation): (Vec3, Quat),
    pole: Option<Vec3>,
) -> f32 {
    let model = skeleton.model_space(pose);
    let (end, held) = (model[limb[2] as usize], model[node as usize]);
    // The node against the end joint: what the end must do for the node
    // to stand as asked.
    let turned = unit(end.rotation.conjugate() * held.rotation);
    let offset = end.rotation.conjugate() * (held.translation - end.translation);
    let end_rotation = unit(rotation * turned.conjugate());
    two_bone(
        skeleton,
        pose,
        &limb,
        position - end_rotation * offset,
        pole,
        1.0,
        &[],
    );
    let middle = skeleton.model_space(pose)[limb[1] as usize].rotation;
    pose[limb[2] as usize].rotation = unit(middle.conjugate() * end_rotation);
    skeleton.model_space(pose)[node as usize]
        .translation
        .distance(position)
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
    let (limb, node) = rig.main;
    miss.weapon = place(skeleton, pose, limb, node, goal.weapon, goal.poles[0]);
    let mut solved = vec![limb];
    if let Some((limb, node, grip, turned)) = rig.off {
        let (at, rotation) = goal.weapon;
        let held = (at + rotation * grip, unit(rotation * turned));
        miss.off = place(skeleton, pose, limb, node, held, goal.poles[1]);
        solved.push(limb);
    }
    for side in 0..2 {
        if let (Some(limb), Some(at)) = (rig.legs[side], goal.feet[side]) {
            let foot = limb[2];
            let rotation = skeleton.model_space(pose)[foot as usize].rotation;
            miss.feet[side] = place(skeleton, pose, limb, foot, (at, rotation), None);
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
        frames: ClipAsset::frames_for(duration, MOVE_RATE),
        channels,
        events: Vec::new(),
    }
}
