//! og.TerrainWater: a generated terrain's rivers, lakes (from a cooked
//! terrain or a runtime basin) and sea level (`sea`, carried on
//! `LoadedTerrain::sea_level`) as water, for both the tick (og-physics'
//! `WaterBody`) and the frame (og-render's `WaterBody`). Both read them through
//! [`waters_of`], directly from packed component bytes with zero JSON
//! decoding, so a floater rides the exact rivers, lakes and sea drawn.

use crate::bind::physics_ext::Reader;
use crate::bind::terrain::TerrainState;
use crate::host::codec::{Layout, Rec, Row};
use glam::{Mat4, Quat, Vec2, Vec3, Vec3Swizzles};
use og_ecs::Entity;
use og_env::river::{River, Station};
use std::cell::RefCell;
use std::sync::Arc;

/// Convert corner-relative basin samples to the centred frame of cooked water.
pub(super) fn from_basin(
    w: crate::host::wire::BasinWater,
    size: Vec2,
) -> Result<Arc<og_bundle::runtime::TerrainWater>, String> {
    if size != w.size {
        return Err("desc.water.size must match desc.size".into());
    }
    let mut water = og_bundle::runtime::TerrainWater::default();
    let local = |p| og_bundle::runtime::terrain_local(size.to_array(), p);
    for (river, r) in w.rivers.into_iter().enumerate() {
        let (points, tail) = r.stations.as_chunks::<9>();
        if !tail.is_empty()
            || points.len() < 2
            || points.iter().any(|p| {
                !p.iter().all(|v| v.is_finite())
                    || p[3] <= 0.0
                    || p[4] <= 0.0
                    || p[5] < 0.0
                    || !(0.0..=1.0).contains(&p[6])
                    || p[8] < 0.0
            })
        {
            return Err(format!("invalid desc.water.rivers[{river}] stations"));
        }
        water.rivers.push(
            points
                .iter()
                .map(|&[x, level, z, width, depth, speed, white, _, flow]| {
                    let [x, level, z] = local([x, level, z]);
                    og_bundle::format::TerrainRiverRow {
                        river: river as u32,
                        x,
                        z,
                        level,
                        width,
                        depth,
                        speed,
                        white,
                        flow,
                    }
                })
                .collect(),
        );
    }
    for (k, l) in w.lakes.into_iter().enumerate() {
        let (vertices, tail) = l.positions.as_chunks::<3>();
        if !tail.is_empty()
            || !l.level.is_finite()
            || !l.area.is_finite()
            || l.area <= 0.0
            || !l.depth.is_finite()
            || l.depth < 0.0
            || !l.positions.iter().all(|v| v.is_finite())
            || l.indices.is_empty()
            || !l.indices.len().is_multiple_of(3)
            || l.indices.iter().any(|&i| i as usize >= vertices.len())
        {
            return Err(format!("invalid desc.water.lakes[{k}] surface"));
        }
        water.lakes.push(og_bundle::runtime::TerrainLake {
            level: l.level,
            area: l.area,
            depth: l.depth,
            indices: l.indices,
            positions: vertices.iter().copied().map(local).collect(),
        });
    }
    Ok(Arc::new(water))
}

/// A terrain's rivers, lakes and optional sea placed in the world.
#[derive(Debug)]
pub(crate) struct TerrainWaters {
    /// The terrain's load index, whose lakes' meshes the frame draws.
    pub index: usize,
    /// World from the terrain's frame (its og.Terrain entity's pose).
    pub model: Mat4,
    /// The terrain entity's world centre and rotation.
    pub centre: Vec3,
    pub rotation: Quat,
    /// World xz size of the terrain (its layout size scaled by entity scale).
    pub size: Vec2,
    /// World-space y of the terrain's generated `sea` level, if any.
    pub sea_level: Option<f32>,
    /// Each river in world space, with its deepest point (m).
    pub rivers: Vec<(Arc<River>, f32)>,
    /// Each lake's cooked index, world-space surface mesh, and deepest point (m).
    pub lakes: Vec<(usize, Arc<og_env::WaterMesh>, f32)>,
}

/// A placement's terrain index and its pose's bits.
type Key = (usize, u64, [u32; 16]);

/// The last placements an engine made, by [`Key`], newest last (kept with
/// its terrains, `TerrainState::waters`).
#[derive(Default)]
pub(crate) struct Placed(RefCell<Vec<(Key, Arc<TerrainWaters>)>>);

impl Placed {
    pub(super) fn remove(&mut self, index: usize) {
        self.0.get_mut().retain(|((i, ..), _)| *i != index);
    }
}

/// How many placements are kept (a world rarely draws more than a few
/// terrains' water).
const KEEP: usize = 8;

/// The rivers, lakes and sea level of the og.Terrain `terrain_entity`,
/// placed by that entity's world pose, reading packed bytes directly.
/// `None` without a terrain, or one with neither rivers, lakes nor a sea level.
pub(crate) fn waters_of(
    terrains: &TerrainState,
    terrain_layout: Option<&Layout>,
    r: &Reader<'_>,
    terrain_entity: u64,
) -> Option<Arc<TerrainWaters>> {
    if terrain_entity == 0 {
        return None;
    }
    let layout = terrain_layout?;
    let e = Entity::from_bits(terrain_entity);
    let bytes = r.row_bytes(Some(layout), e)?;
    let data = Row::new(layout, &bytes).uint("data")?;
    let index = crate::world::assets::index_of(data as f64)?;
    let (at, q, scale) = r.pose(e)?;
    let model = Mat4::from_scale_rotation_translation(scale, q, at);
    let loaded = terrains.loaded.get(index)?;
    let key = (
        index,
        loaded.generation,
        model.to_cols_array().map(f32::to_bits),
    );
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
    let sea_level = loaded
        .sea_level
        .map(|y| model.transform_point3(Vec3::new(0.0, y, 0.0)).y);
    let water = loaded.water.as_ref();
    let has_rivers = water.is_some_and(|w| !w.rivers.is_empty());
    let has_lakes = water.is_some_and(|w| !w.lakes.is_empty());
    if !has_rivers && !has_lakes && sea_level.is_none() {
        return None;
    }
    // Widths scale with the terrain across, depths with it upright, and the
    // water carried with both.
    let across = (scale.x.abs() + scale.z.abs()) * 0.5;
    let rivers = water
        .map(|w| {
            let bed = std::cell::LazyCell::new(|| loaded.river_bed());
            w.rivers
                .iter()
                .filter_map(|points| {
                    let stations: Vec<Station> = points
                        .iter()
                        .map(|p| Station {
                            at: model.transform_point3(Vec3::new(p.x, p.level, p.z)),
                            width: p.width * across,
                            speed: p.speed,
                            white: p.white,
                            depth: p.depth * scale.y.abs(),
                            flow: Some(p.flow * across * scale.y.abs()),
                        })
                        .collect();
                    let deepest =
                        points.iter().map(|p| p.depth).fold(0.0, f32::max) * scale.y.abs();
                    let course = if model.determinant() != 0.0 {
                        let inverse = model.inverse();
                        loaded.with_heights(|height| {
                            River::over_bed(
                                &stations,
                                Some(&|world| {
                                    let local = inverse.transform_point3(world);
                                    model
                                        .transform_point3(Vec3::new(
                                            local.x,
                                            bed(local, height(local.xz())),
                                            local.z,
                                        ))
                                        .y
                                }),
                            )
                        })
                    } else {
                        River::stations(&stations)
                    }?;
                    Some((Arc::new(course), deepest))
                })
                .collect()
        })
        .unwrap_or_default();
    let lakes = water
        .map(|w| {
            w.lakes
                .iter()
                .enumerate()
                .filter_map(|(i, l)| {
                    let at =
                        |idx: u32| model.transform_point3(Vec3::from(l.positions[idx as usize]));
                    let mesh = og_env::WaterMesh::new(
                        l.indices
                            .as_chunks::<3>()
                            .0
                            .iter()
                            .map(|&[a, b, c]| [at(a), at(b), at(c)]),
                    )?;
                    Some((i, Arc::new(mesh), l.depth * scale.y.abs()))
                })
                .collect()
        })
        .unwrap_or_default();
    let size = Vec2::new(
        loaded.layout.size.x * scale.x.abs(),
        loaded.layout.size.y * scale.z.abs(),
    );
    let made = Arc::new(TerrainWaters {
        index,
        model,
        centre: at,
        rotation: q,
        size,
        sea_level,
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

/// Lake meshes in terrain space, added to the scene once per terrain.
pub(crate) fn lake_meshes<'a>(
    terrains: &'a TerrainState,
    scene: &mut og_render::RenderScene,
    index: usize,
) -> &'a [og_render::MeshHandle] {
    let terrain = &terrains.loaded[index];
    let Some(water) = &terrain.water else {
        return &[];
    };
    terrain.lake_meshes.get_or_init(|| {
        water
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
            .collect()
    })
}
