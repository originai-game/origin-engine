//! Material tracks: presentation, not world state. Every frame, before the
//! scene is extracted, each active timeline's material tracks (and those of
//! the timelines it nests) are evaluated at its time and written into the
//! materials they drive; a material no track drives any more is put back as
//! it was. Nothing is accumulated or saved, so a snapshot restored mid-way
//! draws the restored time's material on its next frame, and seeking draws
//! the sought time's.

use super::*;
use crate::host::wire;
use og_timeline::{FieldValue, FieldsKind, FieldsTrack, MATERIAL_FIELDS};

/// What one material is driven to this frame.
type Driven = BTreeMap<u32, (og_render::MaterialHandle, Vec<(String, FieldValue)>)>;

/// A track value applied to the typed descriptor; false skips an empty key.
fn material_field(
    desc: &mut wire::StandardMaterialDesc,
    name: &str,
    value: &FieldValue,
) -> Result<bool, ()> {
    let numbers = match value {
        FieldValue::Numbers(n) if n.is_empty() => return Ok(false),
        FieldValue::Numbers(n) => Some(n.as_slice()),
        _ => None,
    };
    macro_rules! scalar {
        ($field:ident) => {{
            let Some([x]) = numbers else { return Err(()) };
            desc.$field = *x;
        }};
    }
    macro_rules! color {
        ($field:ident) => {{
            let Some([r, g, b, ..]) = numbers else {
                return Err(());
            };
            desc.$field = wire::Color {
                r: *r,
                g: *g,
                b: *b,
            };
        }};
    }
    macro_rules! vector {
        ($field:ident) => {{
            let Some([x, y]) = numbers else {
                return Err(());
            };
            desc.$field = glam::Vec2::new(*x, *y);
        }};
    }
    match name {
        "color" => color!(color),
        "metalness" => scalar!(metalness),
        "roughness" => scalar!(roughness),
        "emissive" => color!(emissive),
        "emissiveIntensity" => scalar!(emissive_intensity),
        "opacity" => scalar!(opacity),
        "transparent" => {
            let FieldValue::Word(w) = value else {
                return Err(());
            };
            desc.transparent = w == "true";
        }
        "alphaTest" => scalar!(alpha_test),
        "envMapIntensity" => scalar!(env_map_intensity),
        "normalScale" => vector!(normal_scale),
        "aoMapIntensity" => scalar!(ao_map_intensity),
        "rimColor" => color!(rim_color),
        "rimIntensity" => scalar!(rim_intensity),
        "rimPower" => scalar!(rim_power),
        "flashColor" => color!(flash_color),
        "flash" => scalar!(flash),
        "dissolve" => scalar!(dissolve),
        "dissolveEdgeColor" => color!(dissolve_edge_color),
        "dissolveEdgeWidth" => scalar!(dissolve_edge_width),
        "dissolveScale" => scalar!(dissolve_scale),
        "outlineColor" => color!(outline_color),
        "outlineWidth" => scalar!(outline_width),
        "clearcoat" => scalar!(clearcoat),
        "clearcoatRoughness" => scalar!(clearcoat_roughness),
        "sheen" => scalar!(sheen),
        "sheenColor" => color!(sheen_color),
        "sheenRoughness" => scalar!(sheen_roughness),
        "transmission" => scalar!(transmission),
        "thickness" => scalar!(thickness),
        "attenuationDistance" => scalar!(attenuation_distance),
        "attenuationColor" => color!(attenuation_color),
        "ior" => scalar!(ior),
        "iridescence" => scalar!(iridescence),
        "anisotropy" => scalar!(anisotropy),
        "anisotropyRotation" => scalar!(anisotropy_rotation),
        "mapOffset" => vector!(map_offset),
        "mapRepeat" => vector!(map_repeat),
        "mapRotation" => scalar!(map_rotation),
        _ => return Err(()),
    }
    Ok(true)
}

/// Applies every active timeline's material tracks to the scene.
pub(crate) fn present(world: &World, rs: &mut crate::present::extract::RenderState) {
    let engine_id = rs.draw.engine;
    let runs: Vec<(u64, i64)> = lock(&shared(engine_id))
        .runs
        .values()
        .filter(|r| r.active)
        .map(|r| (r.asset, r.num))
        .collect();
    let reg = registry(engine_id);
    if runs.is_empty() && lock(&reg).material_base.is_empty() {
        return;
    }
    apply(world, rs, engine_id, reg, runs);
}

// A guarded entry into the engine's `timeline` module (wasm-modules.json).
#[inline(never)]
fn apply(
    world: &World,
    rs: &mut crate::present::extract::RenderState,
    engine_id: u32,
    reg: Arc<Mutex<Registry>>,
    runs: Vec<(u64, i64)>,
) {
    let rate = i64::from(world.time().rate);
    let den = (rate * STEPS) as f64;
    let mut driven = Driven::new();
    for (asset, num) in runs {
        let Some(t) = lock(&reg).timeline(asset) else {
            continue;
        };
        let lt = lock(&t);
        collect(
            world,
            rs,
            engine_id,
            &lt,
            (num as f64 / den) as f32,
            0,
            &mut driven,
        );
    }
    let mut r = lock(&reg);
    // Materials no track drives any more: back as they were.
    let released: Vec<u32> = r
        .material_base
        .keys()
        .filter(|k| !driven.contains_key(k))
        .copied()
        .collect();
    for k in released {
        if let Some(b) = r.material_base.remove(&k) {
            rs.scene.set_standard_material(b.handle, b.standard);
            for (name, v) in &b.params {
                rs.scene.set_shader_param(b.handle, name, v);
            }
        }
    }
    for (k, (h, values)) in driven {
        let Some(current) = rs.scene.standard_material(h).copied() else {
            continue;
        };
        let base = r.material_base.entry(k).or_insert_with(|| MaterialBase {
            handle: h,
            standard: current,
            params: Vec::new(),
        });
        let mut desc = wire::StandardMaterialDesc::default();
        let mut fields = BTreeMap::new();
        let mut valid = true;
        let mut params = Vec::new();
        for (name, v) in values {
            if MATERIAL_FIELDS.contains(&name.as_str()) {
                match material_field(&mut desc, &name, &v) {
                    Ok(true) => {
                        fields.insert(name, wire::WireValue::Bool(true));
                    }
                    Ok(false) => {}
                    Err(()) => valid = false,
                }
            } else if let FieldValue::Numbers(n) = v {
                params.push((name, n));
            }
        }
        // From the material as it was, so a field no key sets stays its own.
        let next = if valid {
            crate::host::api::material(
                base.standard,
                &desc,
                &wire::WireValue::Object(fields),
                &rs.textures,
                &rs.texture_arrays,
            )
            .unwrap_or(base.standard)
        } else {
            base.standard
        };
        if next != current {
            rs.scene.set_standard_material(h, next);
        }
        for (name, n) in params {
            if !base.params.iter().any(|(p, _)| *p == name)
                && let Some((shader, values)) = rs.scene.material_shader(h)
                && let Some((slot, _)) = rs.scene.shaders()[shader.index()].param(&name)
            {
                base.params.push((name.clone(), values[slot]));
            }
            rs.scene.set_shader_param(h, &name, &n);
        }
    }
}

/// The material a track drives: its entity's og.Mesh material, else its
/// og.Model's material `index`.
fn material_of(
    world: &World,
    rs: &crate::present::extract::RenderState,
    engine_id: u32,
    f: &FieldsTrack,
) -> Option<(u32, og_render::MaterialHandle)> {
    let e = world.find(&f.entity)?;
    let handle = if let Some(mesh) = rs.draw.mesh.as_ref()
        && let Ok(id) = world.id_by_name("og.Mesh")
        && let Ok(b) = world.get_bytes(e, id)
    {
        mesh.read::<record::Mesh>(&b).ok()?.material as f64
    } else {
        let model = rs.draw.model.as_ref()?;
        let id = world.id_by_name("og.Model").ok()?;
        let b = world.get_bytes(e, id).ok()?;
        let asset = model.read::<record::Model>(&b).ok()?.asset as f64;
        let eng = engine(engine_id).ok()?;
        let a = eng.assets.try_borrow().ok()?;
        let entry = assets::index_of(asset).and_then(|i| a.entries.get(i))?;
        match &entry.payload {
            assets::Payload::Gltf { materials, .. } => *materials.get(f.index as usize)? as f64,
            _ => return None,
        }
    };
    let i = assets::index_of(handle)?;
    rs.materials
        .get(i)
        .filter(|h| rs.scene.contains_material(**h))
        .map(|h| (i as u32, *h))
}

fn collect(
    world: &World,
    rs: &crate::present::extract::RenderState,
    engine_id: u32,
    lt: &Loaded,
    t: f32,
    depth: usize,
    out: &mut Driven,
) {
    for tr in &lt.timeline.tracks {
        match tr {
            Track::Fields(f) if f.kind == FieldsKind::Material => {
                let Some((k, h)) = material_of(world, rs, engine_id, f) else {
                    note(
                        engine_id,
                        format!(
                            "timeline {}: '{}' draws no og.Mesh or og.Model material {} for its material track",
                            lt.id, f.entity, f.index
                        ),
                    );
                    continue;
                };
                let values = &mut out.entry(k).or_insert_with(|| (h, Vec::new())).1;
                for name in f.fields() {
                    if let Some(v) =
                        og_timeline::eval::field_at(f, name, t, og_timeline::eval::Mix::Lerp)
                    {
                        values.retain(|(n, _)| n != name);
                        values.push((name.to_string(), v));
                    }
                }
            }
            Track::Timeline(keys) if depth < og_timeline::NEST_DEPTH => {
                let Some((ki, _, _)) =
                    og_timeline::eval::nested_at(keys, t, lt.timeline.duration, |_| 0.0)
                else {
                    continue;
                };
                let k = &keys[ki];
                let Some(child) = lt.nested.get(&k.play) else {
                    continue;
                };
                let cl = lock(child);
                let ct = og_timeline::eval::child_time(k, t, cl.timeline.duration);
                collect(world, rs, engine_id, &cl, ct, depth + 1, out);
            }
            _ => {}
        }
    }
}
