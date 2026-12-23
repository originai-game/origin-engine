//! A `file.model` human as glTF: og-shape shapes and dresses the person, and
//! this writes the head's surfaces, with their expressions as morph targets,
//! and the body's as two meshes on one skin.
use super::skinned::bind;
use super::*;
use crate::cook::formats::human_model::model;
use crate::cook::source_schemas::world::model as input;
use og_shape::generators::human::{Girths, Grown, Human, Part, human};

pub(super) fn grow(name: &str, d: &input::Human) -> Result<Grown, String> {
    let who = Human {
        height: d.height,
        sex: d.sex.unwrap_or(0.0),
        weight: d.weight.unwrap_or(0.0),
        girths: d.girths.as_ref().map(|g| Girths {
            bust: g.bust,
            waist: g.waist,
            hip: g.hip,
            thigh: g.thigh,
        }),
        face: d.face.clone(),
    };
    human(model()?, &who).map_err(|e| format!("human '{name}': {e}"))
}

/// Its meshes, each part with the material the item names for it.
pub(super) fn meshes(
    name: &str,
    grown: &Grown,
    look: &BTreeMap<String, String>,
    materials: &BTreeMap<String, usize>,
    bin: &mut Bin,
) -> Result<Vec<serde_json::Value>, String> {
    if let Some(part) = look
        .keys()
        .find(|k| !grown.parts.iter().any(|p| p.name == **k))
    {
        let known: Vec<&str> = grown.parts.iter().map(|p| p.name).collect();
        return Err(format!(
            "human '{name}' has no part '{part}'; it has {}",
            known.join(", ")
        ));
    }
    let shapes = &model()?.shape_names;
    let (head, body): (Vec<&Part>, Vec<&Part>) =
        grown.parts.iter().partition(|p| !p.expressions.is_empty());
    let mut out = Vec::new();
    for (label, parts) in [("head", head), ("body", body)] {
        let mut primitives = Vec::with_capacity(parts.len());
        for p in &parts {
            let material = look.get(p.name).map_or(Ok(usize::MAX), |m| {
                materials
                    .get(m)
                    .copied()
                    .ok_or_else(|| format!("'{m}' is not a material defined above human '{name}'"))
            })?;
            let mut primitive = write_primitive(bin, &p.mesh, material, None);
            bind(bin, &mut primitive, &p.joints, &p.weights);
            if !p.expressions.is_empty() {
                let targets: Vec<serde_json::Value> = p
                    .expressions
                    .iter()
                    .map(|e| {
                        serde_json::json!({
                            "POSITION": offsets(bin, &e.positions),
                            "NORMAL": offsets(bin, &e.normals)
                        })
                    })
                    .collect();
                primitive["targets"] = targets.into();
            }
            primitives.push(primitive);
        }
        let mut mesh = serde_json::json!({
            "name": format!("{name}-{label}"),
            "primitives": primitives
        });
        if parts.iter().any(|p| !p.expressions.is_empty()) {
            mesh["weights"] = vec![0.0; shapes.len()].into();
            mesh["extras"] = serde_json::json!({ "targetNames": shapes });
        }
        out.push(mesh);
    }
    Ok(out)
}

fn offsets(bin: &mut Bin, v: &[[f32; 3]]) -> usize {
    let bound = |pick: fn(f32, f32) -> f32| -> [f32; 3] {
        v.iter()
            .copied()
            .reduce(|a, b| std::array::from_fn(|i| pick(a[i], b[i])))
            .unwrap_or_default()
    };
    bin.add(
        bytemuck::cast_slice(v),
        None,
        serde_json::json!({
            "componentType": 5126, "count": v.len(), "type": "VEC3",
            "min": bound(f32::min), "max": bound(f32::max)
        }),
    )
}
