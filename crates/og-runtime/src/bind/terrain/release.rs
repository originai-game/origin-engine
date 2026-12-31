//! Freeing a terrain. A cooked one goes with its runtime bundle: once the
//! bundle it was loaded from is released (og.load.release) and no record
//! names it any more, the terrain goes whole: its compressed tiles, its
//! field, its physics height field, the renderer's terrain with its GPU
//! tiles, and the layer textures and arrays of that bundle no other terrain
//! uses. One made at run time goes when the game says (og.terrain.destroy),
//! refused while a record names it.

use super::*;
use crate::host::codec::Kind;
use crate::world::assets::{Naming, Payload, naming, numbers};

/// Whether a record's row names terrain `i`: its TerrainData in a field of
/// any record, the engine's (og.Terrain, og.GroundCover, og.CoverBlades,
/// ...) or the game's, or (a collision terrain) a Geometry field holding
/// its height field (a collider's, or a game's).
fn names(i: usize, collision: bool) -> impl Fn(&crate::host::codec::Layout, &Value) -> bool {
    let (data, geometry) = (handle(i), GEOMETRY_BASE + i as u64);
    move |layout, row| {
        layout.fields.iter().any(|f| {
            let wanted = match f.kind {
                Kind::Geometry if collision => geometry,
                Kind::Asset if f.column == "TerrainData" => data,
                _ => return false,
            };
            let value = &row[&f.name];
            let is = |v: &Value| v.as_u64() == Some(wanted);
            value
                .as_array()
                .map_or_else(|| is(value), |vs| vs.iter().any(is))
        })
    }
}

/// Frees each terrain whose bundle was released and that nothing names
/// ([`names`]), live or kept by a persisted cell. Runs at each tick
/// boundary, after the
/// bundles released by then closed; a terrain still named stays and is
/// looked at again at the next boundary.
// A guarded entry into the 3D world's engine module (wasm-modules.json).
#[inline(never)]
pub(crate) fn free_released(eng: &Engine) {
    let candidates: Vec<(usize, bool)> = {
        // The registry and draw layouts stay on the tick thread. Only
        // free() needs the scene back from the renderer.
        let rs = eng.render.borrow_detached();
        let a = eng.assets.borrow();
        rs.terrain
            .loaded
            .iter()
            .filter(|(_, t)| t.bundle.is_some_and(|b| !open(&a.entries[b].payload)))
            .map(|(i, t)| (i, t.collision))
            .collect()
    };
    if candidates.is_empty() {
        return;
    }
    let Ok(world) = eng.world_ref() else {
        return;
    };
    // The terrains an og.Terrain still draws: read as extraction reads them
    // (cheap), so a released bundle's terrain still drawn costs no scan of
    // every record each tick.
    let drawn: BTreeSet<u64> = {
        let layout = eng.render.borrow_detached().draw.terrain.clone();
        kept_rows(&world, layout.as_ref())
            .iter()
            .filter_map(|(_, v)| v["data"].as_u64())
            .collect()
    };
    for (i, collision) in candidates {
        if drawn.contains(&handle(i)) {
            continue;
        }
        if naming(eng, &world, &names(i, collision)).is_none() {
            free(eng, i, true);
        }
    }
}

/// `og.terrain.destroy`.
pub fn og_terrain_destroy(world: u32, data: f64) -> Result<(), String> {
    let eng = engine(world)?;
    let i = index_of(&eng, data)?;
    if eng.render.borrow().terrain.loaded[i].cooked.is_some() {
        return Err(
            "og.terrain.destroy frees a terrain og.terrain.create made; a cooked terrain goes with its bundle (og.load.release)"
                .into(),
        );
    }
    refuse(&eng, i)?;
    if !numbers::later(&eng, "og.terrain.destroy", numbers::Kind::Terrain, i)? {
        free(&eng, i, true);
    }
    Ok(())
}

/// Refuses while a record names terrain `i` or its geometry.
pub(crate) fn refuse(eng: &Engine, i: usize) -> Result<(), String> {
    let collision = eng.render.borrow().terrain.loaded[i].collision;
    {
        let world = eng
            .world_ref()
            .map_err(|e| format!("og.terrain.destroy: {e}"))?;
        // The og.Terrain first: the og.Collider beside it may be the engine's.
        let named = naming(eng, &world, &names(i, false))
            .or_else(|| naming(eng, &world, &names(i, collision)));
        match named {
            Some(Naming::Live(record)) => {
                return Err(format!(
                    "og.terrain.destroy: a {record} still names the terrain or its geometry; despawn or change it first"
                ));
            }
            Some(Naming::Kept(record)) => {
                return Err(format!(
                    "og.terrain.destroy: a {record} an unloaded cell keeps still names the terrain or its geometry"
                ));
            }
            None => {}
        }
    }
    Ok(())
}

/// Whether an asset entry is a bundle still open (not released).
fn open(payload: &Payload) -> bool {
    matches!(payload, Payload::Bundle { .. })
}

/// Frees terrain `i`: everything it holds goes, and its handle answers
/// that it was freed. `edits`: the edits of a ground of its own go too; not
/// while ticks may run again, for they are the world's and the peers free
/// it each at its own time.
// A guarded entry into the 3D world's engine module (wasm-modules.json).
#[inline(never)]
pub(crate) fn free(eng: &Engine, i: usize, edits: bool) {
    let Some(t) = eng.render.borrow_mut().terrain.loaded.take(i) else {
        return;
    };
    if edits && matches!(t.ground, GroundId::Terrain(_)) {
        let log = log_of(eng);
        log.lock().expect("the edit log").grounds.remove(&t.ground);
    }
    if t.collision {
        let geometry = GEOMETRY_BASE + i as u64;
        let mut state = eng.state.borrow_mut();
        state.physics_heightfields.remove(&geometry);
        if let Some(physics) = &state.physics {
            physics.remove_mesh(geometry);
        }
    }
    let mut rs = eng.render.borrow_mut();
    rs.terrain.by_id.retain(|_, &mut v| v != i);
    rs.terrain.drawn.remove(&i);
    rs.terrain.streamer.remove(i);
    rs.terrain.waters.remove(i);
    rs.scene.remove_terrain(t.render);
    if let Some(meshes) = t.cliff_meshes.into_inner() {
        for (mesh, ..) in meshes {
            rs.scene.remove_mesh(mesh);
        }
    }
    if let Some(meshes) = t.lake_meshes.into_inner() {
        for mesh in meshes {
            rs.scene.remove_mesh(mesh);
        }
    }
    // Its layer assets from a released bundle, unless another terrain
    // uses them: a bundle still open (a shared material pack, the boot
    // bundle) keeps its own.
    let mut assets = eng.assets.borrow_mut();
    for (asset, bundle) in &t.owned {
        let Some(b) = *bundle else {
            continue;
        };
        if open(&assets.entries[b].payload)
            || rs
                .terrain
                .loaded
                .iter()
                .any(|(_, o)| o.owned.iter().any(|(a, _)| a == asset))
        {
            continue;
        }
        let Some(&k) = assets.by_path.get(&format!("texture:{asset}")) else {
            continue;
        };
        rs.decoded.forget_prepared(std::slice::from_ref(asset));
        if let Some(&h) = rs.textures.get(k) {
            crate::world::assets::remove_texture_entry(&mut rs, &mut assets, h);
        } else {
            assets.by_path.remove(&format!("texture:{asset}"));
        }
    }
}
