//! What every prop is put together from: boards, turned and bent members,
//! slabs cut to an outline, cushions and sheets, each in a slot of the
//! prop's materials and on what moves. Every shape goes through [`Maker::skin`],
//! which lays the grain, eases the edges and shades them, so how a prop is
//! made is decided in one place.

use super::{
    Collider, Lamp, Move, Part, Shape, Solid, Spot, Use,
    stuff::{MAIN, Slot, TRIM},
};
use crate::generators::shape::triangulate_shape;
use crate::generators::{Mesh, normalize};
use glam::{DMat3, DMat4, DVec2, DVec3};
use og_core::form::Form;
use og_core::hash::splitmix64_next;
use og_core::math::double;
use std::collections::BTreeMap;

/// Two faces this far apart (its cosine) still shade as one: an eased edge
/// rounds into both faces beside it, a corner of a box does not.
const CREASE: f64 = 0.45;

/// How a member's texture lies: the grain runs along v.
#[derive(Clone, Copy, PartialEq)]
pub enum Grain {
    /// Along the rings, u round them.
    Rings,
    /// Along this axis of the member's own frame, laid from the side each
    /// face looks to.
    Axis(DVec3),
}

/// A place in the prop: rows of helpers over a matrix.
#[derive(Clone, Copy)]
pub struct At(pub DMat4);

pub fn at(x: f64, y: f64, z: f64) -> At {
    At(DMat4::from_translation(DVec3::new(x, y, z)))
}

impl At {
    pub fn go(self, x: f64, y: f64, z: f64) -> At {
        At(self.0 * DMat4::from_translation(DVec3::new(x, y, z)))
    }

    /// Turned about an axis of its own by `angle` radians.
    pub fn turn(self, axis: DVec3, angle: f64) -> At {
        let (s, c) = double::sin_cos(angle);
        let (x, y, z) = (axis.x, axis.y, axis.z);
        let t = 1.0 - c;
        At(self.0
            * DMat4::from_mat3(DMat3::from_cols(
                DVec3::new(t * x * x + c, t * x * y + s * z, t * x * z - s * y),
                DVec3::new(t * x * y - s * z, t * y * y + c, t * y * z + s * x),
                DVec3::new(t * x * z + s * y, t * y * z - s * x, t * z * z + c),
            )))
    }

    pub fn yaw(self, angle: f64) -> At {
        self.turn(DVec3::Y, angle)
    }

    pub fn pitch(self, angle: f64) -> At {
        self.turn(DVec3::X, angle)
    }

    pub fn roll(self, angle: f64) -> At {
        self.turn(DVec3::Z, angle)
    }

    pub fn point(&self, p: DVec3) -> DVec3 {
        self.0.transform_point3(p)
    }
}

/// `n` points of a circle of radius `r`, counter-clockwise.
pub fn circle(r: f64, n: usize) -> Vec<DVec2> {
    oval(DVec2::splat(r), n)
}

pub fn oval(r: DVec2, n: usize) -> Vec<DVec2> {
    (0..n)
        .map(|i| {
            let (s, c) = double::sin_cos(double::TAU * i as f64 / n as f64);
            DVec2::new(c * r.x, s * r.y)
        })
        .collect()
}

/// A rectangle about the middle, its corners rounded by `r` in `n` steps
/// (1: cut straight), counter-clockwise.
pub fn rounded(half: DVec2, r: f64, n: usize) -> Vec<DVec2> {
    let r = r.min(half.x * 0.999).min(half.y * 0.999);
    if r <= 1e-6 {
        return vec![
            DVec2::new(half.x, -half.y),
            half,
            DVec2::new(-half.x, half.y),
            -half,
        ];
    }
    let mut out = Vec::with_capacity(4 * (n + 1));
    for (k, (sx, sy)) in [(1.0, -1.0), (1.0, 1.0), (-1.0, 1.0), (-1.0, -1.0)]
        .into_iter()
        .enumerate()
    {
        let c = DVec2::new(sx * (half.x - r), sy * (half.y - r));
        for i in 0..=n {
            let a = double::FRAC_PI_2 * (k as f64 - 1.0 + i as f64 / n as f64);
            let (s, cs) = double::sin_cos(a);
            out.push(c + DVec2::new(cs, s) * r);
        }
    }
    out
}

/// A convex outline moved in by `d` all round.
pub fn inset(outline: &[DVec2], d: f64) -> Vec<DVec2> {
    let n = outline.len();
    (0..n)
        .map(|i| {
            let (a, b, c) = (outline[(i + n - 1) % n], outline[i], outline[(i + 1) % n]);
            let (u, v) = ((b - a).normalize_or_zero(), (c - b).normalize_or_zero());
            // The sum of the two inward normals, long enough to clear both.
            let m = u.perp() + v.perp();
            let l = m.length_squared();
            if l < 1e-9 {
                b
            } else {
                b + m * (2.0 * d / l).min(4.0 * d)
            }
        })
        .collect()
}

/// What of a convex outline lies between `lo` and `hi` along y.
fn strip(outline: &[DVec2], lo: f64, hi: f64) -> Vec<DVec2> {
    let cut = |poly: Vec<DVec2>, keep: &dyn Fn(DVec2) -> f64| -> Vec<DVec2> {
        let n = poly.len();
        let mut out = Vec::new();
        for i in 0..n {
            let (a, b) = (poly[i], poly[(i + 1) % n]);
            let (da, db) = (keep(a), keep(b));
            if da >= 0.0 {
                out.push(a);
            }
            if (da > 0.0 && db < 0.0) || (da < 0.0 && db > 0.0) {
                out.push(a + (b - a) * (da / (da - db)));
            }
        }
        out.dedup_by(|a, b| (*a - *b).length_squared() < 1e-12);
        while out.len() > 1 && (out[0] - out[out.len() - 1]).length_squared() < 1e-12 {
            out.pop();
        }
        out
    };
    cut(cut(outline.to_vec(), &|p| p.y - lo), &|p| hi - p.y)
}

/// A draw as 0 to 1.
fn share(v: u64) -> f64 {
    (v >> 11) as f64 / (1u64 << 53) as f64
}

/// A triangle of a skin: where its texture lies, and its colour.
struct Face {
    slot: Slot,
    p: [DVec3; 3],
    uv: [DVec2; 3],
    normal: DVec3,
    area: f64,
    color: DVec3,
}

impl Face {
    /// None where it has no area; `uv` is asked for by corner and normal.
    fn new(
        slot: Slot,
        p: [DVec3; 3],
        color: DVec3,
        uv: impl Fn(usize, DVec3) -> DVec2,
    ) -> Option<Self> {
        let c = (p[1] - p[0]).cross(p[2] - p[0]);
        let area = c.length();
        let normal = c / area;
        (area >= 1e-14).then(|| Face {
            slot,
            p,
            uv: [0, 1, 2].map(|i| uv(i, normal)),
            normal,
            area,
            color,
        })
    }
}

/// Rows of as many points each, and the slot and colour of the quad after
/// row i and column j.
pub struct Grid<'a> {
    pub points: &'a [Vec<DVec3>],
    pub face: &'a dyn Fn(usize, usize) -> (Slot, DVec3),
}

pub struct Maker {
    /// Draws what is made.
    rng: u64,
    /// Draws each member's tone and where its texture starts, apart from
    /// `rng`: a coarser level leaves members out and is still the same prop.
    tones: u64,
    /// Segments round what is round, over the usual.
    pub detail: f64,
    pub wear: f64,
    /// The edge a sawn or cast member is eased by.
    pub ease: f64,
    /// How far a member strays from true, in radians and shares of itself.
    pub rough: f64,
    /// The colour of the members added now, over their slot's.
    pub tint: DVec3,
    /// The members added now are too fine for a coarse level.
    small: bool,
    /// Members shorter than this many metres are left out.
    pub least: f64,
    /// The style's shape language.
    pub form: Form,
    /// Fine members shorter than this many metres are left out at any level:
    /// a simple style has no nails, hinges and beads.
    pub plain: f64,
    /// The density of the solids added now.
    pub density: f64,
    /// What the members added now move with: an index into `moves`.
    pub on: Option<usize>,
    parts: BTreeMap<(Slot, Option<usize>), Mesh>,
    pub moves: Vec<Move>,
    pub spots: Vec<Spot>,
    pub solids: Vec<Solid>,
    pub lamps: Vec<Lamp>,
}

impl Maker {
    pub fn new(seed: u64, detail: f64, wear: f64) -> Self {
        Maker {
            rng: seed,
            tones: !seed,
            detail,
            wear,
            ease: 0.003,
            rough: 0.0,
            tint: DVec3::ONE,
            small: false,
            least: 0.0,
            form: Form::LIFE,
            plain: 0.0,
            density: 1.0,
            on: None,
            parts: BTreeMap::new(),
            moves: Vec::new(),
            spots: Vec::new(),
            solids: Vec::new(),
            lamps: Vec::new(),
        }
    }

    /// Members a coarse level leaves out: they are drawn for all the same, so
    /// that what follows them is as in the full level.
    pub fn fine(&mut self, make: impl FnOnce(&mut Self)) {
        let was = std::mem::replace(&mut self.small, true);
        make(self);
        self.small = was;
    }

    /// Whether this is the level seen from afar.
    pub fn far(&self) -> bool {
        self.least > 0.0
    }

    /// Many members side by side, or from afar the one surface they look
    /// like, their outline kept.
    pub fn merged(&mut self, many: impl FnOnce(&mut Self), one: impl FnOnce(&mut Self)) {
        if !self.far() {
            return many(self);
        }
        self.fine(many);
        let after = (self.rng, self.tones);
        // No part of what stands for them all is too short for it.
        let least = std::mem::take(&mut self.least);
        one(self);
        (self.rng, self.tones, self.least) = (after.0, after.1, least);
    }

    pub fn unit(&mut self) -> f64 {
        share(splitmix64_next(&mut self.rng))
    }

    pub fn range(&mut self, lo: f64, hi: f64) -> f64 {
        lo + (hi - lo) * self.unit()
    }

    /// Either way of 0 by up to `by`.
    pub fn stray(&mut self, by: f64) -> f64 {
        self.range(-by, by)
    }

    pub fn chance(&mut self, p: f64) -> bool {
        self.unit() < p
    }

    pub fn pick<T: Copy>(&mut self, of: &[T]) -> T {
        of[((self.unit() * of.len() as f64) as usize).min(of.len() - 1)]
    }

    /// Segments round something `r` across the middle.
    pub fn round(&self, r: f64) -> usize {
        // What is round shows its corners long before its small members go.
        let n = (8.0 + 36.0 * r.max(0.0).sqrt())
            * self.detail.sqrt()
            * (1.0 - 0.3 * self.form.simplicity);
        (n as usize).clamp(5, 64)
    }

    /// Steps to a span of a turned curve.
    pub fn smooth(&self) -> usize {
        if self.detail < 0.6 {
            1
        } else {
            (2.0 * self.detail).ceil().min(4.0) as usize
        }
    }

    /// The one way in: a skin over rings of as many points each,
    /// counter-clockwise seen from the last ring's side; an `edges` band
    /// (from ring i to the next) is an eased edge, worn paler.
    pub fn skin(
        &mut self,
        slot: Slot,
        at: At,
        rings: &[Vec<DVec3>],
        edges: &[bool],
        caps: [bool; 2],
        grain: Grain,
    ) {
        let n = rings[0].len();
        let mut draw = || share(splitmix64_next(&mut self.tones));
        let shift = DVec2::new(draw(), draw()) * 7.0;
        let tone = 0.91 + 0.18 * draw();
        let pale = 1.0 + 0.55 * self.wear;
        let short = |least: f64| {
            let all = || rings.iter().flatten();
            let lo = all().fold(DVec3::MAX, |a, p| a.min(*p));
            let hi = all().fold(DVec3::MIN, |a, p| a.max(*p));
            at.0.transform_vector3(hi - lo).length() < least
        };
        if self.small && (self.detail < 0.5 || self.far() || short(self.plain))
            || self.far() && short(self.least)
        {
            self.parts.entry((slot, self.on)).or_default();
            return;
        }
        let mut faces: Vec<Face> = Vec::new();
        let round = rings
            .iter()
            .map(|r| {
                (0..n)
                    .map(|i| (r[(i + 1) % n] - r[i]).length())
                    .sum::<f64>()
            })
            .fold(0.0, f64::max);
        let mut along = vec![0.0; rings.len()];
        for k in 1..rings.len() {
            let mean = (0..n)
                .map(|i| (rings[k][i] - rings[k - 1][i]).length())
                .sum::<f64>()
                / n as f64;
            along[k] = along[k - 1] + mean;
        }
        let lay = |p: DVec3, normal: DVec3| match grain {
            Grain::Axis(g) => {
                let a = normal.abs();
                let (x, y) = if g.cross(normal).length_squared() < 0.25 {
                    // End grain: any way across.
                    if a.x > 0.7 {
                        (DVec3::Z, DVec3::Y)
                    } else if a.y > 0.7 {
                        (DVec3::X, DVec3::Z)
                    } else {
                        (DVec3::X, DVec3::Y)
                    }
                } else {
                    let across = if a.x >= a.y && a.x >= a.z {
                        DVec3::X
                    } else if a.y >= a.z {
                        DVec3::Y
                    } else {
                        DVec3::Z
                    };
                    (normalize(g.cross(across)), g)
                };
                DVec2::new(p.dot(x), p.dot(y))
            }
            Grain::Rings => DVec2::ZERO,
        };
        let tint = self.tint * tone;
        let mut add = |p: [DVec3; 3], uv: Option<[DVec2; 3]>, shade: f64| {
            faces.extend(Face::new(slot, p, tint * shade, |q, normal| {
                uv.map_or_else(|| lay(p[q], normal), |uv| uv[q]) + shift
            }));
        };
        for k in 0..rings.len() - 1 {
            let edge = edges.get(k).copied().unwrap_or(false);
            for i in 0..n {
                let j = (i + 1) % n;
                let q = [rings[k][i], rings[k][j], rings[k + 1][j], rings[k + 1][i]];
                let uv = (grain == Grain::Rings).then(|| {
                    let u = |i: usize| round * i as f64 / n as f64;
                    [
                        DVec2::new(u(i), along[k]),
                        DVec2::new(u(i + 1), along[k]),
                        DVec2::new(u(i + 1), along[k + 1]),
                        DVec2::new(u(i), along[k + 1]),
                    ]
                });
                let shade = if edge { pale } else { 1.0 };
                // A quad that folds is two triangles, each its own plane.
                let (a, b) = (q[0].distance_squared(q[2]), q[1].distance_squared(q[3]));
                let pieces: [[usize; 3]; 2] = if a <= b {
                    [[0, 1, 2], [0, 2, 3]]
                } else {
                    [[0, 1, 3], [1, 2, 3]]
                };
                for t in pieces {
                    add(t.map(|i| q[i]), uv.map(|uv| t.map(|i| uv[i])), shade);
                }
            }
        }
        for (end, on) in caps.into_iter().enumerate() {
            if !on {
                continue;
            }
            let ring = if end == 0 {
                &rings[0]
            } else {
                &rings[rings.len() - 1]
            };
            let mut c = DVec3::ZERO;
            for i in 1..n - 1 {
                c += (ring[i] - ring[0]).cross(ring[i + 1] - ring[0]);
            }
            let z = normalize(c);
            if z == DVec3::ZERO {
                continue;
            }
            let x = normalize(if z.x.abs() < 0.8 {
                DVec3::X - z * z.x
            } else {
                DVec3::Z - z * z.z
            });
            let y = z.cross(x);
            let mut flat: Vec<DVec2> = ring
                .iter()
                .map(|p| DVec2::new(p.dot(x), p.dot(y)))
                .collect();
            for t in triangulate_shape(&mut flat, &mut []) {
                let t = if end == 0 { [t[2], t[1], t[0]] } else { t };
                let uv = (grain == Grain::Rings).then(|| t.map(|i| flat[i]));
                add(t.map(|i| ring[i]), uv, 1.0);
            }
        }
        self.lay(at, &faces);
    }

    /// Sheets of quads over grids of points that meet at their rims, seen from
    /// the side a row crossed with the step to the next one points to: a
    /// pressed body, each quad of its own slot and colour.
    pub fn grids(&mut self, at: At, grids: &[Grid<'_>]) {
        let mut faces = Vec::new();
        for g in grids {
            for (i, rows) in g.points.windows(2).enumerate() {
                for j in 0..rows[0].len() - 1 {
                    let (slot, color) = (g.face)(i, j);
                    let q = [rows[0][j], rows[0][j + 1], rows[1][j + 1], rows[1][j]];
                    let (a, b) = (q[0].distance_squared(q[2]), q[1].distance_squared(q[3]));
                    let pieces: [[usize; 3]; 2] = if a <= b {
                        [[0, 1, 2], [0, 2, 3]]
                    } else {
                        [[0, 1, 3], [1, 2, 3]]
                    };
                    for t in pieces {
                        let p = t.map(|i| q[i]);
                        faces.extend(Face::new(slot, p, color, |i, normal| {
                            // Its grain runs along the prop, or up what
                            // faces its ends.
                            let (p, n) = (p[i], normal.abs());
                            if n.z > n.x.max(n.y) {
                                DVec2::new(p.x, p.y)
                            } else if n.y > n.x {
                                DVec2::new(p.x, p.z)
                            } else {
                                DVec2::new(p.y, p.z)
                            }
                        }));
                    }
                }
            }
        }
        self.lay(at, &faces);
    }

    /// Adds faces of one skin. Corners that meet share the normals of the
    /// faces within a crease, each by its area.
    fn lay(&mut self, at: At, faces: &[Face]) {
        let key = |p: DVec3| (p * 1e6).round().to_array().map(|v| v as i64);
        let mut meet: BTreeMap<[i64; 3], Vec<usize>> = BTreeMap::new();
        for (f, face) in faces.iter().enumerate() {
            for p in &face.p {
                let list = meet.entry(key(*p)).or_default();
                if list.last() != Some(&f) {
                    list.push(f);
                }
            }
        }
        let linear = DMat3::from_mat4(at.0);
        let flip = linear.determinant() < 0.0;
        let turn = linear.inverse().transpose();
        let mut seen: BTreeMap<(Slot, [u32; 11]), u32> = BTreeMap::new();
        for face in faces {
            let mesh = self.parts.entry((face.slot, self.on)).or_default();
            let mut out = [0u32; 3];
            for (o, (p, uv)) in out.iter_mut().zip(face.p.iter().zip(&face.uv)) {
                let mut normal = DVec3::ZERO;
                for &g in &meet[&key(*p)] {
                    if faces[g].normal.dot(face.normal) > CREASE {
                        normal += faces[g].normal * faces[g].area;
                    }
                }
                let p = at.point(*p).as_vec3().to_array();
                let n = normalize(turn * normal).as_vec3().to_array();
                let uv = uv.as_vec2().to_array();
                let c = face.color.as_vec3().to_array();
                let bits = [
                    p[0], p[1], p[2], n[0], n[1], n[2], uv[0], uv[1], c[0], c[1], c[2],
                ]
                .map(f32::to_bits);
                *o = *seen.entry((face.slot, bits)).or_insert_with(|| {
                    mesh.positions.push(p);
                    mesh.normals.push(n);
                    mesh.uvs.push(uv);
                    mesh.colors.push([c[0], c[1], c[2], 1.0]);
                    mesh.positions.len() as u32 - 1
                });
            }
            if flip {
                out.swap(1, 2);
            }
            mesh.indices.extend(out);
        }
    }

    /// The edge eased off something `least` thick: a hair, or in a round style
    /// up to most of it, which its shading makes a rounded bar.
    fn eased(&self, least: f64) -> f64 {
        let life = if self.detail < 0.5 {
            0.0
        } else {
            self.ease.min(least * 0.24)
        };
        let round = if self.far() {
            0.0
        } else {
            (least * 0.42).min(0.05)
        };
        life + (round - life).max(0.0) * self.form.roundness
    }

    /// How much thicker the style has a member `thick`. A body is no member:
    /// it would grow over what is on its faces.
    fn swell(&self, slot: Slot, thick: f64) -> f64 {
        if matches!(slot, MAIN | TRIM) && thick < 0.12 {
            self.form.push(1.0, 1.8)
        } else {
            1.0
        }
    }

    /// A box about the middle of `at`, its grain along its longest side.
    pub fn board(&mut self, slot: Slot, at: At, x: f64, y: f64, z: f64) {
        let mut size = DVec3::new(x, y, z).max(DVec3::splat(1e-4));
        let thin = size.min_element();
        let swell = self.swell(slot, thin);
        // Things stand on a shelf and hang on a panel: one thickens from below,
        // the other not at all.
        let panel = size.x + size.y + size.z - thin - size.max_element() > 4.0 * thin;
        let at = if !panel {
            for v in size.as_mut().iter_mut().filter(|v| **v < thin * 1.5) {
                *v *= swell;
            }
            at
        } else if y <= thin {
            size.y *= swell;
            at.go(0.0, (y - size.y) / 2.0, 0.0)
        } else {
            at
        };
        // Along its grain first; the other two follow it round.
        let (g, a, b) = if size.x >= size.y && size.x >= size.z {
            (DVec3::X, DVec3::Y, DVec3::Z)
        } else if size.y >= size.z {
            (DVec3::Y, DVec3::Z, DVec3::X)
        } else {
            (DVec3::Z, DVec3::X, DVec3::Y)
        };
        let half = |v: DVec3| size.dot(v) / 2.0;
        let (at, thin) = (self.skewed(at, half(g)), size.min_element());
        let e = self.eased(thin);
        let s = DVec2::new(half(a), half(b));
        let ring = |s: DVec2, r: f64, l: f64| -> Vec<DVec3> {
            rounded(s, r, 1)
                .into_iter()
                .map(|p| a * p.x + b * p.y + g * l)
                .collect()
        };
        let l = half(g);
        if e <= 0.0 {
            let rings = [ring(s, 0.0, -l), ring(s, 0.0, l)];
            self.skin(slot, at, &rings, &[], [true; 2], Grain::Axis(g));
        } else {
            let i = s - DVec2::splat(e);
            let rings = [
                ring(i, e * 0.5, -l),
                ring(s, e, e - l),
                ring(s, e, l - e),
                ring(i, e * 0.5, l),
            ];
            let edges = [true, false, true];
            self.skin(slot, at, &rings, &edges, [true; 2], Grain::Axis(g));
        }
    }

    /// `at` off true by as much as the work is rough: a turn that moves its
    /// ends, `half` from the middle, a little.
    fn skewed(&mut self, at: At, half: f64) -> At {
        if self.rough <= 0.0 {
            return at;
        }
        let by = self.rough * (0.3 / half.max(0.3));
        let mut draw = || by * (2.0 * share(splitmix64_next(&mut self.tones)) - 1.0);
        let (a, b, c) = (draw(), draw(), draw());
        at.pitch(a).yaw(b).roll(c)
    }

    /// A squared member from `a` to `b`, `wa` and `wb` across at its ends
    /// (x along the prop's width where it stands).
    pub fn beam(&mut self, slot: Slot, at: At, a: DVec3, b: DVec3, wa: DVec2, wb: DVec2) {
        let swell = self.swell(slot, wa.max_element().max(wb.max_element()));
        let (wa, wb) = (wa * swell, wb * swell);
        let e = self.eased(wa.min_element().min(wb.min_element()));
        // Along it, its edges are as round as at its ends.
        let usual = if self.far() {
            0.0
        } else {
            0.24 * wa.x.min(wa.y).min(0.02)
        };
        let bar = e > 0.1 * wa.min_element().min(wb.min_element());
        let (soft, corners) = if self.form.roundness > 0.0 && self.detail >= 0.5 && bar {
            (usual.max(e), 2)
        } else {
            (usual, 1)
        };
        self.member(
            slot,
            at,
            a,
            b,
            &|t, e| {
                let half = (wa + (wb - wa) * t) / 2.0 - DVec2::splat(e);
                let inner = if corners > 1 { soft - e * 0.5 } else { e * 0.5 };
                rounded(half, if e > 0.0 { inner } else { soft }, corners)
            },
            e,
        );
    }

    /// A round member from `a` to `b`, `ra` and `rb` at its ends.
    pub fn pole(&mut self, slot: Slot, at: At, a: DVec3, b: DVec3, ra: f64, rb: f64) {
        let swell = self.swell(slot, 2.0 * ra.max(rb));
        let (ra, rb) = (ra * swell, rb * swell);
        let n = self.round(ra.max(rb));
        let e = self.eased(ra.min(rb));
        self.member(
            slot,
            at,
            a,
            b,
            &|t, e| circle((ra + (rb - ra) * t - e).max(1e-4), n),
            e,
        );
    }

    fn member(
        &mut self,
        slot: Slot,
        at: At,
        a: DVec3,
        b: DVec3,
        section: &dyn Fn(f64, f64) -> Vec<DVec2>,
        e: f64,
    ) {
        let d = b - a;
        let l = d.length();
        if l < 1e-6 {
            return;
        }
        let t = d / l;
        let x = normalize(if t.x.abs() < 0.9 {
            DVec3::X - t * t.x
        } else {
            DVec3::Z - t * t.z
        });
        let y = t.cross(x);
        let ring = |k: f64, e: f64| -> Vec<DVec3> {
            section(k, e)
                .into_iter()
                .map(|p| a + d * k + x * p.x + y * p.y)
                .collect()
        };
        let s = (e / l).min(0.2);
        if e > 0.0 {
            let rings = [ring(0.0, e), ring(s, 0.0), ring(1.0 - s, 0.0), ring(1.0, e)];
            self.skin(
                slot,
                at,
                &rings,
                &[true, false, true],
                [true; 2],
                Grain::Rings,
            );
        } else {
            let rings = [ring(0.0, 0.0), ring(1.0, 0.0)];
            self.skin(slot, at, &rings, &[], [true; 2], Grain::Rings);
        }
    }

    /// A turned leg or post: a member, as a [`Maker::beam`] is.
    pub fn post(&mut self, slot: Slot, at: At, profile: &[(f64, f64)]) {
        let r = profile.iter().map(|p| p.0).fold(0.0, f64::max);
        let k = self.swell(slot, 2.0 * r);
        let profile: Vec<_> = profile.iter().map(|&(r, y)| (r * k, y)).collect();
        self.turned(slot, at, &profile);
    }

    /// Something turned about y: its radius at each height, from the foot up.
    pub fn turned(&mut self, slot: Slot, at: At, profile: &[(f64, f64)]) {
        let r = profile.iter().map(|p| p.0).fold(0.0, f64::max);
        let n = self.round(r);
        self.turned_by(slot, at, profile, n);
    }

    pub fn turned_by(&mut self, slot: Slot, at: At, profile: &[(f64, f64)], n: usize) {
        let caps = [profile[0].0 > 1e-6, profile[profile.len() - 1].0 > 1e-6];
        self.lathe(slot, at, profile, n, caps);
    }

    pub fn lathe(&mut self, slot: Slot, at: At, profile: &[(f64, f64)], n: usize, caps: [bool; 2]) {
        let rings: Vec<Vec<DVec3>> = profile
            .iter()
            .map(|&(r, y)| {
                // Counter-clockwise seen from above.
                circle(r.max(0.0), n)
                    .into_iter()
                    .map(|p| DVec3::new(p.x, y, -p.y))
                    .collect()
            })
            .collect();
        self.skin(slot, at, &rings, &[], caps, Grain::Rings);
    }

    /// A vessel's wall about y: its outside from the foot up to the rim and
    /// its inside `thick` in, down to a floor `floor` over the foot.
    pub fn hollow(&mut self, slot: Slot, at: At, outside: &[(f64, f64)], thick: f64, floor: f64) {
        let mut all = outside.to_vec();
        let foot = outside[0].1 + floor;
        for &(r, y) in outside.iter().rev() {
            if y > foot + 1e-6 {
                all.push(((r - thick).max(1e-4), y));
            }
        }
        // As wide as the outside leaves room for where the floor is.
        let k = outside.iter().position(|p| p.1 > foot).unwrap_or(1).max(1);
        let ((r, y), (s, z)) = (outside[k - 1], outside[k]);
        let wall = r + (s - r) * ((foot - y) / (z - y)).clamp(0.0, 1.0);
        all.push(((wall - thick).max(1e-4), foot));
        all.push((0.0, foot));
        self.turned(slot, at, &all);
    }

    /// `section` carried along `path`, x of it to the side and y of it up
    /// from the way it goes as nearly as `up` allows; scaled by `scale` over
    /// the path.
    #[allow(clippy::too_many_arguments)]
    pub fn swept(
        &mut self,
        slot: Slot,
        at: At,
        path: &[DVec3],
        section: &[DVec2],
        up: DVec3,
        closed: bool,
        scale: &dyn Fn(f64) -> f64,
    ) {
        let m = path.len();
        if m < 2 {
            return;
        }
        let mut y = up;
        let mut rings: Vec<Vec<DVec3>> = (0..m)
            .map(|i| {
                let (p, q) = if closed {
                    (path[(i + m - 1) % m], path[(i + 1) % m])
                } else {
                    (path[i.saturating_sub(1)], path[(i + 1).min(m - 1)])
                };
                let t = normalize(q - p);
                let side = y.cross(t);
                // Straight up: keep the side of the point before.
                let side = if side.length_squared() < 1e-6 {
                    normalize(DVec3::X - t * t.x)
                } else {
                    normalize(side)
                };
                let u = t.cross(side);
                if up == DVec3::ZERO {
                    y = u;
                }
                let k = scale(i as f64 / (m - 1) as f64);
                section
                    .iter()
                    .map(|s| path[i] + (side * s.x + u * s.y) * k)
                    .collect()
            })
            .collect();
        if closed {
            rings.push(rings[0].clone());
        }
        self.skin(slot, at, &rings, &[], [!closed; 2], Grain::Rings);
    }

    /// A round bar bent along `path`.
    pub fn rod(&mut self, slot: Slot, at: At, path: &[DVec3], r: f64) {
        let n = ((6.0 * self.detail) as usize)
            .clamp(4, 10)
            .max(if r > 0.012 && !self.far() { 8 } else { 4 });
        // Across the plane it bends in, which no stretch of it runs along.
        let along = path[path.len() - 1] - path[0];
        let bend = path
            .iter()
            .map(|p| along.cross(*p - path[0]))
            .fold(DVec3::ZERO, |a, b| {
                if b.length_squared() > a.length_squared() {
                    b
                } else {
                    a
                }
            });
        let up = if bend.length() > 0.02 * along.length_squared() {
            normalize(bend)
        } else if along.y.abs() > 0.9 * along.length() {
            DVec3::Z
        } else {
            DVec3::Y
        };
        self.swept(slot, at, path, &circle(r, n), up, false, &|_| 1.0);
    }

    /// A ring of round bar about y.
    pub fn hoop(&mut self, slot: Slot, at: At, r: f64, thick: f64) {
        let n = self.round(r);
        let path = ring_path(r, n);
        let k = ((6.0 * self.detail) as usize).clamp(4, 10);
        self.swept(slot, at, &path, &circle(thick, k), DVec3::Y, true, &|_| 1.0);
    }

    /// A band of flat iron about y, `tall` high, on what is `r` from the
    /// middle and has `sides`, 0 where it is as round as the band.
    #[allow(clippy::too_many_arguments)]
    pub fn band(
        &mut self,
        slot: Slot,
        at: At,
        r: f64,
        tall: f64,
        thick: f64,
        lean: f64,
        sides: usize,
    ) {
        // With fewer sides it would cut into what it goes round.
        let n = if sides > 0 { sides } else { self.round(r) };
        if self.far() {
            let edge = |y: f64| (r + lean * y + thick, y);
            let profile = [edge(-tall / 2.0), edge(tall / 2.0)];
            return self.lathe(slot, at, &profile, n, [false; 2]);
        }
        let (h, e) = (tall / 2.0, thick * 0.3);
        let p = |y: f64, out: f64| (r + lean * y + out, y);
        let profile = [
            p(-h, 0.0),
            p(-h, thick - e),
            p(e - h, thick),
            p(h - e, thick),
            p(h, thick - e),
            p(h, 0.0),
        ];
        self.lathe(slot, at, &profile, n, [false; 2]);
    }

    /// An outline (x, z) `thick` up from `at`, its grain along x, sawn into
    /// `boards` across z that part by a hair.
    pub fn slab(&mut self, slot: Slot, at: At, outline: &[DVec2], thick: f64, boards: usize) {
        if boards <= 1 {
            return self.plate(slot, at, outline, thick);
        }
        self.merged(
            |m| m.sawn(slot, at, outline, thick, boards),
            |m| m.plate(slot, at, outline, thick),
        );
    }

    fn sawn(&mut self, slot: Slot, at: At, outline: &[DVec2], thick: f64, boards: usize) {
        let (lo, hi) = outline
            .iter()
            .fold((f64::MAX, f64::MIN), |(l, h), p| (l.min(p.y), h.max(p.y)));
        let gap = 0.0008 + 0.0022 * self.wear;
        // A simple style's boards are fewer and broader. All are drawn for the
        // same, for what follows them.
        let broad = boards.div_ceil(self.form.count(boards as u32, 1) as usize);
        let (mut z, mut from) = (lo, lo);
        for k in 0..boards {
            let even = (hi - lo) / boards as f64;
            let next = if k + 1 == boards {
                hi
            } else {
                lo + even * ((k + 1) as f64 + self.stray(0.14))
            };
            let cut = |z: f64| strip(outline, z + gap / 2.0, next - gap / 2.0);
            let own = cut(z);
            z = next;
            // Old boards cup and shrink out of level by a hair.
            let sink = if own.len() < 3 {
                0.0
            } else {
                self.unit() * 0.0025 * self.wear
            };
            if (k + 1) % broad != 0 && k + 1 < boards {
                continue;
            }
            let piece = if broad > 1 { cut(from) } else { own };
            from = next;
            if piece.len() < 3 {
                continue;
            }
            self.plate(slot, at.go(0.0, -sink, 0.0), &piece, thick);
        }
    }

    /// A convex outline (x, z), `thick` up from `at`, its edges eased. A style
    /// thickens it from below: what stands on it stays where it is.
    pub fn plate(&mut self, slot: Slot, at: At, outline: &[DVec2], thick: f64) {
        let more = thick * (self.swell(slot, thick) - 1.0);
        self.flat(slot, at.go(0.0, -more, 0.0), outline, thick + more);
    }

    fn flat(&mut self, slot: Slot, at: At, outline: &[DVec2], thick: f64) {
        let e = self.eased(thick);
        // Counter-clockwise from above is clockwise in (x, z).
        let ring = |d: f64, y: f64| -> Vec<DVec3> {
            let o = if d > 0.0 {
                inset(outline, d)
            } else {
                outline.to_vec()
            };
            o.into_iter()
                .rev()
                .map(|p| DVec3::new(p.x, y, p.y))
                .collect()
        };
        let grain = Grain::Axis(DVec3::X);
        if e > 0.0 {
            let rings = [
                ring(e, 0.0),
                ring(0.0, e),
                ring(0.0, thick - e),
                ring(e, thick),
            ];
            self.skin(slot, at, &rings, &[true, false, true], [true; 2], grain);
        } else {
            self.skin(
                slot,
                at,
                &[ring(0.0, 0.0), ring(0.0, thick)],
                &[],
                [true; 2],
                grain,
            );
        }
    }

    /// A stuffed pad standing on `at`, fullest in the middle by `puff`.
    pub fn cushion(&mut self, slot: Slot, at: At, x: f64, y: f64, z: f64, puff: f64) {
        let n = if self.detail < 0.6 { 2 } else { 4 };
        let half = DVec2::new(x, z) / 2.0;
        let r = (half.min_element() * 0.35).min(y * 0.8);
        let ring = |d: f64, h: f64, k: f64| -> Vec<DVec3> {
            // Its sides bow out between the corners.
            rounded(half - DVec2::splat(d), (r - d * 0.3).max(0.01), n)
                .into_iter()
                .rev()
                .map(|p| {
                    let q = DVec2::new(p.x / half.x, p.y / half.y);
                    let bow = 1.0 - 0.035 * k * (q.x * q.y).abs();
                    DVec3::new(p.x * bow, h, p.y * bow)
                })
                .collect()
        };
        let e = (y * 0.3).min(half.min_element() * 0.4);
        let m = half.min_element();
        let top = y * (1.0 - puff * 0.45);
        let rings = [
            ring(e, 0.0, 0.0),
            ring(e * 0.25, y * 0.14, 1.0),
            ring(0.0, y * 0.45, 1.0),
            ring(e * 0.25, y * 0.75, 1.0),
            ring(e, top, 1.0),
            ring(m * 0.55, y * (1.0 - puff * 0.1), 0.5),
            ring(m * 0.85, y, 0.0),
        ];
        self.skin(slot, at, &rings, &[], [true; 2], Grain::Axis(DVec3::X));
    }

    /// Cloth, hide or thin metal over a grid of points (rows of as many),
    /// `thick`, its face to the side its rows and columns turn to.
    pub fn sheet(&mut self, slot: Slot, at: At, rows: &[Vec<DVec3>], thick: f64) {
        let (m, n) = (rows.len(), rows[0].len());
        let normal = |i: usize, j: usize| {
            let d = rows[(i + 1).min(m - 1)][j] - rows[i.saturating_sub(1)][j];
            let e = rows[i][(j + 1).min(n - 1)] - rows[i][j.saturating_sub(1)];
            normalize(d.cross(e))
        };
        // Each row's ring goes along the face and back along the back.
        let rings: Vec<Vec<DVec3>> = (0..m)
            .map(|i| {
                let face = (0..n)
                    .rev()
                    .map(|j| rows[i][j] + normal(i, j) * (thick / 2.0));
                let back = (0..n).map(|j| rows[i][j] - normal(i, j) * (thick / 2.0));
                back.chain(face).collect()
            })
            .collect();
        self.skin(slot, at, &rings, &[], [true; 2], Grain::Rings);
    }

    /// A flat face whose uvs run 0 to 1 over it, from its lower left corner
    /// round, for a picture.
    pub fn quad(&mut self, slot: Slot, corners: [[f32; 3]; 4], normal: [f32; 3]) {
        let mesh = self.parts.entry((slot, self.on)).or_default();
        let base = mesh.positions.len() as u32;
        mesh.positions.extend(corners);
        mesh.normals.extend([normal; 4]);
        mesh.uvs
            .extend([[0.0, 1.0], [1.0, 1.0], [1.0, 0.0], [0.0, 0.0]]);
        mesh.colors.extend([[1.0; 4]; 4]);
        mesh.indices.extend([0, 1, 2, 0, 2, 3].map(|i| base + i));
    }

    /// An outline (z along the prop, y up) cut from a plate `thick` across x,
    /// whose middle is `at`'s; its corners may turn in.
    pub fn cut(&mut self, slot: Slot, at: At, outline: &[DVec2], thick: f64) {
        let n = outline.len();
        let area: f64 = (0..n)
            .map(|i| outline[i].perp_dot(outline[(i + 1) % n]))
            .sum();
        let thick = thick * self.swell(slot, thick);
        let turned = At(at.0 * DMat4::from_mat3(DMat3::from_cols(DVec3::Z, DVec3::X, DVec3::Y)))
            .go(0.0, -thick / 2.0, 0.0);
        if area > 0.0 {
            self.flat(slot, turned, outline, thick);
        } else {
            let back: Vec<DVec2> = outline.iter().rev().copied().collect();
            self.flat(slot, turned, &back, thick);
        }
    }

    /// Moves everything made by `shift`, then scales it about the origin.
    pub fn rescale(&mut self, by: DVec3, shift: DVec3) {
        let place = |p: DVec3| (p + shift) * by;
        for mesh in self.parts.values_mut() {
            for p in &mut mesh.positions {
                *p = place(glam::Vec3::from(*p).as_dvec3()).as_vec3().to_array();
            }
            for n in &mut mesh.normals {
                *n = normalize(glam::Vec3::from(*n).as_dvec3() / by)
                    .as_vec3()
                    .to_array();
            }
        }
        // A turned thing's own axes, each longer by what lies along it.
        let own = |turn: glam::DQuat| {
            let m = DMat3::from_quat(turn);
            DVec3::new(
                (m.x_axis * by).length(),
                (m.y_axis * by).length(),
                (m.z_axis * by).length(),
            )
        };
        for v in &mut self.moves {
            v.pivot = place(v.pivot);
            if v.slide {
                v.reach *= (v.axis * by).length();
            }
        }
        for s in &mut self.spots {
            s.position = place(s.position);
            s.size *= own(s.rotation);
        }
        for s in &mut self.solids {
            let c = &mut s.collider;
            c.position = place(c.position);
            let k = own(c.rotation);
            c.shape = match c.shape {
                Shape::Box(size) => Shape::Box(size * k),
                Shape::Cylinder(r, h) => Shape::Cylinder(r * k.x.max(k.z), h * k.y),
            };
        }
        for l in &mut self.lamps {
            l.position = place(l.position);
        }
    }

    /// The head of a nail or bolt, its face along `at`'s y.
    pub fn nail(&mut self, slot: Slot, at: At, r: f64) {
        self.fine(|m| {
            m.turned_by(
                slot,
                at,
                &[(r, -r * 0.2), (r * 0.8, r * 0.3), (0.0, r * 0.55)],
                6,
            );
        });
    }

    /// A box that collides, about the middle of `at`.
    pub fn solid(&mut self, at: At, x: f64, y: f64, z: f64) {
        self.collide(at, Shape::Box(DVec3::new(x, y, z)));
    }

    /// The box of a case whose doors and drawers are the solids from the
    /// `leaves`th on: it ends behind them, so that they are not inside it.
    pub fn shell(&mut self, at: At, size: DVec3, leaves: usize) {
        let into = at.0.inverse();
        let (mut lo, mut hi) = (-size.z / 2.0, size.z / 2.0);
        for s in self.solids[leaves..].iter().filter(|s| s.on.is_some()) {
            let Shape::Box(leaf) = s.collider.shape else {
                continue;
            };
            let z = into.transform_point3(s.collider.position).z;
            if z > 0.0 {
                hi = hi.min(z - leaf.z / 2.0);
            } else {
                lo = lo.max(z + leaf.z / 2.0);
            }
        }
        let mid = at.go(0.0, 0.0, (lo + hi) / 2.0);
        self.solid(mid, size.x, size.y, hi - lo);
    }

    pub fn collide(&mut self, at: At, shape: Shape) {
        let (_, rotation, position) = at.0.to_scale_rotation_translation();
        self.solids.push(Solid {
            on: self.on,
            density: self.density,
            collider: Collider {
                shape,
                position,
                rotation,
            },
        });
    }

    /// Where someone or something uses it: `at`'s z is the way it faces.
    pub fn spot(&mut self, name: &str, kind: Use, at: At, size: DVec3) {
        let (_, rotation, position) = at.0.to_scale_rotation_translation();
        let count = self
            .spots
            .iter()
            .filter(|s| s.kind == kind && s.name.starts_with(name))
            .count();
        self.spots.push(Spot {
            name: if count == 0 {
                name.into()
            } else {
                format!("{name}-{}", count + 1)
            },
            kind,
            position,
            rotation,
            size,
            on: self.on,
        });
    }

    /// Adds something that turns (radians) or slides (metres) by up to
    /// `reach` about `pivot`, and makes what follows part of it.
    pub fn moving(&mut self, name: &str, slide: bool, pivot: DVec3, axis: DVec3, reach: f64) {
        let count = self
            .moves
            .iter()
            .filter(|m| m.name.starts_with(name))
            .count();
        self.moves.push(Move {
            name: if count == 0 {
                name.into()
            } else {
                format!("{name}-{}", count + 1)
            },
            slide,
            pivot,
            axis,
            reach,
            like: None,
        });
        self.on = Some(self.moves.len() - 1);
    }

    /// Everything made, by material and by what it moves with, still first.
    pub fn parts(&mut self) -> Vec<Part> {
        let mut parts: Vec<Part> = std::mem::take(&mut self.parts)
            .into_iter()
            .map(|((slot, on), mesh)| Part { slot, on, mesh })
            .collect();
        og_core::sort::sort_by(&mut parts, |a, b| (a.on, a.slot).cmp(&(b.on, b.slot)));
        parts
    }
}

/// A turned profile rounded through its points, `steps` to a span.
pub fn flowing(profile: &[(f64, f64)], steps: usize) -> Vec<(f64, f64)> {
    let points: Vec<DVec3> = profile.iter().map(|p| DVec3::new(p.0, p.1, 0.0)).collect();
    curve(&points, steps)
        .into_iter()
        .map(|p| (p.x.max(0.0), p.y))
        .collect()
}

/// `n` points of a circle about y.
pub fn ring_path(r: f64, n: usize) -> Vec<DVec3> {
    circle(r, n)
        .into_iter()
        .map(|p| DVec3::new(p.x, 0.0, -p.y))
        .collect()
}

/// A curve through `points`, `steps` to a span (Catmull-Rom).
pub fn curve(points: &[DVec3], steps: usize) -> Vec<DVec3> {
    let n = points.len();
    let mut out = Vec::with_capacity((n - 1) * steps + 1);
    for i in 0..n - 1 {
        let (b, c) = (points[i], points[i + 1]);
        let a = if i == 0 { b * 2.0 - c } else { points[i - 1] };
        let d = if i + 2 < n {
            points[i + 2]
        } else {
            c * 2.0 - b
        };
        for k in 0..steps {
            let t = k as f64 / steps as f64;
            out.push(
                (b * 2.0
                    + (c - a) * t
                    + (a * 2.0 - b * 5.0 + c * 4.0 - d) * (t * t)
                    + (b * 3.0 - a - c * 3.0 + d) * (t * t * t))
                    * 0.5,
            );
        }
    }
    out.push(points[n - 1]);
    out
}
