//! The standard skeleton. A person's bones take the names of
//! [`og_anim::HUMAN_BONES`] and stand with the world's axes at rest, whatever
//! their file calls them and however it turns them; its skins and clips are
//! rewritten to match, so nothing drawn moves. This is the one place that
//! reads another tool's names: all that is cooked has this skeleton.
use super::{GltfSource, plain, skin_report};
use crate::cook::anim::{self, Rigs};
use glam::{DMat4, DQuat, DVec3};
use og_anim::{HUMAN_BONES, HumanoidMap};
use serde_json::{Value, json};

/// Rest axes this near the world's (the cosine of half the angle) are its.
const LEVEL: f64 = 1.0 - 1e-7;

/// A rewritten file and what the report says of it.
type Rewritten = (Vec<u8>, Vec<String>);

/// The file with the standard skeleton.
/// `None` when it has no person, or one that has it already.
pub(crate) fn standard(
    src: &GltfSource,
    rigs: &Rigs,
    rig: Option<&str>,
) -> Result<Option<Rewritten>, String> {
    let moves = src.doc.skins().next().is_some() || src.doc.animations().next().is_some();
    if !moves || super::skeleton::beast(src) {
        return Ok(None);
    }
    let order = super::node_order(&src.doc, &mut |_| (0, 0)).map_err(|e| e.0)?;
    let mut skeleton = skin_report::rest_skeleton(src, &order);
    skeleton.human_bones = anim::human_bones(&src.doc, &order.new_index)?;
    let map = match anim::declared(rigs, rig, &skeleton) {
        Ok(map) => map,
        Err(e) if rig.is_some() => return Err(e),
        // What a model that never plays a clip calls its nodes is its own.
        Err(_) => return Ok(None),
    };
    if !map.is_person() {
        return Ok(None);
    }
    let names = names(src, &map, &order.new_index);
    let worlds = worlds(src);
    let turned: Option<Vec<DQuat>> = names
        .iter()
        .zip(&worlds)
        .map(|(name, w)| match name {
            Some(_) => rotation(w),
            None => Some(DQuat::IDENTITY),
        })
        .collect();
    let mut notes = Vec::new();
    let turned = if tied(src) {
        notes.push("the skeleton keeps its own axes: its node constraints or pose shapes are written in them".into());
        None
    } else {
        if turned.is_none() {
            notes.push("warning: a bone is mirrored or sheared at rest, so the skeleton keeps its own axes: apply the armature's scale in the file".into());
        }
        turned
    }
    .unwrap_or_else(|| vec![DQuat::IDENTITY; names.len()]);
    let level = |q: &DQuat| q.w.abs() > LEVEL;
    let named = |(n, name): (gltf::Node<'_>, &Option<String>)| match name {
        Some(name) => n.name() == Some(name),
        None => !n.name().is_some_and(|n| HUMAN_BONES.contains(&n)),
    };
    if turned.iter().all(level) && src.doc.nodes().zip(&names).all(named) {
        return Ok(None);
    }
    let mut json = src.json.clone();
    let mut buffers: Vec<_> = src.buffers.iter().map(|b| b.0.clone()).collect();
    let mut out = plain::Out {
        json: &mut json,
        buffers: &mut buffers,
        extra: Vec::new(),
    };
    rename(src, &mut out, &names);
    if !turned.iter().all(level) {
        turn(src, &mut out, &turned)?;
    }
    notes.push(format!(
        "{}. Its bones now have the standard names, which the game uses",
        skin_report::draft(&map, &skeleton, rigs, rig)
    ));
    super::asset::embed_images(src, &mut out)?;
    out.extra_buffer();
    Ok(Some((super::asset::pack(json, buffers)?, notes)))
}

/// Whether the file says something in its bones' own axes besides poses.
fn tied(src: &GltfSource) -> bool {
    let constrained = |n: gltf::Node<'_>| n.extension_value(anim::CONSTRAINTS).is_some();
    src.doc.nodes().any(constrained)
        || src
            .doc
            .extension_value(anim::pose_shapes::EXTENSION)
            .is_some()
}

/// Each node's standard name, eyes included.
fn names(src: &GltfSource, map: &HumanoidMap, sorted: &[u32]) -> Vec<Option<String>> {
    let eye = |name: &str| {
        let plain: String = (name.rsplit([':', '|']).next().unwrap_or_default().chars())
            .filter(char::is_ascii_alphanumeric)
            .map(|c| c.to_ascii_lowercase())
            .collect();
        match &*plain {
            "lefteye" | "eyeleft" | "eyel" | "leye" | "jadjlfaceeye" => Some("leftEye"),
            "righteye" | "eyeright" | "eyer" | "reye" | "jadjrfaceeye" => Some("rightEye"),
            _ => None,
        }
    };
    let role = |n: usize| map.nodes.iter().position(|&m| m == sorted[n]);
    let mut names: Vec<Option<String>> = (0..sorted.len())
        .map(|n| role(n).map(|b| HUMAN_BONES[b].to_string()))
        .collect();
    let head = (src.doc.nodes()).find(|n| names[n.index()].as_deref() == Some("head"));
    for n in head.iter().flat_map(|h| h.children()) {
        if let Some(name) = n.name().and_then(eye)
            && names[n.index()].is_none()
            && !names.iter().flatten().any(|taken| taken == name)
        {
            names[n.index()] = Some(name.into());
        }
    }
    names
}

fn rename(src: &GltfSource, out: &mut plain::Out, names: &[Option<String>]) {
    for (n, own) in src.doc.nodes().zip(names) {
        let node = &mut out.json["nodes"][n.index()];
        if let Some(name) = own {
            node["name"] = json!(name);
        } else if let Some(name) = n.name()
            && (HUMAN_BONES.contains(&name) || names.iter().flatten().any(|taken| taken == name))
        {
            // A hat called "head" is not the head.
            node["name"] = json!(format!("{name}.{}", n.index()));
        }
    }
}

pub(super) fn worlds(src: &GltfSource) -> Vec<DMat4> {
    fn walk(n: &gltf::Node<'_>, parent: DMat4, out: &mut [DMat4]) {
        let local = glam::Mat4::from_cols_array_2d(&n.transform().matrix()).as_dmat4();
        out[n.index()] = parent * local;
        for c in n.children() {
            walk(&c, out[n.index()], out);
        }
    }
    let mut out = vec![DMat4::IDENTITY; src.doc.nodes().len()];
    let mut child = vec![false; out.len()];
    for c in src.doc.nodes().flat_map(|n| n.children()) {
        child[c.index()] = true;
    }
    for n in src.doc.nodes().filter(|n| !child[n.index()]) {
        walk(&n, DMat4::IDENTITY, &mut out);
    }
    out
}

/// The rotation of a matrix that only turns, moves and scales evenly.
fn rotation(m: &DMat4) -> Option<DQuat> {
    let (scale, q, _) = m.to_scale_rotation_translation();
    let near = |a: f64, b: f64| (a - b).abs() < 1e-3 * scale.x.abs();
    let turn = glam::DMat3::from_quat(q) * scale.x;
    let same = (0..3).all(|c| (turn.col(c) - m.col(c).truncate()).length() < 2e-3 * scale.x.abs());
    (scale.x > 0.0 && near(scale.x, scale.y) && near(scale.x, scale.z) && same).then_some(q)
}

/// Takes each node's rest rotation `turned` out of it: from then on it turns
/// about the world's axes. What hangs from a bone stays where it is.
fn turn(src: &GltfSource, out: &mut plain::Out, turned: &[DQuat]) -> Result<(), String> {
    let mut above = vec![DQuat::IDENTITY; turned.len()];
    for n in src.doc.nodes() {
        for c in n.children() {
            above[c.index()] = turned[n.index()];
        }
    }
    let level = |q: DQuat| q.w.abs() > LEVEL;
    let still = |n: usize| level(above[n]) && level(turned[n]);
    let place = |n: usize, t: DVec3| above[n] * t;
    let face = |n: usize, q: DQuat| {
        let q = above[n] * q * turned[n].conjugate();
        if level(q) {
            DQuat::IDENTITY
        } else {
            q.normalize()
        }
    };
    let mut moved = vec![None; turned.len()];
    for n in src.doc.nodes().filter(|n| !still(n.index())) {
        let i = n.index();
        let (t, q, s) = n.transform().decomposed();
        let node = out.json["nodes"][i]
            .as_object_mut()
            .ok_or("glTF: a bad node")?;
        node.remove("matrix");
        node.insert(
            "translation".into(),
            json!(place(i, DVec3::from(t.map(f64::from))).as_vec3().to_array()),
        );
        node.insert(
            "rotation".into(),
            json!(
                face(i, DQuat::from_array(q.map(f64::from)))
                    .as_quat()
                    .to_array()
            ),
        );
        node.insert("scale".into(), json!(s));
        // A mesh the bone itself carries hangs from it, as it stood.
        if n.mesh().is_some() && n.skin().is_none() && !level(turned[i]) {
            let mut held = serde_json::Map::new();
            for key in ["mesh", "weights"] {
                if let Some(v) = node.remove(key) {
                    held.insert(key.into(), v);
                }
            }
            if let Some(Value::Object(mut all)) = node.remove("extensions") {
                // Hiding a bone hides all that hangs from it.
                if let Some(v) = all.remove("KHR_node_visibility") {
                    node.insert("extensions".into(), json!({"KHR_node_visibility": v}));
                }
                held.insert("extensions".into(), Value::Object(all));
            }
            held.insert(
                "name".into(),
                json!(format!("{}.mesh", n.name().unwrap_or("bone"))),
            );
            held.insert("rotation".into(), json!(turned[i].as_quat().to_array()));
            let nodes = out.list("nodes");
            nodes.push(Value::Object(held));
            let at = nodes.len() - 1;
            moved[i] = Some(at);
            match nodes[i].get_mut("children").and_then(Value::as_array_mut) {
                Some(c) => c.push(json!(at)),
                None => nodes[i]["children"] = json!([at]),
            }
        }
    }
    for skin in src.doc.skins() {
        let reader = skin.reader(|b| Some(&src.buffers[b.index()].0));
        let mut given = reader.read_inverse_bind_matrices().into_iter().flatten();
        let binds: Vec<f32> = skin
            .joints()
            .flat_map(|j| {
                let bind = given.next().map_or(DMat4::IDENTITY, |m| {
                    glam::Mat4::from_cols_array_2d(&m).as_dmat4()
                });
                (DMat4::from_quat(turned[j.index()]) * bind)
                    .as_mat4()
                    .to_cols_array()
            })
            .collect();
        let at = out.accessor(&json!({"type": "MAT4"}), &binds, 16, 5126, false, None);
        out.json["skins"][skin.index()]["inverseBindMatrices"] = json!(at);
    }
    for (a, clip) in src.doc.animations().enumerate() {
        for (c, channel) in clip.channels().enumerate() {
            use gltf::animation::Property;
            let target = channel.target();
            let n = target.node().index();
            let width = match target.property() {
                Property::Translation if !level(above[n]) => 3,
                Property::Rotation if !still(n) => 4,
                Property::MorphTargetWeights => {
                    if let Some(at) = moved[n] {
                        out.json["animations"][a]["channels"][c]["target"]["node"] = json!(at);
                    }
                    continue;
                }
                _ => continue,
            };
            let sampler = channel.sampler();
            let (mut values, _) =
                plain::read_accessor(&src.json, &src.buffers, sampler.output().index())?;
            for v in values.chunks_exact_mut(width) {
                if width == 3 {
                    let t = place(n, DVec3::new(v[0].into(), v[1].into(), v[2].into()));
                    v.copy_from_slice(&t.as_vec3().to_array());
                } else {
                    // Unnormalised, as a cubic key's tangents are.
                    let q = DQuat::from_xyzw(v[0].into(), v[1].into(), v[2].into(), v[3].into());
                    let q = above[n] * q * turned[n].conjugate();
                    v.copy_from_slice(&q.as_quat().to_array());
                }
            }
            let like = json!({"type": if width == 3 { "VEC3" } else { "VEC4" }});
            let output = out.accessor(&like, &values, width, 5126, false, None);
            let animation = &mut out.json["animations"][a];
            let mut own = animation["samplers"][sampler.index()].clone();
            own["output"] = json!(output);
            let samplers = animation["samplers"]
                .as_array_mut()
                .ok_or("glTF: a bad animation")?;
            samplers.push(own);
            animation["channels"][c]["sampler"] =
                json!(animation["samplers"].as_array().map_or(0, |s| s.len() - 1));
        }
    }
    Ok(())
}
