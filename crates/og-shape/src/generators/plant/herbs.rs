//! Low broad-leaved herbs as cards for a field of blades: each picture one
//! plant seen from the side and a little above, its leaves on stalks round
//! its root, cut by the outline trees' leaves are cut by
//! ([`super::outline`]). Near white, for the field's colours to tint.

use super::clusters::dilate;
use super::desc::{LeafOutline, LeafShape, Leaves, Plant};
use super::raster::{Corner, Cut, Target};
use super::textures::{leaf_texture, variant_uv};
use glam::DVec3;
use og_core::math::double;
use og_core::rng::Rng;

/// What the cards show.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Herbs {
    pub seed: u32,
    /// Plants, side by side, each a square of `texels`.
    pub variants: u32,
    pub texels: u32,
    /// Leaves to a plant.
    pub leaves: u32,
    /// A leaf's length as a share of the plant's height, its width as a
    /// share of its length.
    pub length: f64,
    pub width: f64,
    /// How far leaves bend over towards their tips (0..1).
    pub droop: f64,
    pub outline: LeafOutline,
}

/// Samples along a texel's side.
const SUPER: usize = 3;
/// Quads along a leaf.
const STEPS: u32 = 8;
/// How far above level the plant is seen from (radians).
const ABOVE: f64 = 0.45;

/// The cards in a row, RGBA8 in sRGB, rows from the top, the roots along
/// the bottom edge.
pub fn herb_cards(d: &Herbs) -> Vec<u8> {
    let texture = leaf_texture(&Plant {
        leaves: Some(Leaves {
            shape: LeafShape::Blade,
            outline: d.outline,
            width: d.width,
            ..Leaves::default()
        }),
        leaf_mesh: None,
        ..Plant::default()
    });
    let (side, rgba) = texture.expect("a blade has a texture");
    let cut = Cut {
        side: side as usize,
        rgba: &rgba,
    };
    let n = d.texels as usize;
    let row = n * d.variants as usize;
    let mut out = vec![0u8; row * n * 4];
    let mut target = Target::new(n * SUPER);
    for variant in 0..d.variants {
        target.clear();
        let mut rng = Rng::new(d.seed ^ variant.wrapping_mul(0x9e37_79b9)).fork("herb");
        draw(d, &mut rng, &mut target, &cut);
        let (mut color, mut cover) = (vec![[0.0f64; 3]; n * n], vec![0.0f64; n * n]);
        for (i, _) in target.covered.iter().enumerate().filter(|s| *s.1) {
            let at = i / (n * SUPER) / SUPER * n + i % (n * SUPER) / SUPER;
            cover[at] += 1.0;
            for k in 0..3 {
                color[at][k] += target.color[i][k];
            }
        }
        for (c, a) in color.iter_mut().zip(&mut cover) {
            if *a > 0.0 {
                *c = c.map(|v| v / *a);
                *a /= (SUPER * SUPER) as f64;
            }
        }
        dilate(&mut color, &cover, n, [0.5; 3]);
        for (i, (c, a)) in color.iter().zip(&cover).enumerate() {
            let at = 4 * (i / n * row + variant as usize * n + i % n);
            for k in 0..3 {
                out[at + k] = og_core::color::linear_to_srgb8(c[k] as f32);
            }
            out[at + 3] = (a * 255.0).round() as u8;
        }
    }
    out
}

/// Its corners, their places in the leaf texture, and how bright its first
/// two corners and its last two are.
type Quad = ([DVec3; 4], [[f64; 2]; 4], [f64; 2]);

fn draw(d: &Herbs, rng: &mut Rng, target: &mut Target, cut: &Cut) {
    let mut quads: Vec<Quad> = Vec::new();
    let turn = rng.range(0.0, double::TAU);
    for i in 0..d.leaves {
        // Old leaves low and spread, young ones high and upright.
        let young = (f64::from(i) + rng.next_f64()) / f64::from(d.leaves);
        let (sin, cos) = double::sin_cos(turn + 2.4 * f64::from(i) + rng.range(-0.4, 0.4));
        let out = DVec3::new(cos, 0.0, sin);
        let across = DVec3::new(-sin, 0.0, cos);
        let long = d.length * rng.range(0.75, 1.15) * (1.1 - 0.35 * young);
        let stalk = DVec3::Y * (0.08 + 0.75 * young) + out * (0.12 + 0.2 * (1.0 - young));
        // From its stalk up and out, bending over to the tip.
        let mut pitch = 0.25 + 0.75 * young + rng.range(-0.15, 0.15);
        let bend = d.droop * rng.range(1.0, 1.9) / f64::from(STEPS);
        let shade = rng.range(0.66, 1.0);
        let picture = rng.next_u32() % 4;
        let stem = 0.007;
        let ends = [DVec3::ZERO, stalk].map(|p| [p - DVec3::X * stem, p + DVec3::X * stem]);
        // The stalk is of the leaf's own midrib.
        let rib = variant_uv(picture, [0.5, 0.5]).map(f64::from);
        quads.push((
            [ends[0][0], ends[0][1], ends[1][1], ends[1][0]],
            [rib; 4],
            [0.28 * shade, 0.5 * shade],
        ));
        let mut at = stalk;
        for s in 0..STEPS {
            let (up, flat) = double::sin_cos(pitch);
            let next = at + (out * flat + DVec3::Y * up) * (long / f64::from(STEPS));
            let half = across * (0.5 * d.width * long);
            let t = [s, s + 1].map(|s| f64::from(s) / f64::from(STEPS));
            let uv = |x: f64, t: f64| variant_uv(picture, [x, t]).map(f64::from);
            // Lit from above: a leaf's face by how level it lies, and less
            // light down between the others.
            let lit =
                |y: f64| shade * (0.34 + 0.66 * y.clamp(0.0, 1.0)) * (0.82 + 0.18 * flat.abs());
            quads.push((
                [at - half, at + half, next + half, next - half],
                [uv(0.0, t[0]), uv(1.0, t[0]), uv(1.0, t[1]), uv(0.0, t[1])],
                [lit(at.y), lit(next.y)],
            ));
            at = next;
            pitch -= bend;
        }
    }
    let (sin, cos) = double::sin_cos(ABOVE);
    let seen = |p: DVec3| DVec3::new(p.x, p.y * cos - p.z * sin, p.y * sin + p.z * cos);
    // Fitted to the card: its height to the card's, its foot at the middle.
    let (mut lo, mut hi, mut wide) = (0.0f64, 0.0f64, 0.0f64);
    for p in quads.iter().flat_map(|q| q.0).map(seen) {
        (lo, hi, wide) = (lo.min(p.y), hi.max(p.y), wide.max(p.x.abs()));
    }
    let size = target.side as f64;
    let place = |p: DVec3| {
        [
            size * (0.5 + 0.48 * p.x / wide),
            size * (0.99 - 0.98 * (p.y - lo) / (hi - lo)),
        ]
    };
    for (corners, uvs, [near, far]) in quads {
        let c: [Corner; 4] = std::array::from_fn(|k| {
            let p = seen(corners[k]);
            Corner {
                at: place(p),
                depth: p.z,
                color: [if k < 2 { near } else { far }; 3],
                uv: uvs[k],
            }
        });
        target.triangle([c[0], c[1], c[2]], Some(cut));
        target.triangle([c[0], c[2], c[3]], Some(cut));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A field of these must close over the ground: every picture stands on
    /// its bottom edge, fills its card, and is a plant unlike the next.
    #[test]
    fn every_card_holds_its_own_plant_from_its_foot_to_its_top() {
        let d = Herbs {
            seed: 5,
            variants: 4,
            texels: 96,
            leaves: 16,
            length: 0.52,
            width: 0.55,
            droop: 0.6,
            outline: Leaves::default().outline,
        };
        let rgba = herb_cards(&d);
        let n = d.texels as usize;
        let on = |v: usize, x: usize, y: usize| rgba[4 * (y * 4 * n + v * n + x) + 3] >= 128;
        let cards: Vec<Vec<bool>> = (0..4)
            .map(|v| (0..n * n).map(|i| on(v, i % n, i / n)).collect())
            .collect();
        for card in &cards {
            let share = card.iter().filter(|c| **c).count() as f64 / (n * n) as f64;
            assert!((0.15..0.7).contains(&share), "{share}");
            let row = |y: usize| card[y * n..(y + 1) * n].iter().any(|c| *c);
            assert!((0..6).any(row) && (n - 6..n).any(row));
            // Nothing runs over into the picture beside it.
            assert!((0..n).all(|y| !card[y * n] && !card[y * n + n - 1]));
        }
        assert_ne!(cards[0], cards[1]);
    }
}
