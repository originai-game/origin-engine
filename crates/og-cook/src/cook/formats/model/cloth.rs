//! What an import says its clothes are made of (`fabric`, `pieces`), written
//! where a generated garment has it: a mesh's `ogFabric`, and a vertex's
//! `_OG_PIECE`.
use super::{GltfSource, plain, wear};
use crate::cook::source_schemas::world::import::{Model, PieceKind, WornFabric};
use glam::DVec3;
use og_core::cloth::Piece;
use og_shape::mesh::Weights;
use serde_json::json;
use std::collections::BTreeMap;

/// A model file, and what to tell of how it was made.
type Made = (Vec<u8>, Vec<String>);

/// The model with what its import says of its cloth; `None` where that is nothing.
pub(crate) fn marked(src: &GltfSource, d: &Model) -> Result<Option<Made>, String> {
    if d.fabric.is_none() && d.pieces.is_empty() {
        return Ok(None);
    }
    let mut json = src.json.clone();
    let mut buffers: Vec<_> = src.buffers.iter().map(|b| b.0.clone()).collect();
    let mut out = plain::Out {
        json: &mut json,
        buffers: &mut buffers,
        extra: Vec::new(),
    };
    let names: Vec<&str> = (src.doc.materials())
        .filter(|m| m.index().is_some())
        .map(|m| m.name().unwrap_or_default())
        .collect();
    let known = |what: &str, name: &str| {
        if names.contains(&name) {
            return Ok(());
        }
        let all = names.join(", ");
        Err(format!(
            "{what} names material `{name}`; the model has {all}"
        ))
    };
    if let Some(fabric) = &d.fabric {
        if let WornFabric::ByMaterial(by) = fabric {
            for name in by.keys() {
                known("fabric", name)?;
            }
        }
        for mesh in src.doc.meshes() {
            let mut of = None;
            for p in mesh.primitives() {
                let own = match fabric {
                    WornFabric::All(f) => Some(f.kind()),
                    WornFabric::ByMaterial(by) => {
                        (p.material().name().and_then(|n| by.get(n))).map(|f| f.kind())
                    }
                };
                if of.is_some() && own.is_some() && own != of {
                    return Err(format!(
                        "fabric: mesh {} (`{}`) wears two fabrics, and a mesh is one cloth: give its materials the same fabric, or export each as a mesh of its own",
                        mesh.index(),
                        mesh.name().unwrap_or_default()
                    ));
                }
                of = of.or(own);
            }
            if let Some(kind) = of {
                let extras = &mut out.json["meshes"][mesh.index()]["extras"];
                if !extras.is_object() {
                    *extras = json!({});
                }
                extras["ogFabric"] = kind.into();
            }
        }
    }
    let mut notes = Vec::new();
    if !d.pieces.is_empty() {
        let mut all =
            wear::placed(src, &|_| true, &BTreeMap::new()).map_err(|e| format!("pieces: {e}"))?;
        let mut of: Vec<Vec<Piece>> = (all.iter())
            .map(|p| vec![Piece::Cloth; p.points.len()])
            .collect();
        for (k, d) in d.pieces.iter().enumerate() {
            let what = format!("pieces[{k}] ({})", d.piece);
            if let Some(name) = &d.material {
                known(&what, name)?;
            }
            let (low, high) = match (d.min, d.max) {
                (Some(a), Some(b)) => (DVec3::from(a), DVec3::from(b)),
                (None, None) if d.material.is_some() => (DVec3::MIN, DVec3::MAX),
                (None, None) => {
                    return Err(format!(
                        "{what} says not where it is: give it a `material`, or a `min` and a `max`"
                    ));
                }
                _ => return Err(format!("{what} has half a box: give both `min` and `max`")),
            };
            let piece = match d.piece {
                PieceKind::Band => Piece::Band,
                PieceKind::Belt => Piece::Belt,
                PieceKind::Plate => Piece::Plate,
            };
            let mut count = 0;
            for (p, of) in all.iter().zip(&mut of) {
                if let Some(name) = d.material.as_deref()
                    && material(src, p) != Some(name)
                {
                    continue;
                }
                for (at, of) in p.points.iter().zip(of) {
                    if at.cmpge(low).all() && at.cmple(high).all() {
                        *of = piece;
                        count += 1;
                    }
                }
            }
            if count == 0 {
                let (a, b) = wear::bounds(&all, glam::DMat4::IDENTITY);
                return Err(format!(
                    "{what} holds no vertex: in metres the model spans x {:.2} to {:.2}, y {:.2} to {:.2}, z {:.2} to {:.2}",
                    a.x, b.x, a.y, b.y, a.z, b.z
                ));
            }
            notes.push(format!("{what}: {count} vertices"));
        }
        let plates: Vec<Vec<bool>> = (of.iter())
            .map(|of| of.iter().map(|p| *p == Piece::Plate).collect())
            .collect();
        let own = wear::weld(&all, glam::DMat4::IDENTITY);
        let mut rows: Vec<Vec<Weights>> = (all.iter_mut())
            .map(|p| std::mem::take(&mut p.weights))
            .collect();
        rigid(&all, &own, &plates, &mut rows);
        for (((p, of), plates), rows) in all.iter().zip(of).zip(plates).zip(rows) {
            let scalar = json!({ "type": "SCALAR" });
            let words: Vec<f32> = of.iter().map(|&p| f32::from(p as u8)).collect();
            let mut made = vec![(
                "_OG_PIECE",
                out.accessor(&scalar, &words, 1, 5126, false, None),
            )];
            let skinned = rows.iter().any(|w| w.weights[0] > 0.0);
            if skinned && plates.contains(&true) {
                let vec4 = json!({ "type": "VEC4" });
                let joints: Vec<f32> = rows
                    .iter()
                    .flat_map(|w| w.bones.map(|b| b as f32))
                    .collect();
                let weights: Vec<f32> =
                    (rows.iter().flat_map(|w| w.weights.map(|w| w as f32))).collect();
                made.push((
                    "JOINTS_0",
                    out.accessor(&vec4, &joints, 4, 5123, false, None),
                ));
                made.push((
                    "WEIGHTS_0",
                    out.accessor(&vec4, &weights, 4, 5126, false, None),
                ));
            }
            let mesh = (src.doc.nodes().nth(p.node).and_then(|n| n.mesh())).expect("a placed mesh");
            let attributes =
                &mut out.json["meshes"][mesh.index()]["primitives"][p.primitive]["attributes"];
            for (name, accessor) in made {
                attributes[name] = accessor.into();
            }
        }
    }
    super::asset::embed_images(src, &mut out)?;
    out.extra_buffer();
    Ok(Some((super::asset::pack(json, buffers)?, notes)))
}

pub(super) fn primitive<'a>(src: &'a GltfSource, p: &wear::Placed) -> gltf::Primitive<'a> {
    (src.doc.nodes().nth(p.node))
        .and_then(|n| n.mesh()?.primitives().nth(p.primitive))
        .expect("a placed primitive")
}

fn material<'a>(src: &'a GltfSource, p: &wear::Placed) -> Option<&'a str> {
    primitive(src, p).material().name()
}

/// Which of a primitive's `count` vertices are armour.
pub(super) fn plates(
    src: &GltfSource,
    p: &gltf::Primitive<'_>,
    count: usize,
) -> Result<Vec<bool>, String> {
    let piece = gltf::Semantic::Extras("OG_PIECE".into());
    let Some(a) = p.get(&piece) else {
        return Ok(vec![false; count]);
    };
    let (words, _) = plain::read_accessor(&src.json, &src.buffers, a.index())?;
    Ok(words
        .iter()
        .map(|&w| w == f32::from(Piece::Plate as u8))
        .collect())
}

/// Gives each plate, all that hangs together of one, to the bone it lies on
/// most. Skinned by several it would bend between them.
pub(super) fn rigid(
    all: &[wear::Placed],
    own: &wear::Surface,
    plates: &[Vec<bool>],
    rows: &mut [Vec<Weights>],
) {
    let count = own
        .point
        .iter()
        .flatten()
        .max()
        .map_or(0, |&m| m as usize + 1);
    let mut up: Vec<u32> = (0..count as u32).collect();
    fn root(up: &mut [u32], mut i: u32) -> u32 {
        while up[i as usize] != i {
            up[i as usize] = up[up[i as usize] as usize];
            i = up[i as usize];
        }
        i
    }
    for ((p, points), plates) in all.iter().zip(&own.point).zip(plates) {
        for t in &p.triangles {
            if t.iter().all(|&i| plates[i as usize]) {
                let [a, b, c] = t.map(|i| root(&mut up, points[i as usize]));
                up[b as usize] = a;
                let c = root(&mut up, c);
                up[c as usize] = a;
            }
        }
    }
    let mut lies: BTreeMap<u32, BTreeMap<u32, f64>> = BTreeMap::new();
    for ((points, plates), rows) in own.point.iter().zip(plates).zip(&*rows) {
        for ((&i, _), w) in points.iter().zip(plates).zip(rows).filter(|v| *v.0.1) {
            let on = lies.entry(root(&mut up, i)).or_default();
            for (bone, w) in w.pairs() {
                *on.entry(bone).or_default() += w;
            }
        }
    }
    for ((points, plates), rows) in own.point.iter().zip(plates).zip(rows) {
        for ((&i, _), w) in points.iter().zip(plates).zip(rows).filter(|v| *v.0.1) {
            let on = &lies[&root(&mut up, i)];
            if let Some((&bone, _)) = on.iter().max_by(|a, b| a.1.total_cmp(b.1)) {
                *w = Weights::from_raw([(bone, 1.0)]);
            }
        }
    }
}
