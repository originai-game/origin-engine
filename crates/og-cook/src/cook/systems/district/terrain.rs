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

    /// The relief's height at `(x, z)`, bilinear between its samples.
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
        let (fx, fz) = (gx - c as f64, gz - r as f64);
        let s = |c: usize, r: usize| f64::from(self.heights[r * w + c]);
        let (c1, r1) = ((c + 1).min(w - 1), (r + 1).min(h - 1));
        let top = s(c, r) + (s(c1, r) - s(c, r)) * fx;
        let bottom = s(c, r1) + (s(c1, r1) - s(c, r1)) * fx;
        top + (bottom - top) * fz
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

/// Lays each district carve of terrain `rel` into `field`: every district
/// reads the terrain before any district.
pub(crate) fn apply(
    carves: &[DistrictCarve],
    rel: &str,
    field: &mut terrain::Field,
) -> Result<(), String> {
    let before = field.heights.clone();
    let (columns, rows) = (field.columns, field.rows);
    let spacing = [
        f64::from(field.size[0]) / f64::from(columns.max(2) - 1),
        f64::from(field.size[1]) / f64::from(rows.max(2) - 1),
    ];
    let grid = og_render_data::terrain_stamp::Grid {
        size: field.size.into(),
        columns,
        rows,
    };
    let (w, h) = (columns as usize, rows as usize);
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
    for carve in carves.iter().filter(|c| c.terrain == rel) {
        if !carve.depth.is_finite() || !carve.smooth.is_finite() {
            return Err("a district's depth and smooth must be finite".to_string());
        }
        let relief = Relief::new(&before, columns, rows, field.size, carve.smooth);
        let covered = mask(&carve.footprint);
        let road = mask(&carve.roadway);
        if !covered.iter().any(|&c| c) {
            return Err(format!(
                "the district covers no height samples of terrain `{rel}`"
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
                    -f64::from(carve.depth)
                } else {
                    f64::from((carve.kerb - 0.02).max(0.0))
                }
        };
        // Round it: level `shoulder` metres past its edge, then banked at
        // the section's slopes to meet the ground, fading out by `reach`.
        let s = &carve.section;
        let (shoulder, cut, fill) = (f64::from(s.shoulder), f64::from(s.cut), f64::from(s.fill));
        let round = f64::from(s.round).max(1e-3);
        let reach = f64::from(s.reach);
        let fade = round
            .max(2.0 * spacing[0].max(spacing[1]))
            .max(0.35 * reach);
        let mut out = field.heights.clone();
        for i in 0..w * h {
            if covered[i] {
                out[i] = level(i) as f32;
                continue;
            }
            if seed[i] == u32::MAX {
                continue;
            }
            let g = f64::from(field.heights[i]);
            let target = level(seed[i] as usize);
            let e = d2(i, seed[i]).sqrt() - shoulder;
            let (hi, lo) = (target + e.max(0.0) * cut, target - e.max(0.0) * fill);
            let mut v = g;
            if s.lower && v > hi {
                v = smin(v, hi, round);
            }
            if s.raise && v < lo {
                v = smax(v, lo, round);
            }
            if reach > 0.0 {
                let t = ((e - (reach - fade)) / fade).clamp(0.0, 1.0);
                v += (g - v) * t;
            }
            out[i] = v as f32;
        }
        // The banks painted with the carve's layer, by how far the ground
        // moved; the district's own ground is left to the terrain's.
        if let Some(layer) = carve.layer {
            let control = field.control.as_mut().ok_or_else(|| {
                format!("a district paints its banks with layer {layer}, but terrain `{rel}` has no materials stage or control maps")
            })?;
            let page = w * h;
            let pages = control.rgba.len() / (page * 4);
            if layer as usize >= pages * 4 {
                return Err(format!(
                    "a district paints its banks with layer {layer}; terrain `{rel}` has {} layers' control",
                    pages * 4
                ));
            }
            let mut rgba = control.rgba.to_vec();
            for i in 0..page {
                let moved = f64::from((out[i] - before[i]).abs());
                let wt = ((moved - 0.1) / 0.4).clamp(0.0, 1.0);
                if wt <= 0.0 || covered[i] {
                    continue;
                }
                for p in 0..pages {
                    for k in 0..4 {
                        let a = (p * page + i) * 4 + k;
                        let own = f64::from(rgba[a]) * (1.0 - wt);
                        let paint = if p * 4 + k == layer as usize {
                            255.0 * wt
                        } else {
                            0.0
                        };
                        rgba[a] = (own + paint).round() as u8;
                    }
                }
            }
            control.rgba = rgba.into();
        }
        field.heights = out;
    }
    Ok(())
}

/// The smooth minimum of `a` and `b` over `k` (Quilez's polynomial).
fn smin(a: f64, b: f64, k: f64) -> f64 {
    let h = (0.5 + 0.5 * (b - a) / k).clamp(0.0, 1.0);
    b + (a - b) * h - k * h * (1.0 - h)
}

fn smax(a: f64, b: f64, k: f64) -> f64 {
    -smin(-a, -b, k)
}
