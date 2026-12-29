use glam::{Mat4, Vec3};

/// Whether a bind's axes are independent, regardless of its units or
/// dequantization scale. A tiny determinant alone does not mean singular.
pub fn valid_bind(bind: Mat4) -> bool {
    let axes = [bind.x_axis, bind.y_axis, bind.z_axis]
        .map(|v| v.truncate().as_dvec3().normalize_or_zero());
    bind.is_finite()
        && glam::DMat3::from_cols(axes[0], axes[1], axes[2])
            .determinant()
            .abs()
            > 1e-6
}

/// The joints of `count` that move a vertex and each one's share of it: linear
/// blend skinning's one rule, which `skinning.wgsl` keeps too. Weights count
/// for their part of their sum, and a joint past the last is the last. `None`
/// for a vertex without weights or joints, which stays where it is.
pub fn shares(
    joints: &[u16; 4],
    weights: &[f32; 4],
    count: usize,
) -> Option<impl Iterator<Item = (usize, f32)>> {
    let total: f32 = weights.iter().sum();
    let last = count.checked_sub(1).filter(|_| total >= 1e-6)?;
    let each = joints.map(usize::from).into_iter().zip(*weights);
    Some(
        each.filter(|&(_, w)| w != 0.0)
            .map(move |(j, w)| (j.min(last), w / total)),
    )
}

/// The weighted joint matrices of one vertex, from the pose's `palette`: the
/// shaders' `skin_matrix`.
pub fn skin_matrix(joints: &[u16; 4], weights: &[f32; 4], palette: &[Mat4]) -> Mat4 {
    shares(joints, weights, palette.len()).map_or(Mat4::IDENTITY, |of| {
        of.fold(Mat4::ZERO, |m, (j, w)| m + palette[j] * w)
    })
}

/// `p` moved by its vertex's [`skin_matrix`], with half the arithmetic. `None`
/// for a vertex without weights or joints, which stays in the bind pose: `p`,
/// where `palette` takes the bind pose's points.
pub fn skin_point(
    p: Vec3,
    joints: &[u16; 4],
    weights: &[f32; 4],
    palette: &[Mat4],
) -> Option<Vec3> {
    let of = shares(joints, weights, palette.len())?;
    Some(of.fold(Vec3::ZERO, |at, (j, w)| {
        at + palette[j].transform_point3(p) * w
    }))
}

/// The WGSL that skins and morphs a vertex from the palette, the morph deltas
/// and the baked clips, data textures in bind group `group`.
pub fn palette_wgsl(group: u32) -> String {
    concat!(
        wgsl!("skinning.wgsl"),
        wgsl!("morphing.wgsl"),
        wgsl!("skin_storage.wgsl")
    )
    .replace("SKIN_GROUP", &group.to_string())
}
