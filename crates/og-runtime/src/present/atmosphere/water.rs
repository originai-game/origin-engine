//! Water drawn: og.Water (its wave heights and wakes from the physics,
//! its seabed, its river, and its terrain's rivers/lakes/sea) and og.Water2D
//! over an og.WaterLine. Reads packed ECS columns directly without JSON
//! round-trips, and caches `Ocean` spectra, `River` courses, `WaterMesh`
//! grids and `WaterBody` snapshots per engine.

use super::rgb;
use crate::host::codec::Rec;
use crate::host::wire::{Color, record};
use crate::present::extract::{Hierarchy, RenderState, column_rows};
use crate::present::fx::sorted_column_rows;
use glam::{Mat4, Vec2, Vec3};
use og_core::IdMap;
use og_ecs::{Entity, World};
use og_render::{Water, Water2d, WaterCut, WaterHeights, WaterWakes};
use std::sync::Arc;

/// A river's path handle and its width's and speed's bits.
type RiverKey = (u64, u32, u32);

/// A mesh water's geometry handle, its mesh's revision and its world
/// matrix's bits.
type MeshKey = (u64, u64, [u32; 16]);

/// An ocean spectrum key: `(wind.x, wind.y, swell, choppiness)` bits.
type OceanKey = [u32; 4];

/// The water caches on one engine: rivers by [`RiverKey`], mesh waters by
/// [`MeshKey`], JONSWAP ocean spectra by [`OceanKey`], and the last built
/// `WaterBody` snapshot keyed by its ECS/terrain/geometry fingerprint.
#[derive(Default)]
pub(crate) struct ModuleState {
    rivers: std::cell::RefCell<Vec<(RiverKey, Arc<og_env::river::River>)>>,
    meshes: std::cell::RefCell<Vec<(MeshKey, Arc<og_env::WaterMesh>)>>,
    oceans: std::cell::RefCell<Vec<(OceanKey, Arc<og_env::ocean::Ocean>)>>,
    bodies: std::cell::RefCell<Option<(u64, Arc<Vec<og_physics::WaterBody>>)>>,
}

impl ModuleState {
    /// Moves cached world-space rivers by `d` (og.WorldOrigin shift) and drops
    /// cached mesh-water triangles and water body snapshots whose transforms shifted.
    pub(crate) fn shift(&self, d: glam::DVec3) {
        let delta = d.as_vec3();
        if let Ok(mut rivers) = self.rivers.try_borrow_mut() {
            for (_, r) in rivers.iter_mut() {
                *r = Arc::new(r.translated(delta));
            }
        }
        if let Ok(mut meshes) = self.meshes.try_borrow_mut() {
            meshes.clear();
        }
        if let Ok(mut bodies) = self.bodies.try_borrow_mut() {
            *bodies = None;
        }
    }

    pub(crate) fn cached_bodies(
        &self,
        fingerprint: u64,
    ) -> Option<Arc<Vec<og_physics::WaterBody>>> {
        let guard = self.bodies.try_borrow().ok()?;
        let (key, bodies) = guard.as_ref()?;
        (*key == fingerprint).then(|| bodies.clone())
    }

    pub(crate) fn store_bodies(&self, fingerprint: u64, bodies: Arc<Vec<og_physics::WaterBody>>) {
        if let Ok(mut guard) = self.bodies.try_borrow_mut() {
            *guard = Some((fingerprint, bodies));
        }
    }
}

/// Reads an `og.Water` row directly from packed bytes or archetype columns
/// without constructing intermediate JSON values.
pub(crate) fn read_water<R: Rec>(rec: &R) -> record::Water {
    let d = record::Water::default();
    let f = |k: &str, def: f32| rec.num(k).map_or(def, |v| v as f32);
    let u = |k: &str, def: u64| rec.uint(k).unwrap_or(def);
    let v2 = |k: &str, def: Vec2| {
        Vec2::new(
            rec.lane(k, "x").map_or(def.x, |v| v as f32),
            rec.lane(k, "y").map_or(def.y, |v| v as f32),
        )
    };
    let col = |k: &str, def: Color| Color {
        r: rec.lane(k, "r").map_or(def.r, |v| v as f32),
        g: rec.lane(k, "g").map_or(def.g, |v| v as f32),
        b: rec.lane(k, "b").map_or(def.b, |v| v as f32),
    };
    record::Water {
        size: v2("size", d.size),
        depth: f("depth", d.depth),
        geometry: u("geometry", d.geometry),
        river: u("river", d.river),
        terrain: u("terrain", d.terrain),
        river_width: f("riverWidth", d.river_width),
        river_speed: f("riverSpeed", d.river_speed),
        segments: rec.uint("segments").map_or(d.segments, |v| v as u32),
        shallow: col("shallow", d.shallow),
        deep: col("deep", d.deep),
        depth_fade: f("depthFade", d.depth_fade),
        absorption: col("absorption", d.absorption),
        scattering: col("scattering", d.scattering),
        opacity: f("opacity", d.opacity),
        foam: col("foam", d.foam),
        foam_width: f("foamWidth", d.foam_width),
        wave_scale: f("waveScale", d.wave_scale),
        wave_speed: f("waveSpeed", d.wave_speed),
        wave_strength: f("waveStrength", d.wave_strength),
        refraction: f("refraction", d.refraction),
        reflectivity: f("reflectivity", d.reflectivity),
        planar_reflection: f("planarReflection", d.planar_reflection),
        shadows: f("shadows", d.shadows),
        f0: f("f0", d.f0),
        reflection_bias: f("reflectionBias", d.reflection_bias),
        underwater_color: col("underwaterColor", d.underwater_color),
        underwater_density: f("underwaterDensity", d.underwater_density),
        caustics: f("caustics", d.caustics),
        caustics_scale: f("causticsScale", d.caustics_scale),
        normal_map: u("normalMap", d.normal_map),
        normal_scale: f("normalScale", d.normal_scale),
        glint: f("glint", d.glint),
        flow: v2("flow", d.flow),
        flow_map: u("flowMap", d.flow_map),
        wind: v2("wind", d.wind),
        swell: f("swell", d.swell),
        choppiness: f("choppiness", d.choppiness),
        endless: rec.flag("endless").unwrap_or(d.endless),
        seabed: u("seabed", d.seabed),
        shore: f("shore", d.shore),
        shore_wave_length: f("shoreWaveLength", d.shore_wave_length),
        shore_foam: f("shoreFoam", d.shore_foam),
        foam_streaks: f("foamStreaks", d.foam_streaks),
        meniscus: f("meniscus", d.meniscus),
        dynamic_waves: f("dynamicWaves", d.dynamic_waves),
        spray: f("spray", d.spray),
    }
}

fn read_water_line<R: Rec>(rec: &R) -> record::WaterLine {
    let d = record::WaterLine::default();
    let f = |k: &str, def: f32| rec.num(k).map_or(def, |v| v as f32);
    record::WaterLine {
        width: f("width", d.width),
        depth: f("depth", d.depth),
        columns: rec.uint("columns").map_or(d.columns, |v| v as u32),
        damping: f("damping", d.damping),
        splash: f("splash", d.splash),
        buoyancy: f("buoyancy", d.buoyancy),
        drag: f("drag", d.drag),
    }
}

fn read_water_2d<R: Rec>(rec: &R) -> record::Water2D {
    let d = record::Water2D::default();
    let f = |k: &str, def: f32| rec.num(k).map_or(def, |v| v as f32);
    let col = |k: &str, def: Color| Color {
        r: rec.lane(k, "r").map_or(def.r, |v| v as f32),
        g: rec.lane(k, "g").map_or(def.g, |v| v as f32),
        b: rec.lane(k, "b").map_or(def.b, |v| v as f32),
    };
    record::Water2D {
        top: col("top", d.top),
        top_opacity: f("topOpacity", d.top_opacity),
        bottom: col("bottom", d.bottom),
        bottom_opacity: f("bottomOpacity", d.bottom_opacity),
        lip: col("lip", d.lip),
        lip_width: f("lipWidth", d.lip_width),
        layer: rec.int("layer").map_or(d.layer, |v| v as i32),
    }
}

/// Cached 48-wave JONSWAP ocean spectrum for `(wind, swell, choppiness)`.
pub(crate) fn ocean_of(
    engine: u32,
    wind: Vec2,
    swell: f32,
    choppiness: f32,
) -> Option<Arc<og_env::ocean::Ocean>> {
    if wind.length_squared() < 1e-12 || !swell.is_finite() || swell <= 0.0 {
        return None;
    }
    let key: OceanKey = [
        wind.x.to_bits(),
        wind.y.to_bits(),
        swell.to_bits(),
        choppiness.to_bits(),
    ];
    let eng = crate::engine::engine(engine).ok();
    if let Some(eng) = &eng
        && let Ok(cache) = eng.modules.atmosphere.oceans.try_borrow()
        && let Some((_, ocean)) = cache.iter().find(|(k, _)| *k == key)
    {
        return Some(ocean.clone());
    }
    let ocean = Arc::new(og_env::ocean::Ocean::new(wind, swell, choppiness)?);
    if let Some(eng) = &eng
        && let Ok(mut cache) = eng.modules.atmosphere.oceans.try_borrow_mut()
    {
        if cache.len() >= 16 {
            cache.remove(0);
        }
        cache.push((key, ocean.clone()));
    }
    Some(ocean)
}

/// An og.Water drawn over a mesh (og.Water.geometry), given an already-borrowed
/// `RenderState`: builds and caches the world-space `WaterMesh` once per
/// geometry, mesh revision and pose.
pub(crate) fn water_mesh_from(
    eng: &crate::engine::Engine,
    rs: &RenderState,
    geometry: u64,
    world: Mat4,
) -> Option<Arc<og_env::WaterMesh>> {
    let handle = *rs.geometries.get((geometry & 0xffff_ffff) as usize)?;
    water_mesh_for_scene(eng, &rs.scene, geometry, handle, world)
}

fn water_mesh_for_scene(
    eng: &crate::engine::Engine,
    scene: &og_render::RenderScene,
    geometry: u64,
    handle: og_render::MeshHandle,
    world: Mat4,
) -> Option<Arc<og_env::WaterMesh>> {
    let key = (
        geometry,
        scene.mesh_revision(handle.index()),
        world.to_cols_array().map(f32::to_bits),
    );
    let meshes = &eng.modules.atmosphere.meshes;
    if let Some(m) = meshes
        .borrow()
        .iter()
        .find(|(k, _)| *k == key)
        .map(|(_, m)| m.clone())
    {
        return Some(m);
    }
    let data = scene.mesh(handle)?;
    let at = |i: u32| {
        data.vertices
            .get(i as usize)
            .map(|v| world.transform_point3(Vec3::from(v.position)))
    };
    let mesh = Arc::new(og_env::WaterMesh::new(
        data.indices
            .as_chunks::<3>()
            .0
            .iter()
            .filter_map(|&[a, b, c]| Some([at(a)?, at(b)?, at(c)?])),
    )?);
    let mut c = meshes.borrow_mut();
    if c.len() >= 64 {
        c.remove(0);
    }
    c.push((key, mesh.clone()));
    Some(mesh)
}

/// An og.Water's river (og.Water.river: its path sampled every metre or so,
/// riverWidth and riverSpeed), the one record the tick drifts floaters with
/// and the renderer draws: made once per path, width and speed (the same
/// `Arc` frame after frame, so the renderer keeps its ribbon). None without
/// a live path.
pub(crate) fn river_of(engine: u32, w: &record::Water) -> Option<Arc<og_env::river::River>> {
    let handle = Some(w.river).filter(|h| *h != 0)?;
    let eng = crate::engine::engine(engine).ok()?;
    let rivers = &eng.modules.atmosphere.rivers;
    let (width, speed) = (w.river_width.max(0.0), w.river_speed.max(0.0));
    let key = (handle, width.to_bits(), speed.to_bits());
    if let Some(r) = rivers
        .borrow()
        .iter()
        .find(|(k, _)| *k == key)
        .map(|(_, r)| r.clone())
    {
        return Some(r);
    }
    let path = crate::bind::timeline::path_of(engine, handle)?;
    // A point every metre, at least the path's own segments, at most 2048.
    let n = (path.length().ceil() as usize)
        .max(path.segments() + 1)
        .clamp(2, 2048);
    let points: Vec<Vec3> = (0..n)
        .map(|i| path.sample(i as f32 / (n - 1) as f32).position)
        .collect();
    let river = Arc::new(og_env::river::River::new(&points, width, speed)?);
    let mut c = rivers.borrow_mut();
    if c.len() >= 64 {
        c.remove(0);
    }
    c.push((key, river.clone()));
    Some(river)
}

/// og.Water and og.Water2D into `rs.scene`.
pub(super) fn extract(world: &World, rs: &mut RenderState, h: &mut Hierarchy) {
    let engine = rs.engine;
    let RenderState {
        scene,
        draw,
        geometries,
        textures,
        terrain,
        ..
    } = rs;
    scene.world.water.clear();
    scene.sprite.water_2d.clear();
    let layouts = &draw.atmo;
    let physics = layouts.physics.as_ref();
    // The terrains a sea's seabed is read from.
    let terrain_layout = draw.terrain.as_ref();
    let texture =
        |h: u64| crate::world::assets::index_of(h as f64).and_then(|i| textures.get(i).copied());
    // 3D water, with its wave heights when the entity has them.
    if let Some(water_layout) = layouts.water.as_ref() {
        let cols = column_rows(world, water_layout);
        for (e, rec) in sorted_column_rows(&cols) {
            let row = read_water(&rec);
            let entity = Entity::from_bits(e);
            let field = physics.and_then(|p| p.water_heights(entity));
            let wakes = physics.and_then(|p| p.water_wakes(entity)).map(|w| {
                Arc::new(WaterWakes {
                    epoch: w.epoch,
                    wave_speed: w.wave_speed,
                    keep: w.keep,
                    splash: w.splash,
                    dt: w.dt,
                    ticks: w
                        .ticks
                        .into_iter()
                        .map(|(tick, cuts)| {
                            let cuts = cuts
                                .into_iter()
                                .map(|c| WaterCut {
                                    entity: c.entity,
                                    min: c.min,
                                    max: c.max,
                                    centre: c.centre,
                                    half: c.half,
                                    axis: c.axis,
                                    depth: c.depth,
                                    speed: c.speed,
                                })
                                .collect();
                            (tick, cuts)
                        })
                        .collect(),
                })
            });
            let m = h.world_of(e);
            // og.Water.geometry: drawn over that mesh, in the entity's frame (scale included).
            let raw = row.geometry;
            let mesh = (raw != 0)
                .then(|| geometries.get((raw & 0xffff_ffff) as usize).copied())
                .flatten();
            let transform = if mesh.is_some() {
                m
            } else if field.is_some() {
                // The wave field is centred on the entity and unrotated.
                Mat4::from_translation(m.transform_point3(Vec3::ZERO))
            } else {
                let (_, r, t) = m.to_scale_rotation_translation();
                Mat4::from_rotation_translation(r, t)
            };
            let reader = crate::bind::physics_ext::Reader::World(world);
            let placed = crate::bind::terrain_water::waters_of(
                terrain,
                terrain_layout,
                &reader,
                row.terrain,
            );
            let base_shore = if placed.is_some() || mesh.is_some() {
                None
            } else {
                seabed_for(
                    engine,
                    terrain,
                    terrain_layout,
                    &reader,
                    &row,
                    row.seabed,
                    transform.w_axis.truncate(),
                    row.size,
                    row.endless,
                )
            };
            let mesh_field = if placed.is_none()
                && let Some(handle) = mesh
                && let Ok(eng) = crate::engine::engine(engine)
            {
                water_mesh_for_scene(&eng, scene, raw, handle, transform)
            } else {
                None
            };
            let base = Water {
                transform,
                size: row.size,
                segments: row.segments,
                shallow: rgb(&row.shallow),
                deep: rgb(&row.deep),
                depth_fade: row.depth_fade,
                absorption: rgb(&row.absorption),
                scattering: rgb(&row.scattering),
                opacity: row.opacity,
                foam: rgb(&row.foam),
                foam_width: row.foam_width,
                wave_scale: row.wave_scale,
                wave_speed: row.wave_speed,
                wave_strength: row.wave_strength,
                refraction: row.refraction,
                reflectivity: row.reflectivity,
                heights: field.map(|w| WaterHeights {
                    resolution: w.resolution,
                    size: w.size,
                    heights: Arc::from(w.heights),
                }),
                wakes,
                planar_reflection: row.planar_reflection,
                shadows: row.shadows,
                f0: row.f0,
                reflection_bias: row.reflection_bias,
                underwater_color: rgb(&row.underwater_color),
                underwater_density: row.underwater_density,
                caustics: row.caustics,
                caustics_scale: row.caustics_scale,
                mesh,
                mesh_field,
                normal_map: texture(row.normal_map),
                normal_scale: row.normal_scale.max(0.0),
                flow: row.flow,
                glint: row.glint.max(0.0),
                flow_map: texture(row.flow_map),
                wind: row.wind,
                swell: row.swell,
                choppiness: row.choppiness,
                foam_streaks: row.foam_streaks.max(0.0),
                spray: row.spray.max(0.0),
                dynamic_waves: row.dynamic_waves.max(0.0),
                meniscus: row.meniscus,
                endless: row.endless,
                shore: base_shore,
                river: if placed.is_some() {
                    None
                } else {
                    river_of(engine, &row)
                },
            };
            let Some(placed) = placed else {
                scene.world.water.push(base);
                continue;
            };
            // og.Water.terrain: each lake still water over its mesh, each river
            // its ribbon, and if the terrain defines a sea level, its sea backed
            // by that terrain's seabed, all sharing this water's look.
            let still = Water {
                heights: None,
                shore: None,
                river: None,
                mesh: None,
                mesh_field: None,
                wind: Vec2::ZERO,
                endless: false,
                flow: Vec2::ZERO,
                flow_map: None,
                ..base.clone()
            };
            let meshes = crate::bind::terrain_water::lake_meshes(terrain, scene, placed.index);
            for (k, mesh) in meshes.into_iter().enumerate() {
                let lake_field = placed
                    .lakes
                    .iter()
                    .find(|(idx, ..)| *idx == k)
                    .map(|(_, wm, _)| wm.clone());
                scene.world.water.push(Water {
                    transform: placed.model,
                    mesh: Some(mesh),
                    mesh_field: lake_field,
                    ..still.clone()
                });
            }
            let (_, r, t) = placed.model.to_scale_rotation_translation();
            for (river, _) in &placed.rivers {
                scene.world.water.push(Water {
                    transform: Mat4::from_rotation_translation(r, t),
                    river: Some(river.clone()),
                    ..still.clone()
                });
            }
            if let Some(sea_y) = placed.sea_level {
                let sea_pos = Vec3::new(placed.centre.x, sea_y, placed.centre.z);
                let sea_shore = seabed_for(
                    engine,
                    terrain,
                    terrain_layout,
                    &reader,
                    &row,
                    row.terrain,
                    sea_pos,
                    placed.size,
                    row.endless,
                );
                scene.world.water.push(Water {
                    transform: Mat4::from_rotation_translation(placed.rotation, sea_pos),
                    size: placed.size,
                    mesh: None,
                    mesh_field: None,
                    river: None,
                    heights: None,
                    shore: sea_shore,
                    ..base
                });
            }
        }
    }
    // 2D water over its spring line.
    let mut lines: IdMap<u64, record::WaterLine> = IdMap::new();
    if let Some(line_layout) = layouts.water_line.as_ref() {
        let cols = column_rows(world, line_layout);
        for (e, rec) in sorted_column_rows(&cols) {
            lines.insert(e, read_water_line(&rec));
        }
    }
    if let Some(w2d_layout) = layouts.water_2d.as_ref() {
        let cols = column_rows(world, w2d_layout);
        for (e, rec) in sorted_column_rows(&cols) {
            let (Some(line), Some(p)) = (lines.get(&e), physics) else {
                continue;
            };
            let v = read_water_2d(&rec);
            let at = h.world_of(e).transform_point3(Vec3::ZERO);
            let width = line.width;
            let surface = p
                .water_line(Entity::from_bits(e))
                .unwrap_or_else(|| vec![0.0; line.columns.max(2) as usize]);
            scene.sprite.water_2d.push(Water2d {
                origin: Vec2::new(at.x - width * 0.5, at.y),
                width,
                depth: line.depth,
                surface,
                top: rgb(&v.top).extend(v.top_opacity),
                bottom: rgb(&v.bottom).extend(v.bottom_opacity),
                lip: rgb(&v.lip).extend(0.9),
                lip_width: v.lip_width,
                layer: v.layer,
                z: at.z,
            });
        }
    }
}

/// Builds an `og_render::WaterShore` for a planar or wind-driven sea at
/// `position` backed by `seabed_entity`. Uses cached `Ocean` and `Shore`.
#[allow(clippy::too_many_arguments)]
fn seabed_for(
    engine: u32,
    terrains: &crate::bind::terrain::TerrainState,
    terrain_layout: Option<&crate::host::codec::Layout>,
    r: &crate::bind::physics_ext::Reader<'_>,
    row: &record::Water,
    seabed_entity: u64,
    position: Vec3,
    size: Vec2,
    endless: bool,
) -> Option<og_render::WaterShore> {
    let field = crate::bind::seabed::shore_of(
        terrains,
        terrain_layout,
        r,
        seabed_entity,
        position,
        size,
        endless,
    )?;
    let hs = ocean_of(engine, row.wind, row.swell, row.choppiness)
        .map_or(0.0, |sea| sea.significant_height());
    let trains = og_env::ocean::ShoreTrains::new(hs, row.shore, row.shore_wave_length);
    Some(og_render::WaterShore {
        origin: field.origin,
        field,
        trains,
        foam: row.shore_foam,
    })
}
