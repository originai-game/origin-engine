//! VRMC_node_constraint 1.0, evaluated on the assembled local pose, not clips.

use crate::{NONE, SkeletonAsset, Trs, rotation_arc, unit};
use og_bundle::format::node_constraint::{AIM, ROLL, ROTATION};
use og_core::{
    glam::{Quat, Vec3},
    math::quat_slerp,
};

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
                _ => unreachable!("validated constraint kind"),
            };
            pose[dst].rotation = unit(quat_slerp(rest, unit(target), c.weight));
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
