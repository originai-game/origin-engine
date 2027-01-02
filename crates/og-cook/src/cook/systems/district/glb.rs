//! A cell's streets, a building's storey or a road's meshes as one glTF
//! binary: a primitive per material.

use og_shape::generators::Mesh;

use super::build::Acc;
use super::parse::Material;
use crate::cook::model_text;
use crate::cook::vox::Bin;

pub(super) fn primitive(bin: &mut Bin, m: &Mesh, material: usize) -> serde_json::Value {
    let count = m.positions.len();
    let (mut lo, mut hi) = ([f32::MAX; 3], [f32::MIN; 3]);
    for p in &m.positions {
        for a in 0..3 {
            lo[a] = lo[a].min(p[a]);
            hi[a] = hi[a].max(p[a]);
        }
    }
    let mut add = |data: &[u8], ty: &str, extra: serde_json::Value| -> usize {
        let mut acc = serde_json::json!({ "componentType": 5126, "count": count, "type": ty });
        if let Some(o) = extra.as_object() {
            for (k, v) in o {
                acc[k] = v.clone();
            }
        }
        bin.add(data, Some(34962), acc)
    };
    let attributes = serde_json::json!({
        "POSITION": add(bytemuck::cast_slice(&m.positions), "VEC3", serde_json::json!({ "min": lo, "max": hi })),
        "NORMAL": add(bytemuck::cast_slice(&m.normals), "VEC3", serde_json::json!({})),
        "TEXCOORD_0": add(bytemuck::cast_slice(&m.uvs), "VEC2", serde_json::json!({})),
        "COLOR_0": add(bytemuck::cast_slice(&m.colors), "VEC4", serde_json::json!({})),
    });
    let indices = bin.add(
        bytemuck::cast_slice(&m.indices),
        Some(34963),
        serde_json::json!({ "componentType": 5125, "count": m.indices.len(), "type": "SCALAR" }),
    );
    serde_json::json!({ "attributes": attributes, "indices": indices, "material": material })
}

/// The glb of `acc`, its materials `materials` (each map named by asset
/// id, given to the glTF as `uri` makes it).
pub(crate) fn write(
    acc: &Acc,
    materials: &[&Material],
    uri: &dyn Fn(&str) -> String,
) -> Result<Vec<u8>, String> {
    let mut images = Vec::new();
    let mut mats = Vec::new();
    for m in materials {
        let mut fields = m.fields.clone();
        for id in [
            &mut fields.map,
            &mut fields.normal_map,
            &mut fields.metalness_map,
            &mut fields.ao_map,
        ]
        .into_iter()
        .flatten()
        {
            *id = uri(id);
        }
        let mut material = model_text::material(&m.name, &fields, &mut images, 0)
            .map_err(|e| format!("material `{}`: {e}", m.name))?;
        if m.metric_height {
            // All maps still tile together, while the surface's original v
            // stays in metres for grime, across every split and merged building.
            for path in [
                "/pbrMetallicRoughness/baseColorTexture",
                "/pbrMetallicRoughness/metallicRoughnessTexture",
                "/normalTexture",
                "/occlusionTexture",
            ] {
                if let Some(info) = material.pointer_mut(path) {
                    info["extensions"] = serde_json::json!({ "KHR_texture_transform": {
                        "scale": [1.0, 1.0 / m.tile[1]],
                        "offset": [0.0, if m.facade { 1.0 } else { 0.0 }],
                    }});
                }
            }
        }
        if m.window_rooms > 0 {
            material["extras"]["ogMaterial"]["windowRooms"] = m.window_rooms.into();
        }
        if m.kept {
            material["extras"]["ogMaterial"]["paintDetail"] = 1.0.into();
        }
        mats.push(material);
    }
    let index = |name: &str| {
        materials
            .iter()
            .position(|m| m.name == name)
            .expect("a used material")
    };
    let mut bin = Bin::default();
    let prims: Vec<serde_json::Value> = materials
        .iter()
        .filter_map(|m| acc.get(&m.name).map(|mesh| (m, mesh)))
        .filter(|(_, mesh)| !mesh.indices.is_empty())
        .map(|(m, mesh)| primitive(&mut bin, mesh, index(&m.name)))
        .collect();
    let mut json = serde_json::json!({
        "asset": { "version": "2.0", "generator": "og-cook type district" },
        "scene": 0,
        "scenes": [{ "nodes": [0] }],
        "nodes": [{ "name": "district", "mesh": 0 }],
        "meshes": [{ "name": "district", "primitives": prims }],
        "materials": mats,
    });
    if !images.is_empty() {
        let (imgs, texs) = model_text::textures(&images);
        json["images"] = imgs;
        json["textures"] = texs;
        json["samplers"] = serde_json::json!([{ "wrapS": 10497, "wrapT": 10497 }]);
    }
    let mut used = model_text::extensions_used(&json);
    let has_tex_transform = json["materials"].as_array().is_some_and(|ms| {
        ms.iter().any(|mat| {
            [
                "/pbrMetallicRoughness/baseColorTexture/extensions/KHR_texture_transform",
                "/pbrMetallicRoughness/metallicRoughnessTexture/extensions/KHR_texture_transform",
                "/normalTexture/extensions/KHR_texture_transform",
                "/occlusionTexture/extensions/KHR_texture_transform",
            ]
            .iter()
            .any(|p| mat.pointer(p).is_some())
        })
    });
    if has_tex_transform && !used.contains(&"KHR_texture_transform".to_string()) {
        used.push("KHR_texture_transform".into());
    }
    if !used.is_empty() {
        used.sort();
        json["extensionsUsed"] = used.into();
    }
    bin.finish(json)
}
