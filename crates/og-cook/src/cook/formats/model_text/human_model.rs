//! A `file.model` human as glTF: og-shape shapes and dresses the person, and
//! this writes the head's surfaces, with their expressions as morph targets,
//! the body's, with the shapes its joints bend it by, and the hands' as
//! meshes on one skin, then those of what they wear.
use super::plant_model::{Embedded, Slot, png};
use super::skinned::bind;
use super::*;
use crate::cook::formats::anim::pose_shapes::{Follow, Joint, PoseShapes};
use crate::cook::formats::human_model::model;
use crate::cook::formats::model::coats::{Coat, Coats};
use crate::cook::source_schemas::world::model as input;
use og_shape::generators::human::{
    COLLARBONE, Cut, EYE_TEXELS, Features, Girths, Grown, Hair, Hairline, Human, IRIS, IRIS_DEPTH,
    Part, Samples, Skin, brows, eye, hair, human, skin,
};

/// What tells one wearer from another: build, face and features.
fn wearer(d: &input::Human) -> u64 {
    let f = d.features.as_ref();
    let own = [
        d.height,
        d.sex.unwrap_or(0.0),
        d.weight.unwrap_or(0.0),
        f.map_or(0.0, |f| f64::from(f.seed) + 1.0),
    ];
    let bytes = own.into_iter().flat_map(|x| x.to_bits().to_le_bytes());
    let face = d.face.iter().flat_map(|f| f.bytes());
    bytes.chain(face).fold(0xCBF2_9CE4_8422_2325, |h, b| {
        (h ^ u64::from(b)).wrapping_mul(0x100_0000_01B3)
    })
}

pub(super) fn grow(name: &str, d: &input::Human) -> Result<Grown, String> {
    let who = Human {
        height: d.height,
        sex: d.sex.unwrap_or(0.0),
        weight: d.weight.unwrap_or(0.0),
        shoulders: d.shoulders.unwrap_or(0.0),
        muscle: d.muscle.unwrap_or(0.0),
        age: d.age.unwrap_or(0.2),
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
        wear: super::human_wear::garments(&d.wear, wearer(d)),
    };
    let mut grown = human(model()?, &who).map_err(|e| format!("human '{name}': {e}"))?;
    if let Some(s) = &d.skin {
        let on = grown.parts.iter().find(|p| p.name == "skin");
        let hairs = on.and_then(|on| brows(on, &own_skin(d, s)));
        grown.parts.extend(hairs);
    }
    Ok(grown)
}

/// Where the item's hair grows, on the scalp and in the paint under it.
fn hairline(d: &input::Human) -> Hairline {
    let usual = Hairline::default();
    let own = d.hair.as_ref().and_then(|h| h.hairline.as_ref());
    own.map_or(usual, |l| Hairline {
        height: l.height.unwrap_or(usual.height),
        temples: l.temples.unwrap_or(usual.temples),
        nape: l.nape.unwrap_or(usual.nape),
    })
}

/// What the item says of the skin, the rest as usual.
fn own_skin(person: &input::Human, d: &input::Skin) -> Skin {
    let usual = Skin::default();
    Skin {
        tone: d.tone.unwrap_or(usual.tone),
        undertone: d.undertone.unwrap_or(usual.undertone),
        flush: d.flush.unwrap_or(usual.flush),
        lips: d.lips.unwrap_or(usual.lips),
        freckles: d.freckles.unwrap_or(usual.freckles),
        moles: d.moles.unwrap_or(usual.moles),
        age: d.age.or(person.age).unwrap_or(usual.age),
        hair: d.hair.unwrap_or(usual.hair),
        brows: d.brows.unwrap_or(usual.brows),
        scalp: d.scalp.unwrap_or(usual.scalp),
        hairline: hairline(person),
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
            let coat = d.hair.as_ref().map(|_| "hair");
            let known = || grown.parts.iter().map(|p| p.name).chain(coat);
            if !known().any(|p| p == part) {
                let known: Vec<&str> = known().collect();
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
    person: &input::Human,
    look: &mut BTreeMap<String, usize>,
    materials: &mut Vec<serde_json::Value>,
    embedded: &mut Vec<Embedded>,
    bin: &mut Bin,
) -> Result<(), String> {
    let Some(d) = &person.skin else {
        return Ok(());
    };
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
    let whose = own_skin(person, d);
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
                view: png(bin, rgba, [painted.side; 2], &format!("{part} {what}"))?,
                material,
                slot,
            });
        }
    }
    Ok(())
}

/// Gives what the item names no material for one a person has: eyes of their
/// own, dark lashes, teeth and a mouth. The suit takes the colour of the
/// first top over it, so that no white shows where clothes part.
pub(super) fn usual(
    name: &str,
    person: &input::Human,
    known: &BTreeMap<String, usize>,
    look: &mut BTreeMap<String, usize>,
    materials: &mut Vec<serde_json::Value>,
    embedded: &mut Vec<Embedded>,
    bin: &mut Bin,
) -> Result<(), String> {
    for (part, colour, roughness) in [
        ("eyes", [1.0, 1.0, 1.0], 0.3),
        ("lashes", [0.012, 0.009, 0.008], 0.45),
        ("teeth", [0.75, 0.7, 0.6], 0.25),
        ("gums", [0.45, 0.13, 0.12], 0.35),
        ("tongue", [0.45, 0.13, 0.12], 0.35),
    ] {
        if look.contains_key(part) {
            continue;
        }
        let [r, g, b] = colour;
        let mut own = serde_json::json!({
            "name": format!("{name}-{part}"),
            "pbrMetallicRoughness": {
                "baseColorFactor": [r, g, b, 1.0], "metallicFactor": 0.0, "roughnessFactor": roughness
            }
        });
        if part == "eyes" {
            own["extensions"]["KHR_materials_clearcoat"] =
                serde_json::json!({ "clearcoatFactor": 1.0, "clearcoatRoughnessFactor": 0.03 });
            own["extras"]["ogMaterial"] =
                serde_json::json!({ "irisRadius": IRIS, "irisDepth": IRIS_DEPTH });
            let skin = person.skin.as_ref();
            let tone = skin.and_then(|s| s.tone).unwrap_or(Skin::default().tone);
            let who = wearer(person) ^ u64::from(skin.and_then(|s| s.seed).unwrap_or(0));
            let painted = eye((who ^ (who >> 32)) as u32, tone);
            embedded.push(Embedded {
                view: png(bin, &painted, [EYE_TEXELS; 2], "eyes")?,
                material: materials.len(),
                slot: Slot::Colour,
            });
        }
        materials.push(own);
        look.insert(part.into(), materials.len() - 1);
    }
    let over = (person.wear.iter())
        .filter(|g| matches!(g.input, input::wear::GarmentInput::Top(_)))
        .find_map(|g| known.get(g.materials.get("cloth")?));
    if let Some(cloth) = over
        && !look.contains_key("suit")
    {
        look.insert("suit".into(), *cloth);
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

/// Grows the item's hair on the person whose bones are the nodes from `node`
/// on, in the skin's hair colour where it has no material of its own.
pub(super) fn coats(
    name: &str,
    d: &input::Human,
    grown: &Grown,
    node: usize,
    look: &BTreeMap<String, usize>,
    materials: &mut Vec<serde_json::Value>,
    (table, data): &mut (Coats, Vec<f32>),
) -> Result<(), String> {
    let Some(h) = &d.hair else {
        return Ok(());
    };
    let usual = Hair::default();
    let style = Hair {
        hairline: hairline(d),
        part: h.part,
        sweep: h.sweep.unwrap_or(usual.sweep),
        length: h.length.unwrap_or(usual.length),
        sides: h.sides.unwrap_or(usual.sides),
        fringe: h.fringe.unwrap_or(usual.fringe),
        layers: h.layers.unwrap_or(usual.layers),
        curl: h.curl.unwrap_or(usual.curl),
        wave: h.wave.unwrap_or(usual.wave),
        volume: h.volume.unwrap_or(usual.volume),
        tie: None,
        strands: h.strands,
        seed: h.seed.unwrap_or(usual.seed),
    };
    let styled = hair(grown, &style).map_err(|e| format!("human '{name}': {e}"))?;
    if styled.coats.is_empty() {
        return Ok(());
    }
    let head = grown.bones.iter().position(|b| b.name == "head");
    let head = head.ok_or_else(|| format!("human '{name}' has no head"))?;
    // The body under it, in the head's space.
    let mut capsules = Vec::new();
    for c in &styled.contacts {
        let Some(bone) = grown.bones.iter().find(|b| b.name == c.bone) else {
            continue;
        };
        let to = bone.head - grown.bones[head].head;
        capsules.extend((c.a + to).as_vec3().to_array());
        capsules.extend((c.b + to).as_vec3().to_array());
        capsules.push(c.radius as f32);
    }
    let material = look.get("hair").copied().unwrap_or_else(|| {
        let [r, g, b] = (d.skin.as_ref()).map_or(Skin::default().hair, |s| own_skin(d, s).hair);
        materials.push(serde_json::json!({
            "name": format!("{name}-hair"),
            "doubleSided": true,
            "pbrMetallicRoughness": {
                "baseColorFactor": [r, g, b, 1.0], "metallicFactor": 0.0, "roughnessFactor": 0.34
            },
            "extras": { "ogMaterial": { "hair": 1.0 } }
        }));
        materials.len() - 1
    });
    for c in &styled.coats {
        table.coats.push(Coat {
            node: node + head,
            material: material as u32,
            first: data.len() as u32,
            vertices: c.positions.len() as u32,
            triangles: (c.indices.len() / 3) as u32,
            curves: c.roots.len() as u32,
            segments: c.segments,
            capsules: (capsules.len() / 7) as u32,
            strands: c.strands,
            seed: style.seed,
            length: c.length as f32,
            width: c.width as f32,
            clump: c.clump as f32,
        });
        data.extend(c.positions.as_flattened());
        data.extend(&c.density);
        data.extend(c.indices.iter().map(|i| *i as f32));
        data.extend((c.roots.iter()).flat_map(|(t, [u, v])| [*t as f32, *u, *v]));
        data.extend(c.edges.as_flattened());
        data.extend(&capsules);
    }
    Ok(())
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
            if k == body
                && let Some(collar) = bones[b.bone].parent
                && ["leftUpperArm", "rightUpperArm"].contains(&&*bones[b.bone].name)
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

#[test]
fn unlaced_boot_trim_stays_above_the_ankle() {
    let desc = serde_json::from_value(serde_json::json!({
        "height": 1.79, "wear": [{"name":"boots", "input":{"kind":"shoes", "desc":{
            "collar":1.0, "laces":0
        }}}]
    }))
    .unwrap();
    let person = grow("guard", &desc).unwrap();
    let ankle = person
        .bones
        .iter()
        .find(|b| b.name == "leftFoot")
        .unwrap()
        .head
        .y as f32;
    let trim = person.worn[0]
        .parts
        .iter()
        .find(|p| p.name == "trim")
        .unwrap();
    let low = trim
        .mesh
        .positions
        .iter()
        .map(|p| p[1])
        .fold(f32::INFINITY, f32::min);
    assert!(
        low.is_finite() && low > ankle,
        "trim at {low}, ankle at {ankle}"
    );
}

#[test]
fn plate_stops_above_the_belt_and_can_be_worn_alone() {
    let fitted = |top: serde_json::Value| {
        let desc = serde_json::from_value(serde_json::json!({
            "height": 1.79, "wear": [{"name":"guard", "input":{"kind":"top", "desc":top}}]
        }))
        .unwrap();
        grow("guard", &desc).unwrap().worn.remove(0)
    };
    let guard = fitted(serde_json::json!({"belt":{}, "armor":{}}));
    let part = |name: &str| guard.parts.iter().find(|p| p.name == name).unwrap();
    let belt = &part("belt").mesh.positions;
    assert!(belt.iter().any(|p| p[2] < -0.05));
    assert!(part("buckle").mesh.positions.iter().all(|p| p[2] > 0.0));
    let high = belt.iter().map(|p| p[1]).fold(f32::NEG_INFINITY, f32::max);
    for name in ["armor", "edging"] {
        assert!(part(name).mesh.positions.iter().all(|p| p[1] > high));
    }
    let alone = fitted(serde_json::json!({"armor":{"shoulderLayers":0}}));
    assert!(!alone.parts.iter().any(|p| p.name == "belt"));
    assert!(
        alone
            .parts
            .iter()
            .any(|p| p.name == "armor" && p.mesh.positions.iter().any(|p| p[1] < high))
    );
}

#[test]
fn long_coat_has_one_hem_across_both_thighs() {
    let desc = serde_json::from_value(serde_json::json!({
        "height": 1.79, "wear": [{"name":"coat", "input":{"kind":"top", "desc":{
            "length":1.5, "hemBand":0.03, "sleeve":0.25
        }}}]
    }))
    .unwrap();
    let person = grow("coat", &desc).unwrap();
    let height = |name: &str| person.bones.iter().find(|b| b.name == name).unwrap().head.y as f32;
    let thigh = height("leftUpperLeg");
    let knee = height("leftLowerLeg");
    let trim = person.worn[0]
        .parts
        .iter()
        .find(|p| p.name == "trim")
        .unwrap();
    for side in [-1., 1.] {
        let middle = trim
            .mesh
            .positions
            .iter()
            .filter(|p| p[0].abs() < 0.02 && p[2] * side > 0.05);
        let hem = middle.map(|p| p[1]).fold(f32::INFINITY, f32::min);
        assert!(
            (knee..(knee + thigh) * 0.5).contains(&hem),
            "hem at {hem}, knee {knee}, hip {thigh}"
        );
    }
}

#[test]
fn left_limbs_do_not_lift_the_right_sleeve_of_a_layered_top() {
    let top = |name: &str, sleeve: f64, chest: f64| {
        serde_json::json!({
            "name": name, "input": {"kind":"top", "desc": {
                "sleeve": sleeve, "chest": chest, "cuffBand": 0.035
            }}
        })
    };
    let desc = serde_json::from_value(serde_json::json!({
        "height": 1.79, "wear": [top("shirt", 0.97, 0.09),
            top("jacket", 0.38, 0.17), top("vest", 0.14, 0.25)]
    }))
    .unwrap();
    let person = grow("guard", &desc).unwrap();
    for layer in &person.worn[1..] {
        for name in ["cloth", "trim"] {
            let part = layer.parts.iter().find(|p| p.name == name).unwrap();
            let mut left = 0f32;
            let mut right = 0f32;
            for (i, p) in part.mesh.positions.iter().enumerate() {
                if p[0] >= -0.12 || p[1] <= 1.28 {
                    continue;
                }
                for bend in &layer.bends {
                    let bone = &person.bones[bend.bone].name;
                    let count = match &bend.samples {
                        Samples::Angles { at, .. } => at.len(),
                        Samples::Directions { at, .. } => at.len(),
                    };
                    for shape in &part.expressions[bend.first..bend.first + count] {
                        let distance = glam::Vec3::from_array(shape.positions[i]).length();
                        if bone.starts_with("left") {
                            left = left.max(distance);
                        } else if bone == "rightUpperArm" {
                            right = right.max(distance);
                        }
                    }
                }
            }
            assert_eq!(left, 0.0, "{} {name} moved with the other side", layer.name);
            assert!(right > 0.001, "{} {name} follows the right arm", layer.name);
        }
    }
}
