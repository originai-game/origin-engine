//! What a `file.model` human has on: its declaration, its materials and its
//! meshes, one a garment.
use super::plant_model::{Embedded, Slot, png};
use super::*;
use crate::cook::source_schemas::world::model::wear as input;
use og_shape::generators::human::{
    Armor, Belt, Bottom, Garment, GarmentKind, Neck, Shoes, Top, Worn,
};

/// What the items say, the rest as usual.
pub(super) fn garments(d: &[input::Garment], wearer: u64) -> Vec<Garment> {
    let kind = |g: &input::GarmentInput| match g {
        input::GarmentInput::Top(t) => {
            let n = t.neck.as_ref();
            let neck = |of: fn(&input::Neck) -> Option<f64>, usual| n.and_then(of).unwrap_or(usual);
            GarmentKind::Top(Top {
                belt: t.belt.as_ref().map(|b| Belt {
                    width: b.width.unwrap_or(0.055),
                    height: b.height.unwrap_or(0.0),
                }),
                armor: t.armor.as_ref().map(|a| Armor {
                    clearance: a.clearance.unwrap_or(0.012),
                    length: a.length.unwrap_or(1.0),
                    shoulder_layers: a.shoulder_layers.unwrap_or(2),
                }),
                length: t.length.unwrap_or(0.75),
                sleeve: t.sleeve.unwrap_or(0.33),
                neck: Neck {
                    width: neck(|n| n.width, 0.05),
                    front: neck(|n| n.front, 0.08),
                    back: neck(|n| n.back, 0.0),
                    shape: neck(|n| n.shape, 2.0),
                    band: neck(|n| n.band, 0.02),
                },
                chest: t.chest.unwrap_or(0.1),
                hem: t.hem.unwrap_or(0.1),
                cuff: t.cuff.unwrap_or(0.35),
                hang: t.hang.unwrap_or(0.85),
                hem_band: t.hem_band.unwrap_or(0.0),
                cuff_band: t.cuff_band.unwrap_or(0.0),
            })
        }
        input::GarmentInput::Bottom(b) => GarmentKind::Bottom(Bottom {
            rise: b.rise.unwrap_or(0.55),
            length: b.length.unwrap_or(0.93),
            hip: b.hip.unwrap_or(0.05),
            thigh: b.thigh.unwrap_or(0.12),
            knee: b.knee.unwrap_or(0.25),
            hem: b.hem.unwrap_or(0.6),
            hang: b.hang.unwrap_or(0.85),
            waist_band: b.waist_band.unwrap_or(0.035),
            hem_band: b.hem_band.unwrap_or(0.0),
        }),
        input::GarmentInput::Shoes(s) => GarmentKind::Shoes(Shoes {
            sole: s.sole.unwrap_or(0.028),
            collar: s.collar.unwrap_or(0.15),
            room: s.room.unwrap_or(0.012),
            toe: s.toe.unwrap_or(0.7),
            laces: s.laces.unwrap_or(6),
        }),
    };
    d.iter()
        .map(|g| Garment {
            name: g.name.clone(),
            kind: kind(&g.input),
            thickness: g.thickness.unwrap_or(0.0009),
            tile: g.tile.unwrap_or(0.1),
            stiffness: g.stiffness,
            seed: g.seed.map_or_else(|| own(wearer, &g.name), u64::from),
        })
        .collect()
}

/// A wearer's own seed for the garment of a name (FNV-1a).
fn own(wearer: u64, name: &str) -> u64 {
    let bytes = wearer.to_le_bytes().into_iter().chain(name.bytes());
    bytes.fold(0xCBF2_9CE4_8422_2325, |h, b| {
        (h ^ u64::from(b)).wrapping_mul(0x100_0000_01B3)
    })
}

/// The material of each part of a garment. Cloth is one sheet, so it takes a
/// copy of its material that draws both sides.
pub(super) fn look(
    human: &str,
    d: &input::Garment,
    worn: &Worn,
    known: &BTreeMap<String, usize>,
    materials: &mut Vec<serde_json::Value>,
    embedded: &mut Vec<Embedded>,
    bin: &mut Bin,
) -> Result<BTreeMap<String, usize>, String> {
    let name = format!("{human}'s {}", d.name);
    let mut out = BTreeMap::new();
    for (part, m) in &d.materials {
        // A band of no width has no cloth to colour.
        if part == "trim" || worn.parts.iter().any(|p| p.name == part) {
            let i = known
                .get(m)
                .ok_or_else(|| format!("'{m}' is not a material defined above {name}"))?;
            out.insert(part.clone(), *i);
        } else {
            let parts: Vec<&str> = worn.parts.iter().map(|p| p.name).collect();
            return Err(format!(
                "{name} has no part '{part}'; it has {}",
                parts.join(", ")
            ));
        }
    }
    if matches!(d.input, input::GarmentInput::Shoes(_)) {
        return Ok(out);
    }
    for (part, color, metal, rough) in [
        ("belt", [0.065, 0.027, 0.012], 0.0, 0.58),
        ("buckle", [0.57, 0.32, 0.09], 0.8, 0.32),
        ("armor", [0.21, 0.24, 0.28], 0.8, 0.34),
        ("edging", [0.57, 0.32, 0.09], 0.8, 0.32),
    ] {
        if worn.parts.iter().any(|p| p.name == part) {
            let mut m = out.get(part).map_or_else(|| serde_json::json!({
                "pbrMetallicRoughness": {"baseColorFactor": [color[0],color[1],color[2],1.0],
                    "metallicFactor":metal,"roughnessFactor":rough}
            }), |&i| materials[i].clone());
            m["doubleSided"] = true.into();
            m["name"] = format!("{human}-{}-{part}", d.name).into();
            out.insert(part.into(), materials.len());
            materials.push(m);
        }
    }
    if let Some(&cloth) = out.get("cloth") {
        out.entry("trim".into()).or_insert(cloth);
    }
    for part in ["cloth", "trim"] {
        let mut own = match out.get(part) {
            Some(&i) => materials[i].clone(),
            None => serde_json::json!({
                "name": format!("{human}-{}", d.name),
                "pbrMetallicRoughness": { "metallicFactor": 0.0, "roughnessFactor": 0.85 }
            }),
        };
        own["doubleSided"] = true.into();
        // Its uvs are the whole garment's; the material's maps repeat over them.
        let by = worn.span / d.tile.unwrap_or(0.1);
        for at in [
            "/pbrMetallicRoughness/baseColorTexture",
            "/pbrMetallicRoughness/metallicRoughnessTexture",
            "/normalTexture",
            "/occlusionTexture",
            "/emissiveTexture",
        ] {
            if let Some(t) = own.pointer_mut(at).filter(|t| t.is_object()) {
                t["extensions"]["KHR_texture_transform"]["scale"] = serde_json::json!([by, by]);
            }
        }
        // Its creases take the normal map's place, and that lies fine on them.
        if worn.creases.is_some()
            && let Some(t) = own.as_object_mut().and_then(|m| m.remove("normalTexture"))
        {
            own["extras"]["ogMaterial"]["detailNormalTexture"] =
                serde_json::json!({ "index": t["index"], "scale": t["scale"], "repeat": by });
        }
        own["name"] = format!("{human}-{}-{part}", d.name).into();
        materials.push(own);
        out.insert(part.into(), materials.len() - 1);
    }
    if let Some(c) = &worn.creases {
        let view = png(bin, &c.rgba, [c.side; 2], "creases")?;
        for part in ["cloth", "trim"] {
            embedded.push(Embedded {
                view,
                material: out[part],
                slot: Slot::Normal,
            });
        }
    }
    Ok(out)
}
