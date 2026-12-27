//! og.Sea.seabed: the sea's floor from an og.Terrain, as
//! `og_env::shore::Shore` (its depth under the water's rest level and the
//! distance to the waterline), for both the tick (og-physics'
//! `WaterShape::Sea`/`Plane` shore, which og.Buoyancy and
//! og.physics.waterHeight read) and the frame (og-render's `WaterShore`).
//! Both read it through [`shore_of`], from the same packed
//! component bytes the same way, so a floater rides the sea that is drawn.
//! Derived state: it is made from the terrain (cooked, and its edits, which
//! are world state) and the water's components, so the world hash already
//! covers what it is; it is cached by what made it and rebuilt only when
//! that changes.

use crate::bind::physics_ext::Reader;
use crate::bind::terrain::{SeabedGrid, TerrainState};
use crate::host::codec::{Layout, Rec, Row};
use glam::{Mat4, Vec2, Vec3};
use og_ecs::Entity;
use og_env::ocean::Shore;
use std::cell::RefCell;
use std::sync::Arc;

/// The last fields an engine made, by their key and rest level, newest
/// last: kept with its terrains (`TerrainState::shores`), which they are
/// made from.
#[derive(Default)]
pub(crate) struct Shores(RefCell<Vec<(u64, f32, Arc<Shore>)>>);

/// How many fields are kept (a world rarely has more than one sea).
const KEEP: usize = 4;

/// The og.Terrain under a sea at `position`: the one it names, else, of those
/// whose ground reaches below it, the one with the most ground in its extent
/// (the first of equals). 0 without one, or for a sea that never shoals.
pub(crate) fn under(
    terrains: &TerrainState,
    terrain_layout: Option<&Layout>,
    r: &Reader<'_>,
    sea: &crate::host::wire::record::Sea,
    position: Vec3,
) -> Result<u64, String> {
    if !sea.shoals || sea.seabed != 0 {
        return Ok(if sea.shoals { sea.seabed } else { 0 });
    }
    let mut widest = (0, 0.0);
    for (e, bytes) in r.raw_rows(terrain_layout)? {
        let grid = terrain_layout
            .and_then(|l| grid_of(terrains, l, r, e, &bytes, position, sea.size, sea.endless));
        let Some(grid) = grid.filter(|g| g.lowest(terrains) < position.y) else {
            continue;
        };
        let ground = (grid.columns - 1) as f32 * (grid.rows - 1) as f32 * grid.cell * grid.cell;
        if ground > widest.1 {
            widest = (e, ground);
        }
    }
    Ok(widest.0)
}

/// The seabed `Shore` field under a water surface at `position` (its rest
/// level's world point) with horizontal extent (`size`, `endless`), backed by
/// the `og.Terrain` entity `seabed_entity`. Zero JSON decoding: reads packed
/// bytes directly in O(1).
pub(crate) fn shore_of(
    terrains: &TerrainState,
    terrain_layout: Option<&Layout>,
    r: &Reader<'_>,
    seabed_entity: u64,
    position: Vec3,
    size: Vec2,
    endless: bool,
) -> Option<Arc<Shore>> {
    if seabed_entity == 0 {
        return None;
    }
    let layout = terrain_layout?;
    let bytes = r.row_bytes(Some(layout), Entity::from_bits(seabed_entity))?;
    let grid = grid_of(
        terrains,
        layout,
        r,
        seabed_entity,
        &bytes,
        position,
        size,
        endless,
    )?;
    shore(terrains, &grid, position.y)
}

/// The part of og.Terrain `terrain` (its component's `bytes`) in the extent of
/// a sea at `position`.
#[allow(clippy::too_many_arguments)]
fn grid_of(
    terrains: &TerrainState,
    layout: &Layout,
    r: &Reader<'_>,
    terrain: u64,
    bytes: &[u8],
    position: Vec3,
    size: Vec2,
    endless: bool,
) -> Option<SeabedGrid> {
    let data = Row::new(layout, bytes).uint("data")?;
    let index = crate::world::assets::index_of(data as f64)?;
    let (at, q, scale) = r.pose(Entity::from_bits(terrain))?;
    let m = Mat4::from_scale_rotation_translation(scale, q, at);
    let (lo, hi) = if endless {
        (Vec2::splat(-1e9), Vec2::splat(1e9))
    } else {
        let centre = Vec2::new(position.x, position.z);
        (centre - size * 0.5, centre + size * 0.5)
    };
    crate::bind::terrain::seabed_grid(terrains, index, m, lo, hi)
}

/// The seabed's field under a rest level of `level`: cached, or made from
/// the terrain's heights.
fn shore(terrains: &TerrainState, grid: &SeabedGrid, level: f32) -> Option<Arc<Shore>> {
    let found = terrains
        .shores
        .0
        .borrow()
        .iter()
        .find(|(k, l, _)| *k == grid.key && l.to_bits() == level.to_bits())
        .map(|(_, _, s)| s.clone());
    if let Some(s) = found {
        return Some(s);
    }
    let depth: Vec<f32> = grid.heights(terrains).iter().map(|h| level - h).collect();
    let made = Arc::new(Shore::new(
        grid.origin,
        grid.cell,
        grid.columns,
        grid.rows,
        &depth,
    )?);
    let mut kept = terrains.shores.0.borrow_mut();
    kept.push((grid.key, level, made.clone()));
    if kept.len() > KEEP {
        kept.remove(0);
    }
    drop(kept);
    Some(made)
}
