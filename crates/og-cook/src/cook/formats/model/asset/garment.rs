//! Explicit garment paint in source vertex order. Append to the existing
//! palette so clips, body joints and unpainted skin streams keep their IDs.
use super::{GltfSource, append, json, plain};
use og_core::glam::{Mat4, Vec3};
use serde::Deserialize;
use std::collections::{BTreeMap, BTreeSet};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GarmentRig {
    pub mesh: usize,
    pub primitive: usize,
    #[serde(default)]
    pub bones: Vec<Bone>,
    pub freedom: Option<BTreeMap<usize, f32>>,
    #[serde(default)]
    pub preview: bool,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Bone {
    name: String,
    parent: String,
    head: [f32; 3],
    tail: [f32; 3],
    weights: BTreeMap<usize, f32>,
}

pub(super) fn bind(
    src: &GltfSource,
    out: &mut plain::Out,
    rig: GarmentRig,
) -> Result<Vec<String>, String> {
    let mesh = src
        .doc
        .meshes()
        .nth(rig.mesh)
        .ok_or("unknown garment mesh")?;
    let prim = mesh
        .primitives()
        .nth(rig.primitive)
        .ok_or("unknown garment primitive")?;
    let mut instances = src
        .doc
        .nodes()
        .filter(|n| n.mesh().is_some_and(|m| m.index() == rig.mesh));
    let skin = instances
        .next()
        .and_then(|n| n.skin())
        .ok_or("garment mesh needs a skin")?;
    if instances.any(|n| n.skin().map(|s| s.index()) != Some(skin.index())) {
        return Err("garment mesh must have one shared skin".into());
    }
    if src
        .doc
        .nodes()
        .any(|n| n.extension_value("MSFT_lod").is_some())
    {
        return Err("bind the garment before generating LODs".into());
    }
    let reader = prim.reader(|b| Some(&src.buffers[b.index()].0));
    if reader.read_joints(1).is_some() || reader.read_weights(1).is_some() {
        return Err("garment binding requires a single four-influence skin stream".into());
    }
    let mut joints: Vec<_> = reader
        .read_joints(0)
        .ok_or("missing JOINTS_0")?
        .into_u16()
        .collect();
    let mut weights: Vec<_> = reader
        .read_weights(0)
        .ok_or("missing WEIGHTS_0")?
        .into_f32()
        .collect();
    if joints.len() != weights.len()
        || reader
            .read_positions()
            .is_none_or(|p| p.len() != joints.len())
    {
        return Err("garment attributes must match POSITION".into());
    }
    let mut nodes: Vec<_> = skin.joints().map(|n| n.index()).collect();
    let mut inverse: Vec<_> = skin
        .reader(|b| Some(&src.buffers[b.index()].0))
        .read_inverse_bind_matrices()
        .map(|it| it.collect())
        .unwrap_or_else(|| vec![Mat4::IDENTITY.to_cols_array_2d(); nodes.len()]);
    if inverse.len() != nodes.len() || joints.iter().flatten().any(|&j| j as usize >= nodes.len()) {
        return Err("invalid garment skin palette".into());
    }
    let mut notes = Vec::new();
    if let Some(paint) = rig.freedom {
        if prim.material().alpha_mode() != gltf::material::AlphaMode::Opaque {
            return Err("garment freedom uses vertex alpha; choose an opaque primitive".into());
        }
        let mut colors = reader
            .read_colors(0)
            .map(|c| c.into_rgba_f32().collect::<Vec<_>>())
            .unwrap_or_else(|| vec![[1.; 4]; joints.len()]);
        if colors.len() != joints.len() || paint.keys().any(|&i| i >= colors.len()) {
            return Err("garment paint must reference POSITION vertices".into());
        }
        let mut moving = 0;
        for (i, c) in colors.iter_mut().enumerate() {
            let f = paint.get(&i).copied().unwrap_or(0.);
            if !(0.0..=1.).contains(&f) || (!rig.preview && f > c[0]) {
                return Err(format!(
                    "vertex {i}: freedom must be in [0,1] and cannot exceed vertex red"
                ));
            }
            moving += usize::from(f > 0.);
            if rig.preview {
                *c = [f, 0., 1. - f, 1.];
            } else {
                c[3] = if f > 0. { f / c[0] } else { 0. };
            }
        }
        let view = out.view(bytemuck::cast_slice(&colors));
        let accessor = append(
            out,
            "accessors",
            json!({"bufferView":view,"componentType":5126,"type":"VEC4","count":colors.len()}),
        );
        out.json["meshes"][rig.mesh]["primitives"][rig.primitive]["attributes"]["COLOR_0"] =
            json!(accessor);
        if rig.preview {
            let mat = append(
                out,
                "materials",
                json!({"doubleSided":true,"pbrMetallicRoughness":{"metallicFactor":0}}),
            );
            out.json["meshes"][rig.mesh]["primitives"][rig.primitive]["material"] = json!(mat);
        }
        notes.push(format!(
            "garment: {moving} free, {} pinned vertices before seam welding",
            colors.len() - moving
        ));
        if rig.bones.is_empty() {
            return Ok(notes);
        }
    } else if rig.preview {
        return Err("garment preview requires freedom paint".into());
    }
    if rig.bones.is_empty() || nodes.len() + rig.bones.len() > 65536 {
        return Err("expected garment bones fitting a u16 joint palette".into());
    }
    let mut names: BTreeSet<_> = src
        .doc
        .nodes()
        .filter_map(|n| n.name().map(str::to_owned))
        .collect();
    let original_joints = nodes.len();
    let mut tips = BTreeMap::new();
    for bone in rig.bones {
        if bone.name.trim().is_empty() || bone.name.len() > 63 || !names.insert(bone.name.clone()) {
            return Err(format!("invalid or duplicate garment bone '{}'", bone.name));
        }
        let mut matches = nodes
            .iter()
            .enumerate()
            .filter(|&(_, &i)| out.json["nodes"][i]["name"] == bone.parent);
        let Some((slot, &parent)) = matches.next() else {
            return Err(format!("unknown parent joint '{}'", bone.parent));
        };
        if matches.next().is_some() {
            return Err(format!("ambiguous parent joint '{}'", bone.parent));
        }
        let parent_inverse = Mat4::from_cols_array_2d(&inverse[slot]);
        let head = parent_inverse.transform_point3(Vec3::from(bone.head));
        let tail = parent_inverse.transform_point3(Vec3::from(bone.tail)) - head;
        if !head.is_finite()
            || !tail.is_finite()
            || tail.length_squared() < 1e-12
            || bone.weights.is_empty()
        {
            return Err(format!(
                "{} needs a nonzero segment and vertex weights",
                bone.name
            ));
        }
        let depth = if slot >= original_joints {
            let (_, end, depth) = tips.remove(&parent).ok_or("garment chains cannot fork")?;
            if !Vec3::from(bone.head).abs_diff_eq(end, 1e-5) {
                return Err(format!("{} must start at its parent's tail", bone.name));
            }
            if depth == 16 {
                return Err("og.SpringBone supports at most 16 bones per chain".into());
            }
            depth + 1
        } else {
            1
        };
        let joint = nodes.len() as u16;
        for (&v, &w) in &bone.weights {
            if v >= joints.len() || !(w > 0. && w <= 1.) {
                return Err(format!("{}: invalid vertex {v} or weight {w}", bone.name));
            }
            // At rest the child has its parent's skin matrix. Never evict
            // another limb to make room for a partial transfer.
            let source = (0..4)
                .find(|&i| joints[v][i] as usize == slot && weights[v][i] > 0.)
                .ok_or_else(|| format!("vertex {v} has no influence from {}", bone.parent))?;
            if w == 1. {
                joints[v][source] = joint;
            } else {
                let free = weights[v].iter().position(|&a| a == 0.)
                    .ok_or_else(|| format!("vertex {v}: four joints already active; transfer the full parent weight or repaint"))?;
                joints[v][free] = joint;
                weights[v][free] = weights[v][source] * w;
                weights[v][source] -= weights[v][free];
            }
        }
        let id = append(
            out,
            "nodes",
            json!({"name":bone.name,"translation":head.to_array(),"children":[]}),
        );
        let p = &mut out.json["nodes"][parent];
        if p["children"].is_null() {
            p["children"] = json!([]);
        }
        p["children"].as_array_mut().unwrap().push(json!(id));
        tips.insert(id, (tail, Vec3::from(bone.tail), depth));
        nodes.push(id);
        inverse.push((Mat4::from_translation(-head) * parent_inverse).to_cols_array_2d());
        notes.push(format!(
            "garment: {} joint {joint} under {} ({} vertices)",
            bone.name,
            bone.parent,
            bone.weights.len()
        ));
    }
    // SpringBone reads the final child's local translation as its rest tail.
    for (id, (tail, _, depth)) in tips {
        notes.push(format!(
            "og.SpringBone: bone: {}, bones: {depth}",
            out.json["nodes"][id]["name"]
        ));
        let tip = append(out, "nodes", json!({"translation":tail.to_array()}));
        out.json["nodes"][id]["children"] = json!([tip]);
    }
    let view = out.view(bytemuck::cast_slice(&inverse));
    let accessor = append(
        out,
        "accessors",
        json!({"bufferView":view,"componentType":5126,"type":"MAT4","count":nodes.len()}),
    );
    out.json["skins"][skin.index()]["joints"] = json!(nodes);
    out.json["skins"][skin.index()]["inverseBindMatrices"] = json!(accessor);
    for (semantic, component, data) in [
        ("JOINTS_0", 5123, bytemuck::cast_slice(&joints)),
        ("WEIGHTS_0", 5126, bytemuck::cast_slice(&weights)),
    ] {
        let view = out.view(data);
        let accessor = append(
            out,
            "accessors",
            json!({"bufferView":view,"componentType":component,"type":"VEC4","count":joints.len()}),
        );
        out.json["meshes"][rig.mesh]["primitives"][rig.primitive]["attributes"][semantic] =
            json!(accessor);
    }
    Ok(notes)
}
