//! Hair that lies in the skin's texture: stubble and a clipped scalp, each
//! hair drawn from its root, and the shade under the brows.
use super::marks::curve;
use super::plane::Plane;
use super::{Skin, Zones, ramp, uneven};
use glam::DVec2;
use og_core::math::double::{pow, sin_cos};
use og_core::rng::Rng;
use std::f64::consts::PI;

pub(super) struct Hair {
    /// How much of a texel is hair.
    pub cover: Plane,
    /// Whether a texel is wide enough for a hair to stand off the skin.
    pub strands: f32,
}

/// Where hair grows on a head: its line moved from an ordinary one's.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Hairline {
    /// At the forehead, 1 a finger and a half up and -1 as far down.
    pub height: f64,
    /// How far it draws back at the temples, 0..1.
    pub temples: f64,
    /// At the nape, as `height`.
    pub nape: f64,
}

impl Default for Hairline {
    fn default() -> Self {
        Self {
            height: 0.0,
            temples: 0.2,
            nape: 0.0,
        }
    }
}

/// Half an ordinary hairline over the uv layout, from the middle of the
/// forehead round the ear to the nape: across from the middle, and down.
const HAIRLINE: [(f64, f64); 23] = [
    (0.0, 0.214),
    (0.04, 0.213),
    (0.08, 0.216),
    (0.115, 0.226),
    (0.145, 0.244),
    (0.172, 0.268),
    (0.196, 0.294),
    (0.216, 0.322),
    (0.230, 0.352),
    (0.240, 0.385),
    (0.247, 0.415),
    (0.256, 0.415),
    (0.262, 0.37),
    (0.274, 0.33),
    (0.30, 0.303),
    (0.345, 0.315),
    (0.372, 0.37),
    (0.388, 0.42),
    (0.42, 0.45),
    (0.5, 0.458),
    (0.6, 0.458),
    (0.6, -0.1),
    (0.0, -0.1),
];

/// A brow's middle from the nose out, across from the middle and down.
const BROW: [DVec2; 5] = [
    DVec2::new(0.028, 0.342),
    DVec2::new(0.055, 0.330),
    DVec2::new(0.085, 0.319),
    DVec2::new(0.108, 0.317),
    DVec2::new(0.130, 0.326),
];

pub(super) fn hair(s: &Skin, zones: &Zones, side: usize, rng: &Rng) -> Hair {
    let mut cover = Plane::new(side);
    // Pale hair lets the skin under it show.
    let [red, green, blue] = s.hair;
    let light = 0.2126 * red + 0.7152 * green + 0.0722 * blue;
    let depth = 1.0 - (2.2 * light).min(0.75) as f32;
    if s.scalp > 0.0 {
        scalp(
            &mut cover,
            &s.hairline.grown(),
            s.scalp,
            depth,
            rng.fork("scalp"),
        );
    }
    if s.beard > 0.0 {
        beard(&mut cover, s.beard, depth, zones, rng.fork("beard"));
    }
    if s.brows > 0.0 {
        brows(&mut cover, s, depth);
    }
    Hair {
        cover,
        strands: (side as f32 / 4096.0).min(1.0),
    }
}

/// Straight between the pairs of a table rising in its first column.
fn between(table: &[(f64, f64)], x: f64) -> f64 {
    let k = table.partition_point(|p| p.0 < x).clamp(1, table.len() - 1);
    let ((a, from), (b, to)) = (table[k - 1], table[k]);
    from + (to - from) * ((x - a) / (b - a)).clamp(0.0, 1.0)
}

/// Lays `tint` of the hair's colour under what is drawn already: hairs too
/// fine or too deep in the skin to draw.
fn wash(cover: &mut Plane, tint: impl Fn(DVec2) -> f32) {
    cover.near(&[DVec2::ZERO, DVec2::ONE], 0.0, |p, v| {
        *v = 1.0 - (1.0 - *v) * (1.0 - tint(p));
    });
}

impl Hairline {
    /// How far inside it a point of the layout is: a half on the line,
    /// softened.
    pub(in super::super) fn at(&self, uvs: &[[f32; 2]]) -> Vec<f32> {
        let grown = self.grown();
        let of = |[u, v]: &[f32; 2]| grown.linear((*u).into(), (*v).into());
        uvs.iter().map(of).collect()
    }

    fn grown(&self) -> Plane {
        const SIDE: usize = 512;
        let line = HAIRLINE.map(|(x, y)| {
            if y < 0.0 {
                return (x, y);
            }
            let within = |from: f64, to: f64| f64::from(ramp(from as f32, to as f32, x as f32));
            let front = 1.0 - within(0.12, 0.23);
            let temple = within(0.05, 0.13) * (1.0 - within(0.17, 0.23));
            let nape = within(0.345, 0.40);
            let up = 0.032 * self.height * front
                + 0.09 * (self.temples - 0.2) * temple
                + 0.05 * self.nape * nape;
            (x, y - up)
        });
        let mut out = Plane::new(SIDE);
        out.near(&[DVec2::ZERO, DVec2::ONE], 0.0, |p, v| {
            let x = (p.x - 0.5).abs();
            // Crossings of a ray to the right.
            let mut inside = false;
            for (i, a) in line.iter().enumerate() {
                let b = line[(i + 1) % line.len()];
                if (a.1 > p.y) != (b.1 > p.y) && x < a.0 + (b.0 - a.0) * (p.y - a.1) / (b.1 - a.1) {
                    inside = !inside;
                }
            }
            *v = f32::from(inside);
        });
        out.blur(0.012)
    }
}

/// `v` turned by `angle`.
fn turned(v: DVec2, angle: f64) -> DVec2 {
    let (y, x) = sin_cos(angle);
    DVec2::new(x, y).rotate(v)
}

fn scalp(cover: &mut Plane, grown: &Plane, dense: f64, depth: f32, mut r: Rng) {
    let at = |p: DVec2| grown.linear(p.x, p.y);
    let edge = r.next_u32();
    // Uneven along the line alone: no one thins in patches.
    let ragged = |p: DVec2| {
        let inside = at(p);
        inside + 0.2 * uneven(edge, p, 130.0) * inside * (1.0 - inside)
    };
    for _ in 0..(150_000.0 * dense) as u32 {
        let root = DVec2::new(r.next_f64(), r.range(0.0, 0.6));
        let (kept, length) = (r.next_f64() as f32, r.range(0.0025, 0.005));
        let (lean, ink) = (r.range(-0.5, 0.5), r.range(0.6, 1.0));
        if kept > ramp(0.2, 0.9, ragged(root)) {
            continue;
        }
        // Clipped hair points off the scalp's middle, over the line.
        let e = 0.012;
        let slope = |d: DVec2| f64::from(at(root - d) - at(root + d));
        let out = DVec2::new(slope(DVec2::new(e, 0.0)), slope(DVec2::new(0.0, e)))
            + DVec2::new(0.04 * (root.x - 0.5).signum(), 0.05);
        let way = turned(out.normalize_or(DVec2::Y), lean);
        cover.hair(&[root, root + way * length], 0.00042, ink * dense.sqrt());
    }
    let dense = dense as f32 * depth;
    wash(cover, |p| dense * ramp(0.3, 1.0, at(p)));
}

fn beard(cover: &mut Plane, full: f64, depth: f32, zones: &Zones, mut r: Rng) {
    // Along the jaw and the chin, above the lip, and thin between them.
    let zone = |p: DVec2| {
        let x = (p.x - 0.5).abs() as f32;
        let y = p.y as f32;
        let jaw = ramp(0.47, 0.55, y) * (1.0 - ramp(0.63, 0.72, y - 0.12 * x));
        let within = 1.0 - ramp(0.17, 0.215, x);
        let full = 0.35 + ramp(0.10, 0.16, x) + ramp(0.56, 0.60, y) + ramp(0.045, 0.0, x - 0.03);
        let lip = ((y - 0.495) / 0.016).abs();
        let lip = (1.0 - ramp(0.7, 1.4, lip)) * (1.0 - ramp(0.06, 0.08, x));
        let edge = ramp(0.445, 0.52, y + 0.12 * (x - 0.12));
        let off = 1.0 - ramp(0.02, 0.35, zones.lips.linear(p.x, p.y));
        (jaw * within * full.min(1.0)).max(lip) * edge * off
    };
    for _ in 0..(104_000.0 * full) as u32 {
        let root = DVec2::new(r.range(0.27, 0.73), r.range(0.44, 0.74));
        let (kept, ink) = (r.next_f64() as f32, r.range(0.5, 1.0));
        let length = r.range(0.0008, 0.0022) * (0.5 + full);
        let angle = PI / 2.0 + r.range(-0.6, 0.6) - 1.5 * (root.x - 0.5);
        if kept < zone(root) {
            let (y, x) = sin_cos(angle);
            let tip = root + DVec2::new(x, y) * length;
            cover.hair(&[root, tip], 0.00042, ink);
        }
    }
    wash(cover, |p| 0.3 * full as f32 * depth * zone(p));
}

/// Every hair of both brows over the uv layout, root first.
pub(in crate::generators::human) fn strokes(s: &Skin) -> Vec<Vec<DVec2>> {
    if s.brows <= 0.0 {
        return Vec::new();
    }
    let full = s.brows;
    let mut r = Rng::new(s.seed).fork("brows");
    let thick = pow(full, 0.6);
    let half =
        |t: f64| 0.0088 * thick * between(&[(0.0, 0.75), (0.12, 1.0), (0.55, 0.8), (1.0, 0.18)], t);
    let mut out = Vec::new();
    for side in [-1.0, 1.0] {
        // No two brows sit quite level.
        let lift = r.range(-0.002, 0.002);
        let place = |p: DVec2| DVec2::new(0.5 + side * p.x, p.y + lift);
        for _ in 0..(860.0 * pow(full, 0.7)) as u32 {
            let t = r.next_f64();
            // As many as there is room for: the tail is a few hairs wide.
            if r.next_f64() > between(&[(0.0, 0.6), (0.15, 1.0), (0.6, 0.8), (1.0, 0.2)], t) {
                continue;
            }
            let off = (r.next_f64() + r.next_f64() + r.next_f64() - 1.5).clamp(-1.0, 1.0);
            let along = (curve(&BROW, t + 0.02) - curve(&BROW, t - 0.02)).normalize();
            let up = DVec2::new(along.y, -along.x);
            // Up at the inner end, over to the tail; the top row lies down.
            let rise = between(&[(0.0, 1.25), (0.2, 0.75), (0.5, 0.3), (1.0, 0.02)], t);
            let top = if t > 0.15 { 0.45 * off.max(0.0) } else { 0.0 };
            let mut angle = rise - top + r.range(-0.2, 0.2);
            let short = between(&[(0.0, 0.8), (0.15, 1.0), (0.7, 0.95), (1.0, 0.7)], t);
            let step = r.range(0.008, 0.0135) * short / 6.0;
            let mut p = curve(&BROW, t) + up * (off * half(t));
            let mut points = vec![place(p)];
            for _ in 0..6 {
                let (y, x) = sin_cos(angle);
                p += (along * x + up * y) * step;
                points.push(place(p));
                angle *= 0.86;
            }
            out.push(points);
        }
    }
    out
}

/// The skin under a brow's hairs, in their shade: the hairs themselves stand
/// on it ([`super::super::brows`]).
fn brows(cover: &mut Plane, s: &Skin, depth: f32) {
    let mut drawn = Plane::new(cover.side);
    for stroke in strokes(s) {
        drawn.hair(&stroke, 0.0004, 0.85);
    }
    let shade = drawn.no_finer_than(512).blur(0.0022);
    let under = 1.3 * s.brows.min(1.0) as f32 * depth;
    wash(cover, |p| (under * shade.linear(p.x, p.y)).min(0.9));
}
