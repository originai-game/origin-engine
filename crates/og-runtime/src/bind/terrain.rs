//! The IDL's `terrain` module (phase 2): cooked terrains loaded into the
//! renderer and into physics (a height field under a Geometry handle of
//! its own), drawn from og.Terrain components at extraction, sampled and
//! edited from game code. The registry is the render state's: terrains are
//! assets, kept across a hot reload.
//!
//! Phase 3: a terrain is not decoded whole at load. The renderer is handed
//! its tiles as the camera needs them (`crate::bind::terrain_stream`); physics
//! decodes the whole field only for a terrain whose file asks for a
//! collider; `og.terrain.sample` decodes the level-0 tiles it reads. The
//! first edit decodes the whole field (heights and control map), and from
//! then on the renderer draws that field in memory.
//!
//! A terrain is also made at run time from arrays (`og.terrain.create`) and
//! freed again (`og.terrain.destroy`): a session asset, its field always in
//! memory.
//!
//! Edits are world state (phase 3): every edit joins an edit log kept in
//! the world's `og.terrain` state block, so a snapshot saves them, the
//! world hash covers them, and a restore puts every terrain back as cooked
//! and replays the restored log (before the next tick's systems, or the
//! next og.terrain call, whichever comes first).

use crate::engine::{Engine, engine};
use crate::host::wire::{
    self, Color, TerrainBounds, TerrainBrush, TerrainCreateDesc, TerrainEdit, TerrainGrid,
    TerrainGridDesc, TerrainInfo, TerrainLayerDesc, TerrainPointsDesc, TerrainSample,
    TerrainSampleDesc, TerrainStampDesc, ToJson, record,
};
use crate::present::extract::{Hierarchy, RenderState, SolidMesh};
use crate::present::fx::{f, kept_rows};
use crate::world::assets::Assets;
use crate::world::assets::numbers::{self, Place};
use glam::{Mat3, Mat4, Quat, Vec2, Vec3, Vec3Swizzles};
use og_core::IdMap;
use og_ecs::World;
use og_render::terrain_edits::{Edit, Edits, Rect};
use og_render::{
    TerrainControl, TerrainData, TerrainHalo, TerrainLayer, TerrainLayout, TerrainLod,
};
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

mod stamp;

mod community;
mod draw;
mod edit;
pub(crate) mod ground;
pub(crate) mod instances;
mod litter;
mod log;
mod release;
pub(crate) mod semantics;
#[cfg(test)]
mod tests;

pub(crate) use draw::*;
pub use edit::*;
pub(crate) use instances::{
    free as free_instances, refuse as refuse_instances, rewrite as rewrite_instances,
};
pub use instances::{
    og_terrain_create_instances, og_terrain_destroy_instances, og_terrain_update_instances,
};
pub use log::og_terrain_clear_edits;
pub(crate) use log::*;
pub use release::og_terrain_destroy;
pub(crate) use release::{free, free_released, refuse};
pub use semantics::*;

/// The Geometry handles of terrains' height fields: a range of their own,
/// beside glTF geometries' (`assets::handle`).
const GEOMETRY_BASE: u64 = 0x7e << 32;

/// One loaded terrain (cooked streamed or runtime-created).
pub(crate) struct LoadedTerrain {
    /// The ground it lies on, whose edits it takes.
    pub(super) ground: GroundId,
    pub render: og_render::TerrainHandle,
    /// The cooked tiles, still compressed (`None` for runtime-created terrains).
    pub cooked: Option<og_bundle::runtime::CookedTerrain>,
    pub water: Option<Arc<og_bundle::runtime::TerrainWater>>,
    cliffs: Arc<Vec<og_bundle::runtime::TerrainCliff>>,
    /// The cliffs as one solid, made when something first meets them.
    solid: std::cell::OnceCell<Option<SolidMesh>>,
    /// Scene meshes created on the terrain's first draw, released with it.
    cliff_meshes: std::cell::OnceCell<Vec<CliffMesh>>,
    pub(super) lake_meshes: std::cell::OnceCell<Vec<og_render::MeshHandle>>,
    /// Initial heightfield for runtime-created terrains (restored on replay/unstamp).
    pub initial: Option<TerrainData>,
    /// Layout metadata (always populated for both cooked and runtime terrains).
    pub layout: TerrainLayout,
    /// Height range before edits.
    pub initial_range: (f32, f32),
    /// Sea level height for coastal cues.
    pub sea_level: Option<f32>,
    /// The whole field in memory: physics' (a collider terrain), a runtime
    /// terrain, or an edited one's. `None`: only the tiles below are decoded.
    pub field: Option<TerrainData>,
    /// Edited: `field` holds the edits and the renderer draws it.
    pub edited: bool,
    /// Level-0 tiles' heights and hole masks decoded for sampling, by
    /// tile index.
    pub tiles: std::cell::RefCell<IdMap<u32, SampledTile>>,
    /// The cooked control map, decoded the first time a sample reads a
    /// layer while `field` holds none.
    pub cooked_control: std::cell::OnceCell<Option<TerrainControl>>,
    /// The level-0 tiles (their indices in the layout) the edits made since
    /// the field was last as cooked or created can have changed.
    pub dirty_tiles: BTreeSet<u32>,
    pub layers: Vec<TerrainLayer>,
    pub height_blend: f32,
    pub tracks: og_render::TrackLook,
    pub lod: TerrainLod,
    pub cast_shadows: bool,
    pub collision: bool,
    /// Its heights' version, new at its load, each edit and each restore's
    /// reset, unique across engines: what a seabed made from it is keyed by
    /// ([`seabed_grid`]).
    pub generation: u64,
    /// Persisted world semantics (`<id>#semantics`, `og.WorldSemantics`) if cooked.
    pub semantics: Option<Arc<og_bundle::format::CookedWorldSemantics>>,
    /// Its roads over the ground, as its covers read them.
    pub(super) roads: Arc<[og_render::TerrainRoad]>,
    /// What of its cliffs is ground, as its covers stand on it.
    pub(super) laid: Option<Arc<og_render::LaidGround>>,
    /// The runtime bundle it was loaded from (an asset entry index); `None`
    /// for the boot bundle's or runtime-created terrains.
    pub bundle: Option<usize>,
    /// Its layer textures' asset ids with the bundle each came from
    /// (`None`: the boot bundle): what goes with it when it is freed.
    pub owned: Vec<(String, Option<usize>)>,
}

/// A loaded terrain as it is now ([`LoadedTerrain::generation`]), where it
/// is drawn.
#[derive(Clone, Copy, PartialEq)]
pub(crate) struct GroundAt {
    index: usize,
    generation: u64,
    transform: Mat4,
}

/// The loaded terrains by load index. A freed terrain's slot stays empty,
/// so a handle never comes to name another terrain.
#[derive(Default)]
pub(crate) struct Loaded(crate::world::assets::Slots<Option<Box<LoadedTerrain>>>);

impl Loaded {
    pub fn get(&self, i: usize) -> Option<&LoadedTerrain> {
        self.0.get(i)?.as_deref()
    }

    pub fn get_mut(&mut self, i: usize) -> Option<&mut LoadedTerrain> {
        self.0.get_mut(i)?.as_deref_mut()
    }

    /// Terrain `i` where an og.Terrain draws it.
    pub fn placed(&self, i: usize, transform: Mat4) -> Option<GroundAt> {
        Some(GroundAt {
            index: i,
            generation: self.get(i)?.generation,
            transform,
        })
    }

    /// How far (m) `at` lies over the surface of the nearest of `grounds`,
    /// negative under it; `None` over none of them, or over a hole.
    pub fn height_over(&self, grounds: &[GroundAt], at: Vec3) -> Option<f32> {
        let over = grounds.iter().filter_map(|g| {
            let t = self.get(g.index)?;
            let (p, inside) = local(t.size(), g.transform.inverse(), at);
            if !inside || t.hole(p) {
                return None;
            }
            let height = t.with_heights(|h| h(p));
            Some(at.y - g.transform.transform_point3(Vec3::new(p.x, height, p.y)).y)
        });
        over.min_by(|a, b| a.abs().total_cmp(&b.abs()))
    }

    /// The next load's index.
    pub fn next(&self) -> usize {
        self.0.next()
    }

    /// The terrains loaded now, with their load indices.
    pub fn iter(&self) -> impl Iterator<Item = (usize, &LoadedTerrain)> {
        self.0.iter().filter_map(|(i, t)| Some((i, t.as_deref()?)))
    }

    pub fn iter_mut(&mut self) -> impl Iterator<Item = &mut LoadedTerrain> {
        self.0.iter_mut().filter_map(|(_, t)| t.as_deref_mut())
    }

    fn put(&mut self, number: Option<usize>, t: LoadedTerrain) {
        self.0.put(number, Some(Box::new(t)));
    }

    fn take(&mut self, i: usize) -> Option<Box<LoadedTerrain>> {
        self.0.get_mut(i)?.take()
    }
}

impl std::ops::Index<usize> for Loaded {
    type Output = LoadedTerrain;
    fn index(&self, i: usize) -> &LoadedTerrain {
        self.get(i).expect("a loaded terrain (index_of checks it)")
    }
}

impl std::ops::IndexMut<usize> for Loaded {
    fn index_mut(&mut self, i: usize) -> &mut LoadedTerrain {
        self.get_mut(i)
            .expect("a loaded terrain (index_of checks it)")
    }
}

/// A terrain heights' version no other has had ([`LoadedTerrain::generation`]).
fn next_generation() -> u64 {
    static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);
    NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
}

/// Every terrain an engine loaded, by load index, and the og.Terrain
/// layout extraction reads.
#[derive(Default)]
pub(crate) struct TerrainState {
    pub loaded: Loaded,
    pub by_id: BTreeMap<String, usize>,
    pub scatter_issues: BTreeMap<u64, String>,
    pub streamer: crate::bind::terrain_stream::Streamer,
    /// Every wanted tile decoded and shown each frame (no streaming).
    pub resident: bool,
    /// Bytes of tiles each terrain keeps on the GPU (0: its lod's).
    pub budget: u64,
    /// The next extraction is a capture's: settle the tiles first.
    pub settle: bool,
    /// The terrains (load indices) whose tiles a frame asked for already;
    /// the streamer knows those still waiting for their first.
    pub drawn: BTreeSet<usize>,
    /// The terrain (load index) each og.Terrain's entity showed last.
    pub showing: BTreeMap<u64, usize>,
    /// What the herbs of a cover without a form wear, drawn with the first.
    pub meadow: Option<community::Pictures>,
    /// The same of a stylised look's.
    pub drawn_meadow: Option<community::Drawn>,
    /// What the trees that stand on them have shed.
    pub litter: litter::Litter,
    /// The seabeds made from these terrains (og.Sea.seabed), for the
    /// tick and the frame.
    pub shores: crate::bind::seabed::Shores,
    /// The instance sets (`instances.rs`), cooked and made at run time, by
    /// handle index (a freed one's slot stays empty, so a handle never
    /// comes to name another set), and the cooked ones' indices by content
    /// ID.
    pub instance_sets: crate::world::assets::Slots<Option<std::sync::Arc<og_render::InstanceSet>>>,
    pub instance_ids: BTreeMap<String, usize>,
    pub instance_bundles: BTreeMap<usize, usize>,
    /// The sets og.terrain.createInstances made (handle indices).
    pub instance_created: BTreeSet<usize>,
    /// Generated terrains' rivers and lakes placed in the world
    /// (og.TerrainWater), for the tick and the frame.
    pub waters: crate::bind::terrain_water::Placed,
}

/// A cliff face's mesh in the scene and the terrain layer it is drawn with,
/// how its colour goes by its beds, the metres over which its foot
/// takes the ground's look and how it has aged.
pub(crate) type CliffMesh = (
    og_render::MeshHandle,
    Option<u32>,
    og_render::Strata,
    f32,
    Option<og_render::StampAged>,
);

impl LoadedTerrain {
    /// The field's extent, samples and current height range.
    fn size(&self) -> Vec2 {
        self.layout.size
    }

    /// Its samples on its ground's grid, its halo's too.
    fn rect(&self) -> Rect {
        let l = &self.layout;
        Rect {
            start: l.start.map(|v| v - l.halo as i32),
            size: [l.columns + 2 * l.halo, l.rows + 2 * l.halo],
        }
    }

    /// A point of the terrain's space, in samples of its ground's grid.
    fn on_grid(&self, p: Vec3) -> glam::DVec2 {
        let l = &self.layout;
        let start = glam::DVec2::new(f64::from(l.start[0]), f64::from(l.start[1]));
        start + (p.xz().as_dvec2() + l.size.as_dvec2() * 0.5) / l.cell().as_dvec2()
    }

    /// The rectangle of the terrain's space `r`'s samples lie in.
    fn local(&self, r: &Rect) -> (Vec2, Vec2) {
        let l = &self.layout;
        let at = |last: bool| {
            let on = |k: usize| {
                let past = if last { i64::from(r.size[k]) - 1 } else { 0 };
                (i64::from(r.start[k]) + past - i64::from(l.start[k])) as f32
            };
            Vec2::new(on(0), on(1)) * l.cell() - l.size * 0.5
        };
        (at(false), at(true))
    }

    /// `lo`..`hi` of the terrain's space, about to be edited. Ground not in
    /// memory may have been of any height.
    fn place(&self, lo: Vec2, hi: Vec2) -> og_render::Dug {
        match &self.field {
            Some(d) => og_render::Dug::new(d, &self.layout, lo, hi),
            None => og_render::Dug {
                lo,
                hi,
                top: f32::INFINITY,
                control: None,
            },
        }
    }

    /// Marks the level-0 tiles an edit inside `lo`..`hi` of the terrain's
    /// space can have changed.
    fn mark_dirty(&mut self, lo: Vec2, hi: Vec2) {
        let l = self.layout;
        let (tx, tz) = l.tiles(0);
        // The tiles along an axis of `tiles` tiles over `samples` that hold
        // a sample between `a` and `b`. Neighbours share the samples of
        // their seam, so one on a seam is in the tile before it too.
        let span = |a: f32, b: f32, size: f32, samples: u32, tiles: u32| {
            let sample = |p: f32| (p / size + 0.5) * (samples - 1) as f32 / l.tile as f32;
            let first = ((sample(a).ceil() - 1.0).max(0.0) as u32).min(tiles - 1);
            let last = (sample(b).floor().max(0.0) as u32).min(tiles - 1);
            first..=last.max(first)
        };
        for z in span(lo.y, hi.y, l.size.y, l.rows, tz) {
            for x in span(lo.x, hi.x, l.size.x, l.columns, tx) {
                self.dirty_tiles.insert(l.index(0, x, z));
            }
        }
    }

    pub(crate) fn range(&self) -> (f32, f32) {
        match (&self.field, self.edited) {
            (Some(f), true) => f.range(),
            _ => self.initial_range,
        }
    }

    /// Calls `f` with a sampler of the heights as they are now: the field
    /// in memory, or the level-0 tiles decoded as they are read.
    fn with_sampler<R>(&self, f: impl FnOnce(&dyn Fn(Vec2) -> (f32, Vec3)) -> R) -> R {
        if let Some(d) = &self.field {
            return f(&|p| (d.height(p), d.normal(p)));
        }
        let sampler = self.tile_sampler();
        f(&|p| (sampler.height(p), sampler.normal(p)))
    }

    /// [`Self::with_sampler`]'s heights alone: a normal reads sixteen
    /// samples to a height's four, and the drop shadows' fit reads only
    /// heights (many of them a frame, along the sun's rays).
    pub(super) fn with_heights<R>(&self, f: impl FnOnce(&dyn Fn(Vec2) -> f32) -> R) -> R {
        if let Some(d) = &self.field {
            return f(&|p| d.height(p));
        }
        let sampler = self.tile_sampler();
        f(&|p| sampler.height(p))
    }

    /// The terrain's cliffs and boulders (about its centre, as its field
    /// is) as one solid; `None` when it has none.
    pub(crate) fn solid(&self) -> Option<&SolidMesh> {
        self.solid
            .get_or_init(|| {
                let positions = self.cliffs.iter().flat_map(|c| &c.positions);
                let positions = positions.map(|&p| Vec3::from_array(p)).collect();
                let mut first = 0;
                let faces = self.cliffs.iter().flat_map(|c| {
                    let base = first;
                    first += c.positions.len() as u32;
                    c.faces().map(move |t| t.map(|i| base + i))
                });
                SolidMesh::new(positions, faces)
            })
            .as_ref()
    }

    /// The nearest face above the reach distinguishes a buried channel
    /// (a crest facing up) from water under an overhang (a soffit).
    pub(super) fn river_bed(&self) -> impl Fn(Vec3, f32) -> f32 + use<> {
        use og_core::bvh::{TraversalStack, slab, triangle};
        let solid = self.solid().cloned();
        move |p, ground| {
            let Some(solid) = solid.as_ref().filter(|_| ground < p.y) else {
                return ground;
            };
            let trace = |dir: Vec3, mut depth: f32| {
                let mut stack = TraversalStack::with_root(0);
                let mut upward = false;
                while let Some(i) = stack.pop() {
                    let node = solid.nodes[i as usize];
                    if slab(node.min, node.max, p, dir.recip(), depth).is_none() {
                        continue;
                    }
                    if node.count == 0 {
                        stack.push(i + 1);
                        stack.push(node.first);
                        continue;
                    }
                    for j in node.first..node.first + node.count {
                        let face = solid.indices[solid.order[j as usize] as usize]
                            .map(|i| solid.positions[i as usize]);
                        if let Some((t, _, _)) = triangle(&face, p, dir)
                            && t < depth
                        {
                            depth = t;
                            let [a, b, c] = face;
                            upward = (b - a).cross(c - a).y > 0.;
                        }
                    }
                }
                (depth, upward)
            };
            if trace(Vec3::Y, f32::INFINITY).1 {
                return p.y;
            }
            let (depth, upward) = trace(Vec3::NEG_Y, p.y - ground);
            if upward { p.y - depth } else { ground }
        }
    }

    /// The control map as it is now: the field's in memory (edits paint
    /// it), else the cooked one; `None`: the terrain has none.
    fn control(&self) -> Result<Option<&TerrainControl>, String> {
        if let Some(c) = self.field.as_ref().and_then(|d| d.control.as_ref()) {
            return Ok(Some(c));
        }
        let Some(cooked) = &self.cooked else {
            return Ok(None);
        };
        if self.cooked_control.get().is_none() {
            let decoded = cooked.splat_control().map_err(|e| e.to_string())?;
            let _ = self.cooked_control.set(decoded);
        }
        Ok(self.cooked_control.get().and_then(Option::as_ref))
    }

    /// Whether the cell under `p` (the terrain's space) is a hole: the
    /// field's hole map, or its level-0 tile's.
    fn hole(&self, p: Vec2) -> bool {
        if let Some(d) = &self.field {
            return d.hole(p);
        }
        if !self.layout.holes || self.cooked.is_none() {
            return false;
        }
        self.tile_sampler()
            .cell_of(p)
            .is_some_and(|(c, r)| self.hole_at(c, r))
    }

    /// The level-0 tile holding field sample (`c`, `r`), decoded once, and
    /// the sample's place in its `(tile + 3)²` samples.
    fn sampled(&self, c: u32, r: u32) -> (SampledTile, usize) {
        let l = self.layout;
        let (t, side) = (l.tile, l.heights_side());
        let (tx, tz) = l.tiles(0);
        let (x, z) = ((c / t).min(tx - 1), (r / t).min(tz - 1));
        let index = l.index(0, x, z);
        let at = ((r - z * t + 1) * side + (c - x * t + 1)) as usize;
        let mut cache = self.tiles.borrow_mut();
        let tile = cache
            .entry(index)
            .or_insert_with(
                || match self.cooked.as_ref().map(|ck| ck.tile_heights(index)) {
                    Some(Ok((h, m))) => (Arc::from(h), m.map(Arc::from)),
                    _ => (Arc::from(vec![0.0; (side * side) as usize]), None),
                },
            )
            .clone();
        (tile, at)
    }

    /// Whether the cell at field sample (`c`, `r`) is a hole, from its
    /// level-0 tile's mask.
    pub(crate) fn hole_at(&self, c: u32, r: u32) -> bool {
        let ((_, mask), at) = self.sampled(c, r);
        mask.is_some_and(|m| m[at] != 0)
    }

    /// The level-0 tiles as a sampler, decoded as they are read.
    fn tile_sampler(&self) -> og_render::TerrainSampler<impl Fn(i64, i64) -> f32 + '_> {
        let l = self.layout;
        og_render::TerrainSampler {
            size: l.size,
            columns: l.columns,
            rows: l.rows,
            halo: 0,
            sample: move |c, r| {
                let ((heights, _), at) = self.sampled(c as u32, r as u32);
                heights[at]
            },
        }
    }
}

/// A level-0 tile decoded for sampling: its heights and hole mask.
pub(crate) type SampledTile = (Arc<[f32]>, Option<Arc<[u8]>>);

fn handle(index: usize) -> u64 {
    crate::world::assets::handle(index)
}

fn index_of(eng: &Engine, data: f64) -> Result<usize, String> {
    crate::world::assets::index_of(data)
        .filter(|&i| eng.render.borrow().terrain.loaded.get(i).is_some())
        .ok_or_else(|| {
            format!("{data} is not a terrain loaded with og.terrain.load (or it was freed with its released bundle)")
        })
}

fn v3(v: &Value) -> Vec3 {
    Vec3::new(f(v, "x", 0.0), f(v, "y", 0.0), f(v, "z", 0.0))
}

/// A terrain's placement from its entity's world position, rotation and
/// scale as game code passes them (a missing or zero quaternion is the
/// identity, a missing scale is 1).
pub(crate) fn placement(origin: &Value, quaternion: &Value, scale: &Value) -> Mat4 {
    let q = Quat::from_xyzw(
        f(quaternion, "x", 0.0),
        f(quaternion, "y", 0.0),
        f(quaternion, "z", 0.0),
        f(quaternion, "w", 0.0),
    );
    let s = if scale.is_object() {
        Vec3::new(f(scale, "x", 1.0), f(scale, "y", 1.0), f(scale, "z", 1.0))
    } else {
        Vec3::ONE
    };
    placed(v3(origin), q, s)
}

/// [`placement`] from read values: a zero quaternion is the identity.
fn placed(origin: Vec3, q: Quat, scale: Vec3) -> Mat4 {
    let q = if q.length_squared() > 1e-12 {
        q.normalize()
    } else {
        Quat::IDENTITY
    };
    Mat4::from_scale_rotation_translation(scale, q, origin)
}

/// Metres across the terrain's surface per metre of its own space (the mean
/// of its x and z scales) and up its y.
fn scales(m: Mat4) -> (f32, f32) {
    let along = (m.x_axis.truncate().length() + m.z_axis.truncate().length()) * 0.5;
    (along.max(1e-6), m.y_axis.truncate().length().max(1e-6))
}

fn heightfield(d: &TerrainData, stamps: Stamps) -> og_physics::HeightfieldDesc {
    og_physics::HeightfieldDesc {
        columns: d.columns,
        rows: d.rows,
        size: d.size,
        heights: d.heights.clone(),
        holes: d.holes.clone(),
        stamps,
    }
}

/// A terrain's stamps as triangles physics collides with as its own.
type Stamps = Arc<[[Vec3; 3]]>;

/// A terrain's cliff faces as [`Stamps`] (about its centre, as its
/// field is): the walls and ledges its height field cannot hold.
fn stamps_of(cliffs: &[og_bundle::runtime::TerrainCliff]) -> Stamps {
    cliffs
        .iter()
        .flat_map(|c| {
            c.faces()
                .map(|t| t.map(|i| Vec3::from_array(c.positions[i as usize])))
        })
        .collect()
}

/// What of `cliffs` is the hill's own surface over a field of `layout`.
fn laid_of(
    layout: &TerrainLayout,
    cliffs: &[og_bundle::runtime::TerrainCliff],
) -> Option<Arc<og_render::LaidGround>> {
    let ground = cliffs.iter().filter(|c| c.is_ground());
    og_render::LaidGround::new(
        layout.size,
        [layout.columns, layout.rows],
        ground.map(|c| (&c.positions[..], &c.indices[..])),
    )
    .map(Arc::new)
}

/// The stamps registered with `geometry`'s field (none: none yet).
fn stamps(eng: &Engine, geometry: u64) -> Stamps {
    eng.state
        .borrow()
        .physics_heightfields
        .get(&geometry)
        .map(|f| f.stamps.clone())
        .unwrap_or_default()
}

/// The solids a SHAPE_HEIGHTFIELD collider's `mesh` names (a collision
/// terrain's TerrainInfo.geometry), as physics has them: its height field,
/// and its cliffs and boulders.
pub(crate) fn solids_of_geometry(
    t: &TerrainState,
    geometry: u64,
) -> Option<(TerrainData, Option<&SolidMesh>)> {
    let index = geometry.checked_sub(GEOMETRY_BASE)?;
    let loaded = t.loaded.get(index as usize)?;
    Some((loaded.field.clone()?, loaded.solid()))
}

/// Gives each entity an og.Terrain is added to the og.Collider of its
/// ground, unless it has one or the terrain has no collision. A component of
/// its own, so what reads colliders (physics, queries, particles, loading)
/// needs no word of terrains, and a game's og.Collider takes its place. None
/// in 2D, where a height field is a line.
pub(crate) fn make_solid(world: &mut World, engine_id: u32) -> og_core::Result<()> {
    let invalid = |e: String| og_core::Error::new(og_core::ErrorKind::Invalid, e);
    world.add_hook(
        og_ecs::HookDesc {
            name: "og.terrain.solid".into(),
            component: "og.Terrain".into(),
            on: og_ecs::HookEvent::Add,
            reads: vec!["og.Terrain".into()],
            writes: vec!["og.Collider".into()],
        },
        move |ctx, e| {
            let eng = engine(engine_id).map_err(invalid)?;
            if eng.state.borrow().profile == og_physics::PROFILE_2D
                || ctx.try_get::<og_physics::Collider>(e)?.is_some()
            {
                return Ok(());
            }
            let bytes = ctx.get_bytes(e, ctx.id_by_name("og.Terrain")?)?;
            let layout = eng.state.borrow().layouts.get("og.Terrain").cloned();
            let placed = layout
                .ok_or_else(|| "og.Terrain has no layout".to_string())
                .and_then(|l| l.read::<record::Terrain>(&bytes))
                .map_err(invalid)?;
            let rs = eng.render.borrow();
            let ground = crate::world::assets::index_of(placed.data as f64)
                .filter(|&i| rs.terrain.loaded.get(i).is_some_and(|t| t.collision));
            let Some(i) = ground else { return Ok(()) };
            ctx.insert(
                e,
                og_physics::Collider {
                    shape: og_physics::SHAPE_HEIGHTFIELD,
                    mesh: GEOMETRY_BASE + i as u64,
                    ..Default::default()
                },
            )
        },
    )
}

/// Registers a terrain's height field with physics and remembers it, so
/// a hot reload's new physics gets it too.
/// A field already registered keeps its stamps.
fn set_heightfield(eng: &Engine, geometry: u64, d: &TerrainData) -> Result<(), String> {
    let field = heightfield(d, stamps(eng, geometry));
    register(eng, geometry, field)
}

fn register(eng: &Engine, geometry: u64, field: og_physics::HeightfieldDesc) -> Result<(), String> {
    let physics = eng.state.borrow().physics.clone();
    if let Some(p) = physics {
        p.set_heightfield(geometry, field.clone())
            .map_err(|e| e.reason().to_string())?;
    }
    eng.state
        .borrow_mut()
        .physics_heightfields
        .insert(geometry, field);
    Ok(())
}

/// [`set_heightfield`] after an edit that changed the heights only inside
/// `lo`..`hi` (the terrain's space).
fn edit_heightfield(
    eng: &Engine,
    geometry: u64,
    d: &TerrainData,
    lo: Vec2,
    hi: Vec2,
) -> Result<(), String> {
    let field = heightfield(d, stamps(eng, geometry));
    let physics = eng.state.borrow().physics.clone();
    if let Some(p) = physics {
        p.edit_heightfield(geometry, field.clone(), lo, hi)
            .map_err(|e| e.reason().to_string())?;
    }
    eng.state
        .borrow_mut()
        .physics_heightfields
        .insert(geometry, field);
    Ok(())
}

fn info(index: usize, t: &LoadedTerrain) -> TerrainInfo {
    let (lo, hi) = t.range();
    TerrainInfo {
        data: handle(index),
        geometry: GEOMETRY_BASE + index as u64,
        size: t.size(),
        columns: t.layout.columns,
        rows: t.layout.rows,
        min_height: lo,
        max_height: hi,
        layers: t.layers.len() as u32,
        collision: t.collision,
        cast_shadows: t.cast_shadows,
        sea_level: t.sea_level,
        rivers: t.water.as_ref().map_or(0, |w| w.rivers.len() as u32),
        lakes: t.water.as_ref().map_or(0, |w| w.lakes.len() as u32),
        holes: t
            .field
            .as_ref()
            .map_or(t.layout.holes, |f| f.holes.is_some()),
    }
}

/// The runtime bundle an asset comes from; `None` for the boot bundle's.
fn bundle_of(eng: &Engine, asset: &str) -> Option<usize> {
    let a = eng.assets.borrow();
    (a.source(asset, None).ok()).filter(|&b| a.default_bundle != Some(b))
}

fn decode(eng: &Engine, id: &str) -> Result<og_bundle::runtime::CookedTerrain, String> {
    let assets = eng.assets.borrow();
    let (bytes, bundle) = assets.blob(id)?;
    bundle.terrain(id, bytes.bytes()).map_err(|e| e.to_string())
}

/// `cooked`'s layers with their textures, through og.load.texture's cache,
/// and the textures as [`LoadedTerrain::owned`] has them.
#[allow(clippy::type_complexity)]
fn cooked_layers(
    eng: &Engine,
    cooked: &og_bundle::runtime::CookedTerrain,
) -> Result<(Vec<TerrainLayer>, Vec<(String, Option<usize>)>), String> {
    let mut owned = Vec::new();
    let mut layers = Vec::with_capacity(cooked.layers.len());
    for l in &cooked.layers {
        let mut layer = l.layer;
        for (name, slot) in [
            (&l.albedo, &mut layer.albedo),
            (&l.normal, &mut layer.normal),
        ] {
            if let Some(n) = name {
                let i = crate::world::assets::load_texture(eng, n)
                    .map_err(|e| format!("{}: layer texture {e}", cooked.id))?;
                *slot = eng.render.borrow().textures.get(i).copied();
                let asset = og_bundle::runtime::asset_id(n).to_string();
                owned.push((asset.clone(), bundle_of(eng, &asset)));
            }
        }
        layers.push(layer);
    }
    owned.sort();
    owned.dedup();
    Ok((layers, owned))
}

/// Terrain `i` after a re-cook changed its file (`og dev`): its layers and
/// their blend are the file's now, those og.terrain.setLayer wrote too. Its
/// ground stands as it was loaded, since the world's edits and bodies lie on
/// it; the error says when that changed as well.
pub(crate) fn refresh(eng: &Engine, i: usize) -> Result<(), String> {
    let old = eng.render.borrow().terrain.loaded[i].cooked.clone();
    let Some(old) = old else { return Ok(()) };
    let new = decode(eng, &old.id)?;
    let restart = "start the game again to see it";
    if new.layers.len() != old.layers.len() {
        return Err(format!("its number of layers changed; {restart}"));
    }
    let same = new.same_ground(&old);
    let (layers, owned) = cooked_layers(eng, &new)?;
    {
        let mut rs = eng.render.borrow_mut();
        let t = &mut rs.terrain.loaded[i];
        t.layers = layers;
        t.height_blend = new.height_blend;
        t.tracks = new.tracks;
        // What it drew with stays its own, to be freed with it.
        t.owned.extend(owned);
        t.owned.sort();
        t.owned.dedup();
    }
    ground::set(eng, i)?;
    match same {
        true => Ok(()),
        false => Err(format!("its ground changed; {restart}")),
    }
}

/// `og.terrain.load`.
pub(crate) fn load(eng: &Engine, path: &str) -> Result<TerrainInfo, String> {
    let id = og_bundle::runtime::asset_id(path).to_string();
    let known = eng.render.borrow().terrain.by_id.get(&id).copied();
    if let Some(i) = known {
        // Its bundle released and opened again: the open one owns it now.
        let bundle = bundle_of(eng, &id);
        let mut rs = eng.render.borrow_mut();
        let t = &mut rs.terrain.loaded[i];
        if bundle.is_some() {
            t.bundle = bundle;
        }
        return Ok(info(i, t));
    }
    let cooked = decode(eng, &id)?;
    let (layers, owned) = cooked_layers(eng, &cooked)?;
    let index = eng.render.borrow().terrain.loaded.next();
    // Physics needs ONLY the height field (zero control-map LZ4 decompression).
    let field = if cooked.collision {
        let f = cooked.height_field().map_err(|e| e.to_string())?;
        register(
            eng,
            GEOMETRY_BASE + index as u64,
            heightfield(&f, stamps_of(&cooked.cliffs)),
        )?;
        Some(f)
    } else {
        None
    };
    let semantics = semantics::load_optional_semantics(eng, &id);
    let mut rs = eng.render.borrow_mut();
    let render = rs.scene.add_terrain_stream(cooked.layout, cooked.range);
    let layout = cooked.layout;
    let initial_range = cooked.range;
    let sea_level = cooked.sea_level;
    let t = LoadedTerrain {
        ground: GroundId::Terrain(id.clone()),
        render,
        cooked: Some(cooked.clone()),
        water: Some(cooked.water.clone()),
        laid: laid_of(&layout, &cooked.cliffs),
        cliffs: cooked.cliffs.clone(),
        solid: Default::default(),
        cliff_meshes: Default::default(),
        lake_meshes: Default::default(),
        initial: None,
        layout,
        initial_range,
        sea_level,
        field,
        edited: false,
        tiles: Default::default(),
        cooked_control: Default::default(),
        dirty_tiles: BTreeSet::new(),
        layers,
        height_blend: cooked.height_blend,
        tracks: cooked.tracks,
        lod: cooked.lod,
        cast_shadows: cooked.cast_shadows,
        collision: cooked.collision,
        generation: next_generation(),
        roads: semantics
            .as_deref()
            .map(semantics::ground_roads)
            .unwrap_or_default(),
        semantics,
        bundle: bundle_of(eng, &id),
        owned,
    };
    let value = info(index, &t);
    rs.terrain.loaded.put(None, t);
    rs.terrain.by_id.insert(id, index);
    drop(rs);
    ground::set(eng, index)?;
    Ok(value)
}

pub fn og_terrain_load(world: u32, path: String) -> Result<crate::host::wire::TerrainInfo, String> {
    engine(world).and_then(|eng| load(&eng, &path))
}

/// A layer desc's texture (`handle`, 0: none) in the renderer.
fn layer_texture(
    rs: &RenderState,
    handle: u64,
    field: &str,
) -> Result<Option<og_render::TextureHandle>, String> {
    if handle == 0 {
        return Ok(None);
    }
    crate::world::assets::index_of(handle as f64)
        .and_then(|i| rs.textures.get(i).copied())
        .filter(|t| rs.scene.contains_texture(*t))
        .map(Some)
        .ok_or_else(|| {
            format!(
                "TerrainLayerDesc.{field} {handle} is not a loaded texture: pass og.load.texture's handle, or 0 for none"
            )
        })
}

fn layer_from_desc(rs: &RenderState, v: &TerrainLayerDesc) -> Result<TerrainLayer, String> {
    let (soft, pressed) = og_generation::soft_ground(v.ground, &v.soft);
    Ok(TerrainLayer {
        soft,
        pressed,
        albedo: layer_texture(rs, v.albedo, "albedo")?,
        normal: layer_texture(rs, v.normal, "normal")?,
        color: Vec3::new(v.color.r, v.color.g, v.color.b),
        roughness: v.roughness.clamp(0.04, 1.0),
        tile: v.tile.max(0.01),
        triplanar: v.triplanar,
        normal_strength: v.normal_strength,
        slope: [v.slope_min, v.slope_max],
        slope_fade: v.slope_fade.max(0.0),
        altitude: [v.altitude_min, v.altitude_max],
        altitude_fade: v.altitude_fade.max(0.0),
        anti_tiling: v.anti_tiling.clamp(0.0, 1.0),
        directed: v.directed,
        height_contrast: v.height_contrast.clamp(0.0, 1.0),
        cover: v.cover.clamp(0.0, 1.0),
        macro_tint: v.macro_tint.clamp(0.0, 1.0),
        macro_color: Vec3::new(v.macro_color.r, v.macro_color.g, v.macro_color.b),
        macro_relief: v.macro_relief.clamp(0.0, 1.0),
        displacement: v.displacement.clamp(0.0, 4.0),
        cell_variation: v.cell_variation.clamp(0.0, 1.0),
        bedding: v.bedding.map(|b| b.clamp(0.0, 1000.0)),
        surface_only: v.surface_only,
        detail: v.detail.clamp(0.0, 64.0),
        detail_strength: v.detail_strength.clamp(0.0, 4.0),
        surface_tag: v.surface_tag,
    })
}

/// The `columns` × `rows` samples inside a halo of `halo` more on every
/// side.
fn interior<T: Copy>(v: &[T], columns: u32, rows: u32, halo: u32) -> Vec<T> {
    let (w, h) = (columns as usize, halo as usize);
    v.chunks_exact(w + 2 * h)
        .skip(h)
        .take(rows as usize)
        .flat_map(|row| &row[h..][..w])
        .copied()
        .collect()
}

type Holes = Option<Arc<[u8]>>;

/// A hole map of `columns` × `rows` samples' cells and `halo` more on every
/// side: the terrain's own, and with a halo the whole.
fn split_holes(
    bytes: Vec<u8>,
    columns: u32,
    rows: u32,
    halo: u32,
) -> Result<(Holes, Holes), String> {
    let (across, down) = (columns - 1 + 2 * halo, rows - 1 + 2 * halo);
    let cells = across as usize * down as usize;
    if bytes.len() != cells {
        return Err(format!(
            "has {} bytes; {across} x {down} cells{} take {cells}",
            bytes.len(),
            if halo > 0 {
                " (the terrain's and its halo's on every side)"
            } else {
                ""
            }
        ));
    }
    if halo == 0 {
        return Ok((Some(bytes.into()), None));
    }
    Ok((
        Some(interior(&bytes, columns - 1, rows - 1, halo).into()),
        Some(bytes.into()),
    ))
}

/// The most samples or metres a terrain may begin from its world's first:
/// what the cover's 32-bit places (1/256 m, 1/256 of a sample) hold with
/// room for a halo's reach.
const FURTHEST: f64 = 4_000_000.0;

/// `og.terrain.create`: creates a live procedural terrain from TypedArrays.
pub fn og_terrain_create(
    world: u32,
    desc: Option<&[u8]>,
) -> Result<crate::host::wire::TerrainInfo, String> {
    let eng = engine(world)?;
    let d: TerrainCreateDesc = crate::host::wire::decode(desc, "desc")?;
    if d.columns < 2 || d.rows < 2 || d.columns > 4097 || d.rows > 4097 {
        return Err(format!(
            "desc.columns x desc.rows is {} x {}: each must be 2 to 4097",
            d.columns, d.rows
        ));
    }
    if !(d.size.x.is_finite() && d.size.x > 0.0 && d.size.y.is_finite() && d.size.y > 0.0) {
        return Err("desc.size components must be finite and > 0".into());
    }
    if d.halo > 4096 {
        return Err(format!("desc.halo is {}: at most 4096", d.halo));
    }
    let start = {
        let along = |v: f64, size: f32, n: u32, name: &str| {
            let metres = v.abs() * f64::from(size) / f64::from(n - 1);
            if v.fract() != 0.0 || v.is_nan() || v.abs().max(metres) > FURTHEST {
                return Err(format!(
                    "desc.{name} is {v}: a whole number of samples, at most {FURTHEST} samples and metres from 0"
                ));
            }
            Ok(v as i32)
        };
        [
            along(d.start_x, d.size.x, d.columns, "startX")?,
            along(d.start_z, d.size.y, d.rows, "startZ")?,
        ]
    };
    // The samples as given, the halo's included.
    let (across, down) = (d.columns + 2 * d.halo, d.rows + 2 * d.halo);
    let expected_heights = (across as usize) * (down as usize);
    if d.heights.len() != expected_heights {
        return Err(format!(
            "desc.heights has {} values; {across} x {down} requires {expected_heights}{}",
            d.heights.len(),
            if d.halo > 0 {
                " (columns and rows with desc.halo on every side)"
            } else {
                ""
            }
        ));
    }
    if d.heights.iter().any(|h| !h.is_finite()) {
        return Err("desc.heights contains a non-finite value".into());
    }
    let sea_level = match &d.water {
        Some(w) => w.sea,
        None => d.sea_level.is_finite().then_some(d.sea_level),
    };
    if sea_level.is_some_and(|level| !level.is_finite()) {
        return Err("desc.water.sea must be finite".into());
    }
    let water = d
        .water
        .map(|w| crate::bind::terrain_water::from_basin(w, d.size))
        .transpose()?;
    let mut cliffs = Vec::with_capacity(d.cliffs.len());
    for (i, c) in d.cliffs.into_iter().enumerate() {
        let m = c.mesh;
        let (vertices, tail) = m.positions.as_chunks::<3>();
        if !tail.is_empty()
            || vertices.is_empty()
            || m.normals.len() != m.positions.len()
            || m.uvs.len() != vertices.len() * 2
            || m.indices.is_empty()
            || !m.indices.len().is_multiple_of(3)
            || m.indices.iter().any(|&j| j as usize >= vertices.len())
            || m.positions
                .iter()
                .chain(&m.normals)
                .chain(&m.uvs)
                .any(|v| !v.is_finite())
            || c.layer
                .is_some_and(|l| l as usize >= og_render::MAX_TERRAIN_LAYERS)
            || !c.bed.is_finite()
            || c.bed < 0.0
            || c.rise.is_some_and(|v| !(v.is_finite() && v > 0.0))
            || (c.tint.as_ref()).is_some_and(|t| t.len() != vertices.len() * 3)
            || c.aging.as_ref().is_some_and(|a| {
                let looks = [&a.fade, &a.stain, &a.moss].map(|c| [c.r, c.g, c.b]);
                a.amounts.len() != vertices.len() * 4
                    || !(a.patch.is_finite() && a.patch > 0.0)
                    || !(0.0..=1.0).contains(&a.patchiness)
                    || looks
                        .iter()
                        .flatten()
                        .any(|v| !(v.is_finite() && *v >= 0.0))
            })
        {
            return Err(format!(
                "invalid desc.cliffs[{i}] mesh, layer, bedding, rise, tint or aging"
            ));
        }
        cliffs.push(og_bundle::runtime::TerrainCliff {
            positions: vertices
                .iter()
                .map(|&p| og_bundle::runtime::terrain_local(d.size.to_array(), p))
                .collect(),
            normals: m.normals.as_chunks::<3>().0.to_vec(),
            uvs: m.uvs.as_chunks::<2>().0.to_vec(),
            indices: m.indices,
            layer: c.layer,
            bed: c.bed,
            rise: c.rise.unwrap_or(0.0),
            tint: (c.tint.as_ref()).map_or_else(Vec::new, |t| t.as_chunks::<3>().0.to_vec()),
            aging: c.aging.map(|a| {
                let color = |c: og_api::wire::Color| [c.r, c.g, c.b];
                og_bundle::runtime::TerrainCliffAging {
                    amounts: a.amounts.as_chunks::<4>().0.to_vec(),
                    patch: a.patch,
                    patchiness: a.patchiness,
                    fade: color(a.fade),
                    stain: color(a.stain),
                    moss: color(a.moss),
                }
            }),
        });
    }
    if d.layers.len() > og_render::MAX_TERRAIN_LAYERS {
        return Err(format!(
            "desc.layers has {} entries; maximum is {}",
            d.layers.len(),
            og_render::MAX_TERRAIN_LAYERS
        ));
    }
    let (mut control, ctrl_side, mut pages) = match d.control {
        None => (None, 0u32, 1u32),
        Some(bytes) if bytes.is_empty() => (None, 0u32, 1u32),
        Some(bytes) => {
            let mut cw = d.control_width;
            let mut ch = d.control_height;
            if (cw, ch) == (0, 0) {
                // A texel per sample, the halo's too: the map is the field's.
                (cw, ch) = (across, down);
                let texels = across as usize * down as usize;
                if d.halo > 0 && !bytes.len().is_multiple_of(texels * 4) {
                    return Err(format!(
                        "desc.control has {} bytes; expected a multiple of {} ({across} x {down} x 4, the halo's texels included)",
                        bytes.len(),
                        texels * 4
                    ));
                }
            }
            if cw == 0 {
                cw = d.columns;
            }
            if ch == 0 {
                ch = d.rows;
            }
            let page_bytes = (cw as usize)
                .checked_mul(ch as usize)
                .and_then(|n| n.checked_mul(4))
                .ok_or("desc.control dimensions overflow")?;
            if page_bytes == 0 || !bytes.len().is_multiple_of(page_bytes) {
                return Err(format!(
                    "desc.control has {} bytes; expected a multiple of {} ({} x {} x 4)",
                    bytes.len(),
                    page_bytes,
                    cw,
                    ch
                ));
            }
            let pages = (bytes.len() / page_bytes) as u32;
            if !(1..=4).contains(&pages) {
                return Err(format!("desc.control has {pages} pages; expected 1 to 4"));
            }
            (
                Some(TerrainControl {
                    width: cw,
                    height: ch,
                    rgba: Arc::from(bytes),
                    tracks: false,
                }),
                cw.max(ch),
                pages,
            )
        }
    };
    if let Some(tracks) = d.tracks.filter(|t| !t.is_empty()) {
        let needs = across as usize * down as usize * 4;
        let laid = (control.as_mut()).filter(|c| (c.width, c.height) == (across, down));
        let Some(c) = laid else {
            return Err(
                "desc.tracks needs desc.control with a texel per sample, the halo's too".into(),
            );
        };
        if tracks.len() != needs {
            return Err(format!(
                "desc.tracks has {} bytes; expected {needs} ({across} x {down} x 4)",
                tracks.len()
            ));
        }
        // After every page its layers read: one past the map's is not theirs.
        let mut rgba = c.rgba.to_vec();
        rgba.resize(needs * d.layers.len().div_ceil(4).max(pages as usize), 0);
        rgba.extend(tracks);
        (c.rgba, c.tracks) = (rgba.into(), true);
        pages = c.stored();
    }
    let (holes, around) = match d.holes {
        None => (None, None),
        Some(bytes) if bytes.is_empty() => (None, None),
        Some(bytes) => {
            split_holes(bytes, d.columns, d.rows, d.halo).map_err(|e| format!("desc.holes {e}"))?
        }
    };
    let layers: Vec<TerrainLayer> = if d.layers.is_empty() {
        TerrainLayer::defaults()
    } else {
        let rs = eng.render.borrow();
        d.layers
            .iter()
            .map(|l| layer_from_desc(&rs, l))
            .collect::<Result<_, _>>()?
    };
    let data = TerrainData {
        size: d.size,
        columns: d.columns,
        rows: d.rows,
        halo: (d.halo > 0).then(|| TerrainHalo {
            samples: d.halo,
            heights: Arc::from(d.heights.as_slice()),
            holes: around,
        }),
        start,
        heights: match d.halo {
            0 => Arc::from(d.heights),
            h => interior(&d.heights, d.columns, d.rows, h).into(),
        },
        control,
        holes,
    };
    let initial_range = data.range();
    replay_if_restored(&eng)?;
    let name = Assets::made_name("og.terrain.create", &[desc.unwrap_or_default()]);
    let number = match numbers::place(&eng, numbers::Kind::Terrain, &name)? {
        Place::Held(i) => return Ok(info(i, &eng.render.borrow().terrain.loaded[i])),
        Place::New(number) => number,
    };
    let index = number.unwrap_or_else(|| eng.render.borrow().terrain.loaded.next());
    let id = format!("og.terrain.create#{index}");
    let ground = match d.ground {
        name if name.is_empty() => GroundId::Terrain(id.clone()),
        name => GroundId::Named(name),
    };
    let known = {
        let log = log_of(&eng);
        let log = log.lock().expect("the edit log");
        let edited = log.grounds.get(&ground).map(|e| (e.cell, e.layers));
        edited.or_else(|| {
            let rs = eng.render.borrow();
            let mut loaded = rs.terrain.loaded.iter();
            loaded
                .find(|(i, t)| t.ground == ground && !numbers::left(&eng, *i))
                .map(|(_, t)| (t.layout.cell(), t.layers.len()))
        })
    };
    if let Some((cell, count)) = known {
        let own = data.cell();
        if cell != own {
            return Err(format!(
                "desc.ground: its samples lie {} x {} m apart and this terrain's {} x {} m; terrains of one ground share a grid, so size / (samples - 1) must be the same",
                cell.x, cell.y, own.x, own.y
            ));
        }
        if count != layers.len() {
            return Err(format!(
                "desc.ground: its terrains have {count} layer(s) and this one {}; a brush paints its layer on every terrain it reaches, so give them the same layers",
                layers.len()
            ));
        }
    }
    let layout = TerrainLayout {
        size: d.size,
        columns: d.columns,
        rows: d.rows,
        tile: 64,
        control: ctrl_side,
        levels: 1,
        holes: data.has_holes(),
        pages,
        tracks: data.control.as_ref().is_some_and(|c| c.tracks),
        halo: d.halo,
        halo_control: false,
        start,
    };
    let render = eng.render.borrow_mut().scene.add_terrain(data.clone());
    let mut t = LoadedTerrain {
        ground,
        render,
        cooked: None,
        water,
        laid: laid_of(&layout, &cliffs),
        cliffs: Arc::new(cliffs),
        solid: Default::default(),
        cliff_meshes: Default::default(),
        lake_meshes: Default::default(),
        initial: Some(data.clone()),
        layout,
        initial_range,
        sea_level,
        field: Some(data),
        edited: false,
        tiles: Default::default(),
        cooked_control: Default::default(),
        dirty_tiles: BTreeSet::new(),
        layers,
        height_blend: if d.height_blend.is_finite() {
            d.height_blend.clamp(0.0, 1.0)
        } else {
            og_render::DEFAULT_HEIGHT_BLEND
        },
        tracks: {
            let t = d.track_look.unwrap_or_default();
            og_render::TrackLook {
                bright: t.bright,
                smooth: t.smooth,
                depth: t.depth,
                loose: t.loose,
                ragged: t.ragged,
                wet: t.wet,
            }
        },
        lod: TerrainLod::default(),
        cast_shadows: d.cast_shadows,
        collision: d.collision,
        generation: next_generation(),
        semantics: None,
        roads: Arc::from([]),
        bundle: None,
        owned: Vec::new(),
    };
    // The edits made to its ground while it was not loaded.
    for edit in log_of(&eng).lock().expect("the edit log").over(&t) {
        apply_edit(&mut t, edit)?;
    }
    let field = t.field.as_ref().expect("a created terrain's");
    if t.collision {
        register(
            &eng,
            GEOMETRY_BASE + index as u64,
            heightfield(field, stamps_of(&t.cliffs)),
        )?;
    }
    let mut rs = eng.render.borrow_mut();
    if t.edited {
        rs.scene.set_terrain(render, field.clone());
    }
    let value = info(index, &t);
    rs.terrain.loaded.put(number, t);
    rs.terrain.by_id.insert(id, index);
    drop(rs);
    ground::set(&eng, index)?;
    let mut assets = eng.assets.borrow_mut();
    assets.made_as("TerrainData", value.data, name.clone());
    assets.made_as("Geometry", value.geometry, name);
    Ok(value)
}

/// Project a world point at the terrain's centre height into local x,z.
fn local(size: Vec2, inverse: Mat4, point: Vec3) -> (Vec2, bool) {
    let l = inverse.transform_point3(point);
    let p = Vec2::new(l.x, l.z);
    let half = size * 0.5;
    (p, p.x.abs() <= half.x && p.y.abs() <= half.y)
}

/// Drop shadows over terrain (`SpriteDesc.dropShadowHeight`): a shadow
/// whose sprite stands where a drawn og.Terrain is higher than its level
/// ground lies on the terrain instead, on the plane fitted to the heights
/// under it (`ShadowGround::fit`), sampled as og.terrain.sample samples
/// them. Where terrains overlap the highest counts. Runs after the frame's
/// sprites and terrains are extracted.
// A guarded entry into the 3D world's engine module (wasm-modules.json).
#[inline(never)]
pub(crate) fn ground_drop_shadows(rs: &mut RenderState) {
    if rs.scene.sprite.sprite_shadows.is_empty() || rs.scene.world.terrains.is_empty() {
        return;
    }
    let loaded = &rs.terrain.loaded;
    let scene = &mut rs.scene;
    let drawn: Vec<(usize, Mat4)> = scene
        .world
        .terrains
        .iter()
        .filter_map(|t| {
            let (i, _) = loaded.iter().find(|(_, l)| l.render == t.terrain)?;
            Some((i, t.transform))
        })
        .collect();
    if drawn.is_empty() {
        return;
    }
    // The highest drawn terrain's height at world x, z; None off them all.
    let height_at = |x: f32, z: f32| -> Option<f32> {
        drawn
            .iter()
            .filter_map(|&(i, m)| {
                let t = &loaded[i];
                let (p, inside) = local(t.size(), m.inverse(), Vec3::new(x, m.w_axis.y, z));
                inside.then(|| {
                    let h = t.with_heights(|s| s(p));
                    m.transform_point3(Vec3::new(p.x, h, p.y)).y
                })
            })
            .reduce(f32::max)
    };
    let sun = scene.lighting.light.direction_to_light;
    for k in 0..scene.sprite.sprite_shadows.len() {
        let shadow = scene.sprite.sprite_shadows[k];
        let Some(sprite) = scene.sprite.sprites.get(shadow.sprite as usize) else {
            continue;
        };
        let Some(h) = height_at(sprite.position.x, sprite.position.z) else {
            continue;
        };
        if h <= shadow.ground.height {
            continue;
        }
        // A billboard's shadow is cast by its sun-facing card.
        let facing = scene
            .sprite
            .sprite_facing
            .get(shadow.sprite as usize)
            .copied()
            .unwrap_or_default();
        let ground = og_render::ShadowGround::fit_facing(
            |x, z| height_at(x, z).unwrap_or(h),
            sprite,
            facing,
            sun,
        );
        scene.sprite.sprite_shadows[k].ground = ground;
    }
}

fn sample_surface<R>(
    world: u32,
    data: u64,
    m: Mat4,
    read: impl FnOnce(&dyn Fn(f32, f32) -> Result<TerrainSample, String>) -> Result<R, String>,
) -> Result<R, String> {
    let eng = engine(world)?;
    replay_if_restored(&eng)?;
    let i = index_of(&eng, data as f64)?;
    let rs = eng.render.borrow();
    let t = &rs.terrain.loaded[i];
    let normal = Mat3::from_mat4(m).inverse().transpose();
    let inverse = m.inverse();
    t.with_sampler(|s| {
        read(&|x, z| {
            let (p, inside) = local(t.size(), inverse, Vec3::new(x, m.w_axis.y, z));
            let (h, n) = s(p);
            let n = (normal * n).normalize_or(Vec3::Y);
            let surface = m.transform_point3(Vec3::new(p.x, h, p.y));
            let slope = og_core::math::acos(n.y.clamp(-1.0, 1.0)).to_degrees();
            let layer = if inside {
                ground::layer_at(&t.layout, t.control()?, &t.layers, p, h, slope)
            } else {
                0
            };
            Ok(TerrainSample {
                height: surface.y,
                normal: n,
                slope,
                inside,
                hole: inside && t.hole(p),
                layer,
            })
        })
    })
}

pub fn og_terrain_sample(world: u32, desc: Option<&[u8]>) -> Result<TerrainSample, String> {
    let d: TerrainSampleDesc = wire::decode(desc, "desc")?;
    sample_surface(
        world,
        d.data,
        placed(d.origin, d.quaternion, d.scale),
        |sample| sample(d.x, d.z),
    )
}

pub fn og_terrain_sample_grid(world: u32, desc: Option<&[u8]>) -> Result<TerrainGrid, String> {
    let d: TerrainGridDesc = wire::decode(desc, "desc")?;
    let count = u64::from(d.columns) * u64::from(d.rows);
    if !(1..=1 << 20).contains(&count) || !d.spacing.is_finite() || d.spacing.min_element() <= 0.0 {
        return Err("sampleGrid needs 1 to 1048576 points and positive finite spacing".into());
    }
    let first = d.first;
    let points = (0..d.rows).flat_map(|r| {
        let z = first.z + r as f32 * d.spacing.y;
        (0..d.columns).map(move |c| [first.x + c as f32 * d.spacing.x, z])
    });
    sample_points(
        world,
        first.data,
        placed(first.origin, first.quaternion, first.scale),
        count as usize,
        points,
    )
}

pub fn og_terrain_sample_points(world: u32, desc: Option<&[u8]>) -> Result<TerrainGrid, String> {
    let d: TerrainPointsDesc = wire::decode(desc, "desc")?;
    let (points, tail) = d.xz.as_chunks::<2>();
    if !tail.is_empty()
        || !(1..=1 << 20).contains(&points.len())
        || !d.xz.iter().all(|v| v.is_finite())
    {
        return Err("samplePoints needs 1 to 1048576 finite x, z pairs".into());
    }
    sample_points(
        world,
        d.data,
        placed(d.origin, d.quaternion, d.scale),
        points.len(),
        points.iter().copied(),
    )
}

fn sample_points(
    world: u32,
    data: u64,
    m: Mat4,
    count: usize,
    points: impl Iterator<Item = [f32; 2]>,
) -> Result<TerrainGrid, String> {
    sample_surface(world, data, m, |sample| {
        let mut grid = TerrainGrid {
            heights: Vec::with_capacity(count),
            slopes: Vec::with_capacity(count),
            layers: Vec::with_capacity(count),
            solid: Vec::with_capacity(count),
        };
        for [x, z] in points {
            let hit = sample(x, z)?;
            grid.heights.push(hit.height);
            grid.slopes.push(hit.slope);
            grid.layers.push(hit.layer as u8);
            grid.solid.push(u8::from(hit.inside && !hit.hole));
        }
        Ok(grid)
    })
}

pub fn og_terrain_bounds(
    world: u32,
    data: f64,
    origin: Option<&[u8]>,
    quaternion: Option<&[u8]>,
    scale: Option<&[u8]>,
) -> Result<TerrainBounds, String> {
    (|| {
        let eng = engine(world)?;
        let i = index_of(&eng, data)?;
        let m = placed(
            wire::decode(origin, "origin")?,
            wire::decode(quaternion, "quaternion")?,
            wire::decode::<Option<Vec3>>(scale, "scale")?.unwrap_or(Vec3::ONE),
        );
        let rs = eng.render.borrow();
        let t = &rs.terrain.loaded[i];
        let (lo, hi) = t.range();
        let half = t.size() * 0.5;
        let (mut min, mut max) = (Vec3::splat(f32::MAX), Vec3::splat(f32::MIN));
        for k in 0..8 {
            let corner = m.transform_point3(Vec3::new(
                if k & 1 == 0 { -half.x } else { half.x },
                if k & 2 == 0 { lo } else { hi },
                if k & 4 == 0 { -half.y } else { half.y },
            ));
            min = min.min(corner);
            max = max.max(corner);
        }
        Ok(TerrainBounds { min, max })
    })()
}
