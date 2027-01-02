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

use crate::format::{self, CookedWorldSemantics, WorldRoadRow, WorldRoadStationRow};

use super::{build, parse::District, parse::OnTerrain, parse::PAVEMENT};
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

/// Streets as they are driven: each its roadway's width and its centre line
/// on the ground.
pub(super) type Lines = Vec<(f32, Vec<[f32; 3]>)>;

/// Where `plan` builds: its streets, pavements and all, and its lots.
pub(super) fn built(plan: &Layout) -> impl Iterator<Item = Vec<DVec2>> {
    let streets = (plan.streets.iter()).flat_map(|s| {
        let half = s.width / 2.0 + s.sidewalk;
        s.points.windows(2).map(move |w| {
            let on = (w[1] - w[0]).normalize_or_zero() * half;
            let (a, b, side) = (w[0] - on, w[1] + on, on.perp());
            vec![a - side, b - side, b + side, a + side]
        })
    });
    streets.chain(plan.lots.iter().map(|l| l.footprint.clone()))
}

/// The streets of `plan` with a roadway, as they lie on `relief`.
pub(super) fn lines(plan: &Layout, relief: Option<&Relief>) -> Lines {
    let on = |p: DVec2| {
        [
            p.x as f32,
            relief.map_or(0.0, |r| r.at(p)) as f32,
            p.y as f32,
        ]
    };
    (plan.streets.iter())
        .filter(|s| s.width > 0.0)
        .map(|s| {
            let mut line = vec![on(s.points[0])];
            for w in s.points.windows(2) {
                // Over a relief, a point every sample of its ground.
                let each = relief.map_or(f64::INFINITY, |r| r.spacing().max(1.0));
                let n = (w[0].distance(w[1]) / each).ceil().max(1.0) as u32;
                line.extend((1..=n).map(|i| on(w[0].lerp(w[1], f64::from(i) / f64::from(n)))));
            }
            (s.width as f32, line)
        })
        .collect()
}

/// `lines` as the roads of an og.WorldSemantics.
pub(super) fn semantics(lines: &Lines) -> CookedWorldSemantics {
    let mut out = CookedWorldSemantics::default();
    for (id, (width, line)) in (0..).zip(lines) {
        let first = out.road_stations.len() as u32;
        let mut distance = 0.0;
        for (i, p) in line.iter().enumerate() {
            if i > 0 {
                distance += glam::Vec3::from(line[i - 1]).distance((*p).into());
            }
            out.road_stations.push(WorldRoadStationRow {
                x: p[0],
                y: p[1],
                z: p[2],
                distance,
                crossing: format::crossing_kind::GROUND,
            });
        }
        out.roads.push(WorldRoadRow {
            id,
            from_site: format::NONE,
            to_site: format::NONE,
            station_first: first,
            station_count: line.len() as u32,
            width: *width,
            flags: format::road_flag::PAVED,
        });
    }
    out
}

/// The district's streets on terrain `on`: each street of its plan with a
/// roadway a corridor of `on`'s section, half the street's roadway shared by
/// the parts before the pavement's, which is as wide as the street's (none
/// without one), and its lots.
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
                    let paved = (section.parts.iter())
                        .position(|p| p.name == PAVEMENT)
                        .expect("a pavement");
                    let whole: f32 = section.parts[..paved].iter().map(|p| p.width).sum();
                    for p in &mut section.parts[..paved] {
                        p.width *= (s.width * 0.5) as f32 / whole;
                    }
                    if s.sidewalk > 0.0 {
                        section.parts[paved].width = s.sidewalk as f32;
                    } else {
                        section.parts.remove(paved);
                    }
                    og_worldgen::road::Street {
                        points: s.points.iter().map(xz).collect(),
                        section,
                        vary: on.vary,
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
