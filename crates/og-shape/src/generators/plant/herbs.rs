//! Low broad-leaved herbs as cards for a field of blades: each picture one
//! plant seen from the side and a little above, its leaves on stalks round
//! its root or along upright stems, cut by the outline trees' leaves are cut by
//! ([`super::outline`]), its stems ending in spikes of flowers where it has
//! them. Near white unless coloured, for the field's colours to tint.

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
    /// Upright stems the leaves stand along; 0 a rosette, each leaf on its
    /// own stalk from the root.
    pub stems: u32,
    /// Leaves to a plant.
    pub leaves: u32,
    /// Leaves, and stems for twigs, that fell and lie strewn over the card,
    /// seen from above.
    pub fallen: bool,
    /// What fell lies as it is drawn by hand: whole, all of `leaf_color`, and
    /// heaped round the card's middle, so that many make one even shape.
    pub drawn: bool,
    /// A leaf's length as a share of the plant's height, its width as a
    /// share of its length.
    pub length: f64,
    pub width: f64,
    /// How far leaves bend over towards their tips (0..1).
    pub droop: f64,
    pub outline: LeafOutline,
    /// The share of an upright stem its spike of flowers or seeds takes
    /// (0 none).
    pub spike: f64,
    /// Petals of the open flower a stem ends in, as long as `spike` says,
    /// in place of the florets (0: florets).
    pub petals: u32,
    /// What colours its leaves and stalks, and its spikes (linear). Each leaf
    /// that fell is of a colour between the two.
    pub leaf_color: [f64; 3],
    pub spike_color: [f64; 3],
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
    let (side, mut rgba) = texture.expect("a blade has a texture");
    if d.drawn {
        for texel in rgba.as_chunks_mut::<4>().0 {
            texel[..3].fill(255);
        }
    }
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
        // Clear texels hold the plant's own mean, so neither a coarser level
        // nor the picture's mean is of a colour it has not.
        let whole: f64 = cover.iter().sum();
        let mean = std::array::from_fn(|k| {
            let held = color.iter().zip(&cover).map(|(c, a)| c[k] * a);
            held.sum::<f64>() / whole.max(1e-9)
        });
        dilate(&mut color, &cover, n, mean);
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

/// Half a stalk's width at its foot, and half a stem's, as shares of the plant's height.
const STALK: f64 = 0.008;
const STEM: f64 = 0.009;

/// Its corners, their places in the leaf texture, how bright its first two
/// corners and its last two are, and how far it is of a spike's colour.
type Quad = ([DVec3; 4], [[f64; 2]; 4], [f64; 2], f64);

/// Leaves and twigs lying flat every way over a unit square, one on another.
fn strew(d: &Herbs, rng: &mut Rng, quads: &mut Vec<Quad>) {
    let (tip, level) = double::sin_cos(ABOVE);
    // A place of the card, `up` towards the eye.
    let lies = |x: f64, y: f64, up: f64| DVec3::new(x, y * level + up * tip, up * level - y * tip);
    let mut lay = |[long, half]: [f64; 2], uvs, [lit, up, tone]: [f64; 3], rng: &mut Rng| {
        let (sin, cos) = double::sin_cos(rng.range(0.0, double::TAU));
        let reach = 0.5 - 0.5 * long;
        let (x, y) = if d.drawn {
            let (up, aside) = double::sin_cos(rng.range(0.0, double::TAU));
            let out = reach * rng.next_f64().sqrt();
            (out * aside, out * up + 0.5)
        } else {
            (rng.range(-reach, reach), rng.range(-reach, reach) + 0.5)
        };
        let at = |along: f64, across: f64| {
            let (a, b) = (along * long, across * half);
            lies(x + a * cos - b * sin, y + a * sin + b * cos, up)
        };
        let corners = [at(-0.5, -1.0), at(-0.5, 1.0), at(0.5, 1.0), at(0.5, -1.0)];
        let near = if d.drawn {
            lit
        } else {
            lit * rng.range(0.8, 1.0)
        };
        quads.push((corners, uvs, [near, lit], tone));
    };
    for i in 0..d.stems {
        let rib = variant_uv(i % 4, [0.5, 0.5]).map(f64::from);
        let size = [rng.range(0.25, 0.6), 0.6 * STEM];
        lay(size, [rib; 4], [0.7, 0.0, 0.0], rng);
    }
    for i in 0..d.leaves {
        let picture = rng.next_u32() % 4;
        let uv = |x: f64, y: f64| variant_uv(picture, [x, y]).map(f64::from);
        let long = d.length * rng.range(0.7, 1.2);
        // Some lie on edge or curled, narrower than they are.
        let open = if d.drawn { 1.0 } else { rng.range(0.45, 1.0) };
        let half = 0.5 * d.width * long * open;
        let uvs = [uv(0.0, 0.0), uv(1.0, 0.0), uv(1.0, 1.0), uv(0.0, 1.0)];
        let up = 0.01 + 0.1 * f64::from(i) / f64::from(d.leaves);
        let look = match d.drawn {
            true => [1.0, up, 0.0],
            false => [rng.range(0.5, 1.0), up, rng.next_f64()],
        };
        lay([long, half], uvs, look, rng);
    }
}

fn draw(d: &Herbs, rng: &mut Rng, target: &mut Target, cut: &Cut) {
    let mut quads: Vec<Quad> = Vec::new();
    // A stalk faces the eye whichever way it runs, thinner to its end, and
    // is of a leaf's midrib.
    let (tip, level) = double::sin_cos(ABOVE);
    let stalk = |from: DVec3, to: DVec3, half: f64, picture: u32, shade: f64| -> Quad {
        let run = to - from;
        let (x, y) = (run.x, run.y * level - run.z * tip);
        let long = double::hypot(x, y).max(1e-6);
        let side = DVec3::new(-y, x * level, -x * tip) * (half / long);
        let rib = variant_uv(picture, [0.5, 0.5]).map(f64::from);
        (
            [from + side, from - side, to - side * 0.4, to + side * 0.4],
            [rib; 4],
            [0.6 * shade, 0.75 * shade],
            0.0,
        )
    };
    let turn = rng.range(0.0, double::TAU);
    let stems: Vec<(DVec3, DVec3)> = (0..d.stems)
        .map(|i| {
            let (sin, cos) = double::sin_cos(turn + 2.4 * f64::from(i) + rng.range(-0.5, 0.5));
            let out = DVec3::new(cos, 0.0, sin);
            let high = rng.range(0.7, 1.0);
            let foot = out * rng.range(0.0, 0.08);
            (foot, foot + DVec3::Y * high + out * rng.range(0.03, 0.25))
        })
        .collect();
    if !d.fallen {
        quads.extend((stems.iter()).map(|&(foot, top)| stalk(foot, top, STEM, 0, 0.9)));
    }
    if d.fallen {
        strew(d, rng, &mut quads);
    }
    for i in 0..if d.fallen { 0 } else { d.leaves } {
        // Old leaves low and spread, young ones high and upright.
        let young = (f64::from(i) + rng.next_f64()) / f64::from(d.leaves);
        let (sin, cos) = double::sin_cos(turn + 2.4 * f64::from(i) + rng.range(-0.4, 0.4));
        let out = DVec3::new(cos, 0.0, sin);
        let across = DVec3::new(-sin, 0.0, cos);
        let (foot, at, smaller) = if stems.is_empty() {
            let at = DVec3::Y * (0.08 + 0.75 * young) + out * (0.12 + 0.2 * (1.0 - young));
            (DVec3::ZERO, at, 1.1 - 0.35 * young)
        } else {
            let (foot, top) = stems[i as usize % stems.len()];
            let node = foot.lerp(top, 0.1 + 0.9 * young);
            (node, node + (out + DVec3::Y) * 0.03, 1.1 - 0.7 * young)
        };
        let long = d.length * rng.range(0.75, 1.15) * smaller;
        // From its stalk up and out, bending over to the tip.
        let mut pitch = 0.25 + 0.75 * young + rng.range(-0.15, 0.15);
        let bend = d.droop * rng.range(1.0, 1.9) / f64::from(STEPS);
        let shade = rng.range(0.7, 1.0);
        let picture = rng.next_u32() % 4;
        quads.push(stalk(foot, at, STALK, picture, shade));
        let mut at = at;
        for s in 0..STEPS {
            let (up, flat) = double::sin_cos(pitch);
            let next = at + (out * flat + DVec3::Y * up) * (long / f64::from(STEPS));
            let half = across * (0.5 * d.width * long);
            let t = [s, s + 1].map(|s| f64::from(s) / f64::from(STEPS));
            let uv = |x: f64, t: f64| variant_uv(picture, [x, t]).map(f64::from);
            // One leaf from the next, and a leaf's face by how level it
            // lies. The light lost down between them is the field's own.
            let lit = shade * (0.82 + 0.18 * flat.abs());
            quads.push((
                [at - half, at + half, next + half, next - half],
                [uv(0.0, t[0]), uv(1.0, t[0]), uv(1.0, t[1]), uv(0.0, t[1])],
                [lit; 2],
                0.0,
            ));
            at = next;
            pitch -= bend;
        }
    }
    for &(foot, top) in &stems {
        if d.spike <= 0.0 || d.fallen {
            break;
        }
        if d.petals > 0 {
            // Its face looks up and out, half turned to the eye.
            let away = top - foot;
            let face = DVec3::new(1.2 * away.x, 0.25, 1.0 + 0.4 * away.z).normalize();
            let side = face.cross(DVec3::Y).normalize();
            let up = side.cross(face);
            let turn = rng.range(0.0, double::TAU);
            for i in 0..=d.petals {
                let heart = i == d.petals;
                let (sin, cos) =
                    double::sin_cos(turn + double::TAU * f64::from(i) / f64::from(d.petals));
                let out = side * cos + up * sin;
                let across = up * cos - side * sin;
                let long = d.spike * rng.range(0.9, 1.1);
                // The heart lies over the petals' feet.
                let (from, to, half) = if heart {
                    let r = 0.3 * long;
                    (top - out * r + face * 0.02, top + out * r + face * 0.02, r)
                } else {
                    let half = 2.4 * long / f64::from(d.petals);
                    (top, top + out * long, half)
                };
                let uv = |x: f64, y: f64| variant_uv(i % 4, [x, y]).map(f64::from);
                let uvs = if heart {
                    [uv(0.5, 0.5); 4]
                } else {
                    [uv(0.0, 0.0), uv(1.0, 0.0), uv(1.0, 1.0), uv(0.0, 1.0)]
                };
                let across = across * half;
                quads.push((
                    [from - across, from + across, to + across, to - across],
                    uvs,
                    if heart { [0.5; 2] } else { [0.85, 1.0] },
                    1.0,
                ));
            }
            continue;
        }
        // Florets wound round the stem's end, smaller to its tip.
        let long = d.spike * foot.distance(top);
        let florets = (long / 0.012).ceil().max(6.0) as u32;
        for i in 0..florets {
            let t = (f64::from(i) + rng.next_f64()) / f64::from(florets);
            let (sin, cos) = double::sin_cos(2.4 * f64::from(i) + rng.range(-0.3, 0.3));
            let at = top.lerp(foot, (1.0 - t) * d.spike);
            let size = 0.055 * (1.0 - 0.65 * t) * rng.range(0.8, 1.2);
            let out = DVec3::new(cos, 0.55, sin) * size;
            let half = DVec3::new(-sin, 0.0, cos) * (0.42 * size) + DVec3::Y * (0.18 * size);
            let picture = rng.next_u32() % 4;
            let uv = |x: f64, y: f64| variant_uv(picture, [x, y]).map(f64::from);
            let shade = rng.range(0.75, 1.0);
            quads.push((
                [at - half, at + half, at + out + half, at + out - half],
                [uv(0.0, 0.0), uv(1.0, 0.0), uv(1.0, 1.0), uv(0.0, 1.0)],
                [0.7 * shade, shade],
                1.0,
            ));
        }
    }
    let seen = |p: DVec3| DVec3::new(p.x, p.y * level - p.z * tip, p.y * tip + p.z * level);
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
    for (corners, uvs, [near, far], spike) in quads {
        let tint: [f64; 3] =
            std::array::from_fn(|k| d.leaf_color[k] + (d.spike_color[k] - d.leaf_color[k]) * spike);
        let c: [Corner; 4] = std::array::from_fn(|k| {
            let p = seen(corners[k]);
            Corner {
                at: place(p),
                depth: p.z,
                color: tint.map(|c| c * if k < 2 { near } else { far }),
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
            stems: 0,
            leaves: 16,
            fallen: false,
            drawn: false,
            length: 0.52,
            width: 0.55,
            droop: 0.6,
            outline: Leaves::default().outline,
            spike: 0.0,
            petals: 0,
            leaf_color: [1.0; 3],
            spike_color: [1.0; 3],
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

    /// A leaf held by nothing shows as a plant in pieces.
    #[test]
    fn every_leaf_hangs_on_its_plant() {
        for stems in [0, 3] {
            let d = Herbs {
                seed: 5,
                variants: 6,
                texels: 256,
                stems,
                leaves: 9,
                fallen: false,
                drawn: false,
                length: 0.4,
                width: 0.6,
                droop: 0.5,
                outline: Leaves::default().outline,
                spike: 0.3,
                petals: 0,
                leaf_color: [1.0; 3],
                spike_color: [1.0; 3],
            };
            let rgba = herb_cards(&d);
            let (n, row) = (256usize, 256 * 6);
            for v in 0..6 {
                let mut left: Vec<bool> = (0..n * n)
                    .map(|i| rgba[4 * (i / n * row + v * n + i % n) + 3] >= 64)
                    .collect();
                let all = left.iter().filter(|c| **c).count();
                let mut pieces = Vec::new();
                for start in 0..n * n {
                    let (mut open, mut size) = (vec![start], 0);
                    while let Some(i) = open.pop() {
                        if !std::mem::take(&mut left[i]) {
                            continue;
                        }
                        size += 1;
                        let (x, y) = (i % n, i / n);
                        for (x, y) in (y.saturating_sub(1)..(y + 2).min(n)).flat_map(|y| {
                            (x.saturating_sub(1)..(x + 2).min(n)).map(move |x| (x, y))
                        }) {
                            open.push(y * n + x);
                        }
                    }
                    pieces.push(size);
                }
                // Stems stand apart, each a piece with its leaves.
                pieces.sort_unstable_by(|a, b| b.cmp(a));
                let held: usize = pieces.iter().take(stems.max(1) as usize).sum();
                assert!(
                    held * 100 >= all * 97,
                    "{stems} stems, plant {v}: {held} of {all}"
                );
            }
        }
    }
}
