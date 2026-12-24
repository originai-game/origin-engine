//! A pose of an og-motion-train skeleton drawn on a character's own
//! skeleton (a glTF's), joint by joint where their names match (or where
//! the game pairs them).
//!
//! Both skeletons stand Y up facing +Z at rest. A matched node turns by
//! its joint's rotation from that joint's rest, in the model's space
//! (`target = source · source_rest⁻¹ · target_rest`), so each skeleton keeps
//! its own rest frames. Arms first align their bind directions so an
//! A-pose can follow a T-pose. A node keeps its bone's length when the two
//! skeletons agree on its nearest matched ancestor; otherwise (the root, or
//! a bone the character keeps elsewhere, such as an IK paw under the
//! armature) it is placed where its joint is, scaled by the ratio of the
//! two roots' rest heights. Nodes without a joint keep their rest
//! transforms under their parents unless given a relaxed finger pose.

use og_core::glam::{Mat3 as GMat3, Quat, Vec3};

use super::Mat3;
use super::file::{Clip, RigConfig, Skeleton};
use crate::{NONE, SkeletonAsset, Trs};

/// A name compared across exporters: after any `prefix:` or `prefix|`,
/// lower case, letters and digits only (`mixamorig:LeftFoot`, `LeftFoot`
/// and `left_foot` are one; `FrontFoot.L` and `FrontFoot_L` are one).
fn key(name: &str) -> String {
    let tail = name.rsplit([':', '|']).next().unwrap_or(name);
    tail.chars()
        .filter(char::is_ascii_alphanumeric)
        .map(|c| c.to_ascii_lowercase())
        .collect()
}

/// A row-major rotation as a quaternion.
pub fn quat(m: &Mat3) -> Quat {
    let cols = GMat3::from_cols(
        Vec3::new(m[0][0], m[1][0], m[2][0]),
        Vec3::new(m[0][1], m[1][1], m[2][1]),
        Vec3::new(m[0][2], m[1][2], m[2][2]),
    );
    Quat::from_mat3(&cols).normalize()
}

/// `clip` on another family skeleton (`skeleton` and its `rig`): each joint
/// of the target turns as the source joint of its name does from its rest
/// (in the world, so each keeps its own rest frames), joints without one
/// keep their rest under their parents, and the root's path is scaled by
/// the two roots' rest heights. Contacts and styles carry over by their
/// joint and style names (others are 0). Refused when the source's root
/// matches no joint.
pub fn clip_onto(
    clip: &Clip,
    family: &str,
    rig: &RigConfig,
    skeleton: &Skeleton,
) -> Result<Clip, String> {
    let src = &clip.skeleton;
    let keys: Vec<String> = src.names.iter().map(|n| key(n)).collect();
    let find = |name: &str| {
        src.joint(name)
            .or_else(|| keys.iter().position(|k| *k == key(name)))
    };
    let map: Vec<Option<usize>> = skeleton.names.iter().map(|n| find(n)).collect();
    if map[0] != Some(0) {
        return Err(format!(
            "clip '{}' cannot be retargeted: its root '{}' matches no root of the {} skeleton",
            clip.name, src.names[0], rig.name
        ));
    }
    let world = |s: &Skeleton| -> (Vec<f32>, Vec<Quat>) {
        let (p, r) = s.rest_world();
        (
            p.iter().map(|v| v[1] as f32).collect(),
            r.iter()
                .map(|m| quat(&m.map(|row| row.map(|v| v as f32))))
                .collect(),
        )
    };
    let (src_y, src_rest) = world(src);
    let (dst_y, dst_rest) = world(skeleton);
    let scale = if src_y[0] > 1e-4 && dst_y[0] > 1e-4 {
        dst_y[0] / src_y[0]
    } else {
        1.0
    };
    let carry: Vec<Option<(usize, Quat)>> = map
        .iter()
        .enumerate()
        .map(|(j, m)| m.map(|s| (s, (src_rest[s].conjugate() * dst_rest[j]).normalize())))
        .collect();
    let rest_local: Vec<Quat> = skeleton.rest.iter().map(quat).collect();
    let (n, m) = (skeleton.len(), src.len());
    let mut local = Vec::with_capacity(clip.frames * n);
    let mut src_world = vec![Quat::IDENTITY; m];
    let mut dst_world = vec![Quat::IDENTITY; n];
    for t in 0..clip.frames {
        let frame = clip.frame(t);
        for s in 0..m {
            let q = Quat::from_array(frame[s]).normalize();
            src_world[s] = match src.parents[s] {
                -1 => q,
                p => (src_world[p as usize] * q).normalize(),
            };
        }
        for j in 0..n {
            let parent = skeleton.parents[j];
            dst_world[j] = match carry[j] {
                Some((s, c)) => (src_world[s] * c).normalize(),
                None if parent < 0 => rest_local[j],
                None => (dst_world[parent as usize] * rest_local[j]).normalize(),
            };
            let l = if parent < 0 {
                dst_world[j]
            } else {
                (dst_world[parent as usize].conjugate() * dst_world[j]).normalize()
            };
            local.push(l.to_array());
        }
    }
    let channel = |r: &RigConfig, s: &Skeleton, j: usize| -> Option<usize> {
        let k = key(&s.names[j]);
        r.contact_joints.iter().position(|&c| key(&s.names[c]) == k)
    };
    let (c_src, c_dst) = (clip.rig.contact_joints.len(), rig.contact_joints.len());
    let contact_of: Vec<Option<usize>> = rig
        .contact_joints
        .iter()
        .map(|&j| channel(&clip.rig, src, map[j]?))
        .collect();
    let style_of: Vec<Option<usize>> = rig
        .styles
        .iter()
        .map(|n| clip.rig.styles.iter().position(|s| s == n))
        .collect();
    let (s_src, s_dst) = (clip.rig.styles.len(), rig.styles.len());
    let mut contacts = Vec::with_capacity(clip.frames * c_dst);
    let mut styles = Vec::with_capacity(clip.frames * s_dst);
    for t in 0..clip.frames {
        contacts.extend(
            contact_of
                .iter()
                .map(|c| c.map_or(0.0, |c| clip.contacts[t * c_src + c])),
        );
        styles.extend(
            style_of
                .iter()
                .map(|s| s.map_or(0.0, |s| clip.styles[t * s_src + s])),
        );
    }
    Ok(Clip {
        family: family.to_string(),
        rig: rig.clone(),
        skeleton: skeleton.clone(),
        name: clip.name.clone(),
        category: clip.category.clone(),
        fps: clip.fps,
        frames: clip.frames,
        root: clip.root.iter().map(|p| p.map(|v| v * scale)).collect(),
        local,
        contacts,
        styles,
    })
}

/// The mapping of a source skeleton onto a target's nodes.
#[derive(Clone, Debug)]
pub struct Retarget {
    /// Per target node: the source joint driving it, the rotation that
    /// carries that joint's frame to the node's aligned rest frame,
    /// and whether it is placed where its joint is.
    joints: Vec<Option<(usize, Quat, bool)>>,
    fingers: Vec<(usize, Quat)>,
    /// Target root height over source root height, at rest.
    scale: f32,
    matched: usize,
}

impl Retarget {
    /// Matches `source`'s joints to `target`'s nodes: by `pairs` (source
    /// joint name, target node name) first, then by exact name, then by
    /// [`key`]. Refused when the source root matches no node.
    pub fn new(
        source: &Skeleton,
        target: &SkeletonAsset,
        pairs: &[(String, String)],
    ) -> Result<Retarget, String> {
        let mut node_of: Vec<Option<u32>> = vec![None; source.len()];
        for (from, to) in pairs {
            let j = source
                .joint(from)
                .ok_or_else(|| format!("'{from}' is not a joint of the motion's skeleton"))?;
            let n = target
                .node(to)
                .ok_or_else(|| format!("'{to}' is not a bone of the character"))?;
            node_of[j] = Some(n);
        }
        let keys: Vec<String> = target.nodes.iter().map(|n| key(&n.name)).collect();
        for (j, name) in source.names.iter().enumerate() {
            if node_of[j].is_some() {
                continue;
            }
            node_of[j] = target.node(name).or_else(|| {
                let k = key(name);
                keys.iter().position(|t| *t == k).map(|i| i as u32)
            });
        }
        node_of[0].ok_or_else(|| {
            format!(
                "the character has no bone for the motion's root joint '{}' (name its bone in the bones pairs)",
                source.names[0]
            )
        })?;
        let (rest_pos, rest_rot) = source.rest_world();
        let rest_model = target.model_space(&target.rest_pose());
        // Only the arm chains change bind stance. Keep the character's
        // shoulder slope and carry the forearm correction through the wrist.
        let mut alignment = vec![Quat::IDENTITY; source.len()];
        for side in ["Left", "Right"] {
            for (from, to) in [("Arm", "ForeArm"), ("ForeArm", "Hand")] {
                let joint = |part| source.joint(&format!("{side}{part}"));
                let (Some(a), Some(b)) = (joint(from), joint(to)) else {
                    continue;
                };
                let (Some(x), Some(y)) = (node_of[a], node_of[b]) else {
                    continue;
                };
                if source.parents[b] != a as i32 {
                    continue;
                }
                let src = |i: usize| Vec3::from_array(rest_pos[i].map(|v| v as f32));
                let dst = |i: u32| rest_model[i as usize].translation;
                alignment[a] = crate::xform::rotation_arc(dst(y) - dst(x), src(b) - src(a));
                if to == "Hand" {
                    alignment[b] = alignment[a];
                }
            }
        }
        let mut joints = vec![None; target.nodes.len()];
        let mut matched = 0;
        for (j, n) in node_of.iter().enumerate() {
            let Some(n) = *n else { continue };
            if joints[n as usize].is_some() {
                return Err(format!(
                    "two joints of the motion's skeleton match the character's bone '{}'",
                    target.nodes[n as usize].name
                ));
            }
            let r = rest_rot[j].map(|row| row.map(|v| v as f32));
            let carry = quat(&r).conjugate() * alignment[j] * rest_model[n as usize].rotation;
            joints[n as usize] = Some((j, carry.normalize(), false));
            matched += 1;
        }
        // Either chain may have extra links, e.g. two neck bones driving one.
        // Stop at the first match on each side so a reparented IK paw still moves.
        for i in 0..joints.len() {
            let Some((j, carry, _)) = joints[i] else {
                continue;
            };
            let mut up = target.nodes[i].parent;
            while up != NONE && joints[up as usize].is_none() {
                up = target.nodes[up as usize].parent;
            }
            let mut parent = source.parents[j];
            while parent >= 0 && node_of[parent as usize].is_none() {
                parent = source.parents[parent as usize];
            }
            let kept = parent >= 0 && node_of[parent as usize] == Some(up);
            joints[i] = Some((j, carry, !kept));
        }
        let root = node_of[0].unwrap_or(0) as usize;
        let (src, dst) = (rest_pos[0][1] as f32, rest_model[root].translation.y);
        let scale = if src > 1e-4 && dst > 1e-4 {
            dst / src
        } else {
            1.0
        };
        Ok(Retarget {
            joints,
            fingers: Vec::new(),
            scale,
            matched,
        })
    }

    /// Curl undriven fingers towards the palm. Compute local rotations once,
    /// from the bind geometry rather than an exporter's choice of local axes.
    pub fn relax_hands(&mut self, target: &SkeletonAsset, amount: f32) {
        self.fingers.clear();
        if amount <= 0. {
            return;
        }
        let map = crate::HumanoidMap::detect(target);
        let rest = target.model_space(&target.rest_pose());
        for (side, sign) in [("left", 1.), ("right", -1.)] {
            let role = |part| map.node(&format!("{side}{part}"));
            let (Some(hand), Some(index), Some(little)) =
                (role("Hand"), role("IndexProximal"), role("LittleProximal"))
            else {
                continue;
            };
            if self.joints[hand as usize].is_none() {
                continue;
            }
            let pos = |n: u32| rest[n as usize].translation;
            let across = (pos(little) - pos(index)) * sign;
            let along = (pos(index) + pos(little)) * 0.5 - pos(hand);
            let Some(palm) = across.cross(along).try_normalize() else {
                continue;
            };
            let first = crate::human_bone(&format!("{side}ThumbMetacarpal")).unwrap();
            let fingers = map.nodes[first..first + 15].as_chunks::<3>().0;
            for (digit, chain) in fingers.iter().enumerate() {
                // A partial capture owns its entire finger, including gaps.
                if chain
                    .iter()
                    .any(|&n| n == NONE || self.joints[n as usize].is_some())
                {
                    continue;
                }
                let direction = pos(chain[1]) - pos(chain[0]);
                let Some(axis) = direction.cross(palm).try_normalize() else {
                    continue;
                };
                let angles = if digit == 0 {
                    [5., 10., 8.]
                } else {
                    [14., 23., 10.]
                };
                let weight = if digit == 0 {
                    1.
                } else {
                    0.7 + 0.15 * digit as f32
                };
                for (&node, angle) in chain.iter().zip(angles) {
                    let i = node as usize;
                    let local = rest[i].rotation.conjugate() * axis;
                    let curl = og_core::math::quat_from_axis_angle(
                        local,
                        (angle * weight * amount).to_radians(),
                    );
                    self.fingers.push((i, target.nodes[i].rest.rotation * curl));
                }
            }
        }
    }

    /// Source joints that drive a node.
    pub fn matched(&self) -> usize {
        self.matched
    }

    /// Target root height over source root height.
    pub fn scale(&self) -> f32 {
        self.scale
    }

    /// The target's local pose for a source pose given in the character's
    /// own frame (`positions` m, `rotations` row major, one per joint).
    pub fn apply(
        &self,
        target: &SkeletonAsset,
        positions: &[[f32; 3]],
        rotations: &[Mat3],
        out: &mut Vec<Trs>,
    ) {
        out.clear();
        out.extend(target.nodes.iter().map(|n| n.rest));
        for &(i, rotation) in &self.fingers {
            out[i].rotation = rotation;
        }
        let mut model: Vec<Trs> = Vec::with_capacity(out.len());
        for (i, node) in target.nodes.iter().enumerate() {
            let parent = (node.parent != NONE).then(|| model[node.parent as usize]);
            if let Some((j, carry, placed)) = self.joints[i] {
                let want = (quat(&rotations[j]) * carry).normalize();
                out[i].rotation = match parent {
                    Some(p) => (p.rotation.conjugate() * want).normalize(),
                    None => want,
                };
                if placed {
                    let at = Vec3::from_array(positions[j]) * self.scale;
                    out[i].translation = match parent {
                        Some(p) => p.inverse_transform_point(at),
                        None => at,
                    };
                }
            }
            model.push(match parent {
                Some(p) => p.mul(&out[i]),
                None => out[i],
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::motion::ogm::Leg;
    use og_core::math::quat_from_axis_angle;

    const ID: Mat3 = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]];

    fn rig(names: &[&str], styles: &[&str]) -> RigConfig {
        RigConfig {
            name: "test".into(),
            joints: names.iter().map(|n| n.to_string()).collect(),
            n_joints: names.len(),
            feature_feet: vec![2],
            contact_joints: vec![2],
            legs: vec![Leg {
                upper: 0,
                lower: 1,
                foot: 2,
                toe: -1,
                contacts: vec![0],
            }],
            styles: styles.iter().map(|n| n.to_string()).collect(),
            footlock_release_m: 0.22,
        }
    }

    #[test]
    fn relaxed_hands_mirror_and_leave_captured_fingers_alone() {
        for (side, sign) in [("Left", 1.), ("Right", -1.)] {
            let name = |part: &str| format!("{side}Hand{part}");
            let source = Skeleton {
                names: vec![name(""), name("Index2")],
                parents: vec![-1, 0],
                offsets: vec![[0.; 3]; 2],
                rest: vec![ID; 2],
            };
            let mut target = SkeletonAsset::default();
            for (part, parent, z) in [
                ("", NONE, 0.),
                ("Index1", 0, 0.3),
                ("Index2", 1, 0.),
                ("Index3", 2, 0.),
                ("Pinky1", 0, -0.3),
                ("Pinky2", 4, 0.),
                ("Pinky3", 5, 0.),
            ] {
                target.nodes.push(crate::SkeletonNode {
                    name: name(part),
                    parent,
                    mesh: NONE,
                    rest: Trs::new(Vec3::new(sign, 0., z), Quat::IDENTITY, Vec3::ONE),
                });
            }
            let mut map = Retarget::new(&source, &target, &[]).unwrap();
            let draw = |map: &Retarget| {
                let mut out = vec![];
                map.apply(
                    &target,
                    &[[0.; 3]; 2],
                    &[ID, [[0., -1., 0.], [1., 0., 0.], [0., 0., 1.]]],
                    &mut out,
                );
                out
            };
            let bind = draw(&map);
            map.relax_hands(&target, 1.);
            let curled = draw(&map);
            assert_eq!(bind[..4], curled[..4]);
            assert!(target.model_space(&curled)[6].translation.y < -0.5);
            map.relax_hands(&target, 0.);
            assert_eq!(bind, draw(&map));
        }
    }

    #[test]
    fn a_shorter_chain_keeps_its_bone_but_a_reparented_paw_tracks_its_position() {
        let source = Skeleton {
            names: ["Root", "Neck", "Neck2", "Head", "Leg", "Paw"]
                .map(String::from)
                .to_vec(),
            parents: vec![-1, 0, 1, 2, 0, 4],
            offsets: vec![[0., 1., 0.]; 6],
            rest: vec![ID; 6],
        };
        let target = SkeletonAsset {
            nodes: [
                ("Root", NONE, 1.5),
                ("Neck", 0, 0.6),
                ("Head", 1, 0.15),
                ("Leg", 0, -0.4),
                ("Paw", 0, -0.8),
            ]
            .into_iter()
            .map(|(name, parent, y)| crate::SkeletonNode {
                name: name.into(),
                parent,
                rest: Trs::new(Vec3::Y * y, Quat::IDENTITY, Vec3::ONE),
                mesh: NONE,
            })
            .collect(),
            ..Default::default()
        };
        let map = Retarget::new(&source, &target, &[]).unwrap();
        let mut positions = [[0.; 3]; 6];
        positions[0] = [2., 1., 0.];
        positions[3] = [2., 1.5, 0.1];
        positions[5] = [2., 0., 0.4];
        let turn = [[1., 0., 0.], [0., 0., -1.], [0., 1., 0.]];
        let mut local = Vec::new();
        map.apply(
            &target,
            &positions,
            &[ID, turn, turn, ID, ID, ID],
            &mut local,
        );
        let model = target.model_space(&local);
        assert!(
            model[0]
                .translation
                .abs_diff_eq(Vec3::new(3., 1.5, 0.), 1e-5)
        );
        assert!(
            model[4]
                .translation
                .abs_diff_eq(Vec3::new(3., 0., 0.6), 1e-5)
        );
        assert!(
            model[2]
                .translation
                .abs_diff_eq(Vec3::new(3., 2.1, 0.15), 1e-5)
        );
        assert!(model[2].rotation.abs_diff_eq(Quat::IDENTITY, 1e-5));
    }

    #[test]
    fn a_t_pose_drives_an_a_pose_without_bending_the_wrist_or_moving_the_shoulder() {
        let source = Skeleton {
            names: ["Hips", "LeftShoulder", "LeftArm", "LeftForeArm", "LeftHand"]
                .map(String::from)
                .to_vec(),
            parents: vec![-1, 0, 1, 2, 3],
            offsets: vec![
                [0., 1., 0.],
                [0., 0.5, 0.],
                [0.2, 0., 0.],
                [0.3, 0., 0.],
                [0.25, 0., 0.],
            ],
            rest: vec![ID; 5],
        };
        let offsets = [
            Vec3::Y,
            Vec3::Y * 0.5,
            Vec3::new(0.2, 0.05, 0.),
            Vec3::new(0.2, -0.3, 0.),
            Vec3::new(0.2, -0.2, 0.),
        ];
        let target = SkeletonAsset {
            nodes: offsets
                .iter()
                .enumerate()
                .map(|(i, &p)| crate::SkeletonNode {
                    name: source.names[i].clone(),
                    parent: source.parents[i] as u32,
                    rest: Trs::new(p, Quat::IDENTITY, Vec3::ONE),
                    mesh: NONE,
                })
                .collect(),
            ..Default::default()
        };
        let map = Retarget::new(&source, &target, &[]).unwrap();
        let lift = [[0., -1., 0.], [1., 0., 0.], [0., 0., 1.]];
        let bend = [[0., 0., -1.], [0., 1., 0.], [1., 0., 0.]];
        let mut pose = Vec::new();
        map.apply(
            &target,
            &[[0.; 3]; 5],
            &[ID, ID, lift, bend, bend],
            &mut pose,
        );
        let model = target.model_space(&pose);
        for (i, direction) in [(2, Vec3::Y), (3, Vec3::Z)] {
            let bone = model[i + 1].translation - model[i].translation;
            assert!(
                bone.abs_diff_eq(direction * offsets[i + 1].length(), 1e-5),
                "{bone:?}"
            );
        }
        assert_eq!(pose[1].rotation, Quat::IDENTITY);
        assert!(pose[4].rotation.abs_diff_eq(Quat::IDENTITY, 1e-5));
    }

    #[test]
    fn a_clip_put_on_a_larger_skeleton_turns_each_joint_by_its_own_rest() {
        let names = ["Root", "Leg", "Foot"];
        let src = Skeleton {
            names: names.map(String::from).to_vec(),
            parents: vec![-1, 0, 1],
            offsets: vec![[0.0, 0.5, 0.0], [0.0, -0.25, 0.0], [0.0, -0.25, 0.0]],
            rest: vec![ID; 3],
        };
        let swing = |a: f32| quat_from_axis_angle(Vec3::X, a);
        let clip = Clip {
            family: "small".into(),
            rig: rig(&names, &["idle", "loco"]),
            skeleton: src.clone(),
            name: "swing".into(),
            category: "loco".into(),
            fps: 30.0,
            frames: 2,
            root: vec![[0.0, 0.5, 0.0], [0.0, 0.5, 0.1]],
            local: [0.0f32, 0.4]
                .iter()
                .flat_map(|&a| [Quat::IDENTITY, swing(a), Quat::IDENTITY].map(|q| q.to_array()))
                .collect(),
            contacts: vec![1.0, 0.0],
            styles: vec![0.0, 1.0, 0.0, 1.0],
        };
        // The same skeleton: the clip unchanged.
        let same = clip_onto(&clip, "small", &clip.rig, &src).unwrap();
        for (a, b) in same.local.iter().zip(&clip.local) {
            assert!(Quat::from_array(*a).angle_between(Quat::from_array(*b)) < 1e-5);
        }
        // Twice the size, its leg resting a quarter turn about Y, names in
        // another convention, an extra tail and the styles in another order.
        let yaw = [[0.0, 0.0, 1.0], [0.0, 1.0, 0.0], [-1.0, 0.0, 0.0]];
        let big = Skeleton {
            names: ["root", "leg", "foot", "tail"].map(String::from).to_vec(),
            parents: vec![-1, 0, 1, 0],
            offsets: vec![
                [0.0, 1.0, 0.0],
                [0.0, -0.5, 0.0],
                [0.0, -0.5, 0.0],
                [0.0, 0.0, -0.3],
            ],
            rest: vec![ID, yaw, ID, ID],
        };
        let big_rig = rig(&["root", "leg", "foot", "tail"], &["loco", "idle", "graze"]);
        let out = clip_onto(&clip, "big", &big_rig, &big).unwrap();
        assert_eq!(
            out.root[1],
            [0.0, 1.0, 0.2],
            "the path scaled by the root heights"
        );
        // The leg's world rotation is the source's swing on top of its own rest.
        let leg = Quat::from_array(out.local[4 + 1]);
        let want = swing(0.4) * quat(&yaw);
        assert!(leg.angle_between(want) < 1e-5, "{leg:?} {want:?}");
        // The foot rests under the leg's turn and the source foot does not
        // turn under its leg: it keeps its rest; the unmatched tail too.
        assert!(Quat::from_array(out.local[4 + 2]).angle_between(Quat::IDENTITY) < 1e-5);
        assert_eq!(Quat::from_array(out.local[4 + 3]), Quat::IDENTITY);
        assert_eq!(out.contacts, [1.0, 0.0], "the foot's contact by name");
        assert_eq!(
            out.styles,
            [1.0, 0.0, 0.0, 1.0, 0.0, 0.0],
            "loco, idle, graze (none)"
        );
        // A skeleton whose root matches nothing is refused.
        let other = Skeleton {
            names: ["hips".into(), "leg".into(), "foot".into()].to_vec(),
            ..src
        };
        assert!(
            clip_onto(
                &clip,
                "x",
                &rig(&["hips", "leg", "foot"], &["idle"]),
                &other
            )
            .is_err()
        );
    }
}
