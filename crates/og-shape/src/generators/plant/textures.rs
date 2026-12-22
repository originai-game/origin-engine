//! The textures a plant draws with, painted here so the cook and
//! og.procgen.plant draw the same: a veined blade for the leaf atlas,
//! a pine branchlet's needles for
//! [`super::LeafShape::Tuft`] cards ([`tuft_texture`]) and the bark
//! ([`bark_texture`]: a colour and a normal map that tile, in one of five
//! patterns). Rows from the top, RGBA8.

use super::desc::{Bark, BarkPattern};

use og_core::math::double;
use og_core::rng::Rng;

/// A [`super::LeafShape::Tuft`]'s texture's side, in texels: a needle about
/// 1.5 mm across on a 40 cm card is two texels wide.
pub const TUFT_TEXELS: u32 = 256;

/// The bark textures' side, in texels: [`super::BARK_TILE`] of wood.
pub const BARK_TEXELS: u32 = 256;

/// The left half carries a blade, the right half a petal. Cluster cards
/// keep their baked colour and an averaged optical depth, never a cutout
/// derived from the veins of a single leaf.
pub fn botanical_maps(seed: u32, atlas: Option<Vec<u8>>) -> (u32, Vec<u8>, Vec<u8>, Vec<u8>) {
    let (side, tile, x0, y0, mut color) = if let Some(mut a) = atlas {
        let [u, v, ..] = super::clusters::own_tile(None, &mut a);
        let n = super::ATLAS_TEXELS;
        (
            n,
            super::ATLAS_TILE,
            (u * n as f32) as u32,
            (v * n as f32) as u32,
            a,
        )
    } else {
        (512, 512, 0, 0, vec![255; 512 * 512 * 4])
    };
    let mut finish = [32, 160, 0, 255].repeat((side * side) as usize);
    let mut normal = [128, 128, 255, 255].repeat((side * side) as usize);
    let mut relief = vec![0.; (tile * tile) as usize];
    for y in 0..tile {
        let t = 1. - (f64::from(y) + 0.5) / f64::from(tile);
        for x in 0..tile {
            let u = 4. * (f64::from(x % (tile / 2)) + 0.5) / f64::from(tile) - 1.;
            let r = u.abs();
            let grain = f64::from(og_core::noise::perlin2(
                seed,
                u as f32 * 36.,
                t as f32 * 52.,
            ));
            let (tint, depth, rough, height) = if x < tile / 2 {
                let mottling = f64::from(og_core::noise::perlin2(
                    seed ^ 17,
                    u as f32 * 3.2,
                    t as f32 * 9.,
                ));
                // Undo the atlas gutter before tracing the geometry's veins.
                let phase = super::leaves::lateral_phase(u / 0.96, (t - 0.01) / 0.98)
                    + r * (grain * 0.035 + mottling * 0.12);
                let branch = (1. - (phase - phase.round()).abs() / 0.09).max(0.) * (1. - 0.75 * r);
                let rib = (1. - r / (0.062 - 0.042 * t)).max(0.);
                // Bend the fine areoles along the lateral veins; short cross
                // veins span the spaces between successive branches.
                let cells =
                    og_core::noise::worley2(seed ^ 87, u as f32 * 17., (phase * 6.5) as f32);
                let network = (1. - f64::from(cells.f2 - cells.f1) * 7.).max(0.);
                let cross = 11. * r + 0.55 * phase + 0.34 * mottling;
                let bridge = (1. - (cross - cross.round()).abs() / 0.14).max(0.) * (1. - r);
                let vein = rib + 0.83 * branch + 0.23 * network + 0.21 * bridge;
                // Chlorophyll recedes first along the margin. Keep the wax
                // response and the warm, dry edge registered with that loss.
                let dry = (2.8 * (r - 0.81) + 0.85 * mottling + 0.23 * grain).clamp(0., 1.);
                let tissue = 0.67 + 0.32 * mottling + 0.18 * grain - 0.09 * r;
                // The lamina bulges between lateral veins. Break up the
                // reflected sky at that scale as well as at the finer cells.
                let pocket = (phase - phase.round()).abs() * 2.;
                let bulge = pocket * (2. - pocket) * (1. - rib) * (1. - r);
                let cuticle = f64::from(og_core::noise::perlin2(
                    seed ^ 63,
                    u as f32 * 9.,
                    phase as f32 * 1.8,
                ));
                (
                    [
                        0.76 * tissue + 0.71 * vein + 0.55 * dry,
                        0.88 * tissue + 0.47 * vein - 0.22 * dry,
                        tissue + 0.16 * vein - 0.26 * dry,
                    ],
                    0.08 + 0.06 * (1. - t) + 0.62 * vein,
                    0.57 + 0.11 * vein + 0.23 * dry + 0.24 * cuticle - 0.08 * bulge,
                    0.0046 * vein
                        + 0.0011 * grain
                        + 0.0014 * mottling
                        + 0.006 * bulge
                        + 0.0028 * cuticle,
                )
            } else {
                let fan = u * (1. + 0.22 * t) + 0.025 * grain;
                let fibre = 0.64 * double::sin_cos(23. * fan + t).0
                    + 0.36 * double::sin_cos(71. * fan - 2. * t).0;
                let base = (1. - t) * (1. - t);
                let shade = 0.84 + 0.1 * fibre + 0.13 * grain - 0.14 * base;
                (
                    [shade, shade - 0.13 * base, shade - 0.44 * base],
                    0.04 + 0.15 * (1. - t) + 0.016 * fibre,
                    0.62 + 0.06 * fibre,
                    0.0013 * fibre + 0.00047 * grain,
                )
            };
            let i = 4 * ((y + y0) * side + x + x0) as usize;
            relief[(y * tile + x) as usize] = height;
            color[i..i + 3].copy_from_slice(&tint.map(|c| unorm(srgb(c))));
            finish[i] = unorm(depth);
            finish[i + 1] = unorm(rough + grain * 0.09);
        }
    }
    // Derivatives in fractions of blade width. Never sample across the
    // blade/petal boundary or leak a cluster card into the normal map.
    for y in 0..tile {
        for x in 0..tile {
            let lo = x / (tile / 2) * (tile / 2);
            let h = |x: u32, y: u32| relief[(y * tile + x) as usize];
            let dx = (h(x.saturating_sub(1).max(lo), y) - h((x + 1).min(lo + tile / 2 - 1), y))
                * f64::from(tile)
                * 0.25;
            let dy =
                (h(x, y.saturating_sub(1)) - h(x, (y + 1).min(tile - 1))) * f64::from(tile) * 0.16;
            let n = glam::DVec3::new(dx, dy, 1.).normalize();
            let i = 4 * ((y + y0) * side + x + x0) as usize;
            normal[i..i + 3].copy_from_slice(&n.to_array().map(|v| unorm(0.5 + 0.5 * v)));
        }
    }
    (side, color, finish, normal)
}

/// One broad leaf in the atlas. The blade's UVs run from stem (bottom)
/// to tip. Side veins bend towards the tip and end at the teeth of the
/// margin. Keep colour outside the cut for filtering at a distance.
pub(super) fn blade_texture() -> Vec<u8> {
    let n = super::ATLAS_TILE as usize;
    let mut rgba = Vec::with_capacity(n * n * 4);
    for y in 0..n {
        let t = 1.0 - (y as f64 + 0.5) / n as f64;
        // Round the blade's two shoulders inside its polygon. A hard
        // minimum leaves both corners visible even through the teeth.
        let join = |a: f64, b: f64| {
            let overlap = (0.48 - (a - b).abs()).max(0.0);
            a.min(b) - overlap * overlap / (4.0 * 0.48)
        };
        let width = join(join(3.0 * t, 1.06 - 0.48 * t), 2.3 * (1.0 - t));
        for x in 0..n {
            let u = 2.0 * (x as f64 + 0.5) / n as f64 - 1.0;
            let r = u.abs();
            let phase = 9.0 * (t - 0.13 * r - 0.05 * r * r) + 0.16 * u;
            let vein = (phase - phase.round()).abs();
            let edge = width * (1.0 - 0.15 * vein);
            let coverage = (0.5 + (edge - r) * n as f64 * 0.5).clamp(0.0, 1.0);
            let rib = (1.0 - r / (0.035 - 0.025 * t)).max(0.0);
            let side = (1.0 - vein / 0.09).max(0.0) * (1.0 - r);
            let shade = 0.95 - 0.12 * r + 0.05 * rib + 0.09 * side;
            let c = unorm(srgb(shade.min(1.0)));
            rgba.extend([c, c, c, unorm(coverage)]);
        }
    }
    rgba
}

/// A pine branchlet's needles for [`super::LeafShape::Tuft`] cards, as
/// [`TUFT_TEXELS`]² RGBA8 rows from the top (sRGB colour, straight alpha
/// its coverage): a twig up from the bottom's middle, ranks of needles
/// angled up and out from either side of it and a bud at its tip, each
/// tapering to its point and a little lighter or darker than the next.
/// The colour is near white, for the leaf's vertex colour to tint;
/// uncovered texels carry a middling needle's, so filtering and mips
/// keep the edge's colour.
pub fn tuft_texture() -> Vec<u8> {
    let n = TUFT_TEXELS as usize;
    let size = n as f64;
    let mut rng = Rng::new(0x7f1e);
    // Straight colour (luminance) and coverage per texel.
    let mut lum = vec![0.82f64; n * n];
    let mut cover = vec![0.0f64; n * n];
    let mut stroke = |a: [f64; 2], b: [f64; 2], width: f64, shade: f64| {
        let (a, b) = ([a[0] * size, a[1] * size], [b[0] * size, b[1] * size]);
        let half = 0.5 * width * size;
        let lo = [a[0].min(b[0]) - half - 1.0, a[1].min(b[1]) - half - 1.0];
        let hi = [a[0].max(b[0]) + half + 1.0, a[1].max(b[1]) + half + 1.0];
        let d = [b[0] - a[0], b[1] - a[1]];
        let len2 = (d[0] * d[0] + d[1] * d[1]).max(1e-9);
        for y in (lo[1].max(0.0) as usize)..(hi[1].min(size) as usize) {
            for x in (lo[0].max(0.0) as usize)..(hi[0].min(size) as usize) {
                let p = [x as f64 + 0.5 - a[0], y as f64 + 0.5 - a[1]];
                let t = ((p[0] * d[0] + p[1] * d[1]) / len2).clamp(0.0, 1.0);
                let (ex, ey) = (p[0] - d[0] * t, p[1] - d[1] * t);
                let dist = (ex * ex + ey * ey).sqrt();
                // Full width to two thirds along, then to its point.
                let w = half * (1.0 - ((t - 0.66) / 0.34).max(0.0)).max(0.15);
                let c = (w - dist + 0.5).clamp(0.0, 1.0);
                if c <= 0.0 {
                    continue;
                }
                let i = y * n + x;
                let a = c + cover[i] * (1.0 - c);
                lum[i] = (shade * c + lum[i] * cover[i] * (1.0 - c)) / a;
                cover[i] = a;
            }
        }
    };
    // The twig, leaning a little, from the foot to near the top.
    let tip = [0.5 + rng.range(-0.04, 0.04), 0.15];
    stroke([0.5, 1.0], tip, 0.012, 0.55);
    let at = |t: f64| [0.5 + (tip[0] - 0.5) * t, 1.0 + (tip[1] - 1.0) * t];
    let needle = |rng: &mut Rng, from: [f64; 2], angle: f64, length: f64| {
        let (s, c) = double::sin_cos(angle);
        // Kept inside the card with a texel to spare.
        let mut l = length;
        for _ in 0..8 {
            let e = [from[0] + s * l, from[1] - c * l];
            if e[0] > 0.01 && e[0] < 0.99 && e[1] > 0.01 {
                break;
            }
            l *= 0.85;
        }
        (
            from,
            [from[0] + s * l, from[1] - c * l],
            rng.range(0.009, 0.012),
            rng.range(0.78, 1.0),
        )
    };
    let mut strokes = Vec::new();
    // Along the twig: ranks of needles, a pair (one each side) every
    // 1/RANKS of its length from near its foot, angled 35 to 55 degrees
    // from it and longest at mid twig, each rank a little apart from the
    // next so the gaps between them stay open down the texture's mips.
    const RANKS: u32 = 26;
    for k in 0..RANKS {
        let t = 0.08 + 0.9 * (f64::from(k) + rng.range(0.0, 0.4)) / f64::from(RANKS);
        let length = rng.range(0.36, 0.44) * (1.0 - 0.5 * (t - 0.45).abs());
        for side in [1.0, -1.0] {
            let angle = side * double::to_radians(rng.range(35.0, 55.0));
            let length = length * rng.range(0.9, 1.0);
            strokes.push(needle(&mut rng, at(t), angle, length));
        }
    }
    // The bud at its tip: a few short needles.
    for k in 0..7 {
        let angle = double::to_radians(-30.0 + 10.0 * f64::from(k) + rng.range(-3.0, 3.0));
        let length = rng.range(0.1, 0.14);
        strokes.push(needle(&mut rng, tip, angle, length));
    }
    for (a, b, w, shade) in strokes {
        stroke(a, b, w, shade);
    }
    lum.iter()
        .zip(&cover)
        .flat_map(|(l, c)| [unorm(*l), unorm(*l), unorm(*l), unorm(*c)])
        .collect()
}

pub(super) fn unorm(v: f64) -> u8 {
    (v.clamp(0.0, 1.0) * 255.0).round() as u8
}

/// A linear value as sRGB.
pub(super) fn srgb(v: f64) -> f64 {
    let v = v.clamp(0.0, 1.0);
    if v <= 0.0031308 {
        v * 12.92
    } else {
        1.055 * double::pow(v, 1.0 / 2.4) - 0.055
    }
}

/// Value noise that tiles every `period` cells along x and y: smooth
/// between random values on a lattice of whole cells.
struct Tiled {
    period: [i64; 2],
    seed: u32,
}

impl Tiled {
    fn lattice(&self, x: i64, y: i64) -> f64 {
        let (x, y) = (x.rem_euclid(self.period[0]), y.rem_euclid(self.period[1]));
        let h = og_core::hash::mix64(
            og_core::hash::mix64(u64::from(self.seed) ^ x as u64) ^ (y as u64).rotate_left(29),
        );
        og_core::hash::unit24_of64(h) as f64
    }

    fn at(&self, x: f64, y: f64) -> f64 {
        let (x0, y0) = (x.floor(), y.floor());
        let (fx, fy) = (x - x0, y - y0);
        let (sx, sy) = (fx * fx * (3.0 - 2.0 * fx), fy * fy * (3.0 - 2.0 * fy));
        let (i, j) = (x0 as i64, y0 as i64);
        let a = self.lattice(i, j) + (self.lattice(i + 1, j) - self.lattice(i, j)) * sx;
        let b = self.lattice(i, j + 1) + (self.lattice(i + 1, j + 1) - self.lattice(i, j + 1)) * sx;
        a + (b - a) * sy
    }
}

/// Octaves of [`Tiled`] noise over the unit square, `cells` lattice cells
/// across x and `rows` down y at the first octave, 0..1.
fn fbm(seed: u32, u: f64, v: f64, cells: [i64; 2], octaves: u32) -> f64 {
    let (mut sum, mut amp, mut norm) = (0.0, 1.0, 0.0);
    let mut c = cells;
    for o in 0..octaves {
        let n = Tiled {
            period: c,
            seed: seed.wrapping_add(o * 0x9e37),
        };
        sum += amp * n.at(u * c[0] as f64, v * c[1] as f64);
        norm += amp;
        amp *= 0.5;
        c = [c[0] * 2, c[1] * 2];
    }
    sum / norm
}

/// Cells of a tiled Voronoi over the unit square, `cells` across and
/// `rows` down: the distance to the nearest site, the gap to the second
/// nearest (0 on a crack) and the nearest site's own random value.
fn voronoi(seed: u32, u: f64, v: f64, cells: [i64; 2]) -> (f64, f64, f64) {
    let (x, y) = (u * cells[0] as f64, v * cells[1] as f64);
    let (cx, cy) = (x.floor() as i64, y.floor() as i64);
    let mut best = (f64::MAX, f64::MAX, 0.0);
    for dy in -1..=1 {
        for dx in -1..=1 {
            let (i, j) = (cx + dx, cy + dy);
            let (wi, wj) = (i.rem_euclid(cells[0]), j.rem_euclid(cells[1]));
            let h = og_core::hash::mix64(
                og_core::hash::mix64(u64::from(seed) ^ wi as u64) ^ (wj as u64).rotate_left(23),
            );
            let mut r = Rng::new((h >> 32) as u32 ^ h as u32);
            let (sx, sy) = (i as f64 + r.next_f64(), j as f64 + r.next_f64());
            let value = r.next_f64();
            let (ex, ey) = (x - sx, y - sy);
            let d = (ex * ex + ey * ey).sqrt();
            if d < best.0 {
                best = (d, best.0, value);
            } else if d < best.1 {
                best.1 = d;
            }
        }
    }
    (best.0, best.1 - best.0, best.2)
}

/// A bark's height (0 deep in a crack, 1 on a ridge) and its own shade
/// (a multiplier on its colour) at `(u, v)` of the tile, `u` round the
/// stem and `v` along it.
fn bark_at(pattern: BarkPattern, u: f64, v: f64) -> (f64, f64) {
    match pattern {
        BarkPattern::Smooth => {
            let streak = fbm(11, u, v, [24, 3], 3);
            let blotch = fbm(12, u, v, [3, 3], 3);
            (0.5 + 0.3 * (streak - 0.5), 0.85 + 0.3 * blotch)
        }
        BarkPattern::Furrowed => {
            // Ridges along the stem, wandering, splitting and rejoining.
            let warp = fbm(21, u, v, [4, 2], 3) - 0.5;
            let x = (u + 0.18 * warp) * 7.0 + 0.6 * (fbm(22, u, v, [8, 2], 2) - 0.5);
            let tri = 1.0 - (2.0 * (x - x.floor()) - 1.0).abs();
            let ridge = tri * tri * (3.0 - 2.0 * tri);
            let crack = fbm(23, u, v, [14, 6], 3);
            let h = (ridge * (0.7 + 0.5 * crack)).clamp(0.0, 1.0);
            (h, 0.5 + 0.6 * h + 0.15 * (crack - 0.5))
        }
        BarkPattern::Plates => {
            let (_, gap, value) = voronoi(31, u, v, [5, 8]);
            let edge = (gap / 0.22).clamp(0.0, 1.0);
            let plate = edge * (2.0 - edge);
            let grain = fbm(32, u, v, [20, 20], 2);
            (
                plate * (0.8 + 0.2 * grain),
                0.4 + 0.65 * plate * (0.75 + 0.5 * value),
            )
        }
        BarkPattern::Peeling => {
            // Pale bark with dark lenticels across the stem and patches
            // peeled back to darker wood.
            let band = fbm(41, u, v, [3, 16], 2);
            let dash = fbm(42, u, v, [10, 40], 2);
            let lenticel =
                ((dash - 0.62) / 0.1).clamp(0.0, 1.0) * ((band - 0.4) / 0.2).clamp(0.0, 1.0);
            let peel = ((fbm(43, u, v, [4, 6], 3) - 0.6) / 0.08).clamp(0.0, 1.0);
            let h = 0.7 - 0.5 * lenticel - 0.25 * peel;
            (h, (1.0 - 0.75 * lenticel) * (1.0 - 0.45 * peel))
        }
        BarkPattern::Ringed => {
            let y = v * 6.0;
            let f = y - y.floor();
            let ring = (1.0 - (f - 0.5).abs() * 2.0).clamp(0.0, 1.0);
            let node = 1.0 - ((f - 0.04).abs() / 0.04).clamp(0.0, 1.0);
            let streak = fbm(51, u, v, [16, 2], 2);
            (
                0.55 + 0.35 * ring - 0.4 * node,
                0.9 + 0.15 * (streak - 0.5) - 0.45 * node,
            )
        }
    }
}

/// The bark of `b` as two [`BARK_TEXELS`]² RGBA8 images that tile: its
/// colour (sRGB, opaque; `b.color` times the pattern's shade) and its
/// tangent-space normal map (linear; red towards +u round the stem, green
/// up the image).
pub fn bark_texture(b: &Bark) -> (Vec<u8>, Vec<u8>) {
    let n = BARK_TEXELS as usize;
    let mut height = vec![0.0f64; n * n];
    let mut shade = vec![0.0f64; n * n];
    for y in 0..n {
        for x in 0..n {
            let (u, v) = ((x as f64 + 0.5) / n as f64, (y as f64 + 0.5) / n as f64);
            let (h, s) = bark_at(b.pattern, u, v);
            height[y * n + x] = h;
            shade[y * n + x] = s;
        }
    }
    let mut colour = Vec::with_capacity(n * n * 4);
    let mut normal = Vec::with_capacity(n * n * 4);
    // Relief: how many texels of height the deepest crack is.
    let depth = match b.pattern {
        BarkPattern::Smooth => 1.0,
        BarkPattern::Peeling | BarkPattern::Ringed => 2.0,
        BarkPattern::Furrowed | BarkPattern::Plates => 5.0,
    };
    for y in 0..n {
        for x in 0..n {
            let s = shade[y * n + x].clamp(0.0, 2.0);
            for c in b.color {
                colour.push(unorm(srgb(f64::from(c) * s)));
            }
            colour.push(255);
            let h = |dx: isize, dy: isize| {
                let xx = (x as isize + dx).rem_euclid(n as isize) as usize;
                let yy = (y as isize + dy).rem_euclid(n as isize) as usize;
                height[yy * n + xx]
            };
            let du = 0.5 * (h(1, 0) - h(-1, 0)) * depth;
            let dv = 0.5 * (h(0, 1) - h(0, -1)) * depth;
            // Tilted away from the rise: against +u where it climbs to
            // +u, and up the image where it climbs down it (+v).
            let (nx, ny, nz) = (-du, dv, 1.0);
            let len = (nx * nx + ny * ny + nz * nz).sqrt();
            for c in [nx / len, ny / len, nz / len] {
                normal.push(unorm(0.5 + 0.5 * c));
            }
            normal.push(255);
        }
    }
    (colour, normal)
}
