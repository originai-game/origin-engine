//! Rotation drivers evaluated on the assembled local pose, not clips:
//! VRMC_node_constraint 1.0, `ogTwist` twist shares and `ogPoseDrivers`
//! morph weights.

use crate::retarget::twist_angle;
use crate::{NONE, SkeletonAsset, Trs, rotation_arc, unit};
use og_bundle::format::node_constraint::{AIM, ROLL, ROTATION, TWIST};
use og_core::{
    glam::{Quat, Vec3},
    math::{atan2, quat_from_axis_angle, quat_slerp, smoothstep01},
};

/// The frame an `ogTwist` of node `dst` measures its source `src` in:
/// `dst`'s parent when `src` hangs below it (a sibling's or a nephew's
/// twist), else `src`'s parent when `src` is an ancestor of `dst` (the
/// twist of the bone it lies on). `None` when neither holds; `Some(NONE)`
/// is the model's frame. `parent` gives each node's parent.
pub fn twist_frame(parent: impl Fn(u32) -> u32, dst: u32, src: u32) -> Option<u32> {
    let below = |mut n: u32, ancestor: u32| {
        while n != NONE {
            n = parent(n);
            if n == ancestor {
                return true;
            }
        }
        false
    };
    let p = parent(dst);
    if p == NONE || below(src, p) {
        Some(p)
    } else if below(dst, src) {
        Some(parent(src))
    } else {
        None
    }
}

impl SkeletonAsset {
    /// Update helper rotations after animation, retargeting and procedural edits.
    /// Cook orders the drivers, so each reads its dependencies' final rotations.
    pub fn apply_node_constraints(&self, pose: &mut [Trs]) {
        for c in &self.constraints {
            let (dst, src) = (c.node as usize, c.source as usize);
            let rest = self.nodes[dst].rest.rotation;
            let source_rest = self.nodes[src].rest.rotation;
            let axis = || [Vec3::X, Vec3::Y, Vec3::Z][c.axis.unsigned_abs() as usize - 1];
            let target = match c.kind {
                ROTATION => rest * (source_rest.conjugate() * pose[src].rotation),
                ROLL => {
                    // Convert the source delta from parent to destination-rest space,
                    // then remove the shortest swing of the roll axis.
                    let parent_delta = pose[src].rotation * source_rest.conjugate();
                    let delta = unit(rest.conjugate() * parent_delta * rest);
                    let swing = rotation_arc(axis(), delta * axis());
                    rest * (swing.conjugate() * delta)
                }
                AIM => {
                    let (origin, parent) = self.position_and_parent_rotation(pose, dst);
                    let (point, _) = self.position_and_parent_rotation(pose, src);
                    let forward = if c.axis < 0 { -axis() } else { axis() };
                    let world_rest = parent * rest;
                    let swing = rotation_arc(world_rest * forward, point - origin);
                    parent.conjugate() * swing * world_rest
                }
                TWIST => {
                    // Measured from a frame both nodes hang from, so the
                    // twist is the same whichever node between carries it.
                    let r = self
                        .twist_reference(c.node, c.source)
                        .expect("validated twist");
                    let rest_pose = |n: usize| self.nodes[n].rest.rotation;
                    let posed = |n: usize| pose[n].rotation;
                    let source_rest = self.rotation_below(rest_pose, c.source, r);
                    let delta =
                        unit(source_rest.conjugate() * self.rotation_below(posed, c.source, r));
                    let angle = c.weight * twist_angle(delta, axis());
                    let there = self.rotation_below(rest_pose, c.node, r).conjugate() * source_rest;
                    pose[dst].rotation = unit(rest * quat_from_axis_angle(there * axis(), angle));
                    continue;
                }
                _ => unreachable!("validated constraint kind"),
            };
            pose[dst].rotation = unit(quat_slerp(rest, unit(target), c.weight));
        }
    }

    pub(crate) fn twist_reference(&self, dst: u32, src: u32) -> Option<u32> {
        twist_frame(|n| self.nodes[n as usize].parent, dst, src)
    }

    /// The rotation of `node`'s frame in `ancestor`'s ([`NONE`]: the model),
    /// from each node's local rotation `of`.
    fn rotation_below(&self, of: impl Fn(usize) -> Quat, mut node: u32, ancestor: u32) -> Quat {
        let mut q = Quat::IDENTITY;
        while node != ancestor && node != NONE {
            q = of(node as usize) * q;
            node = self.nodes[node as usize].parent;
        }
        unit(q)
    }

    /// The glTF mesh whose morph targets the pose drivers move: their one
    /// mesh, [`crate::ALL_MESHES`] when they name several, [`NONE`] without.
    pub fn driven_mesh(&self) -> u32 {
        match self.pose_drivers.first() {
            None => NONE,
            Some(d) if self.pose_drivers.iter().all(|e| e.mesh == d.mesh) => d.mesh,
            Some(_) => crate::ALL_MESHES,
        }
    }

    /// Adds each pose driver's weight for `mesh` ([`crate::ALL_MESHES`]: every
    /// mesh's) to `weights`, in target order: 1 where its node's rotation from
    /// rest is the driver's, easing to 0 at its cone's edge.
    pub fn drive_morphs(&self, pose: &[Trs], mesh: u32, weights: &mut [f32]) {
        for d in &self.pose_drivers {
            let Some(slot) = weights.get_mut(d.target as usize) else {
                continue;
            };
            if mesh != crate::ALL_MESHES && mesh != d.mesh {
                continue;
            }
            let n = d.node as usize;
            let delta = self.nodes[n].rest.rotation.conjugate() * pose[n].rotation;
            let off = Quat::from_xyzw(d.x, d.y, d.z, d.w).conjugate() * delta;
            let angle = 2.0 * atan2(Vec3::new(off.x, off.y, off.z).length(), off.w.abs());
            *slot += smoothstep01(1.0 - angle / d.cone);
        }
    }

    // Walk only the two aim chains. Applying each TRS to the point preserves
    // non-uniform scales and reads earlier drivers without stale FK matrices.
    fn position_and_parent_rotation(&self, pose: &[Trs], node: usize) -> (Vec3, Quat) {
        let mut position = pose[node].translation;
        let mut rotation = Quat::IDENTITY;
        let mut parent = self.nodes[node].parent;
        while parent != NONE {
            let p = pose[parent as usize];
            position = p.transform_point(position);
            rotation = p.rotation * rotation;
            parent = self.nodes[parent as usize].parent;
        }
        (position, unit(rotation))
    }
}
