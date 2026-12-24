//! What a model import makes of its file's scene: the one node it names
//! ([`pick`]), its pivot and height ([`normalize`]) and its stated
//! orientation (`front: '-x', up: '+y'`): the file's axes that are the
//! object's front (its nose, the way it travels) and its up, turned in the cook to the
//! engine's +Z and +Y, as other engines' importers take
//! a forward and an up axis. A generated or bought model often faces
//! another way; the game then places it as authored, with no turn of its
//! own.
//!
//! The source's glTF is rewritten before anything reads it (the fracture
//! cut, the load, the animation and LOD bakes): each scene's roots go
//! under one new node holding the turn, so meshes, skins, animations and
//! fracture chunks all turn together and no index the file holds moves.
//! The axes read as `og process place --front/--up` reads them.

use crate::cook::source_schemas::world::import::EmissiveScale;
use og_shape_tools::Axis;
use serde_json::{Value, json};
use std::collections::BTreeMap;

/// The node the turn is held in.
pub const NODE: &str = "og:orient";

/// The model's stated front and up (`None`: it faces as authored). Either
/// may be left out: up defaults to +y; with only up,
/// the front is the smallest turn's (`+z`, or `-y` for a `+z` up, `+y`
/// for a `-z` up, as `og process place --z-up`).
pub fn from_input(
    input: Option<&crate::cook::source_schemas::world::import::Model>,
) -> Result<Option<(Axis, Axis)>, String> {
    let Some(d) = input else {
        return Ok(None);
    };
    let axis = |a: &crate::cook::source_schemas::world::import::Axis| {
        use crate::cook::source_schemas::world::import::Axis as Input;
        match a {
            Input::X => Axis::PosX,
            Input::NegX => Axis::NegX,
            Input::Y => Axis::PosY,
            Input::NegY => Axis::NegY,
            Input::Z => Axis::PosZ,
            Input::NegZ => Axis::NegZ,
        }
    };
    let import = og_shape_tools::Import {
        front: d.front.as_ref().map(axis),
        up: d.up.as_ref().map(axis),
        ..Default::default()
    };
    import.turns().then(|| import.orientation()).transpose()
}

/// The rotation taking `front` to +Z and `up` to +Y, as a glTF quaternion
/// (x, y, z, w). Right-handed: the side is up × front, to +X.
pub fn rotation(front: Axis, up: Axis) -> [f32; 4] {
    let v = |a: Axis| {
        let d = a.vector();
        glam::Vec3::new(d.x as f32, d.y as f32, d.z as f32)
    };
    let (f, u) = (v(front), v(up));
    let side = u.cross(f);
    let turn = glam::Mat3::from_cols(side, u, f).transpose();
    glam::Quat::from_mat3(&turn).normalize().to_array()
}

/// Wraps each scene's roots under a wrapper node produced by `make_wrapper`,
/// preserving existing node/mesh/skin indices, and re-packs as `.gltf` or `.glb`.
fn wrap_scene_roots(
    bytes: &[u8],
    context: &str,
    multi_scene_reason: &str,
    make_wrapper: impl Fn(Vec<Value>) -> Value,
) -> Result<Vec<u8>, String> {
    let (text, bin) = super::plain::chunks(bytes)?;
    let mut json: Value =
        serde_json::from_slice(text).map_err(|e| format!("glTF: {e} ({context})"))?;
    let nodes = json["nodes"].as_array().map_or(0, Vec::len);
    // The roots of each scene; a file without scenes is one scene of the
    // nodes no node holds.
    let mut scenes: Vec<Vec<Value>> = match json.get("scenes").and_then(Value::as_array) {
        Some(s) => s
            .iter()
            .map(|s| s["nodes"].as_array().cloned().unwrap_or_default())
            .collect(),
        None => {
            let mut held = vec![false; nodes];
            for n in json["nodes"].as_array().into_iter().flatten() {
                for c in n["children"].as_array().into_iter().flatten() {
                    if let Some(c) = c.as_u64().filter(|&c| (c as usize) < nodes) {
                        held[c as usize] = true;
                    }
                }
            }
            vec![(0..nodes).filter(|&n| !held[n]).map(|n| json!(n)).collect()]
        }
    };
    // A node has one parent: two scenes sharing a root cannot both hold it
    // under their own wrapper.
    let mut seen = std::collections::BTreeSet::new();
    for r in scenes.iter().flatten() {
        if !seen.insert(r.as_u64()) {
            return Err(format!(
                "glTF: node {r} is a root of more than one scene; {multi_scene_reason}"
            ));
        }
    }
    if json.get("nodes").and_then(Value::as_array).is_none() {
        json["nodes"] = json!([]);
    }
    let list = json["nodes"].as_array_mut().expect("an array");
    let mut wrappers = Vec::new();
    for roots in scenes.drain(..) {
        list.push(make_wrapper(roots));
        wrappers.push(list.len() - 1);
    }
    match json.get_mut("scenes").and_then(Value::as_array_mut) {
        Some(s) => {
            for (scene, w) in s.iter_mut().zip(&wrappers) {
                scene["nodes"] = json!([w]);
            }
        }
        None => {
            json["scenes"] = json!([{ "nodes": [wrappers[0]] }]);
            json["scene"] = json!(0);
        }
    }
    pack_glb_chunks(&json, bin, bytes.starts_with(b"glTF"))
}

/// Scale emission before any atlas, LOD or fracture bake reads the source: every material by
/// one number, or the named ones each by its own. A scale of 0 drops the material's emission
/// and its map. Keep all indices stable: other materials may share the same image.
pub fn scale_emission(bytes: &[u8], scale: &EmissiveScale) -> Result<Vec<u8>, String> {
    let (text, bin) = super::plain::chunks(bytes)?;
    let mut doc: Value = serde_json::from_slice(text).map_err(|e| format!("glTF: {e}"))?;
    let valid = |k: f32| {
        (k.is_finite() && k >= 0.0)
            .then_some(k)
            .ok_or_else(|| format!("emissiveScale {k} must be a finite number, 0 or more"))
    };
    let mut named = match scale {
        EmissiveScale::All(k) => {
            valid(*k)?;
            None
        }
        EmissiveScale::ByMaterial(by) => Some(
            by.iter()
                .map(|(name, k)| valid(*k).map(|k| (name.as_str(), (k, false))))
                .collect::<Result<BTreeMap<_, _>, _>>()?,
        ),
    };
    let mut names = Vec::new();
    let mut strengthened = false;
    if let Some(materials) = doc.get_mut("materials").and_then(Value::as_array_mut) {
        for m in materials.iter_mut().filter_map(Value::as_object_mut) {
            let name = m.get("name").and_then(Value::as_str).unwrap_or_default();
            names.push(name.to_owned());
            let k = match (&mut named, scale) {
                (Some(named), _) => match named.get_mut(name) {
                    Some((k, used)) => {
                        *used = true;
                        *k
                    }
                    None => continue,
                },
                (None, EmissiveScale::All(k)) => *k,
                (None, EmissiveScale::ByMaterial(_)) => unreachable!(),
            };
            if k == 0.0 {
                m.remove("emissiveFactor");
                m.remove("emissiveTexture");
                if let Some(ext) = m.get_mut("extensions").and_then(Value::as_object_mut) {
                    ext.remove("KHR_materials_emissive_strength");
                }
            } else if k != 1.0 && m.contains_key("emissiveFactor") {
                let ext = m
                    .entry("extensions")
                    .or_insert_with(|| json!({}))
                    .as_object_mut()
                    .ok_or("glTF: material extensions must be an object")?;
                let strength = ext
                    .get("KHR_materials_emissive_strength")
                    .and_then(|e| e.get("emissiveStrength"))
                    .and_then(Value::as_f64)
                    .unwrap_or(1.0);
                ext.insert(
                    "KHR_materials_emissive_strength".into(),
                    json!({ "emissiveStrength": strength * f64::from(k) }),
                );
                strengthened = true;
            }
        }
    }
    if let Some((name, _)) = named.iter().flatten().find(|(_, (_, used))| !used) {
        return Err(format!(
            "emissiveScale names material `{name}`; the model has {}",
            names.join(", ")
        ));
    }
    if strengthened {
        let used = doc
            .as_object_mut()
            .ok_or("glTF: the document must be an object")?
            .entry("extensionsUsed")
            .or_insert_with(|| json!([]))
            .as_array_mut()
            .ok_or("glTF: extensionsUsed must be an array")?;
        if !used.iter().any(|e| e == "KHR_materials_emissive_strength") {
            used.push(json!("KHR_materials_emissive_strength"));
        }
    }
    pack_glb_chunks(&doc, bin, bytes.starts_with(b"glTF"))
}

fn pack_glb_chunks(json: &Value, bin: Option<Vec<u8>>, was_glb: bool) -> Result<Vec<u8>, String> {
    let text = serde_json::to_vec(json).map_err(|e| e.to_string())?;
    if bin.is_none() && !was_glb {
        return Ok(text);
    }
    Ok(og_interop::gltf::write::pack(
        &text,
        &bin.unwrap_or_default(),
    ))
}

/// The glTF (a `.glb`'s bytes or a `.gltf`'s text) with each scene's roots
/// under one node turning `front` to +Z and `up` to +Y.
pub fn apply(bytes: &[u8], front: Axis, up: Axis) -> Result<Vec<u8>, String> {
    let rotation = rotation(front, up);
    wrap_scene_roots(
        bytes,
        "orienting the model",
        "front and up turn each scene's roots, so a node can be in one scene only",
        |roots| json!({ "name": NODE, "rotation": rotation, "children": roots }),
    )
}

/// The node a picked node is held in.
pub const PICK_NODE: &str = "og:pick";

/// The glTF with one scene of one node, `name`, its children under it and its
/// own origin at the model's: a file of plants laid side by side gives one of
/// them, standing on its root. It keeps its world turn and scale. The nodes,
/// meshes and materials nothing under it uses go, so nothing cooks them.
pub fn pick(bytes: &[u8], name: &str) -> Result<Vec<u8>, String> {
    let (text, bin) = super::plain::chunks(bytes)?;
    let mut json: Value =
        serde_json::from_slice(text).map_err(|e| format!("glTF: {e} (picking node `{name}`)"))?;
    let gltf = gltf::Gltf::from_slice_without_validation(bytes)
        .map_err(|e| format!("glTF: {e} (picking node `{name}`)"))?;
    let mut found = gltf.nodes().filter(|n| n.name() == Some(name));
    let Some(node) = found.next() else {
        let names: Vec<_> = gltf
            .nodes()
            .filter(|n| n.mesh().is_some())
            .filter_map(|n| n.name().map(str::to_owned))
            .collect();
        return Err(format!(
            "node names `{name}`; the file's meshes are at {}",
            names.join(", ")
        ));
    };
    if found.next().is_some() {
        return Err(format!("node names `{name}`, which several nodes share"));
    }
    // Where its parents put it, less where it stands.
    let parent_of = |i: usize| gltf.nodes().find(|p| p.children().any(|c| c.index() == i));
    let mut above = glam::Mat4::IDENTITY;
    let mut at = parent_of(node.index());
    while let Some(p) = at {
        above = glam::Mat4::from_cols_array_2d(&p.transform().matrix()) * above;
        at = parent_of(p.index());
    }
    let own = above * glam::Mat4::from_cols_array_2d(&node.transform().matrix());
    let hold = glam::Mat4::from_translation(-own.w_axis.truncate()) * above;

    // What it reaches, each list in the file's order.
    let level_ids = |v: &Value| -> Vec<usize> {
        let ids = v["extensions"]["MSFT_lod"]["ids"].as_array();
        ids.into_iter().flatten().filter_map(index).collect()
    };
    let mut nodes = std::collections::BTreeSet::new();
    let mut todo = vec![node.index()];
    while let Some(i) = todo.pop() {
        if !nodes.insert(i) {
            continue;
        }
        let n = &json["nodes"][i];
        if n.get("skin").is_some() {
            return Err(format!(
                "node `{name}` holds a skinned mesh, which its skeleton elsewhere in the file places; import the whole file"
            ));
        }
        todo.extend(
            n["children"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(index),
        );
        todo.extend(level_ids(n));
    }
    let meshes: std::collections::BTreeSet<usize> = nodes
        .iter()
        .filter_map(|&i| index(&json["nodes"][i]["mesh"]))
        .collect();
    if meshes.is_empty() {
        return Err(format!("node `{name}` holds no mesh"));
    }
    let mut materials = std::collections::BTreeSet::new();
    let mut todo = Vec::new();
    for prim in meshes.iter().flat_map(|&m| {
        json["meshes"][m]["primitives"]
            .as_array()
            .into_iter()
            .flatten()
    }) {
        todo.extend(index(&prim["material"]));
        let variants = prim["extensions"]["KHR_materials_variants"]["mappings"].as_array();
        todo.extend(
            variants
                .into_iter()
                .flatten()
                .filter_map(|v| index(&v["material"])),
        );
    }
    while let Some(m) = todo.pop() {
        if materials.insert(m) {
            todo.extend(level_ids(&json["materials"][m]));
        }
    }

    let place = |set: &std::collections::BTreeSet<usize>, v: &mut Value| {
        if let Some(i) = index(v) {
            *v = json!(set.range(..i).count());
        }
    };
    let levels = |set: &std::collections::BTreeSet<usize>, v: &mut Value| {
        if let Some(ids) = v.pointer_mut("/extensions/MSFT_lod/ids") {
            ids.as_array_mut()
                .into_iter()
                .flatten()
                .for_each(|i| place(set, i));
        }
    };
    let keep = |set: &std::collections::BTreeSet<usize>, v: &Value| -> Vec<Value> {
        set.iter().map(|&i| v[i].clone()).collect()
    };
    let mut kept = keep(&nodes, &json["nodes"]);
    for n in &mut kept {
        if let Some(m) = n.get_mut("mesh") {
            place(&meshes, m);
        }
        if let Some(c) = n.get_mut("children").and_then(Value::as_array_mut) {
            c.iter_mut().for_each(|c| place(&nodes, c));
        }
        levels(&nodes, n);
    }
    let root = nodes.range(..node.index()).count();
    kept.push(json!({ "name": PICK_NODE, "matrix": hold.to_cols_array(), "children": [root] }));
    let scene = json!([{ "nodes": [kept.len() - 1] }]);
    let mut shapes = keep(&meshes, &json["meshes"]);
    for prim in shapes
        .iter_mut()
        .filter_map(|m| m["primitives"].as_array_mut())
        .flatten()
    {
        if let Some(m) = prim.get_mut("material") {
            place(&materials, m);
        }
        if let Some(Value::Array(v)) =
            prim.pointer_mut("/extensions/KHR_materials_variants/mappings")
        {
            v.iter_mut()
                .for_each(|v| place(&materials, &mut v["material"]));
        }
    }
    let mut surfaces = keep(&materials, &json["materials"]);
    surfaces.iter_mut().for_each(|m| levels(&materials, m));

    let file = json.as_object_mut().ok_or("glTF: not an object")?;
    file.remove("animations");
    file.remove("skins");
    file.insert("nodes".into(), kept.into());
    file.insert("meshes".into(), shapes.into());
    // glTF has no empty lists.
    match surfaces.is_empty() {
        true => file.remove("materials"),
        false => file.insert("materials".into(), surfaces.into()),
    };
    file.insert("scenes".into(), scene);
    file.insert("scene".into(), json!(0));
    pack_glb_chunks(&json, bin, bytes.starts_with(b"glTF"))
}

fn index(v: &Value) -> Option<usize> {
    v.as_u64().map(|i| i as usize)
}

/// The node pivot/height normalization is held in.
pub const NORMALIZE_NODE: &str = "og:normalize";

/// Normalizes a glTF/GLB's world-space height and pivot by wrapping each scene's
/// roots under a single `og:normalize` node carrying uniform scale + translation.
/// Preserves meshes, skins, animations, and fracture chunks without shifting any indices.
pub fn normalize(
    bytes: &[u8],
    pivot: Option<&crate::cook::source_schemas::world::import::ModelPivot>,
    height: Option<f32>,
    resolve: &dyn Fn(&str) -> Result<Vec<u8>, String>,
) -> Result<Vec<u8>, String> {
    use crate::cook::source_schemas::world::import::ModelPivot;
    use glam::{Mat4, Vec3};

    if pivot.is_none() && height.is_none() {
        return Ok(bytes.to_vec());
    }
    if let Some(h) = height
        && (!h.is_finite() || h <= 0.0)
    {
        return Err(format!("model height must be > 0, got {h}"));
    }

    // The bounds of what the load draws: its extensions taken, its
    // compressed and quantised positions decoded, its nodes numbered alike.
    let named = |e: String| format!("{e} (normalizing model pivot/height)");
    let super::plain::Plain { json, buffers, .. } =
        super::plain::plain_with(bytes, resolve).map_err(named)?;
    let root: gltf::json::Root =
        serde::Deserialize::deserialize(&json).map_err(|e| named(format!("glTF: {e}")))?;
    let gltf = gltf::Document::from_json(root).map_err(|e| named(format!("glTF: {e}")))?;

    // Precompute every node's world matrix so skinned meshes can evaluate
    // bind-pose joint matrices (`node_world[joint] * IBM`). Per glTF 2.0
    // §3.7.3.1, a skinned mesh node's own transform (and ancestors) is ignored;
    // vertices deform solely through the skin's joint world matrices.
    let node_count = gltf.nodes().count();
    let mut node_worlds = vec![Mat4::IDENTITY; node_count];
    fn collect_worlds(node: gltf::Node, parent: Mat4, out: &mut [Mat4]) {
        let local = Mat4::from_cols_array_2d(&node.transform().matrix());
        let world = parent * local;
        if let Some(slot) = out.get_mut(node.index()) {
            *slot = world;
        }
        for child in node.children() {
            collect_worlds(child, world, out);
        }
    }
    let has_scenes = gltf.scenes().next().is_some();
    if has_scenes {
        for scene in gltf.scenes() {
            for root in scene.nodes() {
                collect_worlds(root, Mat4::IDENTITY, &mut node_worlds);
            }
        }
    } else {
        for node in gltf.nodes() {
            collect_worlds(node, Mat4::IDENTITY, &mut node_worlds);
        }
    }

    let mut mn = Vec3::splat(f32::INFINITY);
    let mut mx = Vec3::splat(f32::NEG_INFINITY);
    fn visit(
        node: gltf::Node,
        parent: Mat4,
        node_worlds: &[Mat4],
        buffers: &[Vec<u8>],
        mn: &mut Vec3,
        mx: &mut Vec3,
    ) {
        let local = Mat4::from_cols_array_2d(&node.transform().matrix());
        let world = parent * local;
        if let Some(mesh) = node.mesh() {
            let skin_mats: Option<Vec<Mat4>> = node.skin().map(|skin| {
                let reader = skin.reader(|b| buffers.get(b.index()).map(Vec::as_slice));
                let ibms: Vec<Mat4> = reader
                    .read_inverse_bind_matrices()
                    .map(|it| it.map(|m| Mat4::from_cols_array_2d(&m)).collect())
                    .unwrap_or_default();
                skin.joints()
                    .enumerate()
                    .map(|(i, joint)| {
                        let jw = node_worlds
                            .get(joint.index())
                            .copied()
                            .unwrap_or(Mat4::IDENTITY);
                        let ibm = ibms.get(i).copied().unwrap_or(Mat4::IDENTITY);
                        jw * ibm
                    })
                    .collect()
            });
            for prim in mesh.primitives() {
                let reader = prim.reader(|b| buffers.get(b.index()).map(Vec::as_slice));
                if let Some(pos) = reader.read_positions() {
                    if let Some(mats) = &skin_mats {
                        let joints: Option<Vec<[u16; 4]>> =
                            reader.read_joints(0).map(|j| j.into_u16().collect());
                        let weights: Option<Vec<[f32; 4]>> =
                            reader.read_weights(0).map(|w| w.into_f32().collect());
                        for (vi, p) in pos.enumerate() {
                            let vp = Vec3::from_array(p);
                            let wp = if let (Some(js), Some(ws)) = (&joints, &weights)
                                && let (Some(&j), Some(&w)) = (js.get(vi), ws.get(vi))
                            {
                                let wsum = w[0] + w[1] + w[2] + w[3];
                                if wsum > 1e-6 {
                                    let mut acc = Vec3::ZERO;
                                    for k in 0..4 {
                                        if w[k] > 0.0 {
                                            let m = mats
                                                .get(j[k] as usize)
                                                .copied()
                                                .unwrap_or(Mat4::IDENTITY);
                                            acc += m.transform_point3(vp) * (w[k] / wsum);
                                        }
                                    }
                                    acc
                                } else {
                                    vp
                                }
                            } else {
                                vp
                            };
                            *mn = mn.min(wp);
                            *mx = mx.max(wp);
                        }
                    } else {
                        for p in pos {
                            let wp = world.transform_point3(Vec3::from_array(p));
                            *mn = mn.min(wp);
                            *mx = mx.max(wp);
                        }
                    }
                }
            }
        }
        for child in node.children() {
            visit(child, world, node_worlds, buffers, mn, mx);
        }
    }
    if has_scenes {
        for scene in gltf.scenes() {
            for root in scene.nodes() {
                visit(
                    root,
                    Mat4::IDENTITY,
                    &node_worlds,
                    &buffers,
                    &mut mn,
                    &mut mx,
                );
            }
        }
    } else {
        for node in gltf.nodes() {
            visit(
                node,
                Mat4::IDENTITY,
                &node_worlds,
                &buffers,
                &mut mn,
                &mut mx,
            );
        }
    }
    if !mn.x.is_finite() || !mx.x.is_finite() {
        return Ok(bytes.to_vec());
    }

    let span_y = (mx.y - mn.y).max(0.0);
    let scale = match height {
        Some(target) if span_y > 1e-6 => target / span_y,
        _ => 1.0,
    };
    let s_mn = mn * scale;
    let s_mx = mx * scale;
    let translation = match pivot.unwrap_or(&ModelPivot::Origin) {
        ModelPivot::Bottom => [-0.5 * (s_mn.x + s_mx.x), -s_mn.y, -0.5 * (s_mn.z + s_mx.z)],
        ModelPivot::Center => [
            -0.5 * (s_mn.x + s_mx.x),
            -0.5 * (s_mn.y + s_mx.y),
            -0.5 * (s_mn.z + s_mx.z),
        ],
        ModelPivot::Origin => [0.0, 0.0, 0.0],
    };
    if (scale - 1.0).abs() <= 1e-6 && translation.iter().all(|&t| t.abs() <= 1e-6) {
        return Ok(bytes.to_vec());
    }

    wrap_scene_roots(
        bytes,
        "normalizing the model",
        "pivot/height normalize each scene's roots, so a node can be in one scene only",
        |roots| {
            json!({
                "name": NORMALIZE_NODE,
                "translation": translation,
                "scale": [scale, scale, scale],
                "children": roots,
            })
        },
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cook::source_schemas::world::import::ModelPivot;
    use glam::{Mat4, Vec3};

    #[test]
    fn disabling_emission_preserves_shared_textures_and_other_extensions() {
        let source = json!({"materials":[{
            "emissiveFactor":[1,1,1], "emissiveTexture":{"index":0},
            "pbrMetallicRoughness":{"baseColorTexture":{"index":0}},
            "extensions":{"KHR_materials_emissive_strength":{"emissiveStrength":2},"KHR_materials_unlit":{}}
        }], "textures":[{"source":0}]});
        let glb = pack_glb_chunks(&source, Some(vec![1, 2, 3, 4]), true).unwrap();
        let result = scale_emission(&glb, &EmissiveScale::All(0.0)).unwrap();
        let (text, bin) = super::super::plain::chunks(&result).unwrap();
        let doc: Value = serde_json::from_slice(text).unwrap();
        assert_eq!(
            doc["materials"][0],
            json!({
                "pbrMetallicRoughness":{"baseColorTexture":{"index":0}},
                "extensions":{"KHR_materials_unlit":{}}
            })
        );
        assert_eq!(doc["textures"], source["textures"]);
        assert_eq!(bin.unwrap(), [1, 2, 3, 4]);
    }

    /// A named material's emission is scaled through its strength (already 2 here), the others
    /// keep theirs, and a name the model lacks is refused with the names it has.
    ///
    /// Ways it could fail: the scale replacing the source's strength instead of multiplying
    /// it, an unnamed material scaled too, or a typo in a name passing as a no-op.
    #[test]
    fn a_named_material_scales_its_own_emission_only() {
        let source = json!({"materials":[
            {"name":"lamp","emissiveFactor":[1,0.5,0],
             "extensions":{"KHR_materials_emissive_strength":{"emissiveStrength":2}}},
            {"name":"glass","emissiveFactor":[1,1,1]},
            {"name":"wall"}
        ]});
        let glb = pack_glb_chunks(&source, None, true).unwrap();
        let by = |pairs: &[(&str, f32)]| {
            EmissiveScale::ByMaterial(pairs.iter().map(|(n, k)| (n.to_string(), *k)).collect())
        };
        let result = scale_emission(&glb, &by(&[("lamp", 0.25), ("wall", 0.5)])).unwrap();
        let (text, _) = super::super::plain::chunks(&result).unwrap();
        let doc: Value = serde_json::from_slice(text).unwrap();
        assert_eq!(
            doc["materials"][0]["extensions"]["KHR_materials_emissive_strength"]["emissiveStrength"],
            0.5
        );
        assert_eq!(doc["materials"][0]["emissiveFactor"], json!([1, 0.5, 0]));
        assert_eq!(doc["materials"][1], source["materials"][1]);
        assert_eq!(doc["materials"][2], source["materials"][2]);
        assert_eq!(
            doc["extensionsUsed"],
            json!(["KHR_materials_emissive_strength"])
        );
        let refused = scale_emission(&glb, &by(&[("lamps", 0.25)])).unwrap_err();
        assert!(
            refused.contains("`lamps`") && refused.contains("lamp, glass, wall"),
            "{refused}"
        );
        assert!(scale_emission(&glb, &EmissiveScale::All(-1.0)).is_err());
    }

    fn make_shifted_box_glb() -> Vec<u8> {
        // Two triangles spanning x in [2, 3], y in [5, 7] (height 2), z in [-1, 1] (center 0).
        let positions: [[f32; 3]; 4] = [
            [2.0, 5.0, -1.0],
            [3.0, 5.0, 1.0],
            [2.0, 7.0, 1.0],
            [3.0, 7.0, -1.0],
        ];
        let mut bin = Vec::new();
        for p in positions {
            for c in p {
                bin.extend_from_slice(&c.to_le_bytes());
            }
        }
        let indices: [u16; 6] = [0, 1, 2, 0, 2, 3];
        let idx_offset = bin.len();
        for i in indices {
            bin.extend_from_slice(&i.to_le_bytes());
        }
        while !bin.len().is_multiple_of(4) {
            bin.push(0);
        }
        let gltf_json = json!({
            "asset": { "version": "2.0" },
            "scene": 0,
            "scenes": [{ "nodes": [0] }],
            "nodes": [{ "mesh": 0 }],
            "meshes": [{ "primitives": [{ "attributes": { "POSITION": 0 }, "indices": 1 }] }],
            "buffers": [{ "byteLength": bin.len() }],
            "bufferViews": [
                { "buffer": 0, "byteOffset": 0, "byteLength": 48, "target": 34962 },
                { "buffer": 0, "byteOffset": idx_offset, "byteLength": 12, "target": 34963 }
            ],
            "accessors": [
                { "bufferView": 0, "componentType": 5126, "count": 4, "type": "VEC3", "min": [2.0, 5.0, -1.0], "max": [3.0, 7.0, 1.0] },
                { "bufferView": 1, "componentType": 5123, "count": 6, "type": "SCALAR" }
            ]
        });
        let mut text = serde_json::to_vec(&gltf_json).unwrap();
        while !text.len().is_multiple_of(4) {
            text.push(b' ');
        }
        let total = 12 + 8 + text.len() + 8 + bin.len();
        let mut out = Vec::with_capacity(total);
        out.extend_from_slice(b"glTF");
        out.extend_from_slice(&2u32.to_le_bytes());
        out.extend_from_slice(&(total as u32).to_le_bytes());
        out.extend_from_slice(&(text.len() as u32).to_le_bytes());
        out.extend_from_slice(b"JSON");
        out.extend_from_slice(&text);
        out.extend_from_slice(&(bin.len() as u32).to_le_bytes());
        out.extend_from_slice(b"BIN\0");
        out.extend_from_slice(&bin);
        out
    }

    fn world_bounds(glb: &[u8]) -> (Vec3, Vec3) {
        let (doc, buffers, _) = gltf::import_slice(glb).expect("import normalized glb");
        let mut mn = Vec3::splat(f32::INFINITY);
        let mut mx = Vec3::splat(f32::NEG_INFINITY);
        fn visit(
            node: gltf::Node,
            parent: Mat4,
            buffers: &[gltf::buffer::Data],
            mn: &mut Vec3,
            mx: &mut Vec3,
        ) {
            let local = Mat4::from_cols_array_2d(&node.transform().matrix());
            let world = parent * local;
            if let Some(mesh) = node.mesh() {
                for prim in mesh.primitives() {
                    let reader = prim.reader(|b| Some(&buffers[b.index()].0[..]));
                    if let Some(pos) = reader.read_positions() {
                        for p in pos {
                            let wp = world.transform_point3(Vec3::from_array(p));
                            *mn = mn.min(wp);
                            *mx = mx.max(wp);
                        }
                    }
                }
            }
            for child in node.children() {
                visit(child, world, buffers, mn, mx);
            }
        }
        for scene in doc.scenes() {
            for root in scene.nodes() {
                visit(root, Mat4::IDENTITY, &buffers, &mut mn, &mut mx);
            }
        }
        (mn, mx)
    }

    /// A row of plants in one file, under a parent that turns and scales them.
    ///
    /// Ways it could fail: the plant left where it stood in the row, the parent's turn or
    /// scale lost with its place, or a neighbour's mesh or material still in the file.
    #[test]
    fn a_picked_node_stands_on_its_own_origin_alone() {
        let glb = make_shifted_box_glb();
        let (text, bin) = super::super::plain::chunks(&glb).unwrap();
        let mut row: Value = serde_json::from_slice(text).unwrap();
        let half = std::f32::consts::FRAC_1_SQRT_2;
        row["nodes"] = json!([
            {"name":"row","translation":[10,0,0],"rotation":[0,half,0,half],"scale":[2,2,2],"children":[1,2]},
            {"name":"a","mesh":0},
            {"name":"b","mesh":1,"translation":[3,1,0]}
        ]);
        let mesh = row["meshes"][0].clone();
        row["meshes"] = json!([mesh, mesh]);
        row["meshes"][1]["primitives"][0]["material"] = json!(1);
        row["materials"] = json!([{"name":"leaf"},{"name":"petal"}]);
        row["animations"] = json!([{"channels":[],"samplers":[]}]);
        let row = pack_glb_chunks(&row, bin, true).unwrap();

        let out = pick(&row, "b").unwrap();
        // Doubled and turned a quarter about y (x, y, z to z, y, -x), about b's own origin.
        let (mn, mx) = world_bounds(&out);
        assert!(mn.abs_diff_eq(Vec3::new(-2., 10., -6.), 1e-4), "{mn}");
        assert!(mx.abs_diff_eq(Vec3::new(2., 14., -4.), 1e-4), "{mx}");
        let doc = gltf::Gltf::from_slice(&out).unwrap();
        assert_eq!(doc.meshes().len(), 1);
        assert_eq!(doc.animations().len(), 0);
        let materials: Vec<_> = doc.materials().filter_map(|m| m.name()).collect();
        assert_eq!(materials, ["petal"]);

        let refused = pick(&row, "c").unwrap_err();
        assert!(refused.contains("a, b"), "{refused}");
        assert!(pick(&row, "row").is_ok());
    }

    /// A file that requires extensions the load takes has a pivot and height too, read from
    /// its positions as they draw: here shorts, the box's own metres.
    #[test]
    fn normalize_reads_what_a_required_extension_stores() {
        let shorts: [[i16; 4]; 4] = [[2, 5, -1, 0], [3, 5, 1, 0], [2, 7, 1, 0], [3, 7, -1, 0]];
        let bin: Vec<u8> = shorts
            .iter()
            .flatten()
            .flat_map(|c| c.to_le_bytes())
            .collect();
        let file = json!({
            "asset":{"version":"2.0"}, "scene":0, "scenes":[{"nodes":[0]}], "nodes":[{"mesh":0}],
            "extensionsUsed":["KHR_mesh_quantization","KHR_texture_transform"],
            "extensionsRequired":["KHR_mesh_quantization","KHR_texture_transform"],
            "meshes":[{"primitives":[{"attributes":{"POSITION":0},"mode":5}]}],
            "buffers":[{"byteLength":32}],
            "bufferViews":[{"buffer":0,"byteLength":32,"byteStride":8}],
            "accessors":[{"bufferView":0,"componentType":5122,"count":4,"type":"VEC3","min":[2,5,-1],"max":[3,7,1]}]
        });
        let glb = pack_glb_chunks(&file, Some(bin), true).unwrap();
        let out = normalize(&glb, Some(&ModelPivot::Bottom), Some(4.0), &|u| {
            Err(u.into())
        })
        .unwrap();
        let (text, _) = super::super::plain::chunks(&out).unwrap();
        let doc: Value = serde_json::from_slice(text).unwrap();
        assert_eq!(doc["nodes"][1]["scale"], json!([2.0, 2.0, 2.0]));
        assert_eq!(doc["nodes"][1]["translation"], json!([-5.0, -10.0, 0.0]));
        assert_eq!(doc["extensionsRequired"], file["extensionsRequired"]);
    }

    #[test]
    fn normalize_grounds_and_scales_shifted_box_glb() {
        let glb = make_shifted_box_glb();
        let out = normalize(&glb, Some(&ModelPivot::Bottom), Some(4.0), &|u| {
            Err(format!("unexpected external uri {u}"))
        })
        .expect("normalize");
        let (mn, mx) = world_bounds(&out);
        assert!(
            mn.y.abs() < 1e-4,
            "expected min.y == 0.0, got {mn:?}..{mx:?}"
        );
        assert!(
            (mx.y - 4.0).abs() < 1e-4,
            "expected max.y == 4.0, got {mn:?}..{mx:?}"
        );
        assert!(
            ((mn.x + mx.x) * 0.5).abs() < 1e-4 && ((mn.z + mx.z) * 0.5).abs() < 1e-4,
            "expected XZ centered at 0, got {mn:?}..{mx:?}"
        );
    }

    #[test]
    fn normalize_skinned_mesh_ignores_armature_scale() {
        // Meshy/Blender-FBX rigged GLB layout: Armature root has scale 0.01,
        // joint sits at 100 cm (= 1.0 m in world), IBM scales back to meters,
        // and mesh vertices are already 0..1.65 m tall under the Armature node.
        let positions: [[f32; 3]; 3] = [[0.0, 0.0, 0.0], [0.5, 0.0, 0.0], [0.0, 1.65, 0.0]];
        let joints: [[u8; 4]; 3] = [[0, 0, 0, 0]; 3];
        let weights: [[f32; 4]; 3] = [[1.0, 0.0, 0.0, 0.0]; 3];
        // Joint world matrix = Mat4::from_scale(0.01) * Mat4::from_translation([0, 100, 0])
        // = translation([0, 1, 0]) * scale(0.01). Its inverse maps bind-pose world back to joint space.
        let joint_world = Mat4::from_scale(Vec3::splat(0.01))
            * Mat4::from_translation(Vec3::new(0.0, 100.0, 0.0));
        let ibm = joint_world.inverse();

        let mut bin = Vec::new();
        let pos_off = bin.len();
        for p in positions {
            for c in p {
                bin.extend_from_slice(&c.to_le_bytes());
            }
        }
        let j_off = bin.len();
        for j in joints {
            bin.extend_from_slice(&j);
        }
        let w_off = bin.len();
        for w in weights {
            for c in w {
                bin.extend_from_slice(&c.to_le_bytes());
            }
        }
        let ibm_off = bin.len();
        for c in ibm.to_cols_array() {
            bin.extend_from_slice(&c.to_le_bytes());
        }
        let idx_off = bin.len();
        for i in [0u16, 1, 2] {
            bin.extend_from_slice(&i.to_le_bytes());
        }
        while !bin.len().is_multiple_of(4) {
            bin.push(0);
        }

        let gltf_json = json!({
            "asset": { "version": "2.0" },
            "scene": 0,
            "scenes": [{ "nodes": [0] }],
            "nodes": [
                { "name": "Armature", "scale": [0.01, 0.01, 0.01], "children": [1, 2] },
                { "name": "RootJoint", "translation": [0.0, 100.0, 0.0] },
                { "name": "Body", "mesh": 0, "skin": 0 }
            ],
            "skins": [{ "joints": [1], "inverseBindMatrices": 3 }],
            "meshes": [{ "primitives": [{
                "attributes": { "POSITION": 0, "JOINTS_0": 1, "WEIGHTS_0": 2 },
                "indices": 4
            }] }],
            "buffers": [{ "byteLength": bin.len() }],
            "bufferViews": [
                { "buffer": 0, "byteOffset": pos_off, "byteLength": 36 },
                { "buffer": 0, "byteOffset": j_off, "byteLength": 12 },
                { "buffer": 0, "byteOffset": w_off, "byteLength": 48 },
                { "buffer": 0, "byteOffset": ibm_off, "byteLength": 64 },
                { "buffer": 0, "byteOffset": idx_off, "byteLength": 6 }
            ],
            "accessors": [
                { "bufferView": 0, "componentType": 5126, "count": 3, "type": "VEC3", "min": [0.0, 0.0, 0.0], "max": [0.5, 1.65, 0.0] },
                { "bufferView": 1, "componentType": 5121, "count": 3, "type": "VEC4" },
                { "bufferView": 2, "componentType": 5126, "count": 3, "type": "VEC4" },
                { "bufferView": 3, "componentType": 5126, "count": 1, "type": "MAT4" },
                { "bufferView": 4, "componentType": 5123, "count": 3, "type": "SCALAR" }
            ]
        });
        let glb = pack_glb_chunks(&gltf_json, Some(bin), true).expect("pack");
        let out = normalize(&glb, Some(&ModelPivot::Bottom), Some(1.65), &|u| {
            Err(format!("unexpected uri {u}"))
        })
        .expect("normalize skinned");
        let (text, _) = super::super::plain::chunks(&out).expect("chunks");
        let doc: Value = serde_json::from_slice(text).expect("json");
        let norm_node = doc["nodes"]
            .as_array()
            .unwrap()
            .iter()
            .find(|n| n["name"] == NORMALIZE_NODE);
        if let Some(n) = norm_node {
            let s = n["scale"][1].as_f64().unwrap();
            assert!((s - 1.0).abs() < 1e-3, "expected ~1.0x scale, got {s}x");
        }
    }
}
