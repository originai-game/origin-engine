//! Mips of a cut-out: a picture whose alpha its material tests, each level
//! keeping the share of texels the test passes. The cook writes them into
//! its textures; the renderer makes them for one made at run time
//! ([`crate::Mips::Cutout`]).

use crate::scene::{ColorSpace, TextureData};

/// A decoded RGBA8 image, rows top to bottom.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Image {
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
}

/// Levels 1 to 1 × 1 of `texture`, an atlas of `tiles` a side tested at half.
pub fn levels(texture: &TextureData, tiles: u32) -> Vec<Vec<u8>> {
    let first = Image {
        width: texture.width,
        height: texture.height,
        rgba: texture.rgba.clone(),
    };
    let mut levels = cutout_mips(&first, texture.color_space == ColorSpace::Srgb);
    keep_coverage(&mut levels, &first, 128, tiles);
    levels.into_iter().map(|l| l.rgba).collect()
}

/// A cut-out's mips (the base colour of an alpha-tested material), before [`keep_coverage`]: each level half the one before,
/// rounded down to at least 1, each texel the level before sampled bilinearly at its centre. That is the plain mean
/// of the 2 × 2 texels under it where a size is even, and the two texels nearest the centre where it is odd: a card
/// 8 texels by 3 whose middle row holds the leaves halves to 4 × 1 from that row, where a filter that reaches the
/// rows above and below (an area box, or the encoder's Kaiser, which also wraps round the edges) averages in two
/// nearly transparent ones and takes the alpha below the cut-off. Clamped at the edges, never wrapping round them;
/// colour in linear light on an sRGB map, alpha (and linear data) as stored. This is the chain a WebGL
/// `generateMipmap` gives on the GPUs measured (NVIDIA's linear blit). Levels 1 to 1 × 1.
pub fn cutout_mips(img: &Image, srgb: bool) -> Vec<Image> {
    let to_lin: Vec<f32> = (0..256)
        .map(|v| {
            let c = v as f32 / 255.0;
            if !srgb {
                c
            } else if c <= 0.04045 {
                c / 12.92
            } else {
                ((c + 0.055) / 1.055).powf(2.4)
            }
        })
        .collect();
    let to_byte = |c: f32| -> u8 {
        let c = c.clamp(0.0, 1.0);
        let e = if !srgb {
            c
        } else if c <= 0.0031308 {
            c * 12.92
        } else {
            1.055 * c.powf(1.0 / 2.4) - 0.055
        };
        (e * 255.0).round() as u8
    };
    // Per axis: for each target texel, the two source texels round its
    // centre and their bilinear weights (clamped at the edge).
    let spans = |n: usize, m: usize| -> Vec<[(usize, f32); 2]> {
        (0..m)
            .map(|i| {
                let x = ((i as f32 + 0.5) * n as f32 / m as f32 - 0.5).max(0.0);
                let j = (x.floor() as usize).min(n - 1);
                let f = x - j as f32;
                [(j, 1.0 - f), ((j + 1).min(n - 1), f)]
            })
            .collect()
    };
    let mut out = Vec::new();
    let (mut w, mut h) = (img.width as usize, img.height as usize);
    // The level before: colour in linear light, alpha as stored.
    let mut px: Vec<[f32; 4]> = img
        .rgba
        .as_chunks::<4>()
        .0
        .iter()
        .map(|p| {
            [
                to_lin[p[0] as usize],
                to_lin[p[1] as usize],
                to_lin[p[2] as usize],
                p[3] as f32 / 255.0,
            ]
        })
        .collect();
    while w > 1 || h > 1 {
        let (nw, nh) = ((w / 2).max(1), (h / 2).max(1));
        let (sx, sy) = (spans(w, nw), spans(h, nh));
        let mut next = vec![[0.0f32; 4]; nw * nh];
        for (y, ry) in sy.iter().enumerate() {
            for (x, rx) in sx.iter().enumerate() {
                let acc = &mut next[y * nw + x];
                for &(j, wy) in ry {
                    for &(i, wx) in rx {
                        let p = px[j * w + i];
                        for c in 0..4 {
                            acc[c] += p[c] * wx * wy;
                        }
                    }
                }
            }
        }
        let rgba = next
            .iter()
            .flat_map(|p| {
                [
                    to_byte(p[0]),
                    to_byte(p[1]),
                    to_byte(p[2]),
                    (p[3].clamp(0.0, 1.0) * 255.0).round() as u8,
                ]
            })
            .collect();
        out.push(Image {
            width: nw as u32,
            height: nh as u32,
            rgba,
        });
        (w, h, px) = (nw, nh, next);
    }
    out
}

/// Raises the alpha of each cut-out level that shows less at or above the cut-off `cut` (the least alpha byte the
/// material keeps) than the first level does, in share (alpha-to-coverage mips: Castaño 2010, NVTT's
/// `scaleAlphaToCoverage`, here upwards only), tile by tile of an atlas of `tiles` a side: every alpha is scaled by
/// the least that brings the share back, and by [`COVERAGE_MARGIN`] over it, so a box-filtered card's thin leaves
/// stay drawn when minified instead of fading under the cut-off. The share is that of the box the first level's
/// kept texels fill, which is what a card shows: small levels blur a picture past its card's edges, and what lies
/// there is not drawn. It is read between texels as a GPU does, since a coarse level has a few texels to a card. A
/// level that keeps the share is left as it is: the bilinear chain alone is what WebGL draws, so a game tuned there
/// keeps its look.
pub fn keep_coverage(levels: &mut [Image], first: &Image, cut: u8, tiles: u32) {
    // A dense cluster must not pay for a disappearing needle tile. Once
    // tiles share a texel only the atlas-wide coverage is meaningful.
    let split = levels.partition_point(|l| l.width >= tiles && l.height >= tiles);
    if split < levels.len() {
        keep_coverage(&mut levels[split..], first, cut, 1);
    }
    let cut = f32::from(cut);
    for tile in 0..tiles * tiles {
        let span =
            |i: u32, size: u32| (i * size / tiles) as usize..((i + 1) * size / tiles) as usize;
        let region = |img: &Image| {
            (
                span(tile % tiles, img.width),
                span(tile / tiles, img.height),
            )
        };
        let (across, down) = region(first);
        let mut kept = 0usize;
        let (mut lo, mut hi) = ([usize::MAX; 2], [0usize; 2]);
        for y in down {
            for x in across.clone() {
                if f32::from(first.rgba[4 * (y * first.width as usize + x) + 3]) >= cut {
                    kept += 1;
                    lo = [lo[0].min(x), lo[1].min(y)];
                    hi = [hi[0].max(x + 1), hi[1].max(y + 1)];
                }
            }
        }
        if kept == 0 {
            continue;
        }
        let share = kept as f32 / ((hi[0] - lo[0]) * (hi[1] - lo[1])) as f32;
        for l in &mut levels[..split] {
            let (across, down) = region(l);
            let width = l.width as usize;
            // Along an axis: each sample's two texels, kept in the tile, and the second's weight.
            let samples = |k: usize, size: u32, first: u32, tile: &std::ops::Range<usize>| {
                let scale = size as f32 / first as f32;
                let (from, to) = (lo[k] as f32 * scale, hi[k] as f32 * scale);
                let n = ((4.0 * (to - from)).ceil() as usize).clamp(4, COVERAGE_SAMPLES);
                let held = |i: f32| (i.max(0.0) as usize).clamp(tile.start, tile.end - 1);
                (0..n)
                    .map(|i| {
                        let x = from + (to - from) * (i as f32 + 0.5) / n as f32 - 0.5;
                        (held(x.floor()), held(x.floor() + 1.0), x - x.floor())
                    })
                    .collect::<Vec<_>>()
            };
            let columns = samples(0, l.width, first.width, &across);
            let rows = samples(1, l.height, first.height, &down);
            let need = share * (columns.len() * rows.len()) as f32;
            let keeps = |scale: f32| {
                let alpha = |x: usize, y: usize| {
                    (f32::from(l.rgba[4 * (y * width + x) + 3]) * scale).min(255.0)
                };
                let shown = rows.iter().map(|&(y0, y1, fy)| {
                    let at = |&&(x0, x1, fx): &&(usize, usize, f32)| {
                        let top = alpha(x0, y0) * (1.0 - fx) + alpha(x1, y0) * fx;
                        let under = alpha(x0, y1) * (1.0 - fx) + alpha(x1, y1) * fx;
                        top * (1.0 - fy) + under * fy >= cut
                    };
                    columns.iter().filter(at).count()
                });
                shown.sum::<usize>() as f32 >= need
            };
            // Past 255 every texel with any alpha is opaque.
            let (mut under, mut over) = (1.0f32, 255.0f32);
            if keeps(under) || !keeps(over) {
                continue;
            }
            for _ in 0..12 {
                let mid = (under * over).sqrt();
                if keeps(mid) {
                    over = mid;
                } else {
                    under = mid;
                }
            }
            let scale = over * (cut + f32::from(COVERAGE_MARGIN)) / cut;
            for y in down {
                for x in across.clone() {
                    let a = &mut l.rgba[4 * (y * width + x) + 3];
                    *a = (f32::from(*a) * scale).round().min(255.0) as u8;
                }
            }
        }
    }
}

/// The most samples [`keep_coverage`] reads along each side of a tile's box.
const COVERAGE_SAMPLES: usize = 32;

/// How far over the cut-off [`keep_coverage`] raises a level, in alpha bytes: about the alpha error ETC1S and
/// UASTC make there. Raised to the cut-off itself, 7 of the 389 levels (of 16 texels or more) of a game's 57
/// cut-out textures (daguanyuan's) still lost half their coverage once encoded in ETC1S, and 1 in UASTC; raised 8
/// over it, none did.
const COVERAGE_MARGIN: u8 = 8;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_dense_cluster_cannot_hide_the_loss_of_a_sparse_leaf_tile() {
        // Two opaque texels in one tile, one in the other. The whole image
        // needs only one surviving texel at mip one, but each tile needs one.
        let image = Image {
            width: 4,
            height: 4,
            rgba: (0..16)
                .flat_map(|i| [15, 75, 25, if i < 3 { 255 } else { 0 }])
                .collect(),
        };
        let mut levels = cutout_mips(&image, true);
        keep_coverage(&mut levels, &image, 128, 2);
        let alpha: Vec<_> = levels[0].rgba.iter().skip(3).step_by(4).copied().collect();
        assert_eq!(alpha, [128, 128 + COVERAGE_MARGIN, 0, 0]);
        assert!(levels[1].rgba[3] >= 128);
    }

    #[test]
    fn a_frond_card_shows_its_leaves_on_every_level() {
        // Leaflets two texels wide and four apart on a strip across the
        // middle of an empty picture; the card's edges are the strip's.
        let (side, rows) = (64u32, 26..38);
        let leaf = |x: u32, y: u32| rows.contains(&y) && (4..60).contains(&x) && x % 6 < 2;
        let image = Image {
            width: side,
            height: side,
            rgba: (0..side * side)
                .flat_map(|i| [15, 75, 25, if leaf(i % side, i / side) { 255 } else { 0 }])
                .collect(),
        };
        // The share of the card drawn, its texels blended as a GPU does.
        let shown = |l: &Image| {
            let alpha = |x: i32, y: i32| {
                let held = |v: i32| v.clamp(0, l.width as i32 - 1) as u32;
                f32::from(l.rgba[(4 * (held(y) * l.width + held(x)) + 3) as usize])
            };
            let (n, texel) = (90, l.width as f32 / side as f32);
            let drawn = (0..n * n).filter(|i| {
                let across = |i: i32| (i as f32 + 0.5) / n as f32;
                let x = (4.0 + 56.0 * across(i % n)) * texel - 0.5;
                let y = (26.0 + 12.0 * across(i / n)) * texel - 0.5;
                let (x0, y0) = (x.floor(), y.floor());
                let row = |y: i32| {
                    let left = alpha(x0 as i32, y);
                    left + (alpha(x0 as i32 + 1, y) - left) * (x - x0)
                };
                row(y0 as i32) + (row(y0 as i32 + 1) - row(y0 as i32)) * (y - y0) >= 128.0
            });
            drawn.count() as f32 / (n * n) as f32
        };
        let mut levels = cutout_mips(&image, true);
        keep_coverage(&mut levels, &image, 128, 1);
        for l in levels.iter().filter(|l| l.width >= 4) {
            let share = shown(l) / shown(&image);
            assert!(share > 0.9, "{} texels wide: {share}", l.width);
        }
    }
}
