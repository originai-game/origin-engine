//! Caves, arches and overhangs: signed-distance volumes carved into a
//! heightfield or added onto it, and the surface where they change it.
//!
//! **The model.** A [`Density`] is a 3D grid over a rectangle of the
//! heightfield's lattice that holds the ground's signed distance,
//! `y - h(x, z)`, which is negative in rock. Volume stages ([`tunnel`],
//! [`cave`] and [`arch`]) are plain functions. Each combines its own
//! signed distance into the grid by a smooth maximum (carve) or minimum
//! (add), using Quilez's polynomial smooth minimum. [`extract`] then finds
//! the surface by marching tetrahedra over the Kuhn split of each voxel
//! into six tetrahedra around its main diagonal. This is the narrow-band
//! form of the SDF terrains in UE5 voxel plugins and Enshrouded: the
//! heightfield stays the terrain, and voxels exist only where a volume
//! reaches.
//!
//! **Where the heightfield stays.** A lattice cell is *cut* when a volume
//! changed a voxel near its ground, within two layers of the cell's lowest
//! and highest heights. There the mesh replaces the heightfield, and
//! [`Surface::holes`] names the cell for the terrain's hole mask. In other
//! cells the mesh keeps only the surfaces a volume made, such as a cave
//! under intact ground or an arch's span, and drops the ground, which the
//! heightfield draws.
//!
//! **Why tetrahedra.** Surface nets and dual contouring place their
//! vertices inside voxels, so the border of their mesh cannot lie on the
//! heightfield's edges. Marching tetrahedra place vertices on grid edges.
//! Along a lattice line where the grid holds only the ground's distance,
//! every crossing lies on the heightfield's straight edge between two
//! samples, so the mesh and the ground meet on the same polyline. The Kuhn
//! split conforms across voxels and has no ambiguous cases, so the mesh is
//! watertight without marching cubes' face tables.
//!
//! **Seams and determinism.** A voxel's position comes from global integer
//! indices (lattice index times `subdivide`, and layer index times `step`),
//! and the heights between samples are the terrain sampler's triangles.
//! Two tiles that share a lattice line therefore compute the same samples,
//! crossings and triangles on it. Every operation is IEEE-exact (`+ - * /`,
//! `sqrt`, `min`, `max` and comparisons), the noise is og-core's
//! world-space fbm, vertices are keyed in a `BTreeMap`, and triangles are
//! emitted in grid order.

use std::collections::BTreeMap;

use og_core::noise::Fbm;

use og_core::hash::StableHasher;

use crate::graph::{self, Context, Layer, Reach, Stage};
use crate::region::{Field, Lattice, Region};

/// The most voxels one [`Density`] holds.
pub const MAX_VOXELS: u64 = 1 << 25;

/// Layers kept beyond the ground and the volumes, below and above, so
/// that the grid's top and bottom faces never cross a surface.
const MARGIN_LAYERS: f64 = 3.0;

/// The ground's signed distance over a rectangle of a heightfield, with
/// volumes combined into it.
#[derive(Clone, Debug)]
pub struct Density {
    pub lattice: Lattice,
    /// The heightfield samples it covers, with no halo. Its cells are the
    /// quads between them.
    pub region: Region,
    /// Voxels per lattice cell along x and z.
    pub subdivide: u32,
    /// Metres between layers.
    pub step: f64,
    /// Global index of the lowest layer: layer `k` stands at
    /// `(floor + k) · step` metres.
    pub floor: i64,
    pub layers: u32,
    /// The ground height under each column, row-major.
    ground: Vec<f32>,
    /// The ground's own signed distance at each voxel.
    terrain: Vec<f32>,
    /// The signed distance with the volumes, at each voxel: index
    /// `(z · columns + x) · layers + y`.
    pub value: Vec<f32>,
}

/// How far past a volume's surface its smooth combination can still move
/// the ground's zero crossing: the polynomial smooth minimum changes a
/// value by at most `blend / 4` and only where the two distances differ by
/// less than `blend`, so `1.25 · blend`; two is a margin.
fn reach(blend: f32) -> f64 {
    2.0 * f64::from(blend)
}

/// How a volume combines with the ground.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Op {
    Carve,
    Add,
}

/// The polynomial smooth minimum over `k` metres (Quilez 2013). It is
/// exactly `min(a, b)` where the two differ by `k` or more.
fn smin(a: f64, b: f64, k: f64) -> f64 {
    if k <= 0.0 {
        return a.min(b);
    }
    let h = (k - (a - b).abs()).max(0.0) / k;
    a.min(b) - h * h * k * 0.25
}

fn sub(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

fn dot(a: [f64; 3], b: [f64; 3]) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn length(a: [f64; 3]) -> f64 {
    dot(a, a).sqrt()
}

/// The distance from `p` to a chain of tubes through `points`, whose radius
/// runs linearly from each point's to the next one's.
fn chain(points: &[([f64; 3], f64)], p: [f64; 3]) -> f64 {
    if let [(a, r)] = points {
        return length(sub(p, *a)) - r;
    }
    let mut best = f64::INFINITY;
    for w in points.windows(2) {
        let ((a, ra), (b, rb)) = (w[0], w[1]);
        let ab = sub(b, a);
        let len2 = dot(ab, ab);
        let t = if len2 > 0.0 {
            (dot(sub(p, a), ab) / len2).clamp(0.0, 1.0)
        } else {
            0.0
        };
        let q = [a[0] + ab[0] * t, a[1] + ab[1] * t, a[2] + ab[2] * t];
        best = best.min(length(sub(p, q)) - (ra + (rb - ra) * t));
    }
    best
}

fn chain_bounds(points: &[([f64; 3], f64)], grow: f64) -> ([f64; 3], [f64; 3]) {
    let mut lo = [f64::INFINITY; 3];
    let mut hi = [f64::NEG_INFINITY; 3];
    for (p, r) in points {
        for a in 0..3 {
            lo[a] = lo[a].min(p[a] - r - grow);
            hi[a] = hi[a].max(p[a] + r + grow);
        }
    }
    (lo, hi)
}

/// A tunnel carved along a centre line, in the lattice's world frame.
#[derive(Clone, Debug, PartialEq)]
pub struct Tunnel {
    /// The centre line, at least one point.
    pub points: Vec<[f64; 3]>,
    /// The radius at each point in metres; the last one repeats.
    pub radius: Vec<f32>,
    /// Pass through the points on a uniform Catmull-Rom spline instead of
    /// straight segments.
    pub spline: bool,
    /// Metres over which it rounds into the ground.
    pub blend: f32,
}

/// Catmull-Rom segments per span of a spline tunnel.
const SPLINE_SEGMENTS: usize = 8;

impl Tunnel {
    fn centre(&self) -> Vec<([f64; 3], f64)> {
        let r = |i: usize| {
            f64::from(
                self.radius
                    .get(i)
                    .or(self.radius.last())
                    .copied()
                    .unwrap_or(0.0),
            )
        };
        let n = self.points.len();
        if !self.spline || n < 3 {
            return (0..n).map(|i| (self.points[i], r(i))).collect();
        }
        let at = |i: isize| self.points[i.clamp(0, n as isize - 1) as usize];
        let mut out = Vec::with_capacity((n - 1) * SPLINE_SEGMENTS + 1);
        for i in 0..n - 1 {
            let (p0, p1, p2, p3) = (
                at(i as isize - 1),
                at(i as isize),
                at(i as isize + 1),
                at(i as isize + 2),
            );
            for s in 0..SPLINE_SEGMENTS {
                let t = s as f64 / SPLINE_SEGMENTS as f64;
                let (t2, t3) = (t * t, t * t * t);
                let p = std::array::from_fn(|a| {
                    0.5 * (2.0 * p1[a]
                        + (p2[a] - p0[a]) * t
                        + (2.0 * p0[a] - 5.0 * p1[a] + 4.0 * p2[a] - p3[a]) * t2
                        + (3.0 * p1[a] - p0[a] - 3.0 * p2[a] + p3[a]) * t3)
                });
                out.push((p, r(i) + (r(i + 1) - r(i)) * t));
            }
        }
        out.push((self.points[n - 1], r(n - 1)));
        out
    }
}

/// Caves where 3D noise exceeds a threshold, inside a box, in the
/// lattice's world frame.
#[derive(Clone, Debug, PartialEq)]
pub struct Cave {
    pub min: [f64; 3],
    pub max: [f64; 3],
    /// World-space noise; `frequency` is in cycles per metre.
    pub fbm: Fbm,
    /// Rock is carved where the noise is above it.
    pub threshold: f32,
    /// Metres over which it rounds into the ground and the box's walls.
    pub blend: f32,
}

/// An arch of rock added between two feet, in the lattice's world frame:
/// a tube along a half ellipse whose feet sink into the ground.
#[derive(Clone, Debug, PartialEq)]
pub struct Arch {
    pub from: [f64; 3],
    pub to: [f64; 3],
    /// Metres from the feet's line to the top of the centre line.
    pub height: f32,
    /// The tube's radius in metres.
    pub radius: f32,
    /// Metres over which it rounds into the ground.
    pub blend: f32,
}

/// Segments along an arch's half ellipse.
const ARCH_SEGMENTS: usize = 32;

impl Arch {
    fn centre(&self) -> Vec<([f64; 3], f64)> {
        let r = f64::from(self.radius);
        let h = f64::from(self.height);
        let half = sub(self.to, self.from).map(|v| v * 0.5);
        let mid = [
            self.from[0] + half[0],
            self.from[1] + half[1],
            self.from[2] + half[2],
        ];
        let sunk = |p: [f64; 3]| ([p[0], p[1] - 2.0 * r, p[2]], r);
        let mut out = vec![sunk(self.from)];
        for i in 0..=ARCH_SEGMENTS {
            let u = -1.0 + 2.0 * i as f64 / ARCH_SEGMENTS as f64;
            let rise = h * (1.0 - u * u).max(0.0).sqrt();
            out.push((
                [
                    mid[0] + half[0] * u,
                    mid[1] + half[1] * u + rise,
                    mid[2] + half[2] * u,
                ],
                r,
            ));
        }
        out.push(sunk(self.to));
        out
    }
}

/// One volume stage, for callers that hold a list of them.
#[derive(Clone, Debug, PartialEq)]
pub enum Volume {
    Tunnel(Tunnel),
    Cave(Cave),
    Arch(Arch),
}

impl Volume {
    /// The box its signed distance can change, blend included.
    pub fn bounds(&self) -> ([f64; 3], [f64; 3]) {
        match self {
            Volume::Tunnel(t) => chain_bounds(&t.centre(), reach(t.blend)),
            Volume::Arch(a) => chain_bounds(&a.centre(), reach(a.blend)),
            Volume::Cave(c) => {
                let b = reach(c.blend);
                (c.min.map(|v| v - b), c.max.map(|v| v + b))
            }
        }
    }

    /// Combines it into `d`.
    pub fn apply(&self, d: &mut Density) {
        match self {
            Volume::Tunnel(t) => tunnel(d, t),
            Volume::Cave(c) => cave(d, c),
            Volume::Arch(a) => arch(d, a),
        }
    }
}

/// Carves `t` out of `d`.
pub fn tunnel(d: &mut Density, t: &Tunnel) {
    let centre = t.centre();
    if centre.is_empty() {
        return;
    }
    let (lo, hi) = chain_bounds(&centre, reach(t.blend));
    d.combine(lo, hi, Op::Carve, f64::from(t.blend), |p| chain(&centre, p));
}

/// Carves `c`'s caves out of `d`.
pub fn cave(d: &mut Density, c: &Cave) {
    let half = std::array::from_fn::<f64, 3, _>(|a| (c.max[a] - c.min[a]) * 0.5);
    let mid = std::array::from_fn::<f64, 3, _>(|a| c.min[a] + half[a]);
    // The noise's value over a metre: fbm rises by about two per period.
    let metres = 0.5 / f64::from(c.fbm.frequency).max(1e-9);
    let threshold = f64::from(c.threshold);
    let blend = f64::from(c.blend);
    let (lo, hi) = (
        c.min.map(|v| v - reach(c.blend)),
        c.max.map(|v| v + reach(c.blend)),
    );
    d.combine(lo, hi, Op::Carve, blend, |p| {
        let q = std::array::from_fn::<f64, 3, _>(|a| (p[a] - mid[a]).abs() - half[a]);
        let outside = length(q.map(|v| v.max(0.0)));
        let inside = q[0].max(q[1]).max(q[2]).min(0.0);
        let noise = (threshold - f64::from(c.fbm.at_world3(p[0], p[1], p[2]))) * metres;
        // Inside both the noise's caves and the box.
        -smin(-noise, -(outside + inside), blend)
    });
}

/// Adds `a`'s rock to `d`.
pub fn arch(d: &mut Density, a: &Arch) {
    let centre = a.centre();
    let (lo, hi) = chain_bounds(&centre, reach(a.blend));
    d.combine(lo, hi, Op::Add, f64::from(a.blend), |p| chain(&centre, p));
}

impl Density {
    /// The ground of `heights` over `region` (samples inside `heights`'s
    /// interior), `subdivide` voxels per cell along x and z, and layers
    /// `step` metres apart covering `y` (metres) and every height in it.
    pub fn new(
        lattice: Lattice,
        heights: &Field<f32>,
        region: Region,
        subdivide: u32,
        step: f64,
        y: [f64; 2],
    ) -> Result<Density, String> {
        if !(1..=8).contains(&subdivide) {
            return Err(format!("subdivide is 1 to 8, got {subdivide}"));
        }
        if !(step.is_finite() && step > 0.0) {
            return Err(format!(
                "the layer step must be finite and positive, got {step}"
            ));
        }
        let outer = heights.region;
        let h = i64::from(outer.halo);
        let inside = |a: usize| {
            region.start[a] >= outer.start[a] - h
                && region.start[a] + i64::from(region.size[a])
                    <= outer.start[a] + i64::from(outer.size[a]) + h
        };
        if region.size[0] < 2 || region.size[1] < 2 || !inside(0) || !inside(1) {
            return Err(
                "the density's region must be at least 2 × 2 samples of the heightfield".into(),
            );
        }
        let sample = |c: u32, r: u32| {
            let c = (region.start[0] - (outer.start[0] - h)) as usize + c as usize;
            let r = (region.start[1] - (outer.start[1] - h)) as usize + r as usize;
            heights.at(c, r)
        };
        let s = subdivide as usize;
        let columns = (region.size[0] as usize - 1) * s + 1;
        let rows = (region.size[1] as usize - 1) * s + 1;
        let mut ground = Vec::with_capacity(columns * rows);
        let (mut lo, mut hi) = (y[0], y[1]);
        for j in 0..rows {
            for i in 0..columns {
                let v = cell_height(&sample, region.size, s, i, j);
                lo = lo.min(f64::from(v));
                hi = hi.max(f64::from(v));
                ground.push(v);
            }
        }
        if !(lo.is_finite() && hi.is_finite()) {
            return Err("the heights and the volumes' range must be finite".into());
        }
        let floor = (lo / step).floor() as i64 - MARGIN_LAYERS as i64;
        let top = (hi / step).ceil() as i64 + MARGIN_LAYERS as i64;
        let layers = (top - floor + 1) as u64;
        let voxels = layers * (columns * rows) as u64;
        if voxels > MAX_VOXELS {
            return Err(format!(
                "the volumes reach {columns} × {rows} × {layers} voxels, more than {MAX_VOXELS}: use a larger step, a smaller subdivide or smaller volumes"
            ));
        }
        let layers = layers as u32;
        let mut terrain = Vec::with_capacity(voxels as usize);
        for g in &ground {
            for k in 0..layers {
                terrain.push(((floor + i64::from(k)) as f64 * step - f64::from(*g)) as f32);
            }
        }
        Ok(Density {
            lattice,
            region,
            subdivide,
            step,
            floor,
            layers,
            ground,
            value: terrain.clone(),
            terrain,
        })
    }

    /// Voxel columns along x.
    pub fn columns(&self) -> usize {
        (self.region.size[0] as usize - 1) * self.subdivide as usize + 1
    }

    /// Voxel columns along z.
    pub fn rows(&self) -> usize {
        (self.region.size[1] as usize - 1) * self.subdivide as usize + 1
    }

    fn index(&self, i: usize, j: usize, k: usize) -> usize {
        (j * self.columns() + i) * self.layers as usize + k
    }

    /// The world position of voxel column `i` along `axis` (0: x, 1: z),
    /// from its global index alone.
    fn along(&self, axis: usize, i: usize) -> f64 {
        let s = i64::from(self.subdivide);
        (self.region.start[axis] * s + i as i64) as f64 * self.lattice.spacing[axis] / s as f64
    }

    fn height(&self, k: usize) -> f64 {
        (self.floor + k as i64) as f64 * self.step
    }

    fn position(&self, i: usize, j: usize, k: usize) -> [f64; 3] {
        [self.along(0, i), self.height(k), self.along(1, j)]
    }

    /// The voxel index range `[first, last]` inside `lo..=hi` metres along
    /// one axis, given a position function, or `None`.
    fn span(
        &self,
        n: usize,
        at: impl Fn(usize) -> f64,
        lo: f64,
        hi: f64,
    ) -> Option<(usize, usize)> {
        let first = (0..n).find(|&i| at(i) >= lo)?;
        let last = (first..n).rev().find(|&i| at(i) <= hi)?;
        Some((first, last))
    }

    fn combine(
        &mut self,
        lo: [f64; 3],
        hi: [f64; 3],
        op: Op,
        blend: f64,
        sdf: impl Fn([f64; 3]) -> f64,
    ) {
        let (Some((i0, i1)), Some((j0, j1)), Some((k0, k1))) = (
            self.span(self.columns(), |i| self.along(0, i), lo[0], hi[0]),
            self.span(self.rows(), |j| self.along(1, j), lo[2], hi[2]),
            self.span(self.layers as usize, |k| self.height(k), lo[1], hi[1]),
        ) else {
            return;
        };
        for j in j0..=j1 {
            for i in i0..=i1 {
                for k in k0..=k1 {
                    let at = self.index(i, j, k);
                    let s = f64::from(self.value[at]);
                    let v = sdf(self.position(i, j, k));
                    let out = match op {
                        Op::Carve => -smin(-s, v, blend),
                        Op::Add => smin(s, v, blend),
                    };
                    self.value[at] = out as f32;
                }
            }
        }
    }
}

/// The terrain sampler's height at sub-column `(i, j)` of a region's
/// samples: on a cell's border the line between that side's two samples,
/// inside it the triangle the heightfield splits the cell into
/// (`og_render_data::terrain::TerrainSampler::height`).
fn cell_height(
    sample: &impl Fn(u32, u32) -> f32,
    size: [u32; 2],
    s: usize,
    i: usize,
    j: usize,
) -> f32 {
    let (c, fx) = cell_and_fraction(i, s, size[0]);
    let (r, fy) = cell_and_fraction(j, s, size[1]);
    let (h00, h10, h01, h11) = (
        sample(c, r),
        sample(c + 1, r),
        sample(c, r + 1),
        sample(c + 1, r + 1),
    );
    let side = |a: f32, b: f32, t: f32| a * (1.0 - t) + b * t;
    match (fx, fy) {
        (0.0, _) => return side(h00, h01, fy),
        (1.0, _) => return side(h10, h11, fy),
        (_, 0.0) => return side(h00, h10, fx),
        (_, 1.0) => return side(h01, h11, fx),
        _ => {}
    }
    if !og_core::math::heightfield_zigzag(h00, h10, h01, h11) {
        if fx + fy <= 1.0 {
            h00 + (h10 - h00) * fx + (h01 - h00) * fy
        } else {
            h11 + (h01 - h11) * (1.0 - fx) + (h10 - h11) * (1.0 - fy)
        }
    } else if fy >= fx {
        h00 + (h11 - h01) * fx + (h01 - h00) * fy
    } else {
        h00 + (h10 - h00) * fx + (h11 - h10) * fy
    }
}

fn cell_and_fraction(i: usize, s: usize, samples: u32) -> (u32, f32) {
    let last = samples as usize - 2;
    let c = (i / s).min(last);
    (c as u32, (i - c * s) as f32 / s as f32)
}

/// A density's surface in the lattice's world frame, and the cells where
/// it replaces the heightfield.
#[derive(Clone, Debug, PartialEq)]
pub struct Surface {
    pub positions: Vec<[f64; 3]>,
    /// Unit normals, pointing out of the rock.
    pub normals: Vec<[f32; 3]>,
    /// Counter-clockwise triangles seen from outside the rock.
    pub indices: Vec<u32>,
    /// One value per cell of the density's region: the cell whose -x, -z
    /// corner is sample `start + (c, r)`. 1 where the mesh replaces the
    /// heightfield, else 0.
    pub holes: Field<u8>,
}

/// The six tetrahedra of the Kuhn split of a voxel, by corner (bit 0: +x,
/// bit 1: +y, bit 2: +z), each running from corner 0 to corner 7.
const KUHN: [[usize; 4]; 6] = [
    [0, 1, 3, 7],
    [0, 1, 5, 7],
    [0, 2, 3, 7],
    [0, 2, 6, 7],
    [0, 4, 5, 7],
    [0, 4, 6, 7],
];

/// The edge directions of the Kuhn split, by the corner bits they add.
fn direction(bits: usize) -> u64 {
    match bits {
        1 => 0,
        2 => 1,
        4 => 2,
        3 => 3,
        5 => 4,
        6 => 5,
        _ => 6,
    }
}

/// The surface of `d` inside `emit`, and the cells of `d` where it
/// replaces the heightfield. `emit` is a rectangle of lattice samples (no
/// halo) whose cells get triangles; `d`'s columns past it only make the
/// normals on its edge agree with a neighbour's.
pub fn extract(d: &Density, emit: Region) -> Surface {
    let (nx, nz, ny) = (d.columns(), d.rows(), d.layers as usize);
    let s = d.subdivide as usize;
    let cells = [d.region.size[0] - 1, d.region.size[1] - 1];
    let modified = |at: usize| d.value[at] != d.terrain[at];

    // A cell is cut when a voxel within two layers of its ground changed.
    let holes = Field::from_fn(
        Region {
            start: d.region.start,
            size: cells,
            halo: 0,
        },
        |c, r| {
            let (is, js) = (c * s..=(c + 1) * s, r * s..=(r + 1) * s);
            let (mut lo, mut hi) = (f64::INFINITY, f64::NEG_INFINITY);
            for j in js.clone() {
                for i in is.clone() {
                    let g = f64::from(d.ground[j * nx + i]);
                    lo = lo.min(g);
                    hi = hi.max(g);
                }
            }
            let k0 = (((lo / d.step).floor() as i64 - 2 - d.floor).max(0) as usize).min(ny - 1);
            let k1 = (((hi / d.step).ceil() as i64 + 2 - d.floor).max(0) as usize).min(ny - 1);
            let cut = js
                .flat_map(|j| is.clone().map(move |i| (i, j)))
                .any(|(i, j)| (k0..=k1).any(|k| modified(d.index(i, j, k))));
            u8::from(cut)
        },
    );

    let spacing = [
        d.lattice.spacing[0] / s as f64,
        d.step,
        d.lattice.spacing[1] / s as f64,
    ];
    let gradient = |i: usize, j: usize, k: usize| -> [f64; 3] {
        let v = |i: usize, j: usize, k: usize| f64::from(d.value[d.index(i, j, k)]);
        let diff = |a: f64, b: f64, n: usize, h: f64| (b - a) / (n as f64 * h);
        let (il, ih) = (i.saturating_sub(1), (i + 1).min(nx - 1));
        let (kl, kh) = (k.saturating_sub(1), (k + 1).min(ny - 1));
        let (jl, jh) = (j.saturating_sub(1), (j + 1).min(nz - 1));
        [
            diff(v(il, j, k), v(ih, j, k), ih - il, spacing[0]),
            diff(v(i, j, kl), v(i, j, kh), kh - kl, spacing[1]),
            diff(v(i, jl, k), v(i, jh, k), jh - jl, spacing[2]),
        ]
    };

    let mut positions = Vec::new();
    let mut normals = Vec::new();
    let mut indices = Vec::new();
    let mut edges: BTreeMap<u64, u32> = BTreeMap::new();
    let corner = |i: usize, j: usize, k: usize, c: usize| {
        (i + (c & 1), j + ((c >> 2) & 1), k + ((c >> 1) & 1))
    };
    let voxels = |axis: usize| {
        let from = (emit.start[axis] - d.region.start[axis]).max(0) as usize * s;
        let to = (emit.start[axis] + i64::from(emit.size[axis]) - 1 - d.region.start[axis]).max(0)
            as usize
            * s;
        from..to.min(if axis == 0 { nx - 1 } else { nz - 1 })
    };
    for j in voxels(1) {
        for i in voxels(0) {
            let cut = holes.at(
                (i / s).min(cells[0] as usize - 1),
                (j / s).min(cells[1] as usize - 1),
            ) != 0;
            for k in 0..ny - 1 {
                let at: [usize; 8] = std::array::from_fn(|c| {
                    let (a, b, l) = corner(i, j, k, c);
                    d.index(a, b, l)
                });
                // A corner exactly on the surface counts as air a micrometre
                // out, so every crossing lies strictly inside its edge: at a
                // zero corner the edges around it would make coincident but
                // distinct vertices, and the mesh would open there.
                let value = at.map(|a| match d.value[a] {
                    0.0 => 1e-6,
                    v => v,
                });
                let inside = value.map(|v| v < 0.0);
                if inside.iter().all(|&x| x) || inside.iter().all(|&x| !x) {
                    continue;
                }
                if !cut && !at.iter().any(|&a| modified(a)) {
                    continue;
                }
                for tet in KUHN {
                    let (rock, air): (Vec<usize>, Vec<usize>) =
                        tet.iter().partition(|&&c| inside[c]);
                    if rock.is_empty() || air.is_empty() {
                        continue;
                    }
                    let mut vertex = |a: usize, b: usize| -> u32 {
                        let (lo, hi) = if a < b { (a, b) } else { (b, a) };
                        let key = at[lo] as u64 * 7 + direction(lo ^ hi);
                        *edges.entry(key).or_insert_with(|| {
                            let (pa, pb) = (corner(i, j, k, lo), corner(i, j, k, hi));
                            let (qa, qb) =
                                (d.position(pa.0, pa.1, pa.2), d.position(pb.0, pb.1, pb.2));
                            let (va, vb) = (f64::from(value[lo]), f64::from(value[hi]));
                            let t = va / (va - vb);
                            positions.push(std::array::from_fn(|x| qa[x] + (qb[x] - qa[x]) * t));
                            let (ga, gb) = (gradient(pa.0, pa.1, pa.2), gradient(pb.0, pb.1, pb.2));
                            let n: [f64; 3] = std::array::from_fn(|x| ga[x] + (gb[x] - ga[x]) * t);
                            let l = length(n);
                            normals.push(if l > 0.0 {
                                n.map(|v| (v / l) as f32)
                            } else {
                                [0.0, 1.0, 0.0]
                            });
                            (positions.len() - 1) as u32
                        })
                    };
                    let triangles: Vec<[u32; 3]> = match (rock.as_slice(), air.as_slice()) {
                        ([a], [b, c, e]) | ([b, c, e], [a]) => {
                            vec![[vertex(*a, *b), vertex(*a, *c), vertex(*a, *e)]]
                        }
                        ([a, b], [c, e]) => {
                            let (ac, ae, be, bc) = (
                                vertex(*a, *c),
                                vertex(*a, *e),
                                vertex(*b, *e),
                                vertex(*b, *c),
                            );
                            vec![[ac, ae, be], [ac, be, bc]]
                        }
                        _ => unreachable!("a tetrahedron has four corners"),
                    };
                    // Out of the rock: towards the air corners' centre.
                    let centre = |cs: &[usize]| -> [f64; 3] {
                        let mut m = [0.0; 3];
                        for &c in cs {
                            let p = corner(i, j, k, c);
                            let q = d.position(p.0, p.1, p.2);
                            for x in 0..3 {
                                m[x] += q[x] / cs.len() as f64;
                            }
                        }
                        m
                    };
                    let out = sub(centre(&air), centre(&rock));
                    for [a, b, c] in triangles {
                        if a == b || b == c || a == c {
                            continue;
                        }
                        let (pa, pb, pc) = (
                            positions[a as usize],
                            positions[b as usize],
                            positions[c as usize],
                        );
                        let (u, v) = (sub(pb, pa), sub(pc, pa));
                        let n = [
                            u[1] * v[2] - u[2] * v[1],
                            u[2] * v[0] - u[0] * v[2],
                            u[0] * v[1] - u[1] * v[0],
                        ];
                        let side = dot(n, out);
                        if side == 0.0 {
                            continue;
                        }
                        if side > 0.0 {
                            indices.extend([a, b, c]);
                        } else {
                            indices.extend([a, c, b]);
                        }
                    }
                }
            }
        }
    }
    Surface {
        positions,
        normals,
        indices,
        holes,
    }
}

/// Applies `volumes` in order over the part of `heights` they reach and
/// extracts the surface inside `emit` (lattice samples, no halo): the
/// density covers the volumes' boxes and two cells around them, clipped to
/// `heights` with its halo. `None` when no volume reaches the heightfield.
pub fn carve(
    lattice: &Lattice,
    heights: &Field<f32>,
    volumes: &[Volume],
    subdivide: u32,
    step: f64,
    emit: Region,
) -> Result<Option<Surface>, String> {
    let (mut lo, mut hi) = ([f64::INFINITY; 3], [f64::NEG_INFINITY; 3]);
    for v in volumes {
        let (a, b) = v.bounds();
        if !a.iter().chain(&b).all(|x| x.is_finite()) {
            return Err("a volume's points and sizes must be finite".into());
        }
        for x in 0..3 {
            lo[x] = lo[x].min(a[x]);
            hi[x] = hi[x].max(b[x]);
        }
    }
    if volumes.is_empty() {
        return Ok(None);
    }
    let outer = heights.region;
    let h = i64::from(outer.halo);
    let first = [outer.start[0] - h, outer.start[1] - h];
    let last = [
        outer.start[0] + i64::from(outer.size[0]) - 1 + h,
        outer.start[1] + i64::from(outer.size[1]) - 1 + h,
    ];
    let index = |axis: usize, m: f64, up: bool| {
        let v = m / lattice.spacing[axis];
        let v = if up { v.ceil() } else { v.floor() } as i64;
        v + if up { 2 } else { -2 }
    };
    let start = [
        index(0, lo[0], false).max(first[0]),
        index(1, lo[2], false).max(first[1]),
    ];
    let end = [
        index(0, hi[0], true).min(last[0]),
        index(1, hi[2], true).min(last[1]),
    ];
    if end[0] - start[0] < 1 || end[1] - start[1] < 1 {
        return Ok(None);
    }
    let region = Region {
        start,
        size: [
            (end[0] - start[0] + 1) as u32,
            (end[1] - start[1] + 1) as u32,
        ],
        halo: 0,
    };
    let mut d = Density::new(*lattice, heights, region, subdivide, step, [lo[1], hi[1]])?;
    for v in volumes {
        v.apply(&mut d);
    }
    Ok(Some(extract(&d, emit)))
}

impl Volume {
    fn hash(&self, h: &mut StableHasher) {
        let f64s =
            |h: &mut StableHasher, v: &[f64]| v.iter().for_each(|x| h.write_u64(x.to_bits()));
        match self {
            Volume::Tunnel(t) => {
                h.write_str("tunnel");
                h.write_u32(t.points.len() as u32);
                t.points.iter().for_each(|p| f64s(h, p));
                h.write_u32(t.radius.len() as u32);
                t.radius.iter().for_each(|r| h.write_u32(r.to_bits()));
                h.write_u32(u32::from(t.spline));
                h.write_u32(t.blend.to_bits());
            }
            Volume::Cave(c) => {
                h.write_str("cave");
                f64s(h, &c.min);
                f64s(h, &c.max);
                h.write_str(&format!("{:?}", c.fbm.kind));
                h.write_u32(c.fbm.seed);
                h.write_u32(c.fbm.octaves);
                for v in [
                    c.fbm.frequency,
                    c.fbm.lacunarity,
                    c.fbm.gain,
                    c.threshold,
                    c.blend,
                ] {
                    h.write_u32(v.to_bits());
                }
            }
            Volume::Arch(a) => {
                h.write_str("arch");
                f64s(h, &a.from);
                f64s(h, &a.to);
                for v in [a.height, a.radius, a.blend] {
                    h.write_u32(v.to_bits());
                }
            }
        }
    }
}

/// The volume stage: `volumes` carved into or added onto `height`, in
/// order. It writes `holes`, one byte per cell of its region (1 where the
/// mesh replaces the ground), and `mesh`, the surface over its region's
/// interior. It reads one sample of halo so the normals on a shared edge
/// are the neighbour's.
#[derive(Clone, Debug, PartialEq)]
pub struct Volumes {
    pub volumes: Vec<Volume>,
    /// Voxels per lattice cell along x and z, 1 to 8.
    pub subdivide: u32,
    /// Metres between voxel layers.
    pub step: f64,
}

impl Stage for Volumes {
    fn kind(&self) -> &'static str {
        "volumes"
    }

    fn reads(&self) -> &'static [&'static str] {
        &["height"]
    }

    fn writes(&self) -> &'static [&'static str] {
        &["holes", "mesh"]
    }

    fn reach(&self) -> Reach {
        Reach::Local(1)
    }

    fn params(&self, h: &mut StableHasher) {
        h.write_u32(self.volumes.len() as u32);
        self.volumes.iter().for_each(|v| v.hash(h));
        h.write_u32(self.subdivide);
        h.write_u64(self.step.to_bits());
    }

    fn run(&self, cx: &Context, inputs: &[&Layer]) -> Result<Vec<Layer>, String> {
        let heights = inputs[0].f32()?;
        let r = cx.region;
        let cells = Region {
            size: [r.size[0].saturating_sub(1), r.size[1].saturating_sub(1)],
            ..r
        };
        let mut holes = Field::from_fn(cells, |_, _| 0u8);
        let surface = carve(
            cx.lattice,
            heights,
            &self.volumes,
            self.subdivide,
            self.step,
            r.with_halo(0),
        )?;
        let Some(surface) = surface else {
            return Ok(vec![Layer::U8(holes), Layer::Mesh(graph::Mesh::default())]);
        };
        // The density's cells into the region's, its halo included.
        let (from, (w, h)) = (cells.index(0, 0), (cells.columns(), cells.rows()));
        let s = surface.holes.region;
        for y in 0..s.rows() {
            for x in 0..s.columns() {
                let [c, row] = s.index(x, y);
                let (c, row) = (c - from[0], row - from[1]);
                if (0..w as i64).contains(&c) && (0..h as i64).contains(&row) {
                    holes.data[row as usize * w + c as usize] = surface.holes.at(x, y);
                }
            }
        }
        Ok(vec![
            Layer::U8(holes),
            Layer::Mesh(graph::Mesh {
                positions: surface.positions,
                normals: surface.normals,
                indices: surface.indices,
            }),
        ])
    }
}
