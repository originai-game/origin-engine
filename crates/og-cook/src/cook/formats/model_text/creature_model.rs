//! A `file.model` creature as glTF: og-shape grows the plan
//! `og.procgen.creature` takes, and this writes its skeleton as nodes, its
//! parts as one skinned mesh's primitives, its rest pose as the skin and its
//! paint as each painted part's own copy of its material.
use super::plant_model::Embedded;
use super::skinned::bind;
use super::*;
use crate::cook::source_schemas::{desc::Desc, world::model as input};
use og_api::wire::CreatureDesc;
use og_shape::generators::creature::{Grown, creature};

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
            let part = if p.name.is_empty() { "body" } else { &p.name };
            if materials.get(material).is_some_and(super::surface::mapped) {
                return Err(format!(
                    "creature '{name}' paints its {part}: that part's material carries no maps of its own"
                ));
            }
            material = super::surface::paint(
                &format!("{name}-{part}"),
                maps,
                material,
                materials,
                embedded,
                bin,
            )?;
        }
        let mut primitive = write_primitive(bin, &p.mesh, material, None);
        bind(bin, &mut primitive, &p.joints, &p.weights);
        primitives.push(primitive);
    }
    Ok(serde_json::json!({ "name": name, "primitives": primitives }))
}
