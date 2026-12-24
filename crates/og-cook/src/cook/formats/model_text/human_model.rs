//! A `file.model` human as glTF: og-shape shapes and dresses the person, and
//! this writes the head's surfaces, with their expressions as morph targets,
//! the body's, with the shapes its joints bend it by, and the hands' as
//! meshes on one skin, then those of what they wear.
use super::plant_model::{Embedded, Slot, png};
use super::skinned::bind;
use super::*;
use crate::cook::formats::anim::pose_shapes::{Follow, Joint, PoseShapes};
use crate::cook::formats::human_model::model;
use crate::cook::source_schemas::world::model as input;
use og_shape::generators::human::{
    COLLARBONE, Cut, Features, Girths, Grown, Human, Part, Samples, Skin, brows, human, skin,
};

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
        features: d.features.as_ref().map(|f| Features {
            seed: f.seed,
            strength: f.strength.unwrap_or(1.0),
        }),
        suit: d.suit.as_ref().map_or_else(Cut::default, |s| Cut {
            sleeves: s.sleeves.unwrap_or(1.0),
            legs: s.legs.unwrap_or(1.0),
        }),
        wear: super::human_wear::garments(&d.wear),
    };
    let mut grown = human(model()?, &who).map_err(|e| format!("human '{name}': {e}"))?;
    if let Some(s) = &d.skin {
        let on = grown.parts.iter().find(|p| p.name == "skin");
        let hairs = on.and_then(|on| brows(on, &own_skin(s)));
        grown.parts.extend(hairs);
    }
    Ok(grown)
}

/// What the item says of the skin, the rest as usual.
fn own_skin(d: &input::Skin) -> Skin {
    let usual = Skin::default();
    Skin {
        tone: d.tone.unwrap_or(usual.tone),
        undertone: d.undertone.unwrap_or(usual.undertone),
        flush: d.flush.unwrap_or(usual.flush),
        lips: d.lips.unwrap_or(usual.lips),
        freckles: d.freckles.unwrap_or(usual.freckles),
        moles: d.moles.unwrap_or(usual.moles),
        age: d.age.unwrap_or(usual.age),
        hair: d.hair.unwrap_or(usual.hair),
        brows: d.brows.unwrap_or(usual.brows),
        scalp: d.scalp.unwrap_or(usual.scalp),
        hairline: usual.hairline,
        beard: d.beard.unwrap_or(usual.beard),
        seed: d.seed.unwrap_or(usual.seed),
        texels: d.texels.unwrap_or(usual.texels),
    }
}

/// The material index of each part the item names one for.
pub(super) fn look(
    name: &str,
    d: &input::Human,
    grown: &Grown,
    materials: &BTreeMap<String, usize>,
) -> Result<BTreeMap<String, usize>, String> {
    d.materials
        .iter()
        .map(|(part, m)| {
            if !grown.parts.iter().any(|p| p.name == part) {
                let known: Vec<&str> = grown.parts.iter().map(|p| p.name).collect();
                return Err(format!(
                    "human '{name}' has no part '{part}'; it has {}",
                    known.join(", ")
                ));
            }
            let i = materials
                .get(m)
                .ok_or_else(|| format!("'{m}' is not a material defined above human '{name}'"))?;
            Ok((part.clone(), *i))
        })
        .collect()
}

/// Paints the person's own skin onto copies of the skin's material, one for
/// the head and one for the hands and limbs, and gives the brows their hair's
/// colour, where these have no material of their own.
pub(super) fn paint(
    name: &str,
    grown: &Grown,
    d: &input::Skin,
    look: &mut BTreeMap<String, usize>,
    materials: &mut Vec<serde_json::Value>,
    embedded: &mut Vec<Embedded>,
    bin: &mut Bin,
) -> Result<(), String> {
    let Some(&from) = look.get("skin") else {
        return Err(format!(
            "human '{name}' paints its skin but names no material for it"
        ));
    };
    let mut own = materials[from].clone();
    let textured = |m: &serde_json::Value| {
        let pbr = &m["pbrMetallicRoughness"];
        [
            &pbr["baseColorTexture"],
            &pbr["metallicRoughnessTexture"],
            &m["normalTexture"],
            &m["occlusionTexture"],
        ]
        .iter()
        .any(|t| !t.is_null())
    };
    if textured(&own) {
        return Err(format!(
            "human '{name}' paints its skin; its material carries no maps of its own"
        ));
    }
    let whose = own_skin(d);
    let painted = skin(model()?, &whose).map_err(|e| format!("human '{name}': {e}"))?;
    if grown.parts.iter().any(|p| p.name == "brows") && !look.contains_key("brows") {
        let [r, g, b] = whose.hair;
        materials.push(serde_json::json!({
            "name": format!("{name}-brows"),
            "pbrMetallicRoughness": {
                "baseColorFactor": [r, g, b, 1.0], "metallicFactor": 0.0, "roughnessFactor": 0.5
            }
        }));
        look.insert("brows".into(), materials.len() - 1);
    }
    // The painted map is the roughness itself.
    own["pbrMetallicRoughness"]["roughnessFactor"] = 1.into();
    for (part, maps) in [("skin", &painted.head), ("hands", &painted.body)] {
        if look.get(part).is_some_and(|m| *m != from) {
            continue;
        }
        own["name"] = format!("{name}-{part}").into();
        materials.push(own.clone());
        let material = materials.len() - 1;
        look.insert(part.into(), material);
        for (slot, rgba, what) in [
            (Slot::Colour, &maps.colour, "colour"),
            (Slot::Normal, &maps.normal, "normal"),
            (Slot::Finish, &maps.finish, "finish"),
        ] {
            embedded.push(Embedded {
                view: png(bin, rgba, painted.side, &format!("{part} {what}"))?,
                material,
                slot,
            });
        }
    }
    Ok(())
}

/// The least width (px) lashes and brows draw at: at 1 the gaps between a
/// slanted hair's pixels show.
const HAIR_PIXELS: f64 = 1.5;

/// Gives the lashes and brows materials of their own that thin out with
/// distance (`StandardMaterial::minWidth`): a face across a room is some
/// eighty pixels wide, and a hair of it a twentieth of one.
pub(super) fn thin(
    name: &str,
    look: &mut BTreeMap<String, usize>,
    materials: &mut Vec<serde_json::Value>,
) {
    for part in ["lashes", "brows"] {
        let Some(from) = look.get_mut(part) else {
            continue;
        };
        let label = format!("{name}-{part}");
        // The brows' may be their own already (`paint`).
        if materials[*from]["name"] != label.as_str() {
            materials.push(materials[*from].clone());
            *from = materials.len() - 1;
            materials[*from]["name"] = label.into();
        }
        materials[*from]["extras"]["ogMaterial"]["minWidth"] = HAIR_PIXELS.into();
    }
}

/// Adds the person's table of what follows and shapes its pose: its bones are
/// the nodes from `node` on, its meshes those from `mesh` on in the order
/// [`meshes`] writes them.
pub(super) fn pose_table(grown: &Grown, node: usize, mesh: usize, to: &mut PoseShapes) {
    let bones = &grown.bones;
    // The body's mesh follows the head's, and the hands' has its shapes where
    // it has any; the garments' follow those.
    let body = mesh + 1;
    let bare = (grown.parts.iter()).any(|p| p.name == "hands" && !p.expressions.is_empty());
    let own = [Some(body), bare.then_some(mesh + 2)];
    let own = own.into_iter().flatten().map(|k| (k, &grown.bends));
    let worn = grown.worn.iter().map(|w| &w.bends);
    for (k, bends) in own.chain((mesh + 3..).zip(worn)) {
        for b in bends {
            let (way, angles, directions) = match &b.samples {
                Samples::Angles { axis, at } => {
                    (*axis, at.iter().map(|a| *a as f32).collect(), Vec::new())
                }
                Samples::Directions { rest, at } => {
                    let at = at.iter().map(|d| d.as_vec3().normalize().to_array());
                    (*rest, Vec::new(), at.collect())
                }
            };
            let way = way.as_vec3().normalize().to_array();
            let arm = bones[b.bone].name.strip_suffix("Arm");
            if k == body
                && let Some(collar) = bones[b.bone].parent
                && arm.is_some_and(|side| side == "Left" || side == "Right")
            {
                to.follows.push(Follow {
                    node: node + collar,
                    source: node + b.bone,
                    share: COLLARBONE,
                    rest: way,
                    up: [0.0, 1.0, 0.0],
                });
            }
            to.joints.push(Joint {
                node: node + b.bone,
                mesh: k as u32,
                first: b.first as u32,
                way,
                angles,
                directions,
            });
        }
    }
}

/// Its meshes, each part with its material in `look`, a garment's in its own
/// of `worn`.
pub(super) fn meshes(
    name: &str,
    grown: &Grown,
    look: &BTreeMap<String, usize>,
    worn: &[BTreeMap<String, usize>],
    bin: &mut Bin,
) -> Result<Vec<serde_json::Value>, String> {
    // A mesh's surfaces share its morph targets.
    let (mut head, mut body, mut hands): (Vec<&Part>, Vec<&Part>, Vec<&Part>) = Default::default();
    for p in &grown.parts {
        match p.name {
            "suit" => body.push(p),
            "hands" => hands.push(p),
            _ => head.push(p),
        }
    }
    let mut all = vec![
        ("head", head, look),
        ("body", body, look),
        ("hands", hands, look),
    ];
    for (w, look) in grown.worn.iter().zip(worn) {
        all.push((&w.name, w.parts.iter().collect(), look));
    }
    let mut out = Vec::new();
    for (k, (label, parts, look)) in all.into_iter().enumerate() {
        let mut primitives = Vec::with_capacity(parts.len());
        for p in &parts {
            let material = look.get(p.name).copied().unwrap_or(usize::MAX);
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
        let shapes = parts.first().map_or(0, |p| p.expressions.len());
        if shapes > 0 {
            mesh["weights"] = vec![0.0; shapes].into();
        }
        // Bends go unnamed: the pose alone weighs them.
        if k == 0 {
            mesh["extras"] = serde_json::json!({ "targetNames": grown.expressions });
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
