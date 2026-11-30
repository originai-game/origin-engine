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
pub(crate) use crate::cook::systems::terrain::Relief;

/// A district's streets and lots as a step of its terrain's recipe,
/// listed before its materials.
#[derive(Clone, Debug)]
pub(crate) struct DistrictStreets {
    pub terrain: String,
    pub streets: og_worldgen::road::Streets,
}

impl DistrictStreets {
    pub(crate) fn hash(&self, h: &mut og_core::hash::StableHasher) {
        h.write_str(&self.terrain);
        self.streets.params(h);
    }

    pub(crate) fn step(&self) -> og_worldgen::terrain::Step {
        og_worldgen::terrain::Step::Streets(self.streets.clone())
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
/// roadway a corridor of `on`'s section, its first part as wide as half
/// the street's roadway and its second as its pavement (none without
/// one), and its lots.
pub(super) fn streets(plan: &Layout, on: &OnTerrain) -> DistrictStreets {
    let xz = |p: &DVec2| [p.x, p.y];
    DistrictStreets {
        terrain: on.id.clone(),
        streets: og_worldgen::road::Streets {
            streets: plan
                .streets
                .iter()
                .filter(|s| s.width > 0.0)
                .map(|s| {
                    let mut section = on.section.clone();
                    section.parts[0].width = (s.width * 0.5) as f32;
                    if s.sidewalk > 0.0 {
                        section.parts[1].width = s.sidewalk as f32;
                    } else {
                        section.parts.remove(1);
                    }
                    og_worldgen::road::Street {
                        points: s.points.iter().map(xz).collect(),
                        section,
                    }
                })
                .collect(),
            smooth: on.smooth,
            lots: plan
                .lots
                .iter()
                .map(|l| l.footprint.iter().map(xz).collect())
                .collect(),
            bank: on.bank,
        },
    }
}
