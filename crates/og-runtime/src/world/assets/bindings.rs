//! Resolve authored content identities with the registered column's loader.
//! Cooked rows never contain process-local asset handles.
use super::*;
use crate::{bind, host::api, present};
use og_ecs::World;

pub(super) fn has_entity_ref(value: &Value) -> bool {
    match value {
        Value::Object(m) => m.contains_key("$ogEntityIndex") || m.values().any(has_entity_ref),
        Value::Array(a) => a.iter().any(has_entity_ref),
        _ => false,
    }
}

pub(super) struct Preload {
    pub name: String,
    pub fields: Map<String, Value>,
    pub row: Option<Value>,
}

pub(super) fn preload(eng: &Engine, records: Vec<Preload>) -> Vec<String> {
    // Runtime bundles fetch on demand and acquire handles only at the held
    // spawn tick, never according to one host's file-arrival timing.
    fn boot(a: &Assets, value: &Value) -> bool {
        match value {
            Value::Object(fields) => {
                if fields.contains_key("$ogEntityIndex") {
                    return false;
                }
                if let Some(id) = fields.get("$ogRef").and_then(Value::as_str) {
                    let mut pending = vec![id];
                    let mut seen = std::collections::BTreeSet::new();
                    while let Some(id) = pending.pop() {
                        if !seen.insert(id) {
                            continue;
                        }
                        let Ok(owner) = a.source(id, None) else {
                            return false;
                        };
                        if Some(owner) != a.default_bundle {
                            return false;
                        }
                        let Ok((bundle, _)) = a.bundle_from(id, Some(owner)) else {
                            return false;
                        };
                        let Ok(asset) = bundle.asset(id) else {
                            return false;
                        };
                        if asset.outputs.iter().any(|o| o.group.is_some()) {
                            return false;
                        }
                        pending.extend(asset.dependencies.iter().map(String::as_str));
                    }
                    true
                } else {
                    fields.values().all(|v| boot(a, v))
                }
            }
            Value::Array(values) => values.iter().all(|v| boot(a, v)),
            _ => true,
        }
    }
    let layouts = eng.state.borrow().layouts.clone();
    let mut failed = Vec::new();
    for Preload {
        name,
        mut fields,
        row,
    } in records
    {
        let mut value = row.unwrap_or_else(|| json!({}));
        {
            let assets = eng.assets.borrow();
            let complete = fields.len();
            fields.retain(|_, v| !has_entity_ref(v) && boot(&assets, v));
            if fields.len() != complete && name == "og.CrowdAnimation" {
                // A streamed clip is not a request for the rest pose.
                continue;
            }
        }
        if let Some(layout) = layouts
            .get(&name)
            .or_else(|| layouts.get(&format!("og.{name}")))
            && let Err(e) = eng
                .world()
                .and_then(|mut world| apply(eng, &mut world, layout, &fields, &mut value))
        {
            failed.push(e);
        }
    }
    failed
}

pub(crate) fn apply(
    eng: &Engine,
    world: &mut World,
    layout: &Layout,
    fields: &Map<String, Value>,
    value: &mut Value,
) -> Result<(), String> {
    for (name, reference) in fields {
        if has_entity_ref(reference) {
            continue;
        }
        let (_, field) = layout
            .field(name)
            .ok_or_else(|| format!("{}.{}: no registered column", layout.schema, name))?;
        value[name] = load(eng, world, &field.column, reference)
            .map_err(|e| format!("{}.{}: {e}", layout.schema, name))?;
    }
    if layout.schema == "og.CrowdAnimation"
        && let Some(skeleton) = value["skeleton"].as_u64()
        && skeleton != 0
    {
        let mut rs = eng.render.borrow_mut();
        let present::extract::RenderState { fx, scene, .. } = &mut *rs;
        present::fx::baked_clip(
            fx,
            scene,
            skeleton,
            value["skin"].as_f64().unwrap_or(0.) as u32,
            value["clip"].as_u64().unwrap_or(0),
            value["rate"].as_f64().unwrap_or(30.) as f32,
        );
    }
    Ok(())
}

pub(super) fn apply_entities(
    layout: &Layout,
    fields: &Map<String, Value>,
    spawned: &[Entity],
    value: &mut Value,
) -> Result<bool, String> {
    fn resolve(v: &Value, spawned: &[Entity]) -> Result<Value, String> {
        if let Some(values) = v.as_array() {
            return values.iter().map(|item| resolve(item, spawned)).collect();
        }
        if let Some(idx) = v.get("$ogEntityIndex").and_then(Value::as_u64) {
            let entity = spawned.get(idx as usize).ok_or_else(|| {
                format!(
                    "entity reference index {idx} out of range ({})",
                    spawned.len()
                )
            })?;
            return Ok(Value::from(entity.to_bits()));
        }
        Ok(v.clone())
    }
    let mut changed = false;
    for (name, reference) in fields {
        if !has_entity_ref(reference) {
            continue;
        }
        let _ = layout
            .field(name)
            .ok_or_else(|| format!("{}.{}: no registered column", layout.schema, name))?;
        value[name] =
            resolve(reference, spawned).map_err(|e| format!("{}.{}: {e}", layout.schema, name))?;
        changed = true;
    }
    Ok(changed)
}

fn load(eng: &Engine, world: &mut World, column: &str, value: &Value) -> Result<Value, String> {
    if let Some(values) = value.as_array() {
        return values.iter().map(|v| load(eng, world, column, v)).collect();
    }
    if column == "ClipAsset" {
        let path = value["asset"]["$ogRef"]
            .as_str()
            .ok_or("clip needs an asset reference")?;
        let name = value["clip"]
            .as_str()
            .ok_or("clip needs an explicit name")?;
        let animation = bind::anim::load_animation(eng, path)?;
        return animation
            .clips
            .iter()
            .find(|c| c.name == name)
            .map(|c| Value::from(c.clip))
            .ok_or_else(|| format!("{path}: no animation clip '{name}'"));
    }
    if column == "TableRow" {
        let path = value["table"]["$ogRef"]
            .as_str()
            .ok_or("table row needs a table reference")?;
        let row = value["row"].as_str().ok_or("table row needs a row id")?;
        return Ok(Value::from(bind::table::bind_row(eng, world, path, row)?));
    }
    let path = value["$ogRef"]
        .as_str()
        .ok_or("expected a content reference")?
        .to_owned();
    let engine = eng.id;
    Ok(match column {
        "Texture" => Value::from(api::og_load_texture(engine, path)?),
        "TextureArray" => Value::from(api::og_load_texture_array(engine, path)?.array),
        "Sound" => Value::from(api::og_load_sound(engine, path)?),
        "EnvironmentMap" => Value::from(api::og_load_environment(engine, path)?),
        "Post" => Value::from(present::views::og_load_post(engine, path)?),
        "EffectMaterial" => Value::from(api::og_load_effect(engine, path)?),
        "ParticleEmitter" => Value::from(api::og_load_emitter(engine, path)?),
        "FlipbookSheet" => Value::from(present::feel::og_load_flipbook(engine, path)?.sheet),
        "VfxAsset" => {
            let index = bind::vfx::load(eng, &path)?;
            crate::engine::lazy::ensure(eng, world, bind::vfx::COMPONENT)?;
            json!(bind::vfx::handle(index))
        }
        // A record's plain Asset (og.GroundCover, og.Model.asset,
        // og.StreamCell.scene): what its cooked output is.
        "Asset" => {
            use og_bundle::format::{BlobKind, Model, Scene};
            let ty = {
                let id = og_bundle::runtime::asset_id(&path);
                let assets = eng.assets.borrow();
                let (bundle, _) = assets.bundle_for(id)?;
                bundle.output(id).map_err(|e| e.to_string())?.ty.clone()
            };
            match ty.as_str() {
                Model::NAME => Value::from(api::og_load_gltf(engine, path, None)?),
                Scene::NAME => Value::from(api::og_load_scene(engine, path)?),
                other => return Err(format!("{path} is an {other}, not a glTF or scene")),
            }
        }
        // A record's Geometry (og.Collider.mesh): a model's first geometry,
        // registered with physics as the model loads.
        "Geometry" => {
            let index = load_gltf(eng, &path)?;
            let assets = eng.assets.borrow();
            match &assets.entries[index].payload {
                Payload::Gltf { geometries, .. } => json!(
                    geometries
                        .first()
                        .ok_or_else(|| format!("{path} has no geometry"))?
                ),
                _ => return Err(format!("{path} is not a glTF")),
            }
        }
        "TerrainData" => json!(bind::terrain::load(eng, &path)?.data),
        "InstanceSet" => json!(bind::terrain::instances::load(eng, &path)? as f64),
        "Video" => json!(bind::video::og_load_video(engine, path)?.video),
        "TilemapAsset" => Value::from(present::feel::og_load_tilemap(engine, path)?.map),
        "TimelineAsset" => json!(bind::timeline::load_granted(eng, &path, Some(world))? as f64),
        "Rig2D" => Value::from(bind::skeleton2d::og_load_rig2d(engine, path)?.rig),
        "Rig" => Value::from(bind::anim::og_load_rig(engine, path)?),
        "GraphAsset" => Value::from(bind::anim::og_load_animgraph(engine, path)?),
        "SkeletonAsset" => Value::from(bind::anim::load_animation(eng, &path)?.skeleton),
        "Behaviour" => json!(bind::ai::load(engine, &path, Some(world))?.behaviour),
        "Navigation" => Value::from(bind::nav::bind_navmesh(eng, world, &path)?),
        "Palette" => Value::from(api::og_load_palette(engine, path)?),
        "Lut" => Value::from(api::og_load_lut(engine, path)?),
        _ => return Err(format!("{column} is not a loadable content column")),
    })
}
