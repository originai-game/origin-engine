//! A district on its terrain's relief. Its streets, pavements and lots
//! follow the terrain before any district, smoothed ([`Relief`]); the
//! terrain takes that relief inside the district, lowered under its
//! roadways, and og-worldgen's spline conform banks it into the ground
//! round the district's outline.

use glam::{DVec2, Vec3};
use og_shape::generators::{
    earcut::earcut,
    layout::{Layout, Poly},
};
use og_worldgen::spline::Section;

use super::{build, parse::District, parse::OnTerrain};
use crate::cook::systems::terrain;

/// The terrain's heights smoothed over a district's `smooth` metres, read
/// in the terrain's own metres about its centre.
pub(crate) struct Relief {
    columns: u32,
    rows: u32,
    size: [f64; 2],
    heights: Vec<f32>,
}

impl Relief {
    /// `heights` (`columns` × `rows` over `size`) smoothed by three box
    /// passes each way, each `smooth` metres wide.
    pub(crate) fn new(
        heights: &[f32],
        columns: u32,
        rows: u32,
        size: [f32; 2],
        smooth: f32,
    ) -> Relief {
        let (w, h) = (columns as usize, rows as usize);
        let spacing = f64::from(size[0]) / (w.max(2) - 1) as f64;
        let radius = (f64::from(smooth) / spacing / 2.0).round().max(0.0) as usize;
        let mut v: Vec<f64> = heights.iter().map(|&x| f64::from(x)).collect();
        if radius > 0 {
            let pass = |v: &mut Vec<f64>, along_rows: bool| {
                let (n, m) = if along_rows { (h, w) } else { (w, h) };
                let at = |i: usize, j: usize| if along_rows { i * w + j } else { j * w + i };
                let mut line = vec![0.0; m];
                for i in 0..n {
                    for _ in 0..3 {
                        // Edge samples repeated past the border.
                        let get = |line: &[f64], j: i64| line[j.clamp(0, m as i64 - 1) as usize];
                        let src: Vec<f64> = (0..m).map(|j| v[at(i, j)]).collect();
                        let r = radius as i64;
                        let mut sum: f64 = (-r..=r).map(|j| get(&src, j)).sum();
                        for (j, out) in line.iter_mut().enumerate() {
                            *out = sum / (2 * r + 1) as f64;
                            let j = j as i64;
                            sum += get(&src, j + r + 1) - get(&src, j - r);
                        }
                        for (j, x) in line.iter().enumerate() {
                            v[at(i, j)] = *x;
                        }
                    }
                }
            };
            pass(&mut v, true);
            pass(&mut v, false);
        }
        Relief {
            columns,
            rows,
            size: size.map(f64::from),
            heights: v.into_iter().map(|x| x as f32).collect(),
        }
    }

    pub(crate) fn of(field: &terrain::Field, smooth: f32) -> Relief {
        Relief::new(
            &field.heights,
            field.columns,
            field.rows,
            field.size,
            smooth,
        )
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
    /// what the district drapes stands on the ground the carve leaves.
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

/// A district's change to its terrain, applied before quantisation and
/// tile/LOD construction, so sampling, collisions and rendering agree.
#[derive(Clone, Debug)]
pub(crate) struct DistrictCarve {
    pub terrain: String,
    pub depth: f32,
    pub smooth: f32,
    pub section: Section,
    /// The terrain layer its banks are painted with.
    pub layer: Option<u32>,
    /// Its pavements' height above the relief: its yards stand just
    /// under it.
    pub kerb: f32,
    /// What the district covers, which takes the relief.
    pub footprint: Vec<[Vec3; 3]>,
    /// Its roadways, lowered by `depth` (block interiors are not streets).
    pub roadway: Vec<[Vec3; 3]>,
}

impl DistrictCarve {
    pub(crate) fn hash(&self, h: &mut og_core::hash::StableHasher) {
        h.write_str(&self.terrain);
        let s = &self.section;
        for v in [
            self.depth,
            self.smooth,
            self.kerb,
            s.width,
            s.shoulder,
            s.depth,
            s.cut,
            s.fill,
            s.reach,
            s.round,
        ] {
            h.write_u32(v.to_bits());
        }
        h.write_u64(u64::from(s.bowl) | u64::from(s.lower) << 1 | u64::from(s.raise) << 2);
        h.write_u64(self.layer.map_or(u64::MAX, u64::from));
        for tris in [&self.footprint, &self.roadway] {
            h.write_u64(tris.len() as u64);
            for v in tris.iter().flatten() {
                for c in v.to_array() {
                    h.write_u32(c.to_bits());
                }
            }
        }
    }
}

fn triangles(polys: &[Vec<DVec2>]) -> Vec<[Vec3; 3]> {
    let mut out = Vec::new();
    for p in polys {
        let xy: Vec<f64> = p.iter().flat_map(|p| p.to_array()).collect();
        for t in earcut(&xy, &[]).as_chunks::<3>().0 {
            out.push(t.map(|i| Vec3::new(p[i].x as f32, 0.0, p[i].y as f32)));
        }
    }
    out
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

pub(super) fn carve(d: &District, plan: &Layout, on: &OnTerrain) -> DistrictCarve {
    let roadway = roadway(d, plan);
    // What it builds on: its roadways and pavements and its lots. Ground
    // no lot takes (a block's back, its edge past the last lot) stays the
    // terrain's, banked to meet them.
    let mut footprint = roadway.clone();
    footprint.extend(plan.lots.iter().map(|l| l.footprint.clone()));
    DistrictCarve {
        terrain: on.id.clone(),
        depth: on.depth,
        smooth: on.smooth,
        section: on.section,
        layer: on.layer,
        kerb: d.kerb as f32,
        roadway: triangles(&roadway),
        footprint: triangles(&footprint),
    }
}

/// A district carve is a step of its terrain's recipe
/// ([`og_worldgen::terrain::Step::Shape`]), listed before its materials:
/// it reads the ground as the stages before it left it, and the
/// materials classify the banks it cut and filled.
impl og_worldgen::terrain::Shaping for DistrictCarve {
    fn params(&self, h: &mut og_core::hash::StableHasher) {
        self.hash(h);
    }

    fn layer(&self) -> Option<u32> {
        self.layer
    }

    fn run(
        &self,
        lattice: &og_worldgen::Lattice,
        field: &mut og_worldgen::Field<f32>,
    ) -> Result<Option<og_worldgen::Field<f32>>, String> {
        if !self.depth.is_finite() || !self.smooth.is_finite() {
            return Err("a district's depth and smooth must be finite".to_string());
        }
        let region = field.region;
        let (w, h) = (region.columns(), region.rows());
        let spacing = lattice.spacing;
        let size = [
            (spacing[0] * (w.max(2) - 1) as f64) as f32,
            (spacing[1] * (h.max(2) - 1) as f64) as f32,
        ];
        let grid = og_render_data::terrain_stamp::Grid {
            size: size.into(),
            columns: w as u32,
            rows: h as u32,
        };
        let mask = |tris: &[[Vec3; 3]]| -> Vec<bool> {
            let mut m = vec![false; w * h];
            if let Some(([c0, r0, fw, _], v)) =
                og_render_data::terrain_stamp::underside(grid, tris, false)
            {
                for (k, y) in v.iter().enumerate() {
                    if y.is_finite() {
                        let (c, r) = (c0 as usize + k % fw as usize, r0 as usize + k / fw as usize);
                        m[r * w + c] = true;
                    }
                }
            }
            m
        };
        let before = field.data.clone();
        let relief = Relief::new(&before, w as u32, h as u32, size, self.smooth);
        let covered = mask(&self.footprint);
        let road = mask(&self.roadway);
        if !covered.iter().any(|&c| c) {
            return Err(format!(
                "the district covers no height samples of terrain `{}`",
                self.terrain
            ));
        }
        // Each sample's nearest covered sample, by two sweeps each way
        // (a vector distance transform, Danielsson 1980).
        let at = |i: usize| DVec2::new((i % w) as f64 * spacing[0], (i / w) as f64 * spacing[1]);
        let mut seed: Vec<u32> = (0..w * h)
            .map(|i| if covered[i] { i as u32 } else { u32::MAX })
            .collect();
        let d2 = |i: usize, s: u32| {
            if s == u32::MAX {
                f64::INFINITY
            } else {
                at(i).distance_squared(at(s as usize))
            }
        };
        for _ in 0..2 {
            for pass in 0..2 {
                let ahead: [(i64, i64); 4] = if pass == 0 {
                    [(-1, 0), (-1, -1), (0, -1), (1, -1)]
                } else {
                    [(1, 0), (1, 1), (0, 1), (-1, 1)]
                };
                for k in 0..w * h {
                    let i = if pass == 0 { k } else { w * h - 1 - k };
                    let (c, r) = ((i % w) as i64, (i / w) as i64);
                    for (dc, dr) in ahead {
                        let (nc, nr) = (c + dc, r + dr);
                        if nc < 0 || nr < 0 || nc >= w as i64 || nr >= h as i64 {
                            continue;
                        }
                        let s = seed[nr as usize * w + nc as usize];
                        if d2(i, s) < d2(i, seed[i]) {
                            seed[i] = s;
                        }
                    }
                }
            }
        }
        // Inside: the relief, below the roadways by `depth`; the yards and
        // lots, which the terrain draws, 2 cm under their pavements.
        let level = |i: usize| {
            f64::from(relief.heights[i])
                + if road[i] {
                    -f64::from(self.depth)
                } else {
                    f64::from((self.kerb - 0.02).max(0.0))
                }
        };
        // Round it: level `shoulder` metres past its edge, then banked as a
        // road's section banks (og-worldgen's spline conform: toe and crest
        // rounded over `round`), fading out by `reach`.
        let s = &self.section;
        let (shoulder, cut, fill) = (f64::from(s.shoulder), f64::from(s.cut), f64::from(s.fill));
        let reach = f64::from(s.reach);
        let fade = s.fade(spacing[0].max(spacing[1]));
        for i in 0..w * h {
            if covered[i] {
                field.data[i] = level(i) as f32;
                continue;
            }
            if seed[i] == u32::MAX {
                continue;
            }
            let g = f64::from(before[i]);
            let target = level(seed[i] as usize);
            let e = d2(i, seed[i]).sqrt() - shoulder;
            let (hi, lo) = (target + s.cone(e, cut), target - s.cone(e, fill));
            let mut v = s.meet(g, hi, lo, target);
            if reach > 0.0 {
                let t = ((e - (reach - fade)) / fade).clamp(0.0, 1.0);
                v += (g - v) * t;
            }
            field.data[i] = v as f32;
        }
        // The banks' paint, by how far the ground moved; the district's
        // own ground is left to the terrain's.
        Ok(self.layer.map(|_| {
            og_worldgen::Field::from_fn(region, |c, r| {
                let i = r * w + c;
                let moved = f64::from((field.data[i] - before[i]).abs());
                if covered[i] {
                    0.0
                } else {
                    ((moved - 0.1) / 0.4).clamp(0.0, 1.0) as f32
                }
            })
        }))
    }
}
