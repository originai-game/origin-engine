//! A district on its terrain's relief. Its streets, pavements and lots
//! follow the terrain before any district, smoothed ([`Relief`]); the
//! terrain takes that relief inside the district, lowered under its
//! roadways, and og-worldgen's spline conform banks it into the ground
//! round the district's outline.

use glam::{DVec2, Vec3};
use og_shape::generators::{
    earcut::earcut,
    layout::{Layout, Poly, Region as Area},
};
use og_worldgen::spline::{self, Line, Section, Station};
use og_worldgen::{Field, Lattice, Region};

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
    /// Closed outlines its banks run round.
    pub outlines: Vec<Vec<DVec2>>,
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
        h.write_u64(self.outlines.len() as u64);
        for o in &self.outlines {
            h.write_u64(o.len() as u64);
            for p in o {
                h.write_u64(p.x.to_bits());
                h.write_u64(p.y.to_bits());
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

pub(super) fn carve(d: &District, plan: &Layout, on: &OnTerrain) -> DistrictCarve {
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
    // An area's footprint is its region; a district along a street covers
    // its roadway and the blocks lining it.
    let mut footprint = ground.clone();
    if matches!(d.region, Area::Along { .. }) {
        footprint.extend(plan.blocks.iter().map(|b| b.poly.points.clone()));
    }
    DistrictCarve {
        terrain: on.id.clone(),
        depth: on.depth,
        smooth: on.smooth,
        section: on.section,
        layer: on.layer,
        kerb: d.kerb as f32,
        roadway: triangles(&pieces.into_iter().map(|p| p.points).collect::<Vec<_>>()),
        footprint: triangles(&footprint),
        outlines: footprint,
    }
}

/// A closed outline as a line at the relief's heights, on `lattice`'s
/// frame (`half` from the terrain's centre to its corner), a station every
/// `step` metres.
fn outline(points: &[DVec2], relief: &Relief, half: DVec2, step: f64) -> Option<Line> {
    if points.len() < 3 {
        return None;
    }
    let mut at: Vec<DVec2> = Vec::new();
    for i in 0..points.len() {
        let (a, b) = (points[i], points[(i + 1) % points.len()]);
        let n = (a.distance(b) / step).ceil().max(1.0) as usize;
        at.extend((0..n).map(|k| a + (b - a) * (k as f64 / n as f64)));
    }
    at.push(at[0]);
    let n = at.len();
    let mut distance = 0.0;
    let stations = (0..n)
        .map(|i| {
            if i > 0 {
                distance += at[i].distance(at[i - 1]);
            }
            let (a, b) = (at[i.saturating_sub(1)], at[(i + 1).min(n - 1)]);
            let f = (b - a).normalize_or(DVec2::X);
            let p = at[i] + half;
            Station {
                at: [p.x, relief.at(at[i]), p.y],
                forward: [f.x, f.y],
                distance,
            }
        })
        .collect();
    Some(Line::from_stations(stations))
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
    let half = DVec2::new(f64::from(field.size[0]), f64::from(field.size[1])) * 0.5;
    let grid = og_render_data::terrain_stamp::Grid {
        size: field.size.into(),
        columns,
        rows,
    };
    for carve in carves.iter().filter(|c| c.terrain == rel) {
        if !carve.depth.is_finite() || !carve.smooth.is_finite() {
            return Err("a district's depth and smooth must be finite".to_string());
        }
        let relief = Relief::new(&before, columns, rows, field.size, carve.smooth);
        let lattice = Lattice { spacing };
        let mut heights = Field {
            region: Region {
                start: [0, 0],
                size: [columns, rows],
                halo: 0,
            },
            data: std::mem::take(&mut field.heights),
        };
        // The banks: the outline level with the relief, its ground banked
        // to meet the terrain round it.
        let section = Section {
            width: 1e-3,
            depth: 0.0,
            ..carve.section
        };
        let step = spacing[0].min(spacing[1]);
        for o in &carve.outlines {
            if let Some(line) = outline(o, &relief, half, step) {
                spline::conform(&lattice, &mut heights, None, &line, &section, &[])?;
            }
        }
        // The banks painted with the carve's layer, by how far the ground
        // moved; the district's own ground is left to the terrain's.
        let banked = heights.data;
        let footprint = og_render_data::terrain_stamp::underside(grid, &carve.footprint, false);
        let inside = |c: u32, r: u32| {
            footprint
                .as_ref()
                .is_some_and(|&([fc, fr, fw, fh], ref v)| {
                    c >= fc
                        && c < fc + fw
                        && r >= fr
                        && r < fr + fh
                        && v[((r - fr) * fw + c - fc) as usize].is_finite()
                })
        };
        if let Some(layer) = carve.layer {
            let control = field.control.as_mut().ok_or_else(|| {
                format!("a district paints its banks with layer {layer}, but terrain `{rel}` has no materials stage or control maps")
            })?;
            let page = (columns * rows) as usize;
            let pages = control.rgba.len() / (page * 4);
            if layer as usize >= pages * 4 {
                return Err(format!(
                    "a district paints its banks with layer {layer}; terrain `{rel}` has {} layers' control",
                    pages * 4
                ));
            }
            let mut rgba = control.rgba.to_vec();
            for r in 0..rows {
                for c in 0..columns {
                    let i = (r * columns + c) as usize;
                    let moved = f64::from((banked[i] - before[i]).abs());
                    let w = ((moved - 0.1) / 0.4).clamp(0.0, 1.0);
                    if w <= 0.0 || inside(c, r) {
                        continue;
                    }
                    for p in 0..pages {
                        for k in 0..4 {
                            let at = (p * page + i) * 4 + k;
                            let own = f64::from(rgba[at]) * (1.0 - w);
                            let paint = if p * 4 + k == layer as usize {
                                255.0 * w
                            } else {
                                0.0
                            };
                            rgba[at] = (own + paint).round() as u8;
                        }
                    }
                }
            }
            control.rgba = rgba.into();
        }
        field.heights = banked;
        // Inside: the relief, below the roadways by `depth`; the blocks'
        // yards, which the terrain draws, 2 cm under their pavements.
        let Some(([c0, r0, w, _], covered)) =
            og_render_data::terrain_stamp::underside(grid, &carve.footprint, false)
        else {
            return Err(format!(
                "the district covers no height samples of terrain `{rel}`"
            ));
        };
        let road = og_render_data::terrain_stamp::underside(grid, &carve.roadway, false);
        for (i, y) in covered.iter().enumerate() {
            if !y.is_finite() {
                continue;
            }
            let (c, r) = (c0 + i as u32 % w, r0 + i as u32 / w);
            let at = (r * columns + c) as usize;
            let lowered = road.as_ref().is_some_and(|&([rc, rr, rw, rh], ref v)| {
                c >= rc
                    && c < rc + rw
                    && r >= rr
                    && r < rr + rh
                    && v[((r - rr) * rw + c - rc) as usize].is_finite()
            });
            field.heights[at] = relief.heights[at]
                + if lowered {
                    -carve.depth
                } else {
                    (carve.kerb - 0.02).max(0.0)
                };
        }
    }
    Ok(())
}
