//! The static model and its LOD surfaces do not depend on animation
//! samples. Only apply this projection to plain imported files. The
//! animation job, validation and diagnostics always use the full source.
use super::{GltfSource, Source};
use og_core::hash::StableHasher;
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};

/// No animation-based skin repair, generated models or user processing.
pub(super) fn geometry_key(s: &Source, g: &GltfSource) -> Option<[u8; 8]> {
    if g.doc.animations().len() == 0
        || s.authored_model.is_some()
        || g.skin_rig_hash.is_some()
        || s.fracture.is_some()
    {
        return None;
    }
    let spec = s.settings.model()?;
    if spec.options.relax_skin.unwrap_or(spec.skeleton.is_some())
        || spec.process.is_some()
        || !matches!(
            spec.source.rsplit('.').next(),
            Some("gltf" | "glb" | "fbx" | "bvh")
        )
    {
        return None;
    }
    let mut settings = s.settings.clone();
    // The imported data below covers the mesh, materials and maps. The
    // original file and its raw buffers include the motion we are isolating.
    settings.files.clear();
    let mut key = StableHasher::new();
    key.write_str("gltf-bind-geometry");
    key.write_str(&s.rel);
    key.write_u64(settings.hash());
    for image in &g.images {
        key.write_u64(image.stamp());
    }
    bind_data(&g.json, &g.buffers, &mut key)?;
    Some(key.finish().to_le_bytes())
}

fn index(n: &Value) -> Option<usize> {
    n.as_u64()?.try_into().ok()
}

/// Keep all render-facing declarations and the bytes they can address. An
/// accessor serving both a mesh and a sampler still belongs to the mesh.
/// Sparse accessors, instancing and unknown extensions take the full path.
fn bind_data(json: &Value, buffers: &[gltf::buffer::Data], key: &mut StableHasher) -> Option<()> {
    let mut root = json
        .as_object()?
        .iter()
        .map(|(k, v)| (k.as_str(), v))
        .collect::<BTreeMap<_, _>>();
    for name in ["extensionsRequired", "extensionsUsed"] {
        if let Some(names) = root.get(name) {
            for name in names.as_array()? {
                match name.as_str()? {
                    "KHR_lights_punctual" | "KHR_texture_transform" | "KHR_mesh_quantization" => {}
                    s if s.starts_with("KHR_materials_") => {}
                    _ => return None,
                }
            }
        }
    }
    // The format stores the number of takes, but never the curves.
    key.write_u64(root.remove("animations")?.as_array()?.len() as u64);
    let accessors = root.remove("accessors")?.as_array()?;
    let views = root.remove("bufferViews")?.as_array()?;
    root.remove("buffers")?;
    let mut kept = BTreeSet::new();
    for mesh in root.get("meshes")?.as_array()? {
        for prim in mesh.get("primitives")?.as_array()? {
            if let Some(i) = prim.get("indices") {
                kept.insert(index(i)?);
            }
            for attr in prim.get("attributes")?.as_object()?.values() {
                kept.insert(index(attr)?);
            }
            if let Some(targets) = prim.get("targets") {
                for target in targets.as_array()? {
                    for value in target.as_object()?.values() {
                        kept.insert(index(value)?);
                    }
                }
            }
        }
    }
    for skin in json["skins"].as_array().into_iter().flatten() {
        if let Some(i) = skin.get("inverseBindMatrices") {
            kept.insert(index(i)?);
        }
    }
    if json["nodes"]
        .as_array()?
        .iter()
        .any(|n| n["extensions"].get("EXT_mesh_gpu_instancing").is_some())
    {
        return None;
    }
    key.write(&serde_json::to_vec(&root).ok()?);
    let mut used = BTreeSet::new();
    for i in kept {
        let a = accessors.get(i)?;
        if a.get("sparse").is_some() {
            return None;
        }
        used.insert(index(a.get("bufferView")?)?);
        key.write_u64(i as u64);
        key.write(&serde_json::to_vec(a).ok()?);
    }
    key.write_u64(u64::MAX);
    for i in used {
        let v = views.get(i)?;
        let b = &buffers.get(index(v.get("buffer")?)?)?.0;
        let start = v.get("byteOffset").map_or(Some(0), index)?;
        let end = start.checked_add(index(v.get("byteLength")?)?)?;
        key.write_u64(i as u64);
        key.write(&serde_json::to_vec(v).ok()?);
        key.write(b.get(start..end)?);
    }
    Some(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn document() -> Value {
        json!({
            "meshes":[{"primitives":[{"attributes":{"POSITION":0},"targets":[{"POSITION":2}]}]}],
            "nodes":[{"mesh":0}],
            "skins":[{"inverseBindMatrices":3}],
            "buffers":[{"byteLength":4}],
            "bufferViews":[
                {"buffer":0,"byteLength":1},
                {"buffer":0,"byteOffset":1,"byteLength":1},
                {"buffer":0,"byteOffset":2,"byteLength":1},
                {"buffer":0,"byteOffset":3,"byteLength":1}
            ],
            "accessors":[{"bufferView":0},{"bufferView":1},{"bufferView":2},{"bufferView":3}],
            "animations":[{"samplers":[{"input":1,"output":0}]}]
        })
    }
    fn key(doc: &Value, b: [u8; 4]) -> Option<u64> {
        let mut h = StableHasher::new();
        bind_data(doc, &[gltf::buffer::Data(b.to_vec())], &mut h)?;
        Some(h.finish())
    }
    #[test]
    fn only_motion_data_is_independent_of_the_mesh() {
        let mut doc = document();
        let old = key(&doc, [1, 2, 3, 4]).unwrap();
        doc["animations"][0]["name"] = json!("revised");
        doc["accessors"][1]["count"] = json!(1);
        assert_eq!(key(&doc, [1, 7, 3, 4]), Some(old));
        // Joint bind, shared position and morph views still invalidate.
        for bytes in [[5, 2, 3, 4], [1, 2, 5, 4], [1, 2, 3, 5]] {
            assert_ne!(key(&doc, bytes).unwrap(), old);
        }
        doc["nodes"][0]["translation"] = json!([1, 0, 0]);
        assert_ne!(key(&doc, [1, 2, 3, 4]).unwrap(), old);
    }
    #[test]
    fn fall_back_for_unmodelled_accessor_dependencies() {
        let mut doc = document();
        doc["extensionsUsed"] = json!(["EXT_mesh_gpu_instancing"]);
        assert_eq!(key(&doc, [1, 2, 3, 4]), None);
        doc["extensionsUsed"] = json!([]);
        doc["accessors"][2]["sparse"] = json!({});
        assert_eq!(key(&doc, [1, 2, 3, 4]), None);
    }
}
