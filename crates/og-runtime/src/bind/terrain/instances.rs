//! Cooked instance sets (a TS file.scatter's placed copies, 32 bytes each):
//! loaded by the scene that names one, drawn by og.GroundCover's
//! `instances` and collided with by og.Collider's.

use crate::engine::Engine;
use og_render::InstanceSet;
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
        rs.terrain.instance_sets.push(Arc::new(set.clone()));
        let index = rs.terrain.instance_sets.len() - 1;
        rs.terrain.instance_ids.insert(id, index);
        if let Some(b) = owner {
            rs.terrain.instance_bundles.insert(index, b);
        }
        index
    };
    let handle = crate::world::assets::handle(index);
    let placed = physics_instances(&set);
    let physics = eng.state.borrow().physics.clone();
    if let Some(p) = physics {
        p.set_instances(handle, placed.clone())
            .map_err(|e| e.reason().to_string())?;
    }
    eng.state
        .borrow_mut()
        .physics_instances
        .insert(handle, placed);
    Ok(handle)
}

/// Each instance as physics stands a shape at it.
fn physics_instances(set: &InstanceSet) -> Vec<(u16, glam::Vec3, glam::Quat, glam::Vec3)> {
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
