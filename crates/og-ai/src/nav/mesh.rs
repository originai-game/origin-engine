//! The navmesh: Detour-grade tiled convex polygons (`MAX_VERTS = 6`) built via
//! `rerecast` (Recast watershed regions, simplified contours, convex polygon
//! mesh, and `DetailMesh` height sub-meshes), indexed per tile by a 16-bit
//! quantized `BVTree`, linked across tile seams via clipped `ExtLink` portals,
//! and queried for synchronous or time-sliced A* paths and surface movement.
//!
//! Runtime obstacles (`set_obstacle`, `carve`), areas (`set_area`), and
//! streaming tile loads (`add_tile`, `remove_tile`) operate independently per
//! tile: each tile retains an LZ4-compressed eroded `CompactHeightfield` layer
//! (`layer_lz4`), so rebuilding a dirty tile never rebuilds its neighbours'
//! geometry — only cross-tile `ExtLink` portals along the shared border are
//! relinked, and the tile's `salt` increments so stale [`PolyRef`] handles are
//! safely rejected.

mod build;
mod edit;
mod links;
mod path;
mod query;

pub use crate::nav::shape::Shape;
pub(crate) use build::encode_chf_lz4;
pub use links::{Link, LinkKind, PathLink};
use og_core::IdMap;
use og_core::glam::{Vec2, Vec3};
use og_core::hash::StableHasher;
pub use path::{NODE_BUDGET_PER_TICK, PathScratch, SlicedPathQuery, SlicedStatus};
pub use query::NavRayHit;
use serde::{Deserialize, Serialize};
use std::cmp::Reverse;
use std::collections::{BTreeMap, BTreeSet, BinaryHeap};

/// The most vertices a polygon keeps (Detour `DT_VERTS_PER_POLYGON = 6`).
pub const MAX_VERTS: usize = 6;
/// No intra-tile polygon neighbour on an edge.
pub const NO_NEIGHBOR: u16 = u16::MAX;
/// No cross-tile `ExtLink` in a polygon's link chain.
pub const NO_LINK: u32 = u32::MAX;
/// Invalid / absent polygon reference.
pub const NONE: PolyRef = u64::MAX;

/// A generational polygon reference: `(salt << 40) | (tile << 16) | poly`.
/// Incrementing a tile's salt on rebuild or removal invalidates stale refs.
pub type PolyRef = u64;

#[inline]
pub fn poly_ref_with_salt(salt: u16, tile: usize, poly: usize) -> PolyRef {
    ((salt as u64) << 40) | (((tile as u64) & 0x00ff_ffff) << 16) | ((poly as u64) & 0xffff)
}

#[inline]
pub fn split_ref(r: PolyRef) -> (u16, usize, usize) {
    (
        ((r >> 40) & 0xffff) as u16,
        ((r >> 16) & 0x00ff_ffff) as usize,
        (r & 0xffff) as usize,
    )
}

/// How the walkable surface was measured and which agent it is for.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct NavParams {
    /// Cell width on x and z.
    pub cell_size: f32,
    /// Cell height on y.
    pub cell_height: f32,
    /// The agent's height: less headroom than this is not walkable.
    pub agent_height: f32,
    /// The agent's radius: walls are kept this far away.
    pub agent_radius: f32,
    /// The highest step the agent climbs.
    pub agent_climb: f32,
    /// The steepest walkable slope, degrees.
    pub max_slope: f32,
    /// Cells per tile side.
    pub tile_size: u32,
    /// Wall simplification, in cells.
    pub max_error: f32,
}

impl Default for NavParams {
    fn default() -> Self {
        NavParams {
            cell_size: 0.25,
            cell_height: 0.1,
            agent_height: 1.8,
            agent_radius: 0.4,
            agent_climb: 0.4,
            max_slope: 45.0,
            tile_size: 32,
            max_error: 1.3,
        }
    }
}

impl NavParams {
    pub fn climb_cells(&self) -> u32 {
        (self.agent_climb / self.cell_height).floor().max(0.0) as u32
    }
    pub fn height_cells(&self) -> u32 {
        (self.agent_height / self.cell_height).ceil().max(1.0) as u32
    }
    pub fn radius_cells(&self) -> u32 {
        (self.agent_radius / self.cell_size).ceil().max(0.0) as u32
    }
}

/// Grid layout and agent configuration shared by a [`BakedGrid`] and [`NavMesh`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct NavGridMeta {
    pub params: NavParams,
    pub origin: Vec3,
    pub width: u32,
    pub depth: u32,
    pub tiles_x: u32,
    pub tiles_z: u32,
    pub border_size: u16,
}

impl NavGridMeta {
    pub fn tile_count(&self) -> usize {
        (self.tiles_x * self.tiles_z) as usize
    }
}

/// Per-tile LZ4-compressed eroded Recast compact heightfields produced by
/// `bake::bake` and consumed by [`NavMesh::build`] / [`NavMesh::build_with_areas`].
#[derive(Clone, Debug, PartialEq)]
pub struct BakedGrid {
    pub meta: NavGridMeta,
    pub layers_lz4: Vec<Vec<u8>>,
}

impl BakedGrid {
    /// Decompresses the tile covering `(x, z)` and returns the walkable floor
    /// heights (in world Y) at that cell. Useful for inspection and tests.
    pub fn sample_floors(&self, x: i32, z: i32) -> Vec<f32> {
        if x < 0 || z < 0 || x >= self.meta.width as i32 || z >= self.meta.depth as i32 {
            return Vec::new();
        }
        let ts = self.meta.params.tile_size.max(4) as i32;
        let tx = (x / ts) as u32;
        let tz = (z / ts) as u32;
        let t = (tz * self.meta.tiles_x + tx) as usize;
        let Some(lz4) = self.layers_lz4.get(t) else {
            return Vec::new();
        };
        let Some(chf) = build::decode_chf_lz4(lz4) else {
            return Vec::new();
        };
        let lx = (x - (tx * ts as u32) as i32) + chf.border_size as i32;
        let lz = (z - (tz * ts as u32) as i32) + chf.border_size as i32;
        if lx < 0 || lz < 0 || lx >= chf.width as i32 || lz >= chf.height as i32 {
            return Vec::new();
        }
        let cell = chf.cell_at(lx as u16, lz as u16);
        let mut out = Vec::new();
        for i in cell.index_range() {
            if chf.areas[i].is_walkable() {
                out.push(chf.aabb.min.y + chf.spans[i].y as f32 * chf.cell_height);
            }
        }
        out
    }
}

/// A box that blocks the navmesh while it is set.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Obstacle {
    pub min: Vec3,
    pub max: Vec3,
}

/// Detail height sub-mesh for one convex polygon (Detour `dtPolyDetail`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct DetailMesh {
    /// First extra vertex in `Tile::detail_verts` (beyond polygon vertices).
    pub vert_base: u32,
    /// Number of extra vertices in `Tile::detail_verts`.
    pub vert_count: u16,
    /// First triangle in `Tile::detail_tris`.
    pub tri_base: u32,
    /// Number of triangles in `Tile::detail_tris`.
    pub tri_count: u16,
}

/// 16-bit quantized AABB BVTree node (Detour `dtBVNode`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct BvNode {
    pub bmin: [u16; 3],
    pub bmax: [u16; 3],
    /// `>= 0`: leaf polygon index; `< 0`: negative escape offset to skip subtree.
    pub i: i32,
}

/// Cross-tile portal link with quantized `[bmin, bmax]` (`0..=255`) T-junction
/// clipping along polygon edge `edge` (Detour `dtLink`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ExtLink {
    pub target: PolyRef,
    pub next: u32,
    pub edge: u8,
    pub bmin: u8,
    pub bmax: u8,
}

/// A convex polygon of a tile (fixed-size Detour layout, zero per-poly heap alloc).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Poly {
    /// Indices into `Tile::verts`, counter-clockwise seen from `+Y` (`(b - a).perp_dot(p - a) >= 0` inside).
    pub verts: [u16; MAX_VERTS],
    /// Intra-tile neighbour polygon index per edge, or [`NO_NEIGHBOR`].
    pub neighbors: [u16; MAX_VERTS],
    /// Active vertex count (`3..=MAX_VERTS`).
    pub vert_count: u8,
    /// Walkable area id (`0`: ground, `1..=63`: custom).
    pub area: u8,
    /// Recast watershed region id.
    pub region: u16,
    /// Head of this polygon's cross-tile [`ExtLink`] chain in `Tile::links`, or [`NO_LINK`].
    pub first_link: u32,
}

impl Poly {
    #[inline]
    pub fn vert_slice(&self) -> &[u16] {
        &self.verts[..self.vert_count as usize]
    }
}

/// One Detour-grade navmesh tile.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Tile {
    pub verts: Vec<Vec3>,
    pub polys: Vec<Poly>,
    pub detail_meshes: Vec<DetailMesh>,
    /// Extra detail vertices beyond each polygon's vertices (world space).
    pub detail_verts: Vec<Vec3>,
    /// Detail triangles: indices `< poly.vert_count` index `poly.verts[idx]`,
    /// `>= poly.vert_count` index `detail_verts[dm.vert_base + (idx - poly.vert_count)]`.
    pub detail_tris: Vec<[u8; 3]>,
    pub bv_tree: Vec<BvNode>,
    pub bmin: Vec3,
    pub bmax: Vec3,
    /// Cross-tile portal links (rebuilt on tile load / border update).
    pub links: Vec<ExtLink>,
    /// LZ4-compressed eroded Recast compact heightfield for independent dynamic rebuilds.
    pub layer_lz4: Vec<u8>,
    /// Precomputed XZ surface area of each polygon in `polys`.
    pub poly_areas: Vec<f32>,
    /// Cumulative XZ surface area prefix sum over `polys` (for O(log P) unfiltered `random_point`).
    pub poly_area_prefix: Vec<f32>,
}

impl Tile {
    /// Precomputes `poly_areas` and `poly_area_prefix` from `verts` and `polys`.
    pub(crate) fn compute_poly_areas(verts: &[Vec3], polys: &[Poly]) -> (Vec<f32>, Vec<f32>) {
        let mut areas = Vec::with_capacity(polys.len());
        let mut prefix = Vec::with_capacity(polys.len());
        let mut acc = 0.0f32;
        for poly in polys {
            let n = poly.vert_count as usize;
            let mut area = 0.0f32;
            if n >= 3 {
                let a = Vec2::new(
                    verts[poly.verts[0] as usize].x,
                    verts[poly.verts[0] as usize].z,
                );
                for i in 1..n - 1 {
                    let vb = verts[poly.verts[i] as usize];
                    let vc = verts[poly.verts[i + 1] as usize];
                    let b = Vec2::new(vb.x, vb.z);
                    let c = Vec2::new(vc.x, vc.z);
                    area += 0.5 * (b - a).perp_dot(c - a).abs();
                }
            }
            let kept = if area > 1e-8 { area } else { 0.0 };
            acc += kept;
            areas.push(kept);
            prefix.push(acc);
        }
        (areas, prefix)
    }
}

/// Which areas a path may cross and what each costs per metre (an
/// agent's `og.NavFilter`); the default is every area at 1.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Filter {
    /// Per area id, its cost (past the list: 1). At least [`MIN_COST`].
    pub costs: Vec<f32>,
    /// Bit `a` set: area `a` (0 to 63) is never entered.
    pub excluded: u64,
    /// Whether shut doors are planned through: whoever asks opens them.
    pub doors: bool,
}

/// The least area cost a filter takes.
pub const MIN_COST: f32 = 0.01;

impl Filter {
    /// The cost of a metre in area `a`.
    pub fn cost(&self, a: u8) -> f32 {
        self.costs
            .get(a as usize)
            .map_or(1.0, |&c| if c.is_finite() { c.max(MIN_COST) } else { 1.0 })
    }

    /// Whether area `a` is kept out of.
    pub fn excludes(&self, a: u8) -> bool {
        a < 64 && self.excluded & (1u64 << a) != 0
    }

    /// The cheapest cost of any area (1 when none is cheaper).
    pub(in crate::nav::mesh) fn least(&self) -> f32 {
        (0..self.costs.len()).fold(1.0f32, |m, a| m.min(self.cost(a as u8)))
    }
}

/// A path through the navmesh.
#[derive(Clone, Debug, PartialEq)]
pub struct MeshPath {
    /// The corners, start and end included.
    pub points: Vec<Vec3>,
    /// The links it crosses, in order.
    pub links: Vec<PathLink>,
    /// The polygons crossed.
    pub polys: Vec<PolyRef>,
    /// Polygons taken off the open list.
    pub expanded: u32,
    /// False when the end was not reachable and the path stops at the
    /// reachable polygon nearest it.
    pub complete: bool,
}

/// The navmesh: grid metadata, independent tiles with generational salts,
/// runtime obstacles, areas and off-mesh links.
#[derive(Clone, Debug, PartialEq)]
pub struct NavMesh {
    pub meta: NavGridMeta,
    pub tiles_x: u32,
    pub tiles_z: u32,
    pub tiles: Vec<Tile>,
    /// Generational salt per tile slot (1..=65535); bumped on rebuild / stream replace.
    pub tile_salts: Vec<u16>,
    obstacles: IdMap<u32, Shape>,
    /// The areas it was built with (the cook's), in order.
    base_areas: Vec<(Shape, u8)>,
    /// The areas set at run time, by id, after the base ones.
    areas: IdMap<u32, (Shape, u8)>,
    /// The links it was built with, and its links now, by id.
    base_links: IdMap<u32, Link>,
    links: IdMap<u32, Link>,
    /// Per link, the polygons its start and end stand on (a link with an
    /// end off the mesh is left out), and per polygon the links leaving it.
    link_ends: IdMap<u32, (PolyRef, PolyRef)>,
    link_from: BTreeMap<PolyRef, Vec<(u32, bool)>>,
    /// Bumped by every rebuild or tile stream edit.
    version: u64,
    /// `version` at the last edit that was more than a door opened or shut.
    laid: u64,
    /// Deterministic binary hash of the mesh as constructed (for O(1) naming).
    asset_hash: u64,
}

/// Seam 5 read-only diagnostic snapshot of one navmesh (`dump_nav`).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NavMeshFact {
    pub handle: u64,
    pub tiles: u32,
    pub polys: u32,
    pub off_mesh_links: u32,
    pub dynamic_obstacles: u32,
    pub version: u64,
}

impl NavMesh {
    /// Seam 5 read-only diagnostic summary of this navmesh.
    pub fn fact(&self, handle: u64) -> NavMeshFact {
        let polys: usize = self.tiles.iter().map(|t| t.polys.len()).sum();
        NavMeshFact {
            handle,
            tiles: self.tiles.len() as u32,
            polys: polys as u32,
            off_mesh_links: self.links.len() as u32,
            dynamic_obstacles: self.obstacles.len() as u32,
            version: self.version,
        }
    }

    #[inline]
    pub fn params(&self) -> NavParams {
        self.meta.params
    }

    #[inline]
    pub fn origin(&self) -> Vec3 {
        self.meta.origin
    }

    #[inline]
    pub fn width(&self) -> u32 {
        self.meta.width
    }

    #[inline]
    pub fn depth(&self) -> u32 {
        self.meta.depth
    }

    #[inline]
    pub fn poly_ref(&self, tile: usize, poly: usize) -> PolyRef {
        poly_ref_with_salt(self.tile_salts[tile], tile, poly)
    }

    /// Builds every tile of a [`BakedGrid`].
    pub fn build(baked: BakedGrid) -> NavMesh {
        NavMesh::build_with_areas(baked, Vec::new())
    }

    /// [`Self::build`] with baked areas marked (later entries over earlier ones).
    pub fn build_with_areas(baked: BakedGrid, areas: Vec<(Shape, u8)>) -> NavMesh {
        let n = baked.meta.tile_count();
        let mut mesh = NavMesh::empty(baked.meta, areas);
        for t in 0..n {
            let lz4 = baked.layers_lz4.get(t).cloned().unwrap_or_default();
            mesh.tiles[t] = mesh.build_tile_from_lz4(t, lz4);
        }
        mesh.link_all_tiles();
        mesh.asset_hash = mesh.compute_asset_hash();
        mesh
    }

    /// Builds a flat procedural navmesh (`width × depth` cells at `origin.y`)
    /// with cells where `blocked(x, z)` is true omitted, using the exact same
    /// Recast tile pipeline and LZ4 tile layers as [`Self::build`].
    pub fn build_flat(
        params: NavParams,
        origin: Vec3,
        width: u32,
        depth: u32,
        mut blocked: impl FnMut(u32, u32) -> bool,
    ) -> NavMesh {
        let width = width.max(1);
        let depth = depth.max(1);
        let ts = params.tile_size.max(4);
        let tiles_x = width.div_ceil(ts).max(1);
        let tiles_z = depth.div_ceil(ts).max(1);
        let border_size = (params.radius_cells().min(u16::MAX as u32) as u16).saturating_add(3);
        let meta = NavGridMeta {
            params,
            origin,
            width,
            depth,
            tiles_x,
            tiles_z,
            border_size,
        };
        let mut mask = vec![false; (width as usize) * (depth as usize)];
        for z in 0..depth {
            for x in 0..width {
                if blocked(x, z) {
                    mask[(z * width + x) as usize] = true;
                }
            }
        }
        let mut layers_lz4 = Vec::with_capacity(meta.tile_count());
        for tz in 0..tiles_z {
            for tx in 0..tiles_x {
                let chf = build::build_flat_chf(&meta, tx, tz, &mask);
                layers_lz4.push(encode_chf_lz4(&chf));
            }
        }
        NavMesh::build(BakedGrid { meta, layers_lz4 })
    }

    /// A navmesh from pre-built cooked tiles, connecting cross-tile portals at load.
    pub fn from_tiles(meta: NavGridMeta, tiles: Vec<Tile>) -> Option<NavMesh> {
        NavMesh::from_tiles_with_areas(meta, tiles, Vec::new())
    }

    /// [`Self::from_tiles`] for tiles cooked with `areas`.
    pub fn from_tiles_with_areas(
        meta: NavGridMeta,
        tiles: Vec<Tile>,
        areas: Vec<(Shape, u8)>,
    ) -> Option<NavMesh> {
        let mut mesh = NavMesh::empty(meta, areas);
        if tiles.len() != mesh.tiles.len() {
            return None;
        }
        mesh.tiles = tiles;
        mesh.link_all_tiles();
        mesh.resolve_links();
        mesh.asset_hash = mesh.compute_asset_hash();
        Some(mesh)
    }

    fn empty(meta: NavGridMeta, base_areas: Vec<(Shape, u8)>) -> NavMesh {
        let n = meta.tile_count();
        NavMesh {
            meta,
            tiles_x: meta.tiles_x,
            tiles_z: meta.tiles_z,
            tiles: vec![Tile::default(); n],
            tile_salts: vec![1u16; n],
            obstacles: IdMap::new(),
            base_areas,
            areas: IdMap::new(),
            base_links: IdMap::new(),
            links: IdMap::new(),
            link_ends: IdMap::new(),
            link_from: BTreeMap::new(),
            version: 1,
            laid: 1,
            asset_hash: 0,
        }
    }

    /// Streams a pre-built tile into slot `(tx, tz)`, incrementing its salt,
    /// relinking cross-tile portals with its 4 cardinal neighbours, and bumping
    /// the navmesh version. Returns `false` if `(tx, tz)` is out of bounds.
    pub fn add_tile(&mut self, tx: u32, tz: u32, tile: Tile) -> bool {
        if tx >= self.tiles_x || tz >= self.tiles_z {
            return false;
        }
        let t = (tz * self.tiles_x + tx) as usize;
        self.bump_salt(t);
        self.tiles[t] = tile;
        self.relink_dirty_tiles(&[t]);
        self.resolve_links_for(&[t]);
        self.edited();
        true
    }

    /// Removes tile `(tx, tz)`, incrementing its salt (invalidating any cached
    /// [`PolyRef`] pointing to it), clearing cross-tile links from neighbours,
    /// and returning the removed tile if `(tx, tz)` was in bounds.
    pub fn remove_tile(&mut self, tx: u32, tz: u32) -> Option<Tile> {
        if tx >= self.tiles_x || tz >= self.tiles_z {
            return None;
        }
        let t = (tz * self.tiles_x + tx) as usize;
        self.bump_salt(t);
        let old = std::mem::take(&mut self.tiles[t]);
        self.relink_dirty_tiles(&[t]);
        self.resolve_links_for(&[t]);
        self.edited();
        Some(old)
    }

    /// Builds tile `(tx, tz)` again from a new layer (`bake::bake_single_tile`'s:
    /// the level changed under it), with the obstacles and areas set on the
    /// mesh, as [`Self::add_tile`] streams one in: its salt goes up, its
    /// portals to its 4 cardinal neighbours are linked again and the mesh's
    /// version is bumped. The tile's index; `None` if `(tx, tz)` is out of
    /// bounds.
    pub fn replace_tile(&mut self, tx: u32, tz: u32, layer_lz4: Vec<u8>) -> Option<usize> {
        if tx >= self.tiles_x || tz >= self.tiles_z {
            return None;
        }
        let t = (tz * self.tiles_x + tx) as usize;
        self.bump_salt(t);
        self.tiles[t] = self.build_tile_from_lz4(t, layer_lz4);
        self.relink_dirty_tiles(&[t]);
        self.resolve_links_for(&[t]);
        self.edited();
        Some(t)
    }

    /// The ground under `tiles` changed: their salts and the mesh's version go
    /// up now, and [`Self::renew_tiles`] builds them before the mesh is read.
    pub(in crate::nav) fn outdate_tiles(&mut self, tiles: &[usize]) {
        if tiles.is_empty() {
            return;
        }
        for &t in tiles {
            self.bump_salt(t);
        }
        self.edited();
    }

    /// Builds the tiles that come with a new layer, and links each to its
    /// neighbours again. What [`Self::outdate_tiles`] counted is not counted
    /// twice.
    pub(in crate::nav) fn renew_tiles(&mut self, layers: Vec<(usize, Option<Vec<u8>>)>) {
        let tiles: Vec<usize> = layers.iter().map(|&(t, _)| t).collect();
        for (t, layer) in layers {
            if let Some(layer) = layer {
                self.tiles[t] = self.build_tile_from_lz4(t, layer);
            }
        }
        self.relink_dirty_tiles(&tiles);
        self.resolve_links_for(&tiles);
    }

    /// Restores tile salts after a snapshot restore so saved [`PolyRef`] handles
    /// validate identically.
    pub fn restore_salts(&mut self, salts: &[u16]) {
        if salts.len() == self.tile_salts.len() {
            self.tile_salts.copy_from_slice(salts);
            self.link_all_tiles();
            self.resolve_links();
        }
    }

    #[inline]
    pub(in crate::nav::mesh) fn bump_salt(&mut self, t: usize) {
        let next = self.tile_salts[t].wrapping_add(1);
        self.tile_salts[t] = if next == 0 { 1 } else { next };
    }

    /// Deterministic binary hash of this navmesh as constructed.
    pub fn asset_hash(&self) -> u64 {
        self.asset_hash
    }

    pub(in crate::nav::mesh) fn compute_asset_hash(&self) -> u64 {
        let mut h = StableHasher::new();
        let p = &self.meta.params;
        for f in [
            p.cell_size,
            p.cell_height,
            p.agent_height,
            p.agent_radius,
            p.agent_climb,
            p.max_slope,
            p.max_error,
            self.meta.origin.x,
            self.meta.origin.y,
            self.meta.origin.z,
        ] {
            h.write_u32(f.to_bits());
        }
        h.write_u32(p.tile_size);
        h.write_u32(self.meta.width);
        h.write_u32(self.meta.depth);
        h.write_u32(self.tiles_x);
        h.write_u32(self.tiles_z);
        h.write_u32(u32::from(self.meta.border_size));
        h.write_u32(self.tiles.len() as u32);
        for tile in &self.tiles {
            h.write_u32(tile.verts.len() as u32);
            for v in &tile.verts {
                h.write_u32(v.x.to_bits());
                h.write_u32(v.y.to_bits());
                h.write_u32(v.z.to_bits());
            }
            h.write_u32(tile.polys.len() as u32);
            for poly in &tile.polys {
                h.write(&[poly.vert_count, poly.area]);
                h.write_u32(u32::from(poly.region));
                for &vi in poly.vert_slice() {
                    h.write_u32(u32::from(vi));
                }
            }
        }
        h.write_u32(self.base_areas.len() as u32);
        let mut scratch = Vec::new();
        for (shape, area) in &self.base_areas {
            scratch.clear();
            shape.write(&mut scratch);
            h.write(&scratch);
            h.write(&[*area]);
        }
        h.write_u32(self.base_links.len() as u32);
        for (&id, link) in &self.base_links {
            h.write_u32(id);
            scratch.clear();
            link.write(&mut scratch);
            h.write(&scratch);
        }
        h.finish()
    }

    pub fn version(&self) -> u64 {
        self.version
    }

    /// Sets the edit count a restore found saved, so the paths planned on
    /// it before the save stay current, and its [`Self::laid`].
    pub fn restore_version(&mut self, version: u64, laid: Option<u64>) {
        (self.version, self.laid) = (version, laid.unwrap_or(version));
    }

    /// The edit count before the doors opened or shut since the last other
    /// edit; `None` while none has.
    pub(in crate::nav) fn laid(&self) -> Option<u64> {
        (self.laid != self.version).then_some(self.laid)
    }

    /// Counts an edit that can change any path.
    fn edited(&mut self) {
        self.version += 1;
        self.laid = self.version;
    }

    /// Whether a path planned at `version` is still the one to take: for one
    /// who opens doors (`doors`), also after doors opened and shut.
    pub fn current(&self, version: u64, doors: bool) -> bool {
        version == self.version || doors && (self.laid..self.version).contains(&version)
    }

    pub fn poly_count(&self) -> usize {
        self.tiles.iter().map(|t| t.polys.len()).sum()
    }

    /// Yields every polygon edge `(a, b)` in world space for debug rendering.
    pub fn debug_edges(&self) -> Vec<(Vec3, Vec3)> {
        let mut out = Vec::new();
        for tile in &self.tiles {
            for poly in &tile.polys {
                let n = poly.vert_count as usize;
                for i in 0..n {
                    let a = tile.verts[poly.verts[i] as usize];
                    let b = tile.verts[poly.verts[(i + 1) % n] as usize];
                    out.push((a, b));
                }
            }
        }
        out
    }

    /// The box around every polygon's vertices (lowest and highest corners);
    /// a mesh without polygons answers its grid's floor rectangle at the
    /// origin's height.
    pub fn bounds(&self) -> (Vec3, Vec3) {
        let mut lo = Vec3::splat(f32::MAX);
        let mut hi = Vec3::splat(f32::MIN);
        for tile in &self.tiles {
            if !tile.polys.is_empty() {
                lo = lo.min(tile.bmin);
                hi = hi.max(tile.bmax);
            }
        }
        if lo.x > hi.x {
            let size = Vec3::new(
                self.meta.width as f32 * self.meta.params.cell_size,
                0.0,
                self.meta.depth as f32 * self.meta.params.cell_size,
            );
            return (self.meta.origin, self.meta.origin + size);
        }
        (lo, hi)
    }

    /// The obstacles set now, by id.
    pub fn obstacles(&self) -> impl Iterator<Item = (u32, &Shape)> {
        self.obstacles.iter().map(|(k, v)| (*k, v))
    }

    /// The areas set at run time, by id (not the baked ones).
    pub fn areas(&self) -> impl Iterator<Item = (u32, &(Shape, u8))> {
        self.areas.iter().map(|(k, v)| (*k, v))
    }

    /// The areas the mesh was built with.
    pub fn base_areas(&self) -> &[(Shape, u8)] {
        &self.base_areas
    }

    pub(in crate::nav::mesh) fn tile_rect(&self, t: usize) -> (i32, i32, i32, i32) {
        let ts = self.meta.params.tile_size.max(4) as i32;
        let (tx, tz) = (
            (t as u32 % self.tiles_x) as i32,
            (t as u32 / self.tiles_x) as i32,
        );
        let x0 = tx * ts;
        let z0 = tz * ts;
        (
            x0,
            z0,
            (x0 + ts).min(self.meta.width as i32),
            (z0 + ts).min(self.meta.depth as i32),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn polygon_winding_and_neighbor_symmetry() {
        let params = NavParams {
            tile_size: 16,
            cell_size: 0.5,
            agent_radius: 0.25,
            ..NavParams::default()
        };
        let mesh = NavMesh::build_flat(params, Vec3::ZERO, 32, 32, |x, z| {
            (10..14).contains(&x) && (8..20).contains(&z)
        });
        assert!(mesh.poly_count() > 0);
        for (ti, tile) in mesh.tiles.iter().enumerate() {
            for (pi, poly) in tile.polys.iter().enumerate() {
                let n = poly.vert_count as usize;
                assert!((3..=MAX_VERTS).contains(&n));
                let mut cx = 0.0f32;
                let mut cz = 0.0f32;
                for &vi in poly.vert_slice() {
                    let v = tile.verts[vi as usize];
                    cx += v.x;
                    cz += v.z;
                }
                let center = Vec2::new(cx / n as f32, cz / n as f32);
                assert!(
                    NavMesh::inside(tile, poly, center),
                    "tile {ti} poly {pi} centroid must satisfy Origin CCW winding"
                );
                // Verify every intra-tile neighbor edge is symmetric.
                for (e, &nb) in poly.neighbors[..n].iter().enumerate() {
                    if nb != NO_NEIGHBOR {
                        let nb_poly = &tile.polys[nb as usize];
                        let back = (0..nb_poly.vert_count as usize)
                            .any(|ne| nb_poly.neighbors[ne] == pi as u16);
                        assert!(
                            back,
                            "tile {ti} poly {pi} edge {e} -> {nb} missing reverse neighbor"
                        );
                    }
                }
                // Verify every ExtLink has a reciprocal ExtLink back.
                let self_ref = mesh.poly_ref(ti, pi);
                let mut cur = poly.first_link;
                while cur != NO_LINK {
                    let l = tile.links[cur as usize];
                    let (nt, np) = mesh.poly(l.target).expect("live ExtLink target");
                    let mut back = false;
                    let mut ncur = np.first_link;
                    while ncur != NO_LINK {
                        let nl = nt.links[ncur as usize];
                        if nl.target == self_ref {
                            back = true;
                            break;
                        }
                        ncur = nl.next;
                    }
                    assert!(
                        back,
                        "ExtLink {self_ref:#x} -> {:#x} not symmetric",
                        l.target
                    );
                    cur = l.next;
                }
            }
        }
    }

    #[test]
    fn single_tile_obstacle_rebuild_leaves_neighbors_untouched_and_apply_edits_matches() {
        let params = NavParams {
            tile_size: 16,
            cell_size: 0.5,
            agent_radius: 0.25,
            ..NavParams::default()
        };
        let mut local = NavMesh::build_flat(params, Vec3::ZERO, 48, 48, |_, _| false);
        // Obstacle strictly in the interior of tile (1, 1) (world [8..16, 8..16]).
        let interior_obs = Shape::Box {
            min: Vec3::new(11.0, 0.0, 11.0),
            max: Vec3::new(13.0, 2.0, 13.0),
        };
        let neighbor_before = local.tiles[1].verts.clone();
        let rebuilt = local.carve(1, Some(interior_obs.clone()));
        assert_eq!(rebuilt, vec![4], "only tile (1, 1) index 4 should rebuild");
        assert_eq!(
            local.tiles[1].verts, neighbor_before,
            "neighbor tile geometry must remain untouched"
        );

        // Path across tile seams around the carved obstacle must succeed cleanly.
        let p = local
            .find_path(
                Vec3::new(2.0, 0.0, 12.0),
                Vec3::new(22.0, 0.0, 12.0),
                Vec3::splat(1.0),
            )
            .expect("cross-tile path around obstacle");
        assert!(p.complete);

        // Compare incremental edits vs full relink and batched apply_edits.
        let obs2 = Shape::Box {
            min: Vec3::new(7.5, 0.0, 7.5),
            max: Vec3::new(9.0, 2.0, 9.0),
        };
        let area1 = (
            Shape::Box {
                min: Vec3::new(1.0, 0.0, 6.0),
                max: Vec3::new(4.5, 2.0, 9.0),
            },
            2u8,
        );
        local.carve(2, Some(obs2.clone()));
        local.set_area(10, Some(area1.clone()));

        let mut full = local.clone();
        full.link_all_tiles();
        assert_eq!(local.tiles, full.tiles);

        let mut batched = NavMesh::build_flat(params, Vec3::ZERO, 48, 48, |_, _| false);
        let mut obs_map = BTreeMap::new();
        obs_map.insert(1, interior_obs);
        obs_map.insert(2, obs2);
        let mut area_map = BTreeMap::new();
        area_map.insert(10, area1);
        batched.apply_edits(obs_map, area_map);
        // Align salts for structural comparison (apply_edits bumps dirty tiles once).
        batched.restore_salts(&full.tile_salts);
        assert_eq!(batched.tiles, full.tiles);
    }

    #[test]
    fn streaming_add_remove_tile_and_salt_rejection() {
        let params = NavParams {
            tile_size: 12,
            cell_size: 0.5,
            agent_radius: 0.25,
            ..NavParams::default()
        };
        let mut mesh = NavMesh::build_flat(params, Vec3::ZERO, 24, 12, |_, _| false);
        let (r0, _) = mesh
            .nearest(Vec3::new(9.0, 0.0, 3.0), Vec3::splat(1.0))
            .expect("point on tile (1, 0)");
        assert!(mesh.poly(r0).is_some());

        let removed = mesh.remove_tile(1, 0).expect("tile (1, 0) removed");
        // Stale PolyRef must be rejected via salt mismatch.
        assert!(mesh.poly(r0).is_none());
        assert!(
            mesh.nearest(Vec3::new(9.0, 0.0, 3.0), Vec3::splat(1.0))
                .is_none()
        );

        // Stream tile back in: old PolyRef is still rejected (salt incremented twice),
        // while a fresh query reconnects seamlessly across the tile seam.
        assert!(mesh.add_tile(1, 0, removed));
        assert!(mesh.poly(r0).is_none());
        let p = mesh
            .find_path(
                Vec3::new(2.0, 0.0, 3.0),
                Vec3::new(10.0, 0.0, 3.0),
                Vec3::splat(1.0),
            )
            .expect("path across re-streamed tile");
        assert!(p.complete);
    }

    #[test]
    fn sliced_astar_matches_unsliced_bit_for_bit() {
        let params = NavParams {
            tile_size: 8,
            cell_size: 0.5,
            agent_radius: 0.25,
            ..NavParams::default()
        };
        let mesh = NavMesh::build_flat(params, Vec3::ZERO, 32, 32, |x, z| {
            (x == 12 && z < 26) || (x == 22 && z > 6)
        });
        let start = Vec3::new(1.5, 0.0, 1.5);
        let end = Vec3::new(14.5, 0.0, 14.5);
        let ext = Vec3::splat(1.0);
        let direct = mesh.find_path(start, end, ext).expect("direct path exists");
        let mut q = mesh
            .init_sliced_find_path(start, end, ext, Filter::default())
            .expect("init sliced");
        let mut ticks = 0;
        while mesh.update_sliced_find_path(&mut q, 3) == SlicedStatus::InProgress {
            ticks += 1;
            assert!(ticks < 200);
        }
        assert!(ticks > 0, "expected multiple slices with max_iters=3");
        let sliced = mesh.finalize_sliced_find_path(&q).expect("finalize sliced");
        assert_eq!(direct, sliced);
    }

    #[test]
    fn navmesh_raycast_and_random_point() {
        let params = NavParams {
            tile_size: 8,
            cell_size: 0.5,
            agent_radius: 0.25,
            ..NavParams::default()
        };
        let mut mesh = NavMesh::build_flat(params, Vec3::ZERO, 16, 16, |_, _| false);
        let filter = Filter::default();

        // Clear ray across flat floor.
        let clear = mesh
            .raycast(Vec3::new(1.0, 0.0, 1.0), Vec3::new(6.0, 0.0, 6.0), &filter)
            .expect("clear ray");
        assert!(!clear.hit_wall);
        assert!((clear.t - 1.0).abs() < 1e-4);

        // Carve a wall in the middle; ray should hit the wall before t=1.
        mesh.carve(
            1,
            Some(Shape::Box {
                min: Vec3::new(3.0, 0.0, 0.5),
                max: Vec3::new(4.0, 2.0, 7.5),
            }),
        );
        let blocked = mesh
            .raycast(Vec3::new(1.0, 0.0, 4.0), Vec3::new(6.5, 0.0, 4.0), &filter)
            .expect("blocked ray");
        assert!(blocked.hit_wall);
        assert!(blocked.t > 0.0 && blocked.t < 0.7);

        // Uniform random_point always lands on a valid walkable polygon.
        let mut rng = 0x1234_5678_9abc_def0u64;
        for _ in 0..32 {
            let pt = mesh.random_point(&mut rng, &filter).expect("random point");
            let near = mesh.nearest(pt, Vec3::splat(0.1)).expect("on mesh");
            assert!(near.1.distance(pt) < 0.05);
        }
    }

    /// A floor of two triangles over `x0..x1`, `z0..z1` at height `y`.
    #[cfg(feature = "bake")]
    fn floor(x0: f32, z0: f32, x1: f32, z1: f32, y: f32) -> Vec<[Vec3; 3]> {
        let (a, b) = (Vec3::new(x0, y, z0), Vec3::new(x1, y, z0));
        let (c, d) = (Vec3::new(x0, y, z1), Vec3::new(x1, y, z1));
        vec![[a, c, d], [a, d, b]]
    }

    #[cfg(feature = "bake")]
    #[test]
    fn a_tile_baked_again_is_the_tile_a_whole_bake_makes_and_only_it_changes() {
        use crate::nav::bake::{bake, bake_single_tile, box_triangles};

        let params = NavParams {
            cell_size: 0.25,
            agent_radius: 0.25,
            tile_size: 16,
            ..NavParams::default()
        };
        // 12 m × 4 m: three tiles of 4 m along x.
        let level = floor(0.0, 0.0, 12.0, 4.0, 0.0);
        let bounds = Some((Vec3::ZERO, Vec3::new(12.0, 2.0, 4.0)));
        let open = bake(&level, &params, bounds).unwrap();
        assert_eq!((open.meta.tiles_x, open.meta.tiles_z), (3, 1));
        // The same level with a wall across the middle tile.
        let mut walled = level.clone();
        walled.extend(box_triangles(
            Vec3::new(6.0, 1.0, 2.0),
            Vec3::new(0.25, 1.0, 2.0),
        ));
        let whole = NavMesh::build(bake(&walled, &params, bounds).unwrap());

        // One tile from the level as it is now is the whole bake's tile.
        let layer = bake_single_tile(&walled, &open.meta, 1, 0).unwrap();
        let mut mesh = NavMesh::build(open.clone());
        let (before, version) = (mesh.tiles[0].verts.clone(), mesh.version());
        let (start, end) = (Vec3::new(1.0, 0.0, 2.0), Vec3::new(11.0, 0.0, 2.0));
        assert!(
            mesh.find_path(start, end, Vec3::splat(1.0))
                .unwrap()
                .complete
        );
        let (stale, _) = mesh
            .nearest(Vec3::new(5.0, 0.0, 2.0), Vec3::splat(1.0))
            .unwrap();
        assert_eq!(mesh.replace_tile(1, 0, layer), Some(1));
        assert_eq!(mesh.tiles[1].verts, whole.tiles[1].verts);
        assert_eq!(mesh.tiles[1].polys.len(), whole.tiles[1].polys.len());
        assert_eq!(mesh.tiles[0].verts, before);
        assert!(mesh.version() > version);
        // A polygon of the old tile names nothing, and the wall stops the path.
        assert!(mesh.poly(stale).is_none());
        assert!(
            !mesh
                .find_path(start, end, Vec3::splat(1.0))
                .is_some_and(|p| p.complete)
        );

        // The wall gone again: the tile as it was, joined to its neighbours.
        let layer = bake_single_tile(&level, &open.meta, 1, 0).unwrap();
        mesh.replace_tile(1, 0, layer);
        assert_eq!(
            mesh.tiles[1].verts,
            NavMesh::build(open.clone()).tiles[1].verts
        );
        assert!(
            mesh.find_path(start, end, Vec3::splat(1.0))
                .unwrap()
                .complete
        );

        // No triangle under a tile leaves it empty; a tile off the grid is refused.
        let far = floor(0.0, 0.0, 3.0, 4.0, 0.0);
        assert!(bake_single_tile(&far, &open.meta, 2, 0).unwrap().is_empty());
        assert!(bake_single_tile(&level, &open.meta, 3, 0).is_err());
        assert_eq!(mesh.replace_tile(0, 1, Vec::new()), None);
    }

    #[cfg(feature = "bake")]
    #[test]
    fn detail_mesh_tracks_sloped_and_bumpy_terrain_height() {
        use crate::nav::bake::bake;

        // Build a 12x12 m sloped/undulating terrain grid (gentle wave + ramp, max slope ~20 deg).
        let n = 24usize;
        let step = 0.5f32;
        let height_fn = |x: f32, z: f32| -> f32 {
            0.25 * x + 0.35 * og_core::math::sin(x * 0.6) * og_core::math::cos(z * 0.6)
        };
        let mut tris = Vec::new();
        for iz in 0..n {
            for ix in 0..n {
                let x0 = ix as f32 * step;
                let z0 = iz as f32 * step;
                let x1 = x0 + step;
                let z1 = z0 + step;
                let p00 = Vec3::new(x0, height_fn(x0, z0), z0);
                let p10 = Vec3::new(x1, height_fn(x1, z0), z0);
                let p01 = Vec3::new(x0, height_fn(x0, z1), z1);
                let p11 = Vec3::new(x1, height_fn(x1, z1), z1);
                // Counter-clockwise upward (+Y) triangles.
                tris.push([p00, p01, p11]);
                tris.push([p00, p11, p10]);
            }
        }
        let params = NavParams {
            cell_size: 0.25,
            cell_height: 0.1,
            agent_radius: 0.25,
            tile_size: 24,
            ..NavParams::default()
        };
        let baked = bake(&tris, &params, None).expect("bake bumpy terrain");
        let mesh = NavMesh::build(baked.clone());
        assert!(mesh.poly_count() > 0);
        assert!(
            mesh.tiles.iter().any(|t| !t.detail_verts.is_empty()),
            "DetailMesh must add interior height vertices on undulating terrain"
        );
        let mut checked = 0;
        let mut max_voxel_err = 0.0f32;
        let mut max_analytic_err = 0.0f32;
        let cs = params.cell_size;
        for iz in 4..20 {
            for ix in 4..20 {
                let x = ix as f32 * step + 0.25;
                let z = iz as f32 * step + 0.25;
                let expected = height_fn(x, z);
                let (pr, pt) = mesh
                    .nearest(Vec3::new(x, expected, z), Vec3::new(0.5, 1.0, 0.5))
                    .expect("surface point found");
                let (tile, poly) = mesh.poly(pr).unwrap();
                let (_, _, pi) = split_ref(pr);
                let y = NavMesh::height_at_idx(tile, pi, poly, Vec2::new(pt.x, pt.z));
                let cx = ((pt.x - baked.meta.origin.x) / cs).floor() as i32;
                let cz = ((pt.z - baked.meta.origin.z) / cs).floor() as i32;
                if let Some(&voxel_y) = baked.sample_floors(cx, cz).first() {
                    max_voxel_err = max_voxel_err.max((y - voxel_y).abs());
                }
                max_analytic_err = max_analytic_err.max((y - height_fn(pt.x, pt.z)).abs());
                checked += 1;
            }
        }
        assert!(checked > 100);
        // DetailMesh tracks the voxelized floor within ~1.5 cell_height and the
        // continuous sloped surface within rasterization + detail tolerance.
        assert!(
            max_voxel_err <= params.cell_height * 2.0,
            "DetailMesh max voxel height error {max_voxel_err} exceeded 2*cell_height"
        );
        assert!(
            max_analytic_err <= params.cell_height * 3.0,
            "DetailMesh max analytic height error {max_analytic_err} exceeded 3*cell_height"
        );
    }
}
