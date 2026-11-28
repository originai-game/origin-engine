//! The street footprint as a cook-time TerrainStamp. Block interiors are
//! not streets: subtract them before projecting onto the height field.

use glam::{DVec2, Vec3};
use og_shape::generators::{
    earcut::earcut,
    layout::{Layout, Poly},
};

use super::{build, parse::District};

/// Native street carve emitted by a district for its owning terrain.
#[derive(Clone, Debug)]
pub(crate) struct DistrictCarve {
    pub terrain: String,
    pub depth: f32,
    pub triangles: Vec<[Vec3; 3]>,
}

pub(super) fn carve(d: &District, plan: &Layout, terrain: String, depth: f64) -> DistrictCarve {
    let mut pieces: Vec<Poly> = build::roads(d, plan)
        .into_iter()
        // Start with convex pieces: a half-plane cut of a concave region
        // can split it into disconnected polygons.
        .flat_map(|points| {
            let xy: Vec<f64> = points.iter().flat_map(|p| p.to_array()).collect();
            earcut(&xy, &[])
                .as_chunks::<3>()
                .0
                .iter()
                .map(|t| Poly::new(t.map(|i| points[i]).to_vec(), None).ccw())
                .collect::<Vec<_>>()
        })
        .collect();
    for block in &plan.blocks {
        let block = block.poly.clone().ccw();
        let mut outside = Vec::new();
        for mut inside in pieces {
            for i in 0..block.len() {
                if inside.len() < 3 {
                    break;
                }
                let p = block.points[i];
                let edge = block.points[(i + 1) % block.len()] - p;
                let normal = -edge.perp().normalize();
                let cut = p.dot(normal);
                let part = inside.clip(-normal, -cut, None).tidy();
                if part.len() >= 3 && part.area().abs() > 1e-9 {
                    outside.push(part);
                }
                inside = inside.clip(normal, cut, None).tidy();
            }
        }
        pieces = outside;
    }
    let mut triangles = Vec::new();
    for p in pieces {
        let xy: Vec<f64> = p.points.iter().flat_map(|p| p.to_array()).collect();
        for t in earcut(&xy, &[]).as_chunks::<3>().0 {
            let tri = t.map(|i| {
                let DVec2 { x, y: z } = p.points[i];
                Vec3::new(x as f32, 0.0, z as f32)
            });
            triangles.push(tri);
        }
    }
    DistrictCarve {
        terrain,
        depth: depth as f32,
        triangles,
    }
}

/// Applies the scan's street stamps before quantisation and tile/LOD
/// construction, so terrain sampling, collisions and rendering agree.
pub(crate) fn apply(
    carves: &[DistrictCarve],
    rel: &str,
    field: &mut super::super::terrain::Field,
) -> Result<(), String> {
    for carve in carves.iter().filter(|c| c.terrain == rel) {
        if !carve.depth.is_finite() {
            return Err("a district carve depth must be finite".to_string());
        }
        for tri in &carve.triangles {
            if !tri.iter().all(|v| v.is_finite()) {
                return Err("a district carve triangle has nine finite coordinates".to_string());
            }
        }
        let grid = og_render_data::terrain_stamp::Grid {
            size: field.size.into(),
            columns: field.columns,
            rows: field.rows,
        };
        let Some(([c, r, w, _], values)) =
            og_render_data::terrain_stamp::patch(grid, &carve.triangles, false, carve.depth)
        else {
            return Err(format!(
                "district streets cover no height samples of terrain `{}`",
                rel
            ));
        };
        for (i, v) in values.into_iter().enumerate() {
            if !v.is_nan() {
                let at = ((r + i as u32 / w) * field.columns + c + i as u32 % w) as usize;
                field.heights[at] = field.heights[at].min(v);
            }
        }
    }
    Ok(())
}
