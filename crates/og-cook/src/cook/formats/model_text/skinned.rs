//! A grown body's skeleton and weights as glTF, whatever grew it.
use super::*;

/// A joint at rest: its name, its parent and its place. Rest rotations are
/// none.
pub(super) type Rest<'a> = (&'a str, Option<usize>, DVec3);

/// Joint `i`'s node, in its parent's frame, and that parent.
pub(super) fn joint(skeleton: &[Rest<'_>], i: usize) -> (serde_json::Value, Option<usize>) {
    let (name, parent, head) = skeleton[i];
    let from = parent.map_or(DVec3::ZERO, |p| skeleton[p].2);
    let at = Placement {
        position: head - from,
        ..Placement::default()
    };
    (node(name, &at), parent)
}

/// The skin of a skeleton whose nodes start at `first`: without rest
/// rotations each inverse bind only takes its joint's place back.
pub(super) fn skin(
    name: &str,
    skeleton: &[Rest<'_>],
    first: usize,
    bin: &mut Bin,
) -> serde_json::Value {
    let binds: Vec<[f32; 16]> = skeleton
        .iter()
        .map(|j| glam::Mat4::from_translation(-j.2.as_vec3()).to_cols_array())
        .collect();
    let at = bin.add(
        bytemuck::cast_slice(&binds),
        None,
        serde_json::json!({ "componentType": 5126, "count": binds.len(), "type": "MAT4" }),
    );
    serde_json::json!({
        "name": name,
        "skeleton": first,
        "joints": (first..first + binds.len()).collect::<Vec<_>>(),
        "inverseBindMatrices": at
    })
}

/// Adds a primitive's bones and their weights.
pub(super) fn bind(
    bin: &mut Bin,
    primitive: &mut serde_json::Value,
    joints: &[[u16; 4]],
    weights: &[[f32; 4]],
) {
    for (name, bytes, kind) in [
        ("JOINTS_0", bytemuck::cast_slice(joints), 5123),
        ("WEIGHTS_0", bytemuck::cast_slice(weights), 5126),
    ] {
        primitive["attributes"][name] = bin
            .add(
                bytes,
                Some(34962),
                serde_json::json!({ "componentType": kind, "count": joints.len(), "type": "VEC4" }),
            )
            .into();
    }
}
