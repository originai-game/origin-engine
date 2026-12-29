//! How a cliff has weathered: what [`crate::weathering`] makes of its faces,
//! the water its beds let out included.
//!
//! Sun, rain and running water change over blocks, not over the facets of
//! one, so they are reckoned on the face gathered into cells and spread back
//! over its vertices. What lies finer, a patch's edge, is its material's to
//! cut.

use super::CliffMesh;
use crate::weathering::{Surface, Weathering, weather};
use og_core::glam::{IVec3, Vec2, Vec3};
use og_core::hash::{mix64, unit24_of64};
use og_core::math::smoothstep;
use og_core::noise::perlin3;

/// The climate a cliff stands in and what its rock lets through.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Ageing {
    pub weathering: Weathering,
    /// How much water comes out between its beds, 0 to 1.
    pub seep: f32,
}

/// What has become of each vertex, 0 to 255: wet with what seeps out above
/// it, stained, bleached and overgrown.
pub type Aged = Vec<[u8; 4]>;

/// How wide a cell is (m).
const CELL: f32 = 0.5;
/// Metres between two beds that let water out, at least.
const SPRINGS: f32 = 2.5;

/// Ages the cliff `m`, which what falls on the ground `behind` its crest runs
/// down too, or `None` if it is too large to.
pub fn age(m: &CliffMesh, behind: Option<&CliffMesh>, a: &Ageing) -> Option<Aged> {
    let own = m.positions.len();
    let joined = behind.map(|g| {
        let mut all = CliffMesh {
            positions: m.positions.clone(),
            normals: m.normals.clone(),
            uvs: m.uvs.clone(),
            indices: m.indices.clone(),
            bed: m.bed,
            ..CliffMesh::default()
        };
        all.positions.extend(&g.positions);
        all.normals.extend(&g.normals);
        all.uvs.extend(&g.uvs);
        all.indices.extend(g.indices.iter().map(|v| v + own as u32));
        all
    });
    let m = joined.as_ref().unwrap_or(m);
    let at: Vec<Vec3> = m.positions.iter().map(|&p| p.into()).collect();
    let cell = |p: Vec3| (p / CELL).floor().as_ivec3();
    let mut cells: Vec<[i32; 3]> = at.iter().map(|&p| cell(p).to_array()).collect();
    cells.sort_unstable();
    cells.dedup();
    let find = |c: IVec3| cells.binary_search(&c.to_array()).ok();
    let of: Vec<usize> = og_lanes::map(og_lanes::Site::Worldgen, &at, 1024, |&p| {
        find(cell(p)).unwrap_or(0)
    });
    // Each cell's middle place, way out and place in the pile.
    let mut mean = vec![(Vec3::ZERO, Vec3::ZERO, Vec2::ZERO, 0.0f32); cells.len()];
    for (v, &c) in of.iter().enumerate() {
        let on = &mut mean[c];
        on.0 += at[v];
        on.1 += Vec3::from(m.normals[v]);
        on.2 += Vec2::from(m.uvs[v]);
        on.3 += 1.0;
    }
    let mut triangles: Vec<[u32; 3]> = (m.indices.as_chunks::<3>().0.iter())
        .map(|t| t.map(|v| of[v as usize] as u32))
        .filter(|[a, b, c]| a != b && b != c && c != a)
        .map(|[a, b, c]| {
            // From its least corner, so that two alike are equal.
            if a < b && a < c {
                [a, b, c]
            } else if b < c {
                [b, c, a]
            } else {
                [c, a, b]
            }
        })
        .collect();
    triangles.sort_unstable();
    triangles.dedup();
    let positions: Vec<Vec3> = mean.iter().map(|c| c.0 / c.3).collect();
    let normals: Vec<Vec3> = mean.iter().map(|c| c.1.normalize_or(Vec3::Y)).collect();
    let pile: Vec<Vec2> = mean.iter().map(|c| c.2 / c.3).collect();
    let apart = SPRINGS.max(3.0 * m.bed);
    let springs = if a.seep > 0.0 {
        pile.iter()
            .map(|&q| spring(a.weathering.seed, q, apart, a.seep))
            .collect()
    } else {
        Vec::new()
    };
    let count = positions.len();
    let gathered = Surface {
        uvs: pile,
        bared: vec![a.weathering.years; count],
        positions,
        normals,
        triangles,
        springs,
    };
    let done = weather(&gathered, &[], &a.weathering).ok()?;
    let amounts: Vec<[f32; 4]> = (0..count)
        .map(|k| [done.wet[k], done.stain[k], done.fade[k], done.moss[k]])
        .collect();
    let vertices: Vec<usize> = (0..own).collect();
    Some(og_lanes::map(
        og_lanes::Site::Worldgen,
        &vertices,
        1024,
        |&v| {
            // By nearness and by facing alike, over the cells about it.
            let (p, n) = (at[v], Vec3::from(m.normals[v]));
            let mut sum = ([0.0f32; 4], 0.0f32);
            for k in 0..27 {
                let Some(c) = find(cell(p) + IVec3::new(k % 3, k / 3 % 3, k / 9) - 1) else {
                    continue;
                };
                let near = 1.0 - p.distance_squared(gathered.positions[c]) / (2.25 * CELL * CELL);
                let weight =
                    near.max(0.0) * near.max(0.0) * (0.1 + n.dot(gathered.normals[c])).max(0.02);
                for (sum, amount) in sum.0.iter_mut().zip(amounts[c]) {
                    *sum += weight * amount;
                }
                sum.1 += weight;
            }
            let all = if sum.1 > 0.0 {
                sum.0.map(|v| v / sum.1)
            } else {
                amounts[of[v]]
            };
            all.map(|v| (255.0 * v).round() as u8)
        },
    ))
}

/// The water that comes out at a place in the pile, along the strike and up
/// it: from some of its beds, and from those in stretches. The more the rock
/// lets through (`seep`), the more beds and the longer their stretches; dry
/// rock stays between them.
fn spring(seed: u32, q: Vec2, apart: f32, seep: f32) -> f32 {
    let row = (q.y / apart).round();
    let id = mix64(u64::from(seed) ^ (row as i64 as u64).rotate_left(23));
    let height = (row + 0.7 * (unit24_of64(id) - 0.5)) * apart;
    if (q.y - height).abs() > 0.6 * CELL || unit24_of64(mix64(id)) > 0.3 + 0.7 * seep {
        return 0.0;
    }
    let along = perlin3(seed ^ 0x5ee9, q.x / 2.0, 7.3 * row + 0.5, 0.5);
    let from = 0.5 - 0.5 * seep;
    smoothstep(from, from + 0.2, along)
}
