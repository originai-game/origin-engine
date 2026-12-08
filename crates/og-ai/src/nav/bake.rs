//! Recast voxeliser (feature `bake`, run by og-cook): buckets level triangles
//! into independent bordered tiles and runs `rerecast`'s rasterisation,
//! low-hanging / ledge / headroom filtering, compact heightfield build and
//! agent-radius erosion per tile, producing LZ4-compressed [`BakedGrid`] tile
//! layers.

use crate::nav::mesh::{BakedGrid, NavGridMeta, NavParams, encode_chf_lz4};
use og_core::glam::Vec3;
use rerecast::{Aabb3d, AreaType, HeightfieldBuilder, TriMesh};

#[inline]
fn to_rvec(v: Vec3) -> glam_recast::Vec3 {
    glam_recast::Vec3::new(v.x, v.y, v.z)
}

#[inline]
fn to_rveca(v: Vec3) -> glam_recast::Vec3A {
    glam_recast::Vec3A::new(v.x, v.y, v.z)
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
    let cs = params.cell_size;
    let ch = params.cell_height;
    if !(cs > 0.0 && ch > 0.0) {
        return Err("cell size and cell height must be positive".into());
    }
    let width = ((max.x - min.x) / cs).ceil().max(1.0) as u32;
    let depth = ((max.z - min.z) / cs).ceil().max(1.0) as u32;
    if (width as u64) * (depth as u64) > 16_000_000 {
        return Err(format!(
            "the level is {width} × {depth} cells at cell size {cs}: raise cellSize or bake a smaller box"
        ));
    }
    let ts = params.tile_size.max(4);
    let tiles_x = width.div_ceil(ts).max(1);
    let tiles_z = depth.div_ceil(ts).max(1);
    let tile_count = (tiles_x * tiles_z) as usize;
    let radius_cells = params.radius_cells().min(u16::MAX as u32) as u16;
    let border_size = radius_cells.saturating_add(3);
    let pad = border_size as f32 * cs;
    let climb_cells = params.climb_cells().min(u16::MAX as u32) as u16;
    let height_cells = params.height_cells().clamp(1, u16::MAX as u32) as u16;
    let walk_cos = og_core::math::cos(params.max_slope.to_radians());

    // 1. O(T) triangle-to-tile bucketing with border padding.
    let mut tile_tris: Vec<Vec<(usize, AreaType)>> = vec![Vec::new(); tile_count];
    let tile_world = ts as f32 * cs;
    for (ti, t) in triangles.iter().enumerate() {
        let n = (t[1] - t[0]).cross(t[2] - t[0]);
        let len = n.length();
        if len <= 1e-12 {
            continue;
        }
        let area = if n.y / len >= walk_cos {
            AreaType::DEFAULT_WALKABLE
        } else {
            AreaType::NOT_WALKABLE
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
            let t_idx = (tz * tiles_x + tx) as usize;
            let x0 = tx * ts;
            let z0 = tz * ts;
            let tw = (width - x0).min(ts);
            let td = (depth - z0).min(ts);
            let bmin = Vec3::new(
                min.x + x0 as f32 * cs - pad,
                min.y,
                min.z + z0 as f32 * cs - pad,
            );
            let bmax = Vec3::new(
                bmin.x + (tw + 2 * border_size as u32) as f32 * cs,
                max.y,
                bmin.z + (td + 2 * border_size as u32) as f32 * cs,
            );
            let bucket = &tile_tris[t_idx];
            if bucket.is_empty() {
                layers_lz4.push(Vec::new());
                continue;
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
                cell_size: cs,
                cell_height: ch,
            }
            .build()
            .map_err(|e| format!("tile ({tx}, {tz}) heightfield: {e}"))?;
            hf.populate_from_trimesh(trimesh, height_cells, climb_cells)
                .map_err(|e| format!("tile ({tx}, {tz}) rasterize: {e}"))?;
            let mut chf = hf
                .into_compact(height_cells, climb_cells)
                .map_err(|e| format!("tile ({tx}, {tz}) compact: {e}"))?;
            chf.border_size = border_size;
            if radius_cells > 0 {
                chf.erode_walkable_area(radius_cells);
            }
            layers_lz4.push(encode_chf_lz4(&chf));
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
            border_size,
        },
        layers_lz4,
    })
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
