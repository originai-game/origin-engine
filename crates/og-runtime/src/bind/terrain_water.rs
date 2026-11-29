//! og.Water.terrain: a generated terrain's rivers and lakes (its file's
//! `water` stage, cooked into its blob) as water, for both the tick
//! (og-physics' `WaterBody`, which og.Buoyancy and og.physics.waterHeight
//! read) and the frame (og-render's `Water`). Both read them through
//! [`waters_of`], from the same components the same way, so a floater
//! drifts down the river that is drawn. Derived state: made from the cooked
//! terrain and the entities' poses, cached by what made it.

use crate::bind::physics_ext::Reader;
use crate::bind::terrain::TerrainState;
use crate::host::codec::Layout;
use crate::host::wire::{FromJson, record};
use glam::{Mat4, Vec3};
use og_ecs::Entity;
use og_env::river::{River, Station};
use serde_json::Value;
use std::cell::RefCell;
use std::sync::Arc;

/// A terrain's rivers and lakes placed in the world.
#[derive(Debug)]
pub(crate) struct TerrainWaters {
    /// The terrain's load index, whose lakes' meshes the frame draws.
    pub index: usize,
    /// World from the terrain's frame (its og.Terrain entity's pose).
    pub model: Mat4,
    /// Each river in world space, with its deepest point (m).
    pub rivers: Vec<(Arc<River>, f32)>,
    /// Each lake's surface in world space, with its deepest point (m).
    pub lakes: Vec<(Arc<og_physics::WaterMesh>, f32)>,
}

/// A placement's terrain index and its pose's bits.
type Key = (usize, [u32; 16]);

/// The last placements an engine made, by [`Key`], newest last (kept with
/// its terrains, `TerrainState::waters`).
#[derive(Default)]
pub(crate) struct Placed(RefCell<Vec<(Key, Arc<TerrainWaters>)>>);

/// How many placements are kept (a world rarely draws more than a few
/// terrains' water).
const KEEP: usize = 8;

/// The rivers and lakes of the og.Terrain the og.Water `v` names
/// (og.Water.terrain), placed by that entity's world pose, its rows read
/// with `r` by `terrain_layout`. `None` without a terrain, or one with no
/// water stage.
pub(crate) fn waters_of(
    terrains: &TerrainState,
    terrain_layout: Option<&Layout>,
    r: &Reader<'_>,
    v: &Value,
) -> Option<Arc<TerrainWaters>> {
    let w = record::Water::from_json(v).ok()?;
    if w.terrain == 0 {
        return None;
    }
    let e = Entity::from_bits(w.terrain);
    let rows = r.rows(terrain_layout).ok()?;
    let (_, tv) = rows.into_iter().find(|(id, _)| *id == e.to_bits())?;
    let index = crate::world::assets::index_of(record::Terrain::from_json(&tv).ok()?.data as f64)?;
    let (at, q, scale) = r.pose(e)?;
    let model = Mat4::from_scale_rotation_translation(scale, q, at);
    let key = (index, model.to_cols_array().map(f32::to_bits));
    let placed = &terrains.waters;
    if let Some(p) = placed
        .0
        .borrow()
        .iter()
        .find(|(k, _)| *k == key)
        .map(|(_, p)| p.clone())
    {
        return Some(p);
    }
    let cooked = terrains.loaded.get(index)?.cooked.as_ref()?;
    let water = &cooked.water;
    if water.rivers.is_empty() && water.lakes.is_empty() {
        return None;
    }
    // Widths scale with the terrain across, depths with it upright.
    let across = (scale.x.abs() + scale.z.abs()) * 0.5;
    let rivers = water
        .rivers
        .iter()
        .filter_map(|points| {
            let stations: Vec<Station> = points
                .iter()
                .map(|p| Station {
                    at: model.transform_point3(Vec3::new(p.x, p.level, p.z)),
                    width: p.width * across,
                    speed: p.speed,
                    white: p.white,
                })
                .collect();
            let deepest = points.iter().map(|p| p.depth).fold(0.0, f32::max) * scale.y.abs();
            Some((Arc::new(River::stations(&stations)?), deepest))
        })
        .collect();
    let lakes = water
        .lakes
        .iter()
        .filter_map(|l| {
            let at = |i: u32| model.transform_point3(Vec3::from(l.positions[i as usize]));
            let mesh = og_physics::WaterMesh::new(
                l.indices
                    .as_chunks::<3>()
                    .0
                    .iter()
                    .map(|&[a, b, c]| [at(a), at(b), at(c)]),
            )?;
            Some((Arc::new(mesh), l.depth * scale.y.abs()))
        })
        .collect();
    let made = Arc::new(TerrainWaters {
        index,
        model,
        rivers,
        lakes,
    });
    let mut c = placed.0.borrow_mut();
    if c.len() >= KEEP {
        c.remove(0);
    }
    c.push((key, made.clone()));
    Some(made)
}

/// The frame's mesh of each of a terrain's lakes, in the terrain's frame
/// (`TerrainState::lake_meshes`), added to the scene once per terrain.
pub(crate) fn lake_meshes(
    terrains: &mut TerrainState,
    scene: &mut og_render::RenderScene,
    index: usize,
) -> Vec<og_render::MeshHandle> {
    if let Some((_, m)) = terrains.lake_meshes.iter().find(|(i, _)| *i == index) {
        return m.clone();
    }
    let Some(cooked) = terrains.loaded.get(index).and_then(|t| t.cooked.as_ref()) else {
        return Vec::new();
    };
    let meshes: Vec<_> = cooked
        .water
        .lakes
        .iter()
        .map(|l| {
            scene.add_mesh(og_render::MeshData {
                vertices: l
                    .positions
                    .iter()
                    .map(|p| og_render::Vertex {
                        position: *p,
                        normal: [0.0, 1.0, 0.0],
                        // Metres over the ground, as a grid's uv.
                        uv: [p[0], p[2]],
                        color: [1.0; 4],
                        tangent: [1.0, 0.0, 0.0, 1.0],
                    })
                    .collect(),
                indices: l.indices.clone(),
            })
        })
        .collect();
    terrains.lake_meshes.push((index, meshes.clone()));
    meshes
}
