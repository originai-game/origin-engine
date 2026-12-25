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

/// Raises the alpha of each cut-out level that keeps fewer texels at or above the cut-off `cut` (the least alpha
/// byte the material keeps) than the first level does, in share (alpha-to-coverage mips: Castaño 2010, NVTT's
/// `scaleAlphaToCoverage`, here upwards only): the texel that brings the level to that share, rounded up to a
/// whole texel, comes to [`COVERAGE_MARGIN`] over the cut-off, and every alpha is scaled with it, so a
/// box-filtered card's thin leaves stay drawn when minified instead of fading under the cut-off. A level that
/// keeps the share is left as it is: the bilinear chain alone is what WebGL draws, so a game tuned there keeps its
/// look.
pub fn keep_coverage(levels: &mut [Image], first: &Image, cut: u8, tiles: u32) {
    // A dense cluster must not pay for a disappearing needle tile. Once
    // tiles share a texel only the atlas-wide coverage is meaningful.
    let split = levels.partition_point(|l| l.width >= tiles && l.height >= tiles);
    if split < levels.len() {
        keep_coverage(&mut levels[split..], first, cut, 1);
    }
    for tile in 0..tiles * tiles {
        let region = |img: &Image| {
            let w = img.width as usize;
            let range = |i, size| i * size / tiles..(i + 1) * size / tiles;
            let x = range(tile % tiles, img.width);
            range(tile / tiles, img.height).flat_map(move |y| {
                x.clone()
                    .map(move |x| 4 * (y as usize * w + x as usize) + 3)
            })
        };
        let mut kept = 0u64;
        let mut count = 0u64;
        for i in region(first) {
            count += 1;
            kept += u64::from(first.rgba[i] >= cut);
        }
        if kept == 0 {
            continue;
        }
        for l in &mut levels[..split] {
            let mut alpha: Vec<_> = region(l).map(|i| l.rgba[i]).collect();
            let need = (kept * alpha.len() as u64).div_ceil(count) as usize;
            let at = *alpha.select_nth_unstable_by(need - 1, |a, b| b.cmp(a)).1;
            if at == 0 || at >= cut {
                continue;
            }
            let scale = f32::from(cut.saturating_add(COVERAGE_MARGIN)) / f32::from(at);
            for i in region(l) {
                l.rgba[i] = (f32::from(l.rgba[i]) * scale).round().min(255.0) as u8;
            }
        }
    }
}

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
}
