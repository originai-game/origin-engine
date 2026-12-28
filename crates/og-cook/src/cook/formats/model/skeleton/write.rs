//! The skeleton, its skin and the cut surface as glTF. The file's own nodes,
//! materials and images keep their indices.
use super::super::plain;
use super::weigh::{Corner, Skin};
use super::{GltfSource, Rig, Surface};
use crate::cook::formats::anim::pose_shapes::{self, Follow, PoseShapes};
use glam::{DMat4, DVec3};
use serde_json::{Value, json};
use std::collections::BTreeMap;

/// Each vertex's part, for what evens weights out later: it stops where one
/// part ends.
pub(in crate::cook::formats::model) const PARTS: &str = "OG_skin_parts";

pub(super) fn write(
    src: &GltfSource,
    out: &mut plain::Out,
    s: &Surface,
    stand: DMat4,
    rig: &Rig,
    skin: &Skin,
) -> Result<(), String> {
    let first = src.doc.nodes().len();
    for (i, bone) in rig.bones.iter().enumerate() {
        let from = bone.parent.map_or(DVec3::ZERO, |p| rig.bones[p].head);
        let children: Vec<usize> = (0..rig.bones.len())
            .filter(|&c| rig.bones[c].parent == Some(i))
            .map(|c| first + c)
            .collect();
        let mut node = json!({
            "name": bone.name,
            "translation": (bone.head - from).as_vec3().to_array(),
        });
        if !children.is_empty() {
            node["children"] = json!(children);
        }
        out.list("nodes").push(node);
    }
    let taken: Vec<&str> = src
        .doc
        .nodes()
        .filter_map(|n| n.name())
        .filter(|n| rig.bones.iter().any(|b| b.name == *n))
        .collect();
    if !taken.is_empty() {
        return Err(format!(
            "skeleton: the model has nodes named as its bones are: {}; rename them",
            taken.join(", ")
        ));
    }
    let roots: Vec<Value> = (0..rig.bones.len())
        .filter(|&i| rig.bones[i].parent.is_none())
        .map(|i| json!(first + i))
        .collect();
    let scene = src.doc.default_scene().map_or(0, |s| s.index());
    match out.json["scenes"][scene]["nodes"].as_array_mut() {
        Some(nodes) => nodes.extend(roots),
        None => return Err("skeleton: the model has no scene to put its skeleton in".into()),
    }

    // A skin for each way a node places its mesh.
    let all = super::worlds(src);
    let worlds: BTreeMap<usize, DMat4> = s
        .pieces
        .iter()
        .map(|p| (p.node, stand * all[p.node]))
        .collect();
    let mut skins: Vec<(DMat4, usize)> = Vec::new();
    let mut meshes = std::collections::BTreeSet::new();
    let mut own_mesh = BTreeMap::new();
    for (&node, m) in &worlds {
        let at = match skins.iter().find(|k| k.0 == *m) {
            Some(k) => k.1,
            None => {
                let inverse: Vec<f32> = rig
                    .bones
                    .iter()
                    .flat_map(|b| {
                        (DMat4::from_translation(-b.head) * *m)
                            .as_mat4()
                            .to_cols_array()
                    })
                    .collect();
                let accessor =
                    out.accessor(&json!({"type":"MAT4"}), &inverse, 16, 5126, false, None);
                let joints: Vec<usize> = (first..first + rig.bones.len()).collect();
                let list = out.list("skins");
                list.push(
                    json!({"joints": joints, "skeleton": first, "inverseBindMatrices": accessor}),
                );
                skins.push((*m, list.len() - 1));
                list.len() - 1
            }
        };
        out.json["nodes"][node]["skin"] = json!(at);
        // Two places of one mesh are two people's.
        let mesh = src
            .doc
            .nodes()
            .nth(node)
            .and_then(|n| n.mesh())
            .expect("a piece's node has a mesh")
            .index();
        let mesh = if meshes.insert(mesh) {
            mesh
        } else {
            let copy = src.json["meshes"][mesh].clone();
            let list = out.list("meshes");
            list.push(copy);
            let at = list.len() - 1;
            out.json["nodes"][node]["mesh"] = json!(at);
            at
        };
        own_mesh.insert(node, mesh);
    }

    for (n, piece) in s.pieces.iter().enumerate() {
        let mut index = vec![u32::MAX; skin.corners.len()];
        let mut used: Vec<&Corner> = Vec::new();
        let mut corners: Vec<u32> = Vec::new();
        for &c in skin.triangles[n].iter().flatten() {
            if index[c as usize] == u32::MAX {
                index[c as usize] = used.len() as u32;
                used.push(&skin.corners[c as usize]);
            }
            corners.push(index[c as usize]);
        }
        debug_assert!(used.iter().all(|c| c.piece == n));
        let mesh = own_mesh[&piece.node];
        let mut p = out.json["meshes"][mesh]["primitives"][piece.primitive].clone();
        let view = out.view(bytemuck::cast_slice(&corners));
        let accessors = out.list("accessors");
        accessors.push(
            json!({"bufferView":view,"componentType":5125,"type":"SCALAR","count":corners.len()}),
        );
        p["indices"] = json!(accessors.len() - 1);
        let turn = worlds[&piece.node].inverse();
        let mut remap = |attrs: &mut Value, base: bool| -> Result<(), String> {
            for (name, id) in attrs.as_object_mut().into_iter().flatten() {
                let at = id.as_u64().ok_or("skeleton: a bad attribute")? as usize;
                let (values, width) = plain::read_accessor(&src.json, &src.buffers, at)?;
                let paint = name.starts_with("TEXCOORD_");
                let mut to = Vec::with_capacity(width * used.len());
                for c in &used {
                    if let Some(n) = c.normal.filter(|_| base && name == "NORMAL") {
                        let n = turn.transform_vector3(n).normalize_or(DVec3::Y);
                        to.extend(n.as_vec3().to_array());
                        continue;
                    }
                    let v = if paint { c.paint } else { c.source } as usize * width;
                    to.extend_from_slice(
                        values
                            .get(v..v + width)
                            .ok_or_else(|| format!("skeleton: a short {name} accessor"))?,
                    );
                }
                let like = json!({"type": src.json["accessors"][at]["type"]});
                *id = json!(out.accessor(&like, &to, width, 5126, name == "POSITION", None));
            }
            Ok(())
        };
        remap(&mut p["attributes"], true)?;
        for target in p
            .get_mut("targets")
            .and_then(Value::as_array_mut)
            .into_iter()
            .flatten()
        {
            remap(target, false)?;
        }
        let joints: Vec<[u16; 4]> = used.iter().map(|c| c.joints).collect();
        let weights: Vec<f32> = used.iter().flat_map(|c| c.weights).collect();
        let part: Vec<f32> = used.iter().map(|c| f32::from(c.part)).collect();
        let view = out.view(bytemuck::cast_slice(&joints));
        let accessors = out.list("accessors");
        accessors.push(
            json!({"bufferView":view,"componentType":5123,"type":"VEC4","count":joints.len()}),
        );
        p["attributes"]["JOINTS_0"] = json!(accessors.len() - 1);
        p["attributes"]["WEIGHTS_0"] =
            json!(out.accessor(&json!({"type":"VEC4"}), &weights, 4, 5126, false, None));
        p["extensions"][PARTS] = json!({
            "accessor": out.accessor(&json!({"type":"SCALAR"}), &part, 1, 5126, false, None)
        });
        out.json["meshes"][mesh]["primitives"][piece.primitive] = p;
    }

    // A raised arm lifts its collarbone.
    let mut shapes = PoseShapes::default();
    for limb in rig
        .limbs
        .iter()
        .take(if rig.person.is_some() { 2 } else { 0 })
    {
        let arm = limb.bones[0];
        shapes.follows.push(Follow {
            node: first
                + rig.bones[arm]
                    .parent
                    .expect("an arm hangs from its collarbone"),
            source: first + arm,
            share: og_shape::generators::human::COLLARBONE,
            rest: (limb.line[1] - limb.line[0])
                .normalize_or(DVec3::NEG_Y)
                .as_vec3()
                .to_array(),
            up: [0.0, 1.0, 0.0],
        });
    }
    out.json["extensions"][pose_shapes::EXTENSION] =
        serde_json::to_value(&shapes).map_err(|e| e.to_string())?;
    if rig.person.is_none() {
        out.json["extensions"][PARTS] = json!({ "person": false });
    }
    for name in [PARTS, pose_shapes::EXTENSION] {
        let used = out.list("extensionsUsed");
        if !used.iter().any(|v| v == name) {
            used.push(json!(name));
        }
    }
    Ok(())
}
