//! Recast voxeliser (feature `bake`, run by og-cook and by og.nav's run-time
//! bakes): buckets level triangles into independent bordered tiles and runs
//! `rerecast`'s rasterisation, low-hanging / ledge / headroom filtering,
//! compact heightfield build and agent-radius erosion per tile, producing
//! LZ4-compressed [`BakedGrid`] tile layers; or one tile's layer again
//! ([`bake_single_tile`]) after the level changed under it.

use crate::nav::mesh::{BakedGrid, NavGridMeta, NavParams, encode_chf_lz4};
use og_core::glam::Vec3;
use rerecast::{Aabb3d, AreaType, Heightfield, HeightfieldBuilder, TriMesh};

#[inline]
fn to_rvec(v: Vec3) -> glam_recast::Vec3 {
    glam_recast::Vec3::new(v.x, v.y, v.z)
}

#[inline]
fn to_rveca(v: Vec3) -> glam_recast::Vec3A {
    glam_recast::Vec3A::new(v.x, v.y, v.z)
}

/// What every tile of a grid is voxelised with: the grid's cells and its
/// agent, in cells.
struct Voxeliser {
    cs: f32,
    ch: f32,
    /// Cells per tile side.
    ts: u32,
    /// The cells of border each tile is voxelised with, and their width.
    border_size: u16,
    pad: f32,
    radius_cells: u16,
    climb_cells: u16,
    height_cells: u16,
    walk_cos: f32,
}

/// The most cells a bake voxelises at once: a level's, or one tile's with
/// its border.
const MAX_CELLS: u64 = 16_000_000;

/// The floors of one column a layer tells apart, from the lowest: a span names
/// its neighbour's in six bits, two values of which name none.
pub(super) const MAX_FLOORS: usize = 62;

/// Leaves the lowest [`MAX_FLOORS`] of each column walkable. Whether any was
/// above them.
fn keep_floors(hf: &mut Heightfield) -> bool {
    let mut above = false;
    for column in &hf.spans {
        let (mut next, mut floors) = (*column, 0);
        while let Some(span) = next.and_then(|key| hf.allocated_spans.get_mut(key)) {
            next = span.next;
            if span.area.is_walkable() {
                floors += 1;
                if floors > MAX_FLOORS {
                    span.area = AreaType::NOT_WALKABLE;
                    above = true;
                }
            }
        }
    }
    above
}

impl Voxeliser {
    fn new(params: &NavParams) -> Result<Voxeliser, String> {
        let (cs, ch) = (params.cell_size, params.cell_height);
        if !(cs > 0.0 && ch > 0.0) {
            return Err("cell size and cell height must be positive".into());
        }
        // A NaN passes every clamp and an infinity every `max`.
        let numbers = [
            ("cell size", cs),
            ("cell height", ch),
            ("agent radius", params.agent_radius),
            ("agent height", params.agent_height),
            ("agent climb", params.agent_climb),
            ("max slope", params.max_slope),
        ];
        if let Some((name, x)) = numbers.iter().find(|(_, x)| !x.is_finite()) {
            return Err(format!(
                "the bake's {name} is {x}: it must be a finite number"
            ));
        }
        let radius_cells = params.radius_cells().min(u16::MAX as u32) as u16;
        let border_size = radius_cells.saturating_add(3);
        // Each tile is voxelised with a border the agent's radius wide.
        let ts = params.tile_size.max(4);
        let side = u64::from(ts) + 2 * u64::from(border_size);
        if side * side > MAX_CELLS {
            return Err(format!(
                "an agent radius of {} m borders each tile to {side} × {side} cells at cell size {cs}: lower it or raise the cell size",
                params.agent_radius
            ));
        }
        Ok(Voxeliser {
            cs,
            ch,
            ts,
            border_size,
            pad: border_size as f32 * cs,
            radius_cells,
            climb_cells: params.climb_cells().min(u16::MAX as u32) as u16,
            height_cells: params.height_cells().clamp(1, u16::MAX as u32) as u16,
            walk_cos: og_core::math::cos(params.max_slope.to_radians()),
        })
    }

    /// Whether a triangle is walked on, by its slope; `None` for one
    /// without area.
    fn area(&self, t: &[Vec3; 3]) -> Option<AreaType> {
        let n = (t[1] - t[0]).cross(t[2] - t[0]);
        let len = n.length();
        if len <= 1e-12 {
            return None;
        }
        Some(if n.y / len >= self.walk_cos {
            AreaType::DEFAULT_WALKABLE
        } else {
            AreaType::NOT_WALKABLE
        })
    }

    /// The x and z of tile (`tx`, `tz`)'s box, border included, in a grid
    /// of `width` × `depth` cells from `origin`: its lowest and highest
    /// corners (their y is 0).
    fn tile_box(&self, origin: Vec3, width: u32, depth: u32, tx: u32, tz: u32) -> (Vec3, Vec3) {
        let (x0, z0) = (tx * self.ts, tz * self.ts);
        let tw = (width - x0).min(self.ts);
        let td = (depth - z0).min(self.ts);
        let bmin = Vec3::new(
            origin.x + x0 as f32 * self.cs - self.pad,
            0.0,
            origin.z + z0 as f32 * self.cs - self.pad,
        );
        let bmax = Vec3::new(
            bmin.x + (tw + 2 * self.border_size as u32) as f32 * self.cs,
            0.0,
            bmin.z + (td + 2 * self.border_size as u32) as f32 * self.cs,
        );
        (bmin, bmax)
    }

    /// Tile (`tx`, `tz`)'s layer: the triangles of `bucket` rasterised into
    /// the box `bmin`..`bmax`, filtered, compacted and eroded by the agent's
    /// radius. Empty for an empty bucket. With `above`, floors over the
    /// [`MAX_FLOORS`]th of a column are left out and it is told of any;
    /// without, a tile they connect in is refused.
    fn tile(
        &self,
        triangles: &[[Vec3; 3]],
        bucket: &[(usize, AreaType)],
        (bmin, bmax): (Vec3, Vec3),
        (tx, tz): (u32, u32),
        above: Option<&mut bool>,
    ) -> Result<Vec<u8>, String> {
        if bucket.is_empty() {
            return Ok(Vec::new());
        }
        let mut trimesh = TriMesh {
            vertices: Vec::with_capacity(bucket.len() * 3),
            indices: Vec::with_capacity(bucket.len()),
            area_types: Vec::with_capacity(bucket.len()),
        };
        for &(tri_i, area) in bucket {
            let t = &triangles[tri_i];
            let base = trimesh.vertices.len() as u32;
            trimesh.vertices.push(to_rveca(t[0]));
            trimesh.vertices.push(to_rveca(t[1]));
            trimesh.vertices.push(to_rveca(t[2]));
            trimesh
                .indices
                .push(glam_recast::UVec3::new(base, base + 1, base + 2));
            trimesh.area_types.push(area);
        }
        let mut hf = HeightfieldBuilder {
            aabb: Aabb3d {
                min: to_rvec(bmin),
                max: to_rvec(bmax),
            },
            cell_size: self.cs,
            cell_height: self.ch,
        }
        .build()
        .map_err(|e| format!("tile ({tx}, {tz}) heightfield: {e}"))?;
        hf.populate_from_trimesh(trimesh, self.height_cells, self.climb_cells)
            .map_err(|e| format!("tile ({tx}, {tz}) rasterize: {e}"))?;
        if let Some(above) = above {
            *above = keep_floors(&mut hf);
        }
        let mut chf = hf
            .into_compact(self.height_cells, self.climb_cells)
            .map_err(|e| format!("tile ({tx}, {tz}) compact: {e}"))?;
        chf.border_size = self.border_size;
        if self.radius_cells > 0 {
            chf.erode_walkable_area(self.radius_cells);
        }
        Ok(encode_chf_lz4(&chf))
    }
}

/// Refuses a level of more columns than a bake takes, naming the fix.
pub(super) fn check_size(width: u32, depth: u32, cell_size: f32) -> Result<(), String> {
    if u64::from(width) * u64::from(depth) > MAX_CELLS {
        return Err(format!(
            "the level is {width} × {depth} cells at cell size {cell_size}: raise cellSize or bake a smaller box"
        ));
    }
    Ok(())
}

/// Voxelises `triangles` (world space, counter-clockwise front faces) inside
/// `bounds` (or their own bounds) into per-tile LZ4-compressed eroded Recast
/// compact heightfields ([`BakedGrid`]). Refuses an empty input or a grid of
/// more than 16 million columns, naming the fix.
pub fn bake(
    triangles: &[[Vec3; 3]],
    params: &NavParams,
    bounds: Option<(Vec3, Vec3)>,
) -> Result<BakedGrid, String> {
    if triangles.is_empty() {
        return Err(
            "the level has no triangles: give the navmesh a scene with static colliders or models"
                .into(),
        );
    }
    let (mut min, mut max) = bounds.unwrap_or_else(|| {
        let mut lo = Vec3::splat(f32::MAX);
        let mut hi = Vec3::splat(f32::MIN);
        for t in triangles {
            for v in t {
                lo = lo.min(*v);
                hi = hi.max(*v);
            }
        }
        (lo, hi)
    });
    max.y += params.agent_height;
    min.y -= params.cell_height;
    let v = Voxeliser::new(params)?;
    let cs = v.cs;
    let width = ((max.x - min.x) / cs).ceil().max(1.0) as u32;
    let depth = ((max.z - min.z) / cs).ceil().max(1.0) as u32;
    check_size(width, depth, cs)?;
    let ts = v.ts;
    let tiles_x = width.div_ceil(ts).max(1);
    let tiles_z = depth.div_ceil(ts).max(1);
    let tile_count = (tiles_x * tiles_z) as usize;
    let pad = v.pad;

    // 1. O(T) triangle-to-tile bucketing with border padding.
    let mut tile_tris: Vec<Vec<(usize, AreaType)>> = vec![Vec::new(); tile_count];
    let tile_world = ts as f32 * cs;
    for (ti, t) in triangles.iter().enumerate() {
        let Some(area) = v.area(t) else {
            continue;
        };
        let lo = t[0].min(t[1]).min(t[2]);
        let hi = t[0].max(t[1]).max(t[2]);
        if hi.y < min.y || lo.y > max.y {
            continue;
        }
        let tx0 = (((lo.x - pad - min.x) / tile_world).floor() as i32).clamp(0, tiles_x as i32 - 1);
        let tx1 = (((hi.x + pad - min.x) / tile_world).floor() as i32).clamp(0, tiles_x as i32 - 1);
        let tz0 = (((lo.z - pad - min.z) / tile_world).floor() as i32).clamp(0, tiles_z as i32 - 1);
        let tz1 = (((hi.z + pad - min.z) / tile_world).floor() as i32).clamp(0, tiles_z as i32 - 1);
        if hi.x + pad < min.x
            || lo.x - pad > min.x + width as f32 * cs
            || hi.z + pad < min.z
            || lo.z - pad > min.z + depth as f32 * cs
        {
            continue;
        }
        for tz in tz0..=tz1 {
            for tx in tx0..=tx1 {
                tile_tris[(tz as u32 * tiles_x + tx as u32) as usize].push((ti, area));
            }
        }
    }

    // 2. Independent per-tile Recast rasterisation, filtering, compacting and erosion.
    let mut layers_lz4 = Vec::with_capacity(tile_count);
    for tz in 0..tiles_z {
        for tx in 0..tiles_x {
            let (mut bmin, mut bmax) = v.tile_box(min, width, depth, tx, tz);
            (bmin.y, bmax.y) = (min.y, max.y);
            let bucket = &tile_tris[(tz * tiles_x + tx) as usize];
            layers_lz4.push(v.tile(triangles, bucket, (bmin, bmax), (tx, tz), None)?);
        }
    }

    Ok(BakedGrid {
        meta: NavGridMeta {
            params: *params,
            origin: min,
            width,
            depth,
            tiles_x,
            tiles_z,
            border_size: v.border_size,
        },
        layers_lz4,
    })
}

/// Voxelises one tile of the grid `meta` again from `triangles` (world
/// space, counter-clockwise front faces; those that reach the tile and its
/// border are used, the others ignored): the layer [`bake`] makes of the
/// tile, for `NavMesh::replace_tile`. Heights stay on the grid's cells: the
/// tile's box goes whole cells below the grid's origin to hold a triangle
/// lower than the level was when it was baked. Empty when no triangle
/// reaches the tile. Refused for a tile outside the grid.
pub fn bake_single_tile(
    triangles: &[[Vec3; 3]],
    meta: &NavGridMeta,
    tx: u32,
    tz: u32,
) -> Result<Vec<u8>, String> {
    single_tile(triangles, meta, (tx, tz), None)
}

/// [`bake_single_tile`], with `above` as [`Voxeliser::tile`] takes it.
pub(super) fn single_tile(
    triangles: &[[Vec3; 3]],
    meta: &NavGridMeta,
    (tx, tz): (u32, u32),
    above: Option<&mut bool>,
) -> Result<Vec<u8>, String> {
    if tx >= meta.tiles_x || tz >= meta.tiles_z {
        return Err(format!(
            "tile ({tx}, {tz}) is outside the navmesh's {} × {} tiles",
            meta.tiles_x, meta.tiles_z
        ));
    }
    let v = Voxeliser::new(&meta.params)?;
    let (mut bmin, mut bmax) = v.tile_box(meta.origin, meta.width, meta.depth, tx, tz);
    let (mut lo_y, mut hi_y) = (f32::MAX, f32::MIN);
    let mut bucket = Vec::new();
    for (ti, t) in triangles.iter().enumerate() {
        let Some(area) = v.area(t) else {
            continue;
        };
        let lo = t[0].min(t[1]).min(t[2]);
        let hi = t[0].max(t[1]).max(t[2]);
        if hi.x < bmin.x || lo.x > bmax.x || hi.z < bmin.z || lo.z > bmax.z {
            continue;
        }
        lo_y = lo_y.min(lo.y);
        hi_y = hi_y.max(hi.y);
        bucket.push((ti, area));
    }
    if bucket.is_empty() {
        return Ok(Vec::new());
    }
    // No further down than a column's spans count (a triangle far below
    // the mesh would otherwise put the tile's floor out of all range).
    let below = ((meta.origin.y - (lo_y - v.ch)) / v.ch)
        .ceil()
        .clamp(0.0, f32::from(u16::MAX));
    bmin.y = meta.origin.y - below * v.ch;
    bmax.y = hi_y + meta.params.agent_height;
    v.tile(triangles, &bucket, (bmin, bmax), (tx, tz), above)
}

/// The twelve triangles of an axis-aligned box (outward, counter-clockwise).
pub fn box_triangles(center: Vec3, half: Vec3) -> Vec<[Vec3; 3]> {
    let c = |sx: f32, sy: f32, sz: f32| center + Vec3::new(sx * half.x, sy * half.y, sz * half.z);
    let quads = [
        [
            c(-1., 1., -1.),
            c(-1., 1., 1.),
            c(1., 1., 1.),
            c(1., 1., -1.),
        ],
        [
            c(-1., -1., -1.),
            c(1., -1., -1.),
            c(1., -1., 1.),
            c(-1., -1., 1.),
        ],
        [
            c(-1., -1., 1.),
            c(1., -1., 1.),
            c(1., 1., 1.),
            c(-1., 1., 1.),
        ],
        [
            c(1., -1., -1.),
            c(-1., -1., -1.),
            c(-1., 1., -1.),
            c(1., 1., -1.),
        ],
        [
            c(1., -1., 1.),
            c(1., -1., -1.),
            c(1., 1., -1.),
            c(1., 1., 1.),
        ],
        [
            c(-1., -1., -1.),
            c(-1., -1., 1.),
            c(-1., 1., 1.),
            c(-1., 1., -1.),
        ],
    ];
    quads
        .iter()
        .flat_map(|q| [[q[0], q[1], q[2]], [q[0], q[2], q[3]]])
        .collect()
}
