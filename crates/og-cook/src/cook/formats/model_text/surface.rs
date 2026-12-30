//! One glTF material writer for native model and surface declarations.
use super::plant_model::{Embedded, Slot, png};
use super::{Bin, DIFFUSE_TRANSMISSION, foliage_extras};
use crate::cook::source_schemas::world::materials::Material;
use glam::DVec3;
use og_shape::generators::creature::Maps;

pub(crate) fn material(
    name: &str,
    d: &Material,
    images: &mut Vec<String>,
    first: usize,
) -> Result<serde_json::Value, String> {
    if d.surface.is_some() {
        return Err(format!(
            "material '{name}': only a material among a file.model's items takes a `surface`; name image maps here"
        ));
    }
    if d.tile.is_some() {
        return Err(format!(
            "material '{name}': only a material among a file.model's items takes a `tile`"
        ));
    }
    let paint = d.car_paint.unwrap_or(0.0);
    let base = if paint > 0.0 {
        og_render_data::StandardMaterial::car_paint()
    } else {
        og_render_data::StandardMaterial::default()
    };
    let or = |said: Option<f64>, base: f32| said.unwrap_or_else(|| shortest(base));
    let c = d.color.unwrap_or([1.0; 3]);
    let opacity = d.opacity.unwrap_or(1.0);
    let e = DVec3::from_array(d.emissive.unwrap_or([0.0; 3])) * d.emissive_intensity.unwrap_or(1.0);
    let mut m = serde_json::json!({"name":name,"pbrMetallicRoughness":{
        "baseColorFactor":[c[0],c[1],c[2],opacity],"metallicFactor":or(d.metalness, base.metalness),"roughnessFactor":or(d.roughness, base.roughness)
    },"doubleSided":d.double_sided.unwrap_or(false)});
    if e != DVec3::ZERO {
        let peak = e.max_element();
        m["emissiveFactor"] = serde_json::json!(if peak > 1.0 {
            (e / peak).to_array()
        } else {
            e.to_array()
        });
        if peak > 1.0 {
            m["extensions"] =
                serde_json::json!({"KHR_materials_emissive_strength":{"emissiveStrength":peak}});
        }
    }
    if let Some(cut) = d.alpha_test {
        m["alphaMode"] = "MASK".into();
        m["alphaCutoff"] = cut.into();
    } else if opacity < 1.0 {
        m["alphaMode"] = "BLEND".into();
    }
    let mut texture = |file: &Option<String>| -> Result<Option<usize>, String> {
        let Some(file) = file else {
            return Ok(None);
        };
        if file.is_empty() || file.starts_with('/') || file.contains('\\') {
            return Err(format!("material '{name}': names a relative image input"));
        }
        let i = match images.iter().position(|u| u == file) {
            Some(i) => i,
            None => {
                images.push(file.clone());
                images.len() - 1
            }
        };
        Ok(Some(first + i))
    };
    if let Some(t) = texture(&d.map)? {
        m["pbrMetallicRoughness"]["baseColorTexture"] = serde_json::json!({"index":t});
    }
    if let Some(t) = texture(&d.normal_map)? {
        m["normalTexture"] = serde_json::json!({"index":t,"scale":d.normal_scale.unwrap_or(1.0)});
    }
    if let Some(t) = texture(&d.metalness_map)? {
        m["pbrMetallicRoughness"]["metallicRoughnessTexture"] = serde_json::json!({"index":t});
    }
    if let Some(t) = texture(&d.ao_map)? {
        m["occlusionTexture"] = serde_json::json!({"index":t});
    }
    let mut ext = serde_json::Map::new();
    let transmission = d.transmission.unwrap_or(0.0);
    if transmission > 0.0 {
        ext.insert(
            "KHR_materials_transmission".into(),
            serde_json::json!({"transmissionFactor":transmission}),
        );
        let thickness = d.thickness.unwrap_or(0.0);
        if thickness > 0.0 {
            ext.insert(
                "KHR_materials_volume".into(),
                serde_json::json!({"thicknessFactor":thickness}),
            );
        }
    }
    if let Some(ior) = d.ior {
        ext.insert("KHR_materials_ior".into(), serde_json::json!({"ior":ior}));
    }
    let translucency = d.translucency.unwrap_or(0.0);
    if translucency > 0.0 {
        ext.insert(
            DIFFUSE_TRANSMISSION.into(),
            serde_json::json!({"diffuseTransmissionFactor":translucency}),
        );
    }
    let default = og_render_data::foliage::LeafSeason::EVERGREEN;
    let season = og_render_data::foliage::LeafSeason {
        season: d.season.unwrap_or(default.season as f64) as f32,
        autumn_color: d.autumn_color.unwrap_or(default.autumn_color),
        autumn_color2: d.autumn_color2.unwrap_or(default.autumn_color2),
        shift: d.season_shift.unwrap_or(default.shift),
        litter: default.litter,
    };
    if let Some(extras) = foliage_extras(&season) {
        m["extras"] = extras;
    }
    let snow = d.snow.unwrap_or(0.0);
    let grime = d.grime.unwrap_or(0.0);
    let stains = d.stains.unwrap_or(0.0);
    let scuffs = d.scuffs.unwrap_or(0.0);
    let stochastic = d.stochastic.unwrap_or(0.0);
    if [snow, grime, stains, scuffs, stochastic]
        .iter()
        .any(|v| *v > 0.0)
    {
        if !m["extras"].is_object() {
            m["extras"] = serde_json::json!({});
        }
        m["extras"]["ogVariation"] = serde_json::json!({"snow":snow,"grime":grime,"grimeColor":d.grime_color.unwrap_or([0.0;3]),"grimeHeight":d.grime_height.unwrap_or(0.0),"stains":stains,"scuffs":scuffs,"stochastic":stochastic});
    }
    let mut living = serde_json::Map::new();
    for (key, value) in [
        ("subsurface", d.subsurface.map(Into::into)),
        (
            "subsurfaceRadius",
            d.subsurface_radius.map(|r| serde_json::json!(r)),
        ),
        ("carPaint", d.car_paint.map(Into::into)),
        ("irisRadius", d.iris_radius.map(Into::into)),
        ("irisDepth", d.iris_depth.map(Into::into)),
    ] {
        if let Some(value) = value {
            living.insert(key.into(), value);
        }
    }
    if !living.is_empty() {
        if !m["extras"].is_object() {
            m["extras"] = serde_json::json!({});
        }
        m["extras"]["ogMaterial"] = living.into();
    }
    let coat = or(d.clearcoat, base.clearcoat);
    if coat > 0.0 {
        ext.insert("KHR_materials_clearcoat".into(),serde_json::json!({"clearcoatFactor":coat,"clearcoatRoughnessFactor":or(d.clearcoat_roughness, base.clearcoatRoughness)}));
    }
    if !ext.is_empty() {
        let mut all = m["extensions"]
            .as_object_mut()
            .map(std::mem::take)
            .unwrap_or_default();
        all.extend(ext);
        m["extensions"] = all.into();
    }
    Ok(m)
}

/// `x` as it is written: 0.03, not the f64 nearest to its f32.
fn shortest(x: f32) -> f64 {
    x.to_string().parse().expect("a number as written")
}

/// Whether the material `m` of a model's JSON draws maps.
pub(super) fn mapped(m: &serde_json::Value) -> bool {
    let pbr = &m["pbrMetallicRoughness"];
    [
        &pbr["baseColorTexture"],
        &pbr["metallicRoughnessTexture"],
        &m["normalTexture"],
    ]
    .iter()
    .any(|t| !t.is_null())
}

/// The colour of the material `m` of a model's JSON, which its map is times.
pub(super) fn color(m: Option<&serde_json::Value>) -> glam::Vec3 {
    let factor = m.map(|m| &m["pbrMetallicRoughness"]["baseColorFactor"]);
    glam::Vec3::from_array(std::array::from_fn(|a| {
        factor.and_then(|f| f[a].as_f64()).unwrap_or(1.0) as f32
    }))
}

/// Takes the maps off the material `m` of a model's JSON.
pub(super) fn strip(m: &mut serde_json::Value) {
    for (of, maps) in [
        (
            "/pbrMetallicRoughness",
            &["baseColorTexture", "metallicRoughnessTexture"][..],
        ),
        ("", &["normalTexture", "occlusionTexture"]),
    ] {
        if let Some(o) = m.pointer_mut(of).and_then(|o| o.as_object_mut()) {
            maps.iter().for_each(|t| drop(o.remove(*t)));
        }
    }
}

/// A copy of material `from`, called `name`, that carries the maps a part
/// paints itself in place of its own, its colour the material's times the
/// paint's.
pub(super) fn paint(
    name: &str,
    maps: &Maps,
    from: usize,
    materials: &mut Vec<serde_json::Value>,
    embedded: &mut Vec<Embedded>,
    bin: &mut Bin,
) -> Result<usize, String> {
    let mut own = materials
        .get(from)
        .cloned()
        .unwrap_or_else(|| serde_json::json!({ "pbrMetallicRoughness": {} }));
    strip(&mut own);
    own["name"] = name.into();
    // The painted map is the roughness and the metalness themselves.
    own["pbrMetallicRoughness"]["roughnessFactor"] = 1.into();
    own["pbrMetallicRoughness"]["metallicFactor"] = 1.into();
    if own["alphaMode"].is_null() && maps.color.iter().skip(3).step_by(4).any(|a| *a < 255) {
        own["alphaMode"] = "BLEND".into();
    }
    materials.push(own);
    let material = materials.len() - 1;
    for (slot, rgba, what) in [
        (Slot::Colour, &maps.color, "colour"),
        (Slot::Normal, &maps.normal, "normal"),
        (Slot::Finish, &maps.orm, "finish"),
    ] {
        embedded.push(Embedded {
            view: png(bin, rgba, [maps.side; 2], &format!("{name} {what}"))?,
            material,
            slot,
        });
    }
    Ok(material)
}
