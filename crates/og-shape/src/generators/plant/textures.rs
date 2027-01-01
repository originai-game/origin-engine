//! The textures a plant draws with, painted here so the cook and
//! og.procgen.plant draw the same: veined blades for the leaf atlas,
//! a pine branchlet's needles for
//! [`super::LeafShape::Tuft`] cards ([`tuft_texture`]) and the bark
//! ([`bark_texture`]: a colour and a normal map that tile, in one of five
//! patterns). Rows from the top, RGBA8.

use super::desc::{Bark, BarkPattern, LeafOutline, LeafShape, Leaves, Plant};
use super::outline::{Outline, VARIANTS};

use og_core::math::double;
use og_core::rng::Rng;

/// A [`super::LeafShape::Tuft`]'s texture's side, in texels: a needle about
/// 1.5 mm across on a 40 cm card is two texels wide.
pub const TUFT_TEXELS: u32 = 256;

/// The side of the texture broad leaves are cut by, in texels.
pub const LEAF_TEXELS: u32 = 256;

/// The grey green of a crust of lichen (linear).
pub(super) const LICHEN: [f64; 3] = [0.3, 0.33, 0.25];

/// A bark texture's texels to a [`super::BARK_TILE`] of wood.
const BARK_TEXELS: u32 = 256;

/// The tiles a bark's texture holds across, the second its younger bark, and
/// how many of them it is tall: a long plate needs room not to repeat.
pub(super) fn bark_size(b: &Bark) -> (u32, f64) {
    let tall = b.pattern == BarkPattern::Plates || b.upper.is_some();
    (
        1 + u32::from(b.upper.is_some()),
        if tall { 2.0 } else { 1.0 },
    )
}

/// The left half carries a blade, the right half a petal. Cluster cards
/// keep their baked colour and an averaged optical depth, never a cutout
/// derived from the veins of a single leaf.
pub fn botanical_maps(p: &Plant, atlas: Option<Vec<u8>>) -> (u32, Vec<u8>, Vec<u8>, Vec<u8>) {
    let seed = p.seed;
    let blade = p.leaves.map(|l| {
        let shape = Outline::new(&l.outline, l.width, 0);
        (l, shape)
    });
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
                (
                    [
                        0.76 * tissue + 0.71 * vein + 0.55 * dry,
                        0.88 * tissue + 0.47 * vein - 0.22 * dry,
                        tissue + 0.16 * vein - 0.26 * dry,
                    ],
                    0.08 + 0.06 * (1. - t) + 0.62 * vein,
                    0.44 + 0.17 * vein + 0.26 * dry,
                    0.0046 * vein + 0.00045 * grain + 0.0014 * mottling,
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
            color[i + 3] = match &blade {
                // The mesh runs to the envelope; the texture cuts the rest.
                Some((l, shape)) if x < tile / 2 => {
                    let along = ((t - 0.01) / 0.98).clamp(0., 1.);
                    let edge = 0.5 * l.width * l.outline.envelope(along);
                    cover(
                        shape.inside((u / 0.96).clamp(-1., 1.) * edge, along),
                        f64::from(tile / 2),
                    )
                }
                _ => 255,
            };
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
            // Up the image, as the rows run down it.
            let dy =
                (h(x, (y + 1).min(tile - 1)) - h(x, y.saturating_sub(1))) * f64::from(tile) * 0.16;
            let n = glam::DVec3::new(dx, dy, 1.).normalize();
            let i = 4 * ((y + y0) * side + x + x0) as usize;
            normal[i..i + 3].copy_from_slice(&n.to_array().map(|v| unorm(0.5 + 0.5 * v)));
        }
    }
    (side, color, finish, normal)
}

/// How much of a leaf's square texel holds it: `inside` its outline in leaf
/// lengths, on `n` texels a length.
fn cover(inside: f64, n: f64) -> u8 {
    unorm((0.5 + inside * n).clamp(0.0, 1.0))
}

/// A leaf variant's square in the texture, less the gutter that keeps its
/// neighbours out of its mips: where `[across, along]` (0..1 each, along
/// from the stem) of variant `v` lies in it, rows from the top.
pub(super) fn variant_uv(v: u32, [across, along]: [f64; 2]) -> [f32; 2] {
    const GUTTER: f64 = 4.0 / LEAF_TEXELS as f64;
    let side = 1.0 / f64::from(VARIANTS);
    let at =
        |cell: u32, k: f64| (f64::from(cell) * side + GUTTER + k * (side - 2.0 * GUTTER)) as f32;
    [at(v % VARIANTS, across), at(v / VARIANTS, 1.0 - along)]
}

/// The texture a plant's leaves are cut by when no atlas holds it: its side
/// and RGBA8 texels. `None` for leaves that are their geometry alone.
pub fn leaf_texture(p: &Plant) -> Option<(u32, Vec<u8>)> {
    let lv = p.leaves.as_ref().filter(|_| p.leaf_mesh.is_none())?;
    match lv.shape {
        LeafShape::Tuft => Some((TUFT_TEXELS, tuft_texture())),
        LeafShape::Blade => Some((LEAF_TEXELS, blade_textures(&lv.outline, lv.width).0)),
        LeafShape::Shoot => Some((LEAF_TEXELS, Sprig::new(lv).rgba)),
        LeafShape::Needles => None,
    }
}

/// How thick a plant's broad leaves are and how rough, over what
/// [`leaf_texture`] covers or, with `atlas`, the cards' atlas: its side and
/// RGBA8 texels, red the optical thickness (the veins pass the least light)
/// and green the roughness. `None` for leaves of another shape.
pub fn leaf_finish(p: &Plant, atlas: bool) -> Option<(u32, Vec<u8>)> {
    let broad = |l: &&Leaves| l.shape == LeafShape::Blade && p.leaf_mesh.is_none();
    // Petals read one spot of the leaves' texture: a vein's.
    let lv = p
        .leaves
        .as_ref()
        .filter(broad)
        .filter(|_| p.flowers.is_none())?;
    let own = blade_textures(&lv.outline, lv.width).1;
    if !atlas {
        return Some((LEAF_TEXELS, own));
    }
    // Half the atlas's size: a card's leaves are a mean leaf.
    let (side, tile) = (super::ATLAS_TEXELS / 2, super::ATLAS_TILE / 2);
    let mut out = [unorm(LAMINA), unorm(LEAF_ROUGH), 0, 255].repeat((side * side) as usize);
    let [x0, y0] = super::clusters::OWN_AT.map(|k| k * tile);
    for y in 0..tile {
        for x in 0..tile {
            let to = 4 * ((y + y0) * side + x + x0) as usize;
            for k in 0..2 {
                let at = |i: u32, j: u32| {
                    u32::from(own[(4 * ((2 * y + j) * LEAF_TEXELS + 2 * x + i)) as usize + k])
                };
                out[to + k] = ((at(0, 0) + at(1, 0) + at(0, 1) + at(1, 1) + 2) / 4) as u8;
            }
        }
    }
    Some((side, out))
}

/// A leaf's optical thickness between its veins, and its roughness there.
const LAMINA: f64 = 0.06;
const LEAF_ROUGH: f64 = 0.74;

/// [`VARIANTS`]² broad leaves, each cut by its own [`Outline`] and veined
/// to its lobes or teeth, and their thickness and roughness ([`leaf_finish`]).
/// Colour runs on outside the cut for filtering at a distance; the midrib is
/// opaque and near white from stem to tip.
fn blade_textures(o: &LeafOutline, width: f64) -> (Vec<u8>, Vec<u8>) {
    let (n, cell) = (LEAF_TEXELS, LEAF_TEXELS / VARIANTS);
    let shapes: Vec<Outline> = (0..VARIANTS * VARIANTS)
        .map(|v| Outline::new(o, width, v))
        .collect();
    let veins = f64::from(match o.teeth {
        0 => 8,
        t if t > 12 => t.div_ceil(2),
        t => t,
    });
    let mut rgba = Vec::with_capacity((n * n * 4) as usize);
    let mut finish = Vec::with_capacity((n * n * 4) as usize);
    for y in 0..n {
        for x in 0..n {
            let v = y / cell * VARIANTS + x / cell;
            // The texel's place on the leaf, by the inverse of its corners.
            let (lo, hi) = (variant_uv(v, [0.0, 1.0]), variant_uv(v, [1.0, 0.0]));
            let along = |k: u32, a: f32, b: f32| {
                ((f64::from(k) + 0.5) / f64::from(n) - f64::from(a)) / f64::from(b - a)
            };
            let u = 2.0 * along(x, lo[0], hi[0]) - 1.0;
            let t = 1.0 - along(y, lo[1], hi[1]);
            let (r, shape) = (u.abs(), &shapes[v as usize]);
            let across = 0.5 * width * u;
            let vein = shape.rib(across, t).map_or_else(
                || {
                    let phase = shape.vein(veins, across, t);
                    (phase - phase.round()).abs() / 0.09
                },
                |d| d / 0.008,
            );
            let rib = (1.0 - r / (0.035 - 0.025 * t.clamp(0.0, 1.0))).max(0.0);
            let side = (1.0 - vein).max(0.0) * (1.0 - r).max(0.0);
            // Its tissue is uneven, darker and drier towards its margin.
            let noise = |seed: u32, k: f64| {
                let at = [(u + 3.0 * f64::from(v)) * width * k, t * k].map(|c| c as f32);
                f64::from(og_core::noise::perlin2(seed, at[0], at[1]))
            };
            let uneven = 0.6 * noise(81, 5.0) + 0.4 * noise(82, 17.0);
            let margin = (-shape.inside(across, t) / 0.05 + 1.0).clamp(0.0, 1.0);
            let shade = 0.87 + 0.16 * uneven - 0.1 * margin + 0.2 * rib.max(side);
            let c = unorm(srgb(shade.min(1.0)));
            rgba.extend([c, c, c, cover(shape.inside(across, t), f64::from(cell))]);
            let depth = LAMINA * (1.0 + uneven) + (0.62 * rib).max(0.42 * side) + 0.1 * margin;
            finish.extend([
                unorm(depth),
                unorm(LEAF_ROUGH + 0.12 * rib.max(side)),
                0,
                255,
            ]);
        }
    }
    (rgba, finish)
}

/// A pine branchlet's needles for [`super::LeafShape::Tuft`] cards, as
/// [`TUFT_TEXELS`]² RGBA8 rows from the top (sRGB colour, straight alpha
/// its coverage): a twig up from the bottom's middle, ranks of needles
/// angled up and out from either side of it and a bud at its tip, each
/// tapering to its point and a little lighter or darker than the next.
/// The colour is near white, for the leaf's vertex colour to tint;
/// uncovered texels carry a middling needle's, so filtering and mips
/// keep the edge's colour.
pub(super) fn tuft_texture() -> Vec<u8> {
    let n = TUFT_TEXELS as usize;
    let mut rng = Rng::new(0x7f1e);
    let mut ink = Ink::new([n; 2], [1.0 / n as f64; 2], 0.82);
    // The twig, leaning a little, from the foot to near the top.
    let tip = [0.5 + rng.range(-0.04, 0.04), 0.15];
    ink.stroke([0.5, 1.0], tip, 0.012, [0.55; 3]);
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
        ink.stroke(a, b, w, [shade; 3]);
    }
    ink.rgba().into_flattened()
}

/// Strokes laid one over another on a picture, in its own units.
struct Ink {
    /// Its texels across and down, and how large each is.
    n: [usize; 2],
    texel: [f64; 2],
    /// Straight colour and coverage per texel.
    color: Vec<[f64; 3]>,
    cover: Vec<f64>,
}

impl Ink {
    fn new(n: [usize; 2], texel: [f64; 2], ground: f64) -> Self {
        Ink {
            n,
            texel,
            color: vec![[ground; 3]; n[0] * n[1]],
            cover: vec![0.0; n[0] * n[1]],
        }
    }

    /// A line `width` wide from `a` to its point at `b`.
    fn stroke(&mut self, a: [f64; 2], b: [f64; 2], width: f64, color: [f64; 3]) {
        let half = 0.5 * width;
        let d = [b[0] - a[0], b[1] - a[1]];
        let len2 = (d[0] * d[0] + d[1] * d[1]).max(1e-18);
        let span = |k: usize| {
            let lo = (a[k].min(b[k]) - half) / self.texel[k] - 1.0;
            let hi = (a[k].max(b[k]) + half) / self.texel[k] + 1.0;
            (lo.max(0.0) as usize)..(hi.clamp(0.0, self.n[k] as f64) as usize)
        };
        let soft = 0.5 * (self.texel[0] + self.texel[1]);
        for y in span(1) {
            for x in span(0) {
                let p = [
                    (x as f64 + 0.5) * self.texel[0] - a[0],
                    (y as f64 + 0.5) * self.texel[1] - a[1],
                ];
                let t = ((p[0] * d[0] + p[1] * d[1]) / len2).clamp(0.0, 1.0);
                let (ex, ey) = (p[0] - d[0] * t, p[1] - d[1] * t);
                let dist = (ex * ex + ey * ey).sqrt();
                // Full width to two thirds along, then to its point.
                let w = half * (1.0 - ((t - 0.66) / 0.34).max(0.0)).max(0.15);
                let c = ((w - dist) / soft + 0.5).clamp(0.0, 1.0);
                if c <= 0.0 {
                    continue;
                }
                let i = y * self.n[0] + x;
                let under = self.cover[i] * (1.0 - c);
                let a = c + under;
                for (own, new) in self.color[i].iter_mut().zip(color) {
                    *own = (new * c + *own * under) / a;
                }
                self.cover[i] = a;
            }
        }
    }

    fn rgba(&self) -> Vec<[u8; 4]> {
        let texels = self.color.iter().zip(&self.cover);
        texels
            .map(|(c, a)| [unorm(c[0]), unorm(c[1]), unorm(c[2]), unorm(*a)])
            .collect()
    }
}

/// The spot of a [`Sprig`]'s texture that is opaque and white, for what is
/// drawn whole beside it.
pub(super) const OPAQUE: [f32; 2] = [0.5, 0.5];

/// A twig clad in needles as one flat picture, at their real size: what a
/// [`LeafShape::Shoot`] is made of.
pub(super) struct Sprig {
    /// Across it and along it (m).
    pub size: [f64; 2],
    /// The share of it the needles cover, and their mean light.
    pub fill: f64,
    pub light: f64,
    rgba: Vec<u8>,
}

impl Sprig {
    /// How many lie side by side in the texture, each a little unlike.
    pub const PICTURES: u32 = 2;
    /// The gutter round each, in texels.
    const GUTTER: usize = 4;

    /// Where `[across, along]` (0..1 each, along from its foot) of picture
    /// `k` lies in the texture.
    pub fn uv(k: u32, [across, along]: [f64; 2]) -> [f32; 2] {
        let g = Self::GUTTER as f64 / f64::from(LEAF_TEXELS);
        let wide = 1.0 / f64::from(Self::PICTURES);
        [
            (f64::from(k) * wide + g + across * (wide - 2.0 * g)) as f32,
            (g + (1.0 - along) * (1.0 - 2.0 * g)) as f32,
        ]
    }

    pub fn new(lv: &Leaves) -> Self {
        let long = lv.needle.clamp(0.004, 0.3);
        // A spruce's 17 mm needle is 1.1 mm across and stands off its twig, a
        // pine's 55 mm one 1.6 mm and lies along it.
        let thick = 0.0009 + 0.013 * long;
        let lean = (62.0 - 350.0 * long).clamp(28.0, 60.0).to_radians();
        // How far one strays from the next: the longer, the looser.
        let stray = 0.1 + 3.0 * long;
        let size = [
            2.0 * long * double::sin_cos(lean + 0.6 * stray).0 + 2.0 * thick,
            (3.2 * long).max(0.12),
        ];
        let n = LEAF_TEXELS as usize;
        let (wide, g) = (n / Self::PICTURES as usize, Self::GUTTER);
        let inner = [wide - 2 * g, n - 2 * g];
        let texel = [size[0] / inner[0] as f64, size[1] / inner[1] as f64];
        let mut rng = Rng::new(0x5b21);
        let mut rgba = vec![[217, 217, 217, 0]; n * n];
        let (mut fill, mut light) = (0.0, 0.0);
        for k in 0..Self::PICTURES as usize {
            let mut ink = Ink::new(inner, texel, 0.85);
            let middle = 0.5 * size[0];
            // From the foot at the bottom, to where the last needles reach
            // the top.
            let twig = size[1] - 0.8 * long;
            ink.stroke(
                [middle, size[1]],
                [middle, size[1] - twig],
                1.5 * thick,
                [0.8, 0.5, 0.5],
            );
            // Long needles come in pairs, off the younger part of the twig.
            let (pair, bare) = if long > 0.035 { (2, 0.22) } else { (1, 0.0) };
            // Room between long ones, or a few metres off a sprig is one leaf.
            let step = if pair > 1 { 9.6 } else { 2.2 } * thick;
            let ranks = (twig * (1.0 - bare) / step).round().max(4.0) as u32;
            for r in 0..ranks {
                for side in [-1.0, 1.0] {
                    let at = (f64::from(r) + rng.range(0.1, 0.9)) / f64::from(ranks);
                    let up = twig * (bare + (1.0 - bare) * at);
                    // Needles stand all round a twig: seen from one side most
                    // reach out short. A flat spray's are combed to its sides.
                    let round = if lv.rows == 2 {
                        rng.range(0.8, 1.0)
                    } else {
                        double::sin_cos(0.5 * double::PI * rng.range(0.2, 1.0)).0
                    };
                    // Those near its end close round the bud.
                    let close = 1.0 - 0.6 * at * at;
                    let (sin, cos) = double::sin_cos(lean * close + stray * rng.range(-1.0, 1.0));
                    for k in 0..pair {
                        let splay = 0.09 * (f64::from(k) - 0.5 * f64::from(pair - 1));
                        let reach = long * rng.range(0.82, 1.0);
                        let out = (reach * (sin + splay * cos) * round).min(middle - 0.5 * thick);
                        let to = [
                            middle + side * out,
                            (size[1] - up - reach * (cos - splay * sin)).max(0.0),
                        ];
                        let shade = rng.range(0.72, 1.0);
                        ink.stroke([middle, size[1] - up], to, thick, [shade; 3]);
                    }
                }
            }
            for (i, texel) in ink.rgba().into_iter().enumerate() {
                let (x, y) = (i % inner[0], i / inner[0]);
                rgba[(y + g) * n + k * wide + g + x] = texel;
                if texel[3] >= 128 {
                    fill += 1.0;
                    light += f64::from(og_core::color::srgb8_to_linear(texel[1]));
                }
            }
        }
        light /= fill;
        fill /= (Self::PICTURES as usize * inner[0] * inner[1]) as f64;
        for y in n / 2 - 2..n / 2 + 2 {
            rgba[y * n + n / 2 - 2..y * n + n / 2 + 2].fill([255; 4]);
        }
        Sprig {
            size,
            fill,
            light,
            rgba: rgba.into_flattened(),
        }
    }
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
        // Its plates are as long as the bark says ([`plates`]).
        BarkPattern::Plates => (0.0, 0.0),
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

/// A point of a bark: how high it stands, in texels, the multiplier on its
/// colour, and how far that turns to the red of fresh wood under it.
#[derive(Clone, Copy, Default)]
struct Scale {
    height: f64,
    shade: f64,
    fresh: f64,
}

/// Cells `wide` across a tile and `long` up two, pushed about by `loose` of a
/// tile: how far, in tiles, `(x, y)` is from the nearest crack between them,
/// how nearly upright that crack runs (0..1), and the cell's random value.
fn split(seed: u32, x: f64, y: f64, [wide, long]: [i64; 2], loose: f64) -> (f64, f64, f64) {
    const E: f64 = 1e-3;
    let gap = |x: f64, y: f64| {
        let push = |k: u32| loose * (fbm(seed ^ k, x, 0.5 * y, [6, 6], 3) - 0.5);
        let (_, gap, value) = voronoi(seed, x + push(1), 0.5 * y + push(2), [wide, long]);
        (gap, value)
    };
    let (g, value) = gap(x, y);
    let (dx, dy) = ((gap(x + E, y).0 - g) / E, (gap(x, y + E).0 - g) / E);
    let slope = (dx * dx + dy * dy).sqrt().max(1.0);
    (g / slope, (dx / slope).abs().min(1.0), value)
}

/// `depth` as sheets lying on one another: how many lie under a point, their
/// torn edges a short climb, how near an edge it is (0..1), and a random
/// value for the sheet it is on.
fn sheets(seed: u32, depth: f64) -> (f64, f64, f64) {
    const EDGE: f64 = 0.16;
    let level = depth.floor();
    let climb = ((depth - level - 1.0 + EDGE) / EDGE).max(0.0);
    let value = og_core::hash::mix64(u64::from(seed) ^ (level as i64 as u64).rotate_left(17));
    let edge = 1.0 - (2.0 * climb - 1.0).abs();
    let climb = climb * climb * (3.0 - 2.0 * climb);
    (
        level + climb,
        edge.clamp(0.0, 1.0),
        f64::from(og_core::hash::unit24_of64(value)),
    )
}

/// The thick bark of an old conifer: slabs `length` times as long as wide,
/// parted by deep furrows up the stem and shallower cracks across it, each
/// built of thin sheets that have scaled off to different depths.
fn plates(length: f64, x: f64, y: f64) -> Scale {
    const WIDE: i64 = 5;
    let v = 0.5 * y;
    let long = ((2.0 * WIDE as f64 / length).round() as i64).max(2);
    let (far, upright, value) = split(31, x, y, [WIDE, long], 0.1);
    // A furrow is two or three centimetres across up the stem, narrowing and
    // widening along it; a crack across is under one.
    let open = (0.25 + 1.1 * fbm(33, x, v, [7, 12], 3)) * (0.014 + 0.034 * upright * upright);
    let slab = 1.0 - double::exp(-(far / open) * (far / open));
    let worn = fbm(34, x, v, [9, 12], 4);
    let fine = fbm(32, x, v, [48, 40], 3);
    let (stands, edge, tone) = sheets(35, 4.5 * slab + 6.0 * worn + 0.7 * fine);
    let grain = fbm(36, x, v, [90, 120], 2);
    // What scaled off last shows red; the oldest face is grey.
    let young = ((6.6 - stands) / 3.0).clamp(0.0, 1.0);
    Scale {
        height: 5.0 * slab + 1.15 * stands + 1.0 * grain,
        shade: 0.2
            + slab * (0.5 + 0.16 * value + 0.22 * tone + 0.4 * (grain - 0.5) + 0.3 * (fine - 0.5))
            - 0.1 * edge * slab,
        fresh: (0.35 + 0.5 * tone) * young,
    }
}

/// Young bark: sheets as thin as paper, longer up the stem than round it,
/// their edges curling off it.
fn flakes(x: f64, y: f64) -> Scale {
    let v = 0.5 * y;
    let bend = |k| 0.12 * (fbm(k, x, v, [5, 5], 3) - 0.5);
    let worn = fbm(61, x + bend(65), v + bend(66), [9, 7], 3);
    let fine = fbm(62, x, v, [30, 24], 3);
    let (stands, edge, tone) = sheets(63, 7.0 * worn + 0.9 * fine);
    let grain = fbm(64, x, v, [14, 120], 3);
    Scale {
        height: 0.9 * stands + 0.5 * edge + 0.5 * grain + 0.8 * fine,
        shade: 0.66 + 0.5 * tone + 0.35 * (grain - 0.5) + 0.4 * (fine - 0.5) - 0.18 * edge,
        fresh: 0.6 * (1.0 - tone) * (1.0 - tone),
    }
}

/// Round spots over the unit square, one to a cell `n` to a side for `share`
/// of the cells: how far inside the deepest `(u, v)` lies, in cells, negative
/// off them all.
fn spots(seed: u32, u: f64, v: f64, n: i64, share: f64) -> f64 {
    let (x, y) = (u * n as f64, v * n as f64);
    let (cx, cy) = (x.floor() as i64, y.floor() as i64);
    let near = (-1..=1).flat_map(|dy| (-1..=1).map(move |dx| (cx + dx, cy + dy)));
    near.fold(-1.0, |deepest, (i, j)| {
        let (wi, wj) = (i.rem_euclid(n) as u64, j.rem_euclid(n) as u64);
        let h =
            og_core::hash::mix64(og_core::hash::mix64(u64::from(seed) ^ wi) ^ wj.rotate_left(23));
        let mut r = Rng::new((h >> 32) as u32 ^ h as u32);
        if r.next_f64() >= share {
            return deepest;
        }
        let (dx, dy) = (x - i as f64 - r.next_f64(), y - j as f64 - r.next_f64());
        let size = r.range(0.2, 0.62);
        deepest.max(size - (dx * dx + dy * dy).sqrt())
    })
}

/// How thickly lichen covers a point of a bark it covers `share` of (0..1),
/// and its own shade: crusts from a lentil's size to a palm's, run together
/// where there is much of it, thin at their edges.
fn lichen(share: f64, u: f64, v: f64) -> (f64, f64) {
    let push = |k| 0.05 * (fbm(k, u, v, [14, 14], 3) - 0.5);
    let (x, y) = (u + push(71), v + push(72));
    // Three sizes, each covering half of what cells it has.
    let cells = 2.0 * (1.0 - double::pow(1.0 - share, 1.0 / 3.0));
    let thick = [(73, 6), (74, 14), (75, 31)]
        .map(|(seed, n)| (spots(seed, x, y, n, cells) / 0.14).clamp(0.0, 1.0))
        .into_iter()
        .fold(0.0, f64::max);
    let grain = fbm(76, u, v, [70, 70], 2);
    (
        thick * (0.55 + 0.9 * (grain - 0.2)).clamp(0.0, 1.0),
        0.8 + 0.5 * (grain - 0.5),
    )
}

/// The bark of `b` as two RGBA8 images that tile, and their width and height:
/// its colour (sRGB, opaque; `b.color` times the pattern's shade) and its
/// tangent-space normal map (linear; red towards +u round the stem, green
/// up the image). With an upper bark the left half is the older one's and the
/// right half its own, each tiling within its half.
pub fn bark_texture(b: &Bark) -> (Vec<u8>, Vec<u8>, [u32; 2]) {
    let n = BARK_TEXELS as usize;
    let (halves, tall) = bark_size(b);
    let (width, rows) = (
        n * halves as usize,
        (f64::from(BARK_TEXELS) * tall) as usize,
    );
    // How many texels of height the deepest crack is.
    let depth = match b.pattern {
        BarkPattern::Smooth => 1.0,
        BarkPattern::Peeling | BarkPattern::Ringed => 2.0,
        BarkPattern::Furrowed | BarkPattern::Plates => 5.0,
    };
    let mut bark = vec![Scale::default(); width * rows];
    for y in 0..rows {
        for x in 0..width {
            let u = ((x % n) as f64 + 0.5) / n as f64;
            let v = (y as f64 + 0.5) / n as f64;
            bark[y * width + x] = if x >= n {
                flakes(u, v)
            } else if b.pattern == BarkPattern::Plates {
                plates(b.plate_length, u, v)
            } else {
                let (height, shade) = bark_at(b.pattern, u, v.fract());
                Scale {
                    height: height * depth,
                    shade,
                    fresh: 0.0,
                }
            };
        }
    }
    let mut colour = Vec::with_capacity(width * rows * 4);
    let mut normal = Vec::with_capacity(width * rows * 4);
    for y in 0..rows {
        for x in 0..width {
            let s = bark[y * width + x];
            let of = b.upper.filter(|_| x >= n).map_or(b.color, |u| u.color);
            let red = [
                1.0 + 0.5 * s.fresh,
                1.0 - 0.1 * s.fresh,
                1.0 - 0.4 * s.fresh,
            ];
            let (crust, tone) = if b.lichen > 0.0 {
                let [u, v] = [x % n, y].map(|k| (k as f64 + 0.5) / n as f64);
                lichen(b.lichen, u, v.fract())
            } else {
                (0.0, 0.0)
            };
            for ((c, red), pale) in of.into_iter().zip(red).zip(LICHEN) {
                let wood = f64::from(c) * s.shade.clamp(0.0, 2.0) * red;
                colour.push(unorm(srgb(wood + (pale * tone - wood) * crust)));
            }
            colour.push(255);
            // Each half wraps round on itself.
            let h = |dx: usize, dy: usize| {
                let half = x / n * n;
                bark[(y + dy) % rows * width + half + (x - half + dx) % n].height
            };
            let du = 0.5 * (h(1, 0) - h(n - 1, 0));
            let dv = 0.5 * (h(0, 1) - h(0, rows - 1));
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
    (colour, normal, [width as u32, rows as u32])
}
