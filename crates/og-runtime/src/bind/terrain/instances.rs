//! Instance sets (placed copies, 32 bytes each), drawn by og.GroundCover's
//! `instances` and collided with by og.Collider's. A cooked one (a TS
//! file.scatter's) is loaded by the scene that names it and goes with its
//! bundle; og.terrain.createInstances makes one at run time from the same
//! bytes, which the game replaces and frees.

use crate::engine::{Engine, engine};
use crate::host::codec::Kind;
use crate::host::wire;
use crate::world::assets::numbers::{self, Place};
use crate::world::assets::{Assets, Naming, handle, index_of, naming};
use og_render::InstanceSet;
use serde_json::Value;
use std::sync::Arc;

/// The set `path` names: loaded once, its handle the same on every load,
/// and registered with physics under that handle.
pub(crate) fn load(eng: &Engine, path: &str) -> Result<u64, String> {
    let id = og_bundle::runtime::asset_id(path).to_string();
    if let Some(&i) = eng.render.borrow().terrain.instance_ids.get(&id) {
        return Ok(crate::world::assets::handle(i));
    }
    let (set, owner) = {
        let assets = eng.assets.borrow();
        let owner = assets.source(&id, None).ok();
        let (bytes, bundle) = assets.blob(&id)?;
        let set = bundle
            .instance_set(&id, bytes.bytes())
            .map_err(|e| e.to_string())?;
        (set, owner)
    };
    let index = {
        let mut rs = eng.render.borrow_mut();
        let index = (rs.terrain.instance_sets).put(None, Some(Arc::new(set.clone())));
        rs.terrain.instance_ids.insert(id, index);
        if let Some(b) = owner {
            rs.terrain.instance_bundles.insert(index, b);
        }
        index
    };
    register(eng, handle(index), &set)?;
    Ok(handle(index))
}

/// Hands a set's instances to physics under `handle` and remembers them, so
/// a hot reload's new physics gets them too.
fn register(eng: &Engine, handle: u64, set: &InstanceSet) -> Result<(), String> {
    let placed = Arc::new(physics_instances(set));
    let physics = eng.state.borrow().physics.clone();
    if let Some(p) = physics {
        p.set_instances(handle, placed.clone())
            .map_err(|e| e.reason().to_string())?;
    }
    eng.state
        .borrow_mut()
        .physics_instances
        .insert(handle, placed);
    Ok(())
}

/// A set about the origin from instances in og.procgen.place's layout.
fn decode(instances: &[u8]) -> Result<InstanceSet, String> {
    let bytes: Vec<u8> = wire::decode(Some(instances), "instances")?;
    let (rows, rest) = bytes.as_chunks::<32>();
    if !rest.is_empty() {
        return Err(format!(
            "instances has {} bytes: an instance is 32, as og.procgen.place writes them",
            bytes.len()
        ));
    }
    // The set's blob: its origin, its count, its instances as they are.
    let mut blob = Vec::with_capacity(28 + bytes.len());
    blob.extend_from_slice(&[0; 24]);
    blob.extend_from_slice(&(rows.len() as u32).to_le_bytes());
    blob.extend_from_slice(&bytes);
    let set = InstanceSet::decode(&blob)?;
    for (k, i) in set.instances.iter().enumerate() {
        let finite = i.position.iter().all(|p| p.is_finite()) && i.scale().is_finite();
        if !finite || i.rotation == [0; 4] {
            return Err(format!(
                "instance {k} has a position or scale that is not finite, or a zero quaternion"
            ));
        }
    }
    Ok(set)
}

/// The index of a set og.terrain.createInstances made and has not freed.
fn created(eng: &Engine, set: f64, call: &str) -> Result<usize, String> {
    let rs = eng.render.borrow();
    index_of(set)
        .filter(|i| rs.terrain.instance_created.contains(i))
        .ok_or_else(|| {
            format!(
                "og.terrain.{call}: {set} is not a set og.terrain.createInstances made (a cooked set stays as cooked and goes with its bundle)"
            )
        })
}

/// `og.terrain.createInstances`.
pub fn og_terrain_create_instances(world: u32, instances: &[u8]) -> Result<f64, String> {
    let eng = engine(world)?;
    let set = decode(instances)?;
    let name = Assets::made_name("og.terrain.createInstances", &[instances]);
    let number = match numbers::place(&eng, numbers::Kind::Instances, &name)? {
        Place::Held(i) => return Ok(handle(i) as f64),
        Place::New(number) => number,
    };
    let index = number.unwrap_or_else(|| eng.render.borrow().terrain.instance_sets.next());
    register(&eng, handle(index), &set)?;
    let mut rs = eng.render.borrow_mut();
    rs.terrain.instance_sets.put(number, Some(Arc::new(set)));
    rs.terrain.instance_created.insert(index);
    let mut assets = eng.assets.borrow_mut();
    assets.made_as("InstanceSet", handle(index), name);
    Ok(handle(index) as f64)
}

/// `og.terrain.updateInstances`.
pub fn og_terrain_update_instances(world: u32, set: f64, instances: &[u8]) -> Result<(), String> {
    let eng = engine(world)?;
    let index = created(&eng, set, "updateInstances")?;
    let new = decode(instances)?;
    let was = eng.render.borrow().terrain.instance_sets[index].clone();
    numbers::rewriting(&eng, index, || {
        numbers::Was::Instances(was.expect("a live set's"))
    });
    rewrite(&eng, index, Arc::new(new))?;
    numbers::changed(&eng, index);
    Ok(())
}

/// Gives set `index` other instances.
pub(crate) fn rewrite(eng: &Engine, index: usize, set: Arc<InstanceSet>) -> Result<(), String> {
    register(eng, handle(index), &set)?;
    // A new set to the renderer, which places its copies again.
    eng.render.borrow_mut().terrain.instance_sets[index] = Some(set);
    Ok(())
}

/// `og.terrain.destroyInstances`.
pub fn og_terrain_destroy_instances(world: u32, set: f64) -> Result<(), String> {
    let eng = engine(world)?;
    let index = created(&eng, set, "destroyInstances")?;
    refuse(&eng, index)?;
    if !numbers::later(
        &eng,
        "og.terrain.destroyInstances",
        numbers::Kind::Instances,
        index,
    )? {
        free(&eng, index);
    }
    Ok(())
}

/// Refuses while a record names set `index`.
pub(crate) fn refuse(eng: &Engine, index: usize) -> Result<(), String> {
    let wanted = handle(index);
    {
        let world = eng
            .world_ref()
            .map_err(|e| format!("og.terrain.destroyInstances: {e}"))?;
        let names = |layout: &crate::host::codec::Layout, row: &Value| {
            layout.fields.iter().any(|f| {
                if f.kind != Kind::Asset || f.column != "InstanceSet" {
                    return false;
                }
                // One handle, or a list of them.
                let value = &row[&f.name];
                let is = |v: &Value| v.as_u64() == Some(wanted);
                value
                    .as_array()
                    .map_or_else(|| is(value), |vs| vs.iter().any(is))
            })
        };
        match naming(eng, &world, &names) {
            Some(Naming::Live(record)) => {
                return Err(format!(
                    "og.terrain.destroyInstances: a {record} still names the set; despawn or change it first"
                ));
            }
            Some(Naming::Kept(record)) => {
                return Err(format!(
                    "og.terrain.destroyInstances: a {record} an unloaded cell keeps still names the set"
                ));
            }
            None => {}
        }
    }
    Ok(())
}

/// Frees set `index`, one made at run time.
pub(crate) fn free(eng: &Engine, index: usize) {
    let wanted = handle(index);
    {
        let mut rs = eng.render.borrow_mut();
        rs.terrain.instance_sets[index] = None;
        rs.terrain.instance_created.remove(&index);
    }
    let mut state = eng.state.borrow_mut();
    state.physics_instances.remove(&wanted);
    if let Some(physics) = &state.physics {
        physics.remove_instances(wanted);
    }
}

/// Each instance as physics stands a shape at it.
fn physics_instances(set: &InstanceSet) -> Vec<og_physics::InstancePose> {
    set.instances
        .iter()
        .map(|i| {
            (
                i.kind,
                glam::Vec3::from_array(i.position),
                i.rotation(),
                i.scale(),
            )
        })
        .collect()
}
