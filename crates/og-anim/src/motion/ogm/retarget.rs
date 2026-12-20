//! A pose of an og-motion-train skeleton drawn on a character's own
//! skeleton (a glTF's), joint by joint where their names match (or where
//! the game pairs them).
//!
//! Both skeletons stand Y up facing +Z at rest. A matched node turns by
//! its joint's rotation from that joint's rest, in the model's space
//! (`target = source · source_rest⁻¹ · target_rest`), so each skeleton keeps
//! its own rest frames. A node keeps its bone's length when its nearest
//! matched ancestor is its joint's parent's node; otherwise (the root, or
//! a bone the character keeps elsewhere, such as an IK paw under the
//! armature) it is placed where its joint is, scaled by the ratio of the
//! two roots' rest heights. Nodes without a joint keep their rest
//! transforms under their parents.

use og_core::glam::{Mat3 as GMat3, Quat, Vec3};

use super::Mat3;
use super::file::Skeleton;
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

/// The mapping of a source skeleton onto a target's nodes.
#[derive(Clone, Debug)]
pub struct Retarget {
    /// Per target node: the source joint driving it, the rotation that
    /// carries that joint's frame to the node's (`source_rest⁻¹ · target_rest`),
    /// and whether it is placed where its joint is.
    joints: Vec<Option<(usize, Quat, bool)>>,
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
            let carry = quat(&r).conjugate() * rest_model[n as usize].rotation;
            joints[n as usize] = Some((j, carry.normalize(), false));
            matched += 1;
        }
        // A node keeps its bone when its nearest matched ancestor is its
        // joint's parent's node; any other is placed.
        for i in 0..joints.len() {
            let Some((j, carry, _)) = joints[i] else {
                continue;
            };
            let mut up = target.nodes[i].parent;
            while up != NONE && joints[up as usize].is_none() {
                up = target.nodes[up as usize].parent;
            }
            let kept = source.parents[j] >= 0
                && up != NONE
                && joints[up as usize].is_some_and(|(pj, ..)| pj as i32 == source.parents[j]);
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
            scale,
            matched,
        })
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
