//! A model's stated orientation (`front: '-x', up: '+y'` in its
//! import settings): the file's axes that are the object's front (its
//! nose, the way it travels) and its up, turned in the cook to the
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

use og_shape_tools::Axis;
use serde_json::{Value, json};

/// The node the turn is held in.
pub const NODE: &str = "og:orient";

/// The model's stated front and up (`None`: it faces as authored). Either
/// may be left out: up is +y unless the front lies along y; with only up,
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
    let (front, up) = (d.front.as_ref().map(axis), d.up.as_ref().map(axis));
    let (front, up) = match (front, up) {
        (None, None) => return Ok(None),
        (Some(f), Some(u)) => (f, u),
        (Some(f), None) => (
            f,
            match f {
                Axis::PosY | Axis::NegY => {
                    return Err(format!(
                        "front {f} lies along y, the default up: give up too (`up: '+z'`)"
                    ));
                }
                _ => Axis::PosY,
            },
        ),
        (None, Some(u)) => (
            match u {
                Axis::PosZ => Axis::NegY,
                Axis::NegZ => Axis::PosY,
                _ => Axis::PosZ,
            },
            u,
        ),
    };
    if up.cross(front).is_none() {
        return Err(format!(
            "front {front} and up {up} lie along one axis; give two axes at right angles"
        ));
    }
    Ok(Some((front, up)))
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

/// The glTF (a `.glb`'s bytes or a `.gltf`'s text) with each scene's roots
/// under one node turning `front` to +Z and `up` to +Y.
pub fn apply(bytes: &[u8], front: Axis, up: Axis) -> Result<Vec<u8>, String> {
    let (text, bin) = super::plain::chunks(bytes)?;
    let mut json: Value =
        serde_json::from_slice(text).map_err(|e| format!("glTF: {e} (orienting the model)"))?;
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
    // under their own turn.
    let mut seen = std::collections::BTreeSet::new();
    for r in scenes.iter().flatten() {
        if !seen.insert(r.as_u64()) {
            return Err(format!(
                "glTF: node {r} is a root of more than one scene; front and up turn each scene's roots, so a node can be in one scene only"
            ));
        }
    }
    let rotation = rotation(front, up);
    if json.get("nodes").and_then(Value::as_array).is_none() {
        json["nodes"] = json!([]);
    }
    let list = json["nodes"].as_array_mut().expect("an array");
    let mut wrappers = Vec::new();
    for roots in scenes.drain(..) {
        list.push(json!({ "name": NODE, "rotation": rotation, "children": roots }));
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
    let mut text = serde_json::to_vec(&json).map_err(|e| e.to_string())?;
    if bin.is_none() && !bytes.starts_with(b"glTF") {
        return Ok(text);
    }
    while !text.len().is_multiple_of(4) {
        text.push(b' ');
    }
    let bin = bin.unwrap_or_default();
    let padded = bin.len().next_multiple_of(4);
    let total = 12 + 8 + text.len() + if bin.is_empty() { 0 } else { 8 + padded };
    let mut out = Vec::with_capacity(total);
    out.extend_from_slice(b"glTF");
    out.extend_from_slice(&2u32.to_le_bytes());
    out.extend_from_slice(&(total as u32).to_le_bytes());
    out.extend_from_slice(&(text.len() as u32).to_le_bytes());
    out.extend_from_slice(b"JSON");
    out.extend_from_slice(&text);
    if !bin.is_empty() {
        out.extend_from_slice(&(padded as u32).to_le_bytes());
        out.extend_from_slice(b"BIN\0");
        out.extend_from_slice(&bin);
        out.resize(total, 0);
    }
    Ok(out)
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

    let gltf = gltf::Gltf::from_slice(bytes)
        .map_err(|e| format!("glTF: {e} (normalizing model pivot/height)"))?;
    let mut buffers: Vec<Vec<u8>> = Vec::new();
    for buf in gltf.buffers() {
        match buf.source() {
            gltf::buffer::Source::Bin => {
                buffers.push(gltf.blob.clone().unwrap_or_default());
            }
            gltf::buffer::Source::Uri(uri) => {
                if let Some(rest) = uri.strip_prefix("data:") {
                    let (_, b64) = rest
                        .split_once(";base64,")
                        .ok_or_else(|| format!("glTF: unsupported data URI in buffer: {uri}"))?;
                    let decoded = decode_base64(b64)
                        .ok_or_else(|| format!("glTF: invalid base64 buffer URI"))?;
                    buffers.push(decoded);
                } else {
                    buffers.push(resolve(uri)?);
                }
            }
        }
    }

    let mut mn = Vec3::splat(f32::INFINITY);
    let mut mx = Vec3::splat(f32::NEG_INFINITY);
    fn visit(
        node: gltf::Node,
        parent: Mat4,
        buffers: &[Vec<u8>],
        mn: &mut Vec3,
        mx: &mut Vec3,
    ) {
        let local = Mat4::from_cols_array_2d(&node.transform().matrix());
        let world = parent * local;
        if let Some(mesh) = node.mesh() {
            for prim in mesh.primitives() {
                let reader = prim.reader(|b| buffers.get(b.index()).map(Vec::as_slice));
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
    let has_scenes = gltf.scenes().next().is_some();
    if has_scenes {
        for scene in gltf.scenes() {
            for root in scene.nodes() {
                visit(root, Mat4::IDENTITY, &buffers, &mut mn, &mut mx);
            }
        }
    } else {
        for node in gltf.nodes() {
            visit(node, Mat4::IDENTITY, &buffers, &mut mn, &mut mx);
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
        ModelPivot::Bottom => [
            -0.5 * (s_mn.x + s_mx.x),
            -s_mn.y,
            -0.5 * (s_mn.z + s_mx.z),
        ],
        ModelPivot::Center => [
            -0.5 * (s_mn.x + s_mx.x),
            -0.5 * (s_mn.y + s_mx.y),
            -0.5 * (s_mn.z + s_mx.z),
        ],
        ModelPivot::Origin => [0.0, 0.0, 0.0],
    };
    if (scale - 1.0).abs() <= 1e-6
        && translation.iter().all(|&t| t.abs() <= 1e-6)
    {
        return Ok(bytes.to_vec());
    }

    let (text, bin) = super::plain::chunks(bytes)?;
    let mut json: Value =
        serde_json::from_slice(text).map_err(|e| format!("glTF: {e} (normalizing the model)"))?;
    let nodes = json["nodes"].as_array().map_or(0, Vec::len);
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
    let mut seen = std::collections::BTreeSet::new();
    for r in scenes.iter().flatten() {
        if !seen.insert(r.as_u64()) {
            return Err(format!(
                "glTF: node {r} is a root of more than one scene; pivot/height normalize each scene's roots, so a node can be in one scene only"
            ));
        }
    }
    if json.get("nodes").and_then(Value::as_array).is_none() {
        json["nodes"] = json!([]);
    }
    let list = json["nodes"].as_array_mut().expect("an array");
    let mut wrappers = Vec::new();
    for roots in scenes.drain(..) {
        list.push(json!({
            "name": NORMALIZE_NODE,
            "translation": translation,
            "scale": [scale, scale, scale],
            "children": roots,
        }));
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
    let mut text = serde_json::to_vec(&json).map_err(|e| e.to_string())?;
    if bin.is_none() && !bytes.starts_with(b"glTF") {
        return Ok(text);
    }
    while !text.len().is_multiple_of(4) {
        text.push(b' ');
    }
    let bin = bin.unwrap_or_default();
    let padded = bin.len().next_multiple_of(4);
    let total = 12 + 8 + text.len() + if bin.is_empty() { 0 } else { 8 + padded };
    let mut out = Vec::with_capacity(total);
    out.extend_from_slice(b"glTF");
    out.extend_from_slice(&2u32.to_le_bytes());
    out.extend_from_slice(&(total as u32).to_le_bytes());
    out.extend_from_slice(&(text.len() as u32).to_le_bytes());
    out.extend_from_slice(b"JSON");
    out.extend_from_slice(&text);
    if !bin.is_empty() {
        out.extend_from_slice(&(padded as u32).to_le_bytes());
        out.extend_from_slice(b"BIN\0");
        out.extend_from_slice(&bin);
        out.resize(total, 0);
    }
    Ok(out)
}

fn decode_base64(input: &str) -> Option<Vec<u8>> {
    let val = |b: u8| -> Option<u8> {
        match b {
            b'A'..=b'Z' => Some(b - b'A'),
            b'a'..=b'z' => Some(b - b'a' + 26),
            b'0'..=b'9' => Some(b - b'0' + 52),
            b'+' => Some(62),
            b'/' => Some(63),
            _ => None,
        }
    };
    let clean: Vec<u8> = input
        .bytes()
        .filter(|b| !b.is_ascii_whitespace())
        .collect();
    if !clean.len().is_multiple_of(4) {
        return None;
    }
    let mut out = Vec::with_capacity(clean.len() / 4 * 3);
    for chunk in clean.chunks_exact(4) {
        let a = val(chunk[0])?;
        let b = val(chunk[1])?;
        out.push((a << 2) | (b >> 4));
        if chunk[2] != b'=' {
            let c = val(chunk[2])?;
            out.push((b << 4) | (c >> 2));
            if chunk[3] != b'=' {
                let d = val(chunk[3])?;
                out.push((c << 6) | d);
            }
        }
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cook::source_schemas::world::import::ModelPivot;
    use glam::{Mat4, Vec3};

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

    #[test]
    fn normalize_grounds_and_scales_shifted_box_glb() {
        let glb = make_shifted_box_glb();
        let out = normalize(&glb, Some(&ModelPivot::Bottom), Some(4.0), &|u| {
            Err(format!("unexpected external uri {u}"))
        })
        .expect("normalize");
        let (mn, mx) = world_bounds(&out);
        assert!(mn.y.abs() < 1e-4, "expected min.y == 0.0, got {mn:?}..{mx:?}");
        assert!((mx.y - 4.0).abs() < 1e-4, "expected max.y == 4.0, got {mn:?}..{mx:?}");
        assert!(
            ((mn.x + mx.x) * 0.5).abs() < 1e-4 && ((mn.z + mx.z) * 0.5).abs() < 1e-4,
            "expected XZ centered at 0, got {mn:?}..{mx:?}"
        );
    }
}
