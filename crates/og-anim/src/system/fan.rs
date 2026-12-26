//! `og.Fan`: a row of bones shares the turn between two others, as flight
//! feathers do the one between a bird's shoulder and its hand. It keeps
//! nothing from tick to tick.

use super::constraints::resolve_bone;
use super::*;
use og_core::math::{quat_from_axis_angle, quat_slerp};

/// How `node` is turned in model space, by what each node is turned in its
/// parent.
fn turned(w: &Work, node: u32, local: impl Fn(u32) -> Quat) -> Quat {
    let mut q = local(node);
    let mut at = w.asset.nodes[node as usize].parent;
    while at != NONE {
        q = local(at) * q;
        at = w.asset.nodes[at as usize].parent;
    }
    q
}

/// Turns the bones `f` names on `w`, from the pose it finds the two in.
pub(super) fn step(w: &mut Work, f: &Fan) -> Result<()> {
    let first = resolve_bone(w, &f.bone, f.joint, "og.Fan.joint")?;
    let joints = &w.asset.skins[w.skeleton.skin as usize].joints;
    let row = joints
        .iter()
        .position(|&j| j == first)
        .and_then(|at| joints.get(at..at + f.bones as usize))
        .ok_or_else(|| {
            invalid(format!(
                "og.Fan: fewer than {} bones from '{}' on",
                f.bones, w.asset.nodes[first as usize].name
            ))
        })?
        .to_vec();
    let from = resolve_bone(w, &f.from, 0, "og.Fan.from")?;
    let to = if f.to == Str64::default() {
        from
    } else {
        resolve_bone(w, &f.to, 0, "og.Fan.to")?
    };
    let rest = |n: u32| w.asset.nodes[n as usize].rest.rotation;
    let pose = |n: u32| w.pose.nodes[n as usize].rotation;
    // How far each of the two is turned from rest.
    let by = |n: u32| turned(w, n, pose) * turned(w, n, rest).conjugate();
    let (a, b) = (by(from), by(to));
    let axis = f.axis.normalize_or(Vec3::Y);
    let last = (row.len() - 1).max(1) as f32;
    let locals: Vec<Quat> = row
        .iter()
        .enumerate()
        .map(|(i, &n)| {
            let t = if row.len() > 1 { i as f32 / last } else { 0.5 };
            let open = quat_from_axis_angle(axis, f.spread * (t - 0.5));
            let wants = quat_slerp(a, b, t) * open * turned(w, n, rest);
            let parent = w.asset.nodes[n as usize].parent;
            let above = if parent == NONE {
                Quat::IDENTITY
            } else {
                turned(w, parent, pose)
            };
            quat_slerp(pose(n), unit(above.conjugate() * wants), f.weight)
        })
        .collect();
    for (n, q) in row.into_iter().zip(locals) {
        w.pose.nodes[n as usize].rotation = q;
    }
    Ok(())
}
