//! og.Water.seabed (W1): the sea's floor from an og.Terrain, as
//! `og_env::shore::Shore` (its depth under the water's rest level and the
//! distance to the waterline), and the trains rolling in on it, for both the
//! tick (og-physics' `WaterShape::Sea`/`Plane` shore, which og.Buoyancy and
//! og.physics.waterHeight read) and the frame (og-render's `Water::shore`).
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
    let e = Entity::from_bits(seabed_entity);
    let bytes = r.row_bytes(Some(layout), e)?;
    let data = Row::new(layout, &bytes).uint("data")?;
    let index = crate::world::assets::index_of(data as f64)?;
    let (at, q, scale) = r.pose(e)?;
    let m = Mat4::from_scale_rotation_translation(scale, q, at);
    let (lo, hi) = if endless {
        (Vec2::splat(-1e9), Vec2::splat(1e9))
    } else {
        let centre = Vec2::new(position.x, position.z);
        (centre - size * 0.5, centre + size * 0.5)
    };
    let grid = crate::bind::terrain::seabed_grid(terrains, index, m, lo, hi)?;
    shore(terrains, &grid, position.y)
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
