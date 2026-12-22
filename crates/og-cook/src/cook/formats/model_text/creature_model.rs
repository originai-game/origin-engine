//! A `file.model` creature as glTF: og-shape grows the plan
//! `og.procgen.creature` takes, and this writes its skeleton as nodes, its
//! parts as one skinned mesh's primitives and its rest pose as the skin.
use super::*;
use crate::cook::source_schemas::{desc::Desc, world::model as input};
use og_api::wire::CreatureDesc;
use og_shape::generators::creature::{Grown, Joint, creature};

pub(super) fn grow(
    name: &str,
    c: &Desc<CreatureDesc, input::CreatureLook>,
) -> Result<Grown, String> {
    creature(&og_generation::creature_plan(c.0.clone()))
        .map_err(|e| format!("creature '{name}': {e}"))
}

/// A bone's node, at its joint in its parent's frame, and that parent.
pub(super) fn joint(grown: &Grown, j: &Joint) -> (serde_json::Value, Option<usize>) {
    let from = j.parent.map_or(DVec3::ZERO, |p| grown.skeleton[p].head);
    let at = Placement {
        position: j.head - from,
        ..Placement::default()
    };
    (node(&j.name, &at), j.parent)
}

/// The skin of a skeleton whose nodes start at `first`. Rest rotations are
/// none, so each inverse bind only takes its joint's place back.
pub(super) fn skin(name: &str, grown: &Grown, first: usize, bin: &mut Bin) -> serde_json::Value {
    let binds: Vec<[f32; 16]> = grown
        .skeleton
        .iter()
        .map(|j| glam::Mat4::from_translation(-j.head.as_vec3()).to_cols_array())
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

/// Its parts, each with the material the look names for it.
pub(super) fn mesh(
    name: &str,
    grown: &Grown,
    look: &input::CreatureLook,
    materials: &BTreeMap<String, usize>,
    bin: &mut Bin,
) -> Result<serde_json::Value, String> {
    for part in look.materials.keys() {
        if part.is_empty() || !grown.parts.iter().any(|p| p.name == *part) {
            return Err(format!("creature '{name}' has no part '{part}'"));
        }
    }
    let mut primitives = Vec::with_capacity(grown.parts.len());
    for p in &grown.parts {
        let named = if p.name.is_empty() {
            look.material.as_ref()
        } else {
            look.materials.get(&p.name)
        };
        let material = named.map_or(Ok(usize::MAX), |m| {
            materials
                .get(m)
                .copied()
                .ok_or_else(|| format!("'{m}' is not a material defined above creature '{name}'"))
        })?;
        let mut primitive = write_primitive(bin, &p.mesh, material, None);
        primitive["attributes"]["JOINTS_0"] = bin
            .add(
                bytemuck::cast_slice(&p.joints),
                Some(34962),
                serde_json::json!({ "componentType": 5123, "count": p.joints.len(), "type": "VEC4" }),
            )
            .into();
        primitive["attributes"]["WEIGHTS_0"] = bin
            .add(
                bytemuck::cast_slice(&p.weights),
                Some(34962),
                serde_json::json!({ "componentType": 5126, "count": p.weights.len(), "type": "VEC4" }),
            )
            .into();
        primitives.push(primitive);
    }
    Ok(serde_json::json!({ "name": name, "primitives": primitives }))
}
