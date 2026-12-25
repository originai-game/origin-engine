//! A `file.model` creature as glTF: og-shape grows the plan
//! `og.procgen.creature` takes, and this writes its skeleton as nodes, its
//! parts as one skinned mesh's primitives, its rest pose as the skin and its
//! paint as each painted part's own copy of its material.
use super::plant_model::{Embedded, Slot, png};
use super::skinned::bind;
use super::*;
use crate::cook::source_schemas::{desc::Desc, world::model as input};
use og_api::wire::CreatureDesc;
use og_shape::generators::creature::{Grown, Maps, creature};

pub(super) fn grow(
    name: &str,
    c: &Desc<CreatureDesc, input::CreatureLook>,
) -> Result<Grown, String> {
    creature(&og_generation::creature_plan(c.0.clone()))
        .map_err(|e| format!("creature '{name}': {e}"))
}

/// Its parts, each with the material the look names for it.
pub(super) fn mesh(
    name: &str,
    grown: &Grown,
    look: &input::CreatureLook,
    named: &BTreeMap<String, usize>,
    materials: &mut Vec<serde_json::Value>,
    embedded: &mut Vec<Embedded>,
    bin: &mut Bin,
) -> Result<serde_json::Value, String> {
    for part in look.materials.keys() {
        if part.is_empty() || !grown.parts.iter().any(|p| p.name == *part) {
            return Err(format!("creature '{name}' has no part '{part}'"));
        }
    }
    let mut primitives = Vec::with_capacity(grown.parts.len());
    for p in &grown.parts {
        let wanted = if p.name.is_empty() {
            look.material.as_ref()
        } else {
            look.materials.get(&p.name)
        };
        let mut material = wanted.map_or(Ok(usize::MAX), |m| {
            named
                .get(m)
                .copied()
                .ok_or_else(|| format!("'{m}' is not a material defined above creature '{name}'"))
        })?;
        if let Some(maps) = &p.maps {
            material = paint(name, &p.name, maps, material, materials, embedded, bin)?;
        }
        let mut primitive = write_primitive(bin, &p.mesh, material, None);
        bind(bin, &mut primitive, &p.joints, &p.weights);
        primitives.push(primitive);
    }
    Ok(serde_json::json!({ "name": name, "primitives": primitives }))
}

/// A copy of material `from` that carries a part's paint, its colour the
/// material's times the paint's.
fn paint(
    name: &str,
    part: &str,
    maps: &Maps,
    from: usize,
    materials: &mut Vec<serde_json::Value>,
    embedded: &mut Vec<Embedded>,
    bin: &mut Bin,
) -> Result<usize, String> {
    let part = if part.is_empty() { "body" } else { part };
    let mut own = materials
        .get(from)
        .cloned()
        .unwrap_or_else(|| serde_json::json!({ "pbrMetallicRoughness": {} }));
    let pbr = &own["pbrMetallicRoughness"];
    if [
        &pbr["baseColorTexture"],
        &pbr["metallicRoughnessTexture"],
        &own["normalTexture"],
    ]
    .iter()
    .any(|t| !t.is_null())
    {
        return Err(format!(
            "creature '{name}' paints its {part}: that part's material carries no maps of its own"
        ));
    }
    own["name"] = format!("{name}-{part}").into();
    // The painted map is the roughness and the metalness themselves.
    own["pbrMetallicRoughness"]["roughnessFactor"] = 1.into();
    own["pbrMetallicRoughness"]["metallicFactor"] = 1.into();
    if own["alphaMode"].is_null() && maps.color.iter().skip(3).step_by(4).any(|a| *a < 255) {
        own["alphaMode"] = "BLEND".into();
    }
    materials.push(own);
    let material = materials.len() - 1;
    for (slot, rgba, what) in [
        (Slot::Colour, &maps.color, "colour"),
        (Slot::Normal, &maps.normal, "normal"),
        (Slot::Finish, &maps.orm, "finish"),
    ] {
        embedded.push(Embedded {
            view: png(bin, rgba, [maps.side; 2], &format!("{part} {what}"))?,
            material,
            slot,
        });
    }
    Ok(material)
}
