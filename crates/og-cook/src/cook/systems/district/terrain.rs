//! A district on its terrain. Its streets are corridors of the terrain's
//! recipe ([`og_worldgen::terrain::Step::Streets`]): each street's
//! centreline, as wide as its roadway and pavements, conformed into the
//! ground by the grader roads are and painted by its parts as roads
//! paint theirs, and its lots levelled as plots are. The district then
//! lies on the ground that leaves ([`Relief`]).

use glam::DVec2;
use og_shape::generators::{
    earcut::earcut,
    layout::{Layout, Poly},
};

use super::{build, parse::District, parse::OnTerrain};
use crate::cook::systems::terrain;

/// A terrain's heights, read in the terrain's own metres about its centre.
pub(crate) struct Relief {
    columns: u32,
    rows: u32,
    size: [f64; 2],
    heights: Vec<f32>,
}

impl Relief {
    pub(crate) fn of(field: &terrain::Field) -> Relief {
        Relief {
            columns: field.columns,
            rows: field.rows,
            size: field.size.map(f64::from),
            heights: field.heights.clone(),
        }
    }

    /// Metres between its samples.
    pub(crate) fn spacing(&self) -> f64 {
        self.size[0] / f64::from(self.columns.max(2) - 1)
    }

    /// The relief's unit normal at `(x, z)`.
    pub(crate) fn normal(&self, p: DVec2) -> glam::DVec3 {
        let e = self.spacing() * 0.5;
        let dx = (self.at(p + DVec2::X * e) - self.at(p - DVec2::X * e)) / (2.0 * e);
        let dz = (self.at(p + DVec2::Y * e) - self.at(p - DVec2::Y * e)) / (2.0 * e);
        glam::DVec3::new(-dx, 1.0, -dz).normalize()
    }

    /// The relief's height at `(x, z)`, on the triangle between its
    /// samples the terrain draws (`og_core::math::heightfield_triangle`):
    /// what the district drapes stands on the ground the terrain draws.
    pub(crate) fn at(&self, p: DVec2) -> f64 {
        let (w, h) = (self.columns as usize, self.rows as usize);
        let gx =
            ((p.x + self.size[0] * 0.5) / self.size[0] * (w - 1) as f64).clamp(0.0, (w - 1) as f64);
        let gz =
            ((p.y + self.size[1] * 0.5) / self.size[1] * (h - 1) as f64).clamp(0.0, (h - 1) as f64);
        let (c, r) = (
            (gx as usize).min(w.saturating_sub(2)),
            (gz as usize).min(h.saturating_sub(2)),
        );
        let (fx, fz) = ((gx - c as f64) as f32, (gz - r as f64) as f32);
        let s = |c: usize, r: usize| self.heights[r * w + c];
        let (c1, r1) = ((c + 1).min(w - 1), (r + 1).min(h - 1));
        let h = [s(c, r), s(c1, r), s(c, r1), s(c1, r1)];
        f64::from(og_core::math::heightfield_triangle(h, fx, fz).0)
    }
}

/// A district's streets and lots as a step of its terrain's recipe,
/// listed before its materials.
#[derive(Clone, Debug)]
pub(crate) struct DistrictStreets {
    pub terrain: String,
    pub streets: og_worldgen::road::Streets,
    pub parts: Vec<og_worldgen::terrain::Part>,
}

impl DistrictStreets {
    pub(crate) fn hash(&self, h: &mut og_core::hash::StableHasher) {
        h.write_str(&self.terrain);
        self.streets.params(h);
        h.write_u64(self.parts.len() as u64);
        for p in &self.parts {
            h.write_u32(p.to.to_bits());
            h.write_u32(p.layer);
        }
    }

    pub(crate) fn step(&self) -> og_worldgen::terrain::Step {
        og_worldgen::terrain::Step::Streets {
            streets: self.streets.clone(),
            parts: self.parts.clone(),
        }
    }
}

/// The district's roadways and pavements: its road's ground less its
/// blocks, without slivers under half a metre across (where a block's
/// edge runs a hair inside the region's).
pub(super) fn roadway(d: &District, plan: &Layout) -> Vec<Vec<DVec2>> {
    let ground = build::roads(d, plan);
    let mut pieces: Vec<Poly> = ground
        .iter()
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
    pieces
        .into_iter()
        .filter(|p| {
            let perimeter: f64 = (0..p.len())
                .map(|k| p.points[k].distance(p.points[(k + 1) % p.len()]))
                .sum();
            2.0 * p.area().abs() / perimeter.max(1e-9) >= 0.25
        })
        .map(|p| p.points)
        .collect()
}

/// The district's streets on terrain `on`: each street of its plan with a
/// roadway, as wide as its roadway and pavements, and its lots.
pub(super) fn streets(plan: &Layout, on: &OnTerrain) -> DistrictStreets {
    let xz = |p: &DVec2| [p.x, p.y];
    DistrictStreets {
        terrain: on.id.clone(),
        streets: og_worldgen::road::Streets {
            streets: plan
                .streets
                .iter()
                .filter(|s| s.width > 0.0)
                .map(|s| og_worldgen::road::Street {
                    points: s.points.iter().map(xz).collect(),
                    width: (s.width + 2.0 * s.sidewalk) as f32,
                })
                .collect(),
            section: on.section,
            smooth: on.smooth,
            lots: plan
                .lots
                .iter()
                .map(|l| l.footprint.iter().map(xz).collect())
                .collect(),
            bank: on.bank,
        },
        parts: on.parts.clone(),
    }
}
