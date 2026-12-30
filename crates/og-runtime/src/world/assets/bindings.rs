//! Resolve authored content identities with the registered column's loader.
//! Cooked rows never contain process-local asset handles.
use super::*;
use crate::{bind, host::api, present};
use og_bundle::format::BlobKind;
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
        present::fx::bake_ahead(
            fx,
            scene,
            (
                skeleton,
                value["skin"].as_f64().unwrap_or(0.) as u32,
                value["clip"].as_u64().unwrap_or(0),
                value["rate"].as_f64().unwrap_or(30.) as f32,
            ),
            value["loop"].as_bool().unwrap_or(true),
            value["variation"].as_f64().unwrap_or(1.) as f32,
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
            for name in bind::vfx::records(eng, index) {
                crate::engine::lazy::ensure(eng, world, name)?;
            }
            json!(bind::vfx::handle(index))
        }
        // A record's plain Asset (og.GroundCover, og.Model.asset,
        // og.StreamCell.scene): what its cooked output is.
        "Asset" => {
            use og_bundle::format::{Model, Scene};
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
        // A record's Geometry (og.Collider.mesh, og.Mesh.geometry): the
        // model as it is drawn, in its own space (model_geometry).
        // A terrain's is its height field.
        "Geometry" => {
            let terrain = {
                let id = og_bundle::runtime::asset_id(&path);
                let assets = eng.assets.borrow();
                let (bundle, _) = assets.bundle_for(id)?;
                (bundle.output(id)).is_ok_and(|o| o.ty == og_bundle::format::Terrain::NAME)
            };
            if terrain {
                return Ok(json!(bind::terrain::load(eng, &path)?.geometry));
            }
            let index = load_gltf(eng, &path)?;
            json!(model_geometry(eng, index, &path)?)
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

/// The geometry a content reference to a model names in a record (a
/// scene's `og.Collider { shape: "trimesh", mesh: ref(model) }`): the model
/// as it is drawn, in its own space. A model of one primitive at its node's
/// origin is that primitive's geometry, and so is one whose primitives the
/// cook baked colliders for (`collider` on its import, a capsule chain):
/// those collide primitive by primitive. Any other model, as a Blender
/// export of many objects is, is every part merged into one geometry, each
/// moved by its node's transform (a mirroring one with its triangles turned
/// back), made once per model and registered with physics.
fn model_geometry(eng: &Engine, index: usize, path: &str) -> Result<u64, String> {
    let model = handle(index);
    let first = match &eng.assets.borrow().entries[index].payload {
        Payload::Gltf { geometries, .. } => *geometries
            .first()
            .ok_or_else(|| format!("{path} has no geometry"))?,
        _ => return Err(format!("{path} is not a glTF")),
    };
    let mesh = {
        let rs = eng.render.borrow();
        if let Some(&merged) = rs.merged_models.get(&model) {
            return Ok(merged);
        }
        let parts = rs
            .models
            .get(&model)
            .ok_or_else(|| format!("{path} has no parts"))?;
        let baked = eng.state.borrow().physics_baked.contains_key(&first);
        if baked || (parts.len() == 1 && parts[0].2 == glam::Mat4::IDENTITY) {
            return Ok(first);
        }
        let mut merged = og_render::MeshData::default();
        for (part, _, transform) in parts {
            let data = rs
                .scene
                .mesh(*part)
                .ok_or_else(|| format!("{path}: a part's mesh has no vertices on the CPU"))?;
            let normals = glam::Mat3::from_mat4(*transform).inverse().transpose();
            let base = merged.vertices.len() as u32;
            merged.vertices.extend(data.vertices.iter().map(|v| {
                let mut v = *v;
                v.position = transform.transform_point3(v.position.into()).into();
                v.normal = (normals * glam::Vec3::from(v.normal))
                    .normalize_or_zero()
                    .into();
                // Moved tangents are made again from the moved normals and uvs.
                v.tangent = [0.0; 4];
                v
            }));
            let flip = transform.determinant() < 0.0;
            for t in data.indices.as_chunks::<3>().0 {
                let [a, b, c] = t.map(|i| base + i);
                merged
                    .indices
                    .extend(if flip { [a, c, b] } else { [a, b, c] });
            }
        }
        merged.generate_tangents();
        merged
    };
    let geometry = api::add_geometry(eng.id, mesh, true, None)?;
    eng.render
        .borrow_mut()
        .merged_models
        .insert(model, geometry);
    Ok(geometry)
}
