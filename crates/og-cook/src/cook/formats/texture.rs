//! Images → KTX2 Basis Universal texture blobs: ETC1S (BasisLZ) for colour,
//! UASTC (+ Zstandard) for normals and linear data, with a full mip chain,
//! encoded with the built-in `basis-universal` crate (basisu 1.16).

use super::{
    ActionKey, CookError, Cx, Exec, Job, KindDef, Out, PlanState, Planned, Source, Split,
    TextureOptions, conform, ktx2_source, mesh_texture, normal2d, not_split, stamp, sway2d,
    texture_kind, texture_stream,
};
use crate::format::{self, *};
use crate::ktx2;
use og_blob::BlobWriter;

mod spread;
pub mod svg;

pub use crate::cook::conform_core::Image;

/// Decodes a source image to RGBA8, by its bytes: PNG, JPEG, WebP, SVG, and
/// KTX2 (Basis or RGBA8, `KTXorientation` and `KTXswizzle` honoured).
pub fn decode(bytes: &[u8]) -> Result<Image, String> {
    if std::str::from_utf8(bytes).is_ok_and(|text| text.contains("<svg")) {
        return svg::decode(bytes);
    }
    if bytes.starts_with(&ktx2::IDENTIFIER) {
        return super::ktx2_source::decode_image(bytes);
    }
    // A glTF material's occlusion and metallic-roughness maps, packed here.
    if bytes.starts_with(super::model::ORM_PACK) {
        return super::model::decode_orm(bytes);
    }
    // A material's roughness map made for its normal map's spread.
    if bytes.starts_with(super::model::FLAT_PACK) {
        return super::model::decode_flat(bytes);
    }
    let img = image::load_from_memory(bytes).map_err(|e| format!("image: {e}"))?;
    let rgba = img.to_rgba8();
    Ok(Image {
        width: rgba.width(),
        height: rgba.height(),
        rgba: rgba.into_raw(),
    })
}

/// A source image's EXIF orientation (1 to 8; 1 upright), read from its
/// metadata alone: what a JPEG, PNG (`eXIf`), WebP or TIFF carries. The
/// texels stay as stored; the texture keeps it for the draw to apply
/// (CSS `image-orientation`).
pub fn orientation(bytes: &[u8]) -> u32 {
    use image::ImageDecoder;
    image::ImageReader::new(std::io::Cursor::new(bytes))
        .with_guessed_format()
        .ok()
        .and_then(|r| r.into_decoder().ok())
        .and_then(|mut d| d.orientation().ok())
        .map_or(1, |o| u32::from(o.to_exif()))
}

/// A source image's width and height, read from its header alone (a
/// KTX2's, or what the `image` crate reads without decoding); `None` when
/// that is not cheap (DDS, PSD, TGA) or the bytes are not an image.
pub fn size(bytes: &[u8]) -> Option<(u32, u32)> {
    if bytes.starts_with(&ktx2::IDENTIFIER) {
        return ktx2::parse(bytes).ok().map(|i| (i.width, i.height));
    }
    if bytes.starts_with(super::model::ORM_PACK) {
        return super::model::orm_size(bytes);
    }
    if bytes.starts_with(super::model::FLAT_PACK) {
        return super::model::flat_size(bytes);
    }
    image::ImageReader::new(std::io::Cursor::new(bytes))
        .with_guessed_format()
        .ok()?
        .into_dimensions()
        .ok()
}

/// A source image's longest side, by its header ([`size`]).
pub fn longest_side(bytes: &[u8]) -> Option<u32> {
    size(bytes).map(|(w, h)| w.max(h))
}

/// How much work encoding the image `bytes` as a texture of kind `k` is,
/// for `execute`'s order and threads (`Job::cost`): its texels, by its
/// header, times what its encoder takes a texel. UASTC at level 3 with RDO
/// takes about 8 times ETC1S's time (a 1024x1024 map with its mips: 27 to
/// 36 s against 3.8 s, one thread of an x86-64 orb); at level 1 without RDO
/// (the default) about ETC1S's own (2.3 s for a 1024x1024 map); pixel art is
/// not encoded. 0 when the header does not say its size.
pub(crate) fn encode_cost(bytes: &[u8], k: u32, opts: &TextureOptions) -> u64 {
    if opts.fast {
        return 0;
    }
    let Some((w, h)) = size(bytes) else { return 0 };
    let texel = match k {
        kind::PIXEL => 0,
        _ if opts.uastc(k) && (opts.uastc_rdo.is_some() || opts.uastc_level >= 3) => 8,
        _ => 1,
    };
    u64::from(w) * u64::from(h) * texel
}

thread_local! {
    /// Thread budgets for a single encode and for a shared impostor bake.
    static ENCODE_THREADS: std::cell::Cell<(u32, usize)> = const { std::cell::Cell::new((1, 1)) };
}

pub(crate) fn impostor_threads() -> usize {
    ENCODE_THREADS.get().1
}

/// Runs `cook` with each texture it encodes allowed `lanes` threads.
/// `execute` sets it for every output it cooks, from the cores the other
/// outputs leave idle: an encode is one thread while there are outputs
/// enough for every core, and a lone large texture takes them all. The
/// bytes are the same at every count ([`encode_basisu`]), so this is
/// scheduling alone and is in no stamp.
pub(crate) fn with_encode_threads<R>(lanes: usize, workers: usize, cook: impl FnOnce() -> R) -> R {
    // The model and three atlas jobs wait for the same OnceLock. Use up
    // to those four workers' worth of parallelism while filling it.
    let before = ENCODE_THREADS.replace((lanes.clamp(1, 64) as u32, workers.min(4)));
    let result = cook();
    ENCODE_THREADS.set(before);
    result
}

/// A streamed texture's mip tail, from the blob of its whole chain
/// (what `<id>#mips` holds): the chain's levels from the first whose
/// longest side is at most [`MIP_TAIL`](crate::runtime::MIP_TAIL), byte for
/// byte, and the whole chain's size in the raw section `mips`. A chain
/// with no such level (no mips) keeps its last. The report's line too.
pub fn tail(whole: &[u8], stamp: u64) -> Result<(Vec<u8>, String), CookError> {
    let bad = |e: String| CookError(format!("the whole chain's blob: {e}"));
    let blob = og_blob::Blob::parse(whole, "texture").map_err(|e| bad(e.to_string()))?;
    let meta = blob
        .table::<TextureMeta>("meta", row_hash::<TextureMeta>())
        .map_err(|e| bad(e.to_string()))?
        .first()
        .copied()
        .ok_or_else(|| bad("no meta row".into()))?;
    let ktx = blob.raw("ktx2").map_err(|e| bad(e.to_string()))?;
    let levels = ktx2::parse(ktx).map_err(bad)?.levels.len() as u32;
    let side = |l: u32| (meta.width >> l).max(1).max((meta.height >> l).max(1));
    let from = (0..levels)
        .find(|&l| side(l) <= crate::runtime::MIP_TAIL)
        .unwrap_or(levels.saturating_sub(1));
    let tail_meta = TextureMeta {
        width: (meta.width >> from).max(1),
        height: (meta.height >> from).max(1),
        levels: levels - from,
        ..meta
    };
    let chain = crate::runtime::MipChain {
        width: meta.width,
        height: meta.height,
        levels,
    };
    let mut w = BlobWriter::new(format::Texture::type_hash(), stamp);
    w.table("meta", &[tail_meta], row_hash::<TextureMeta>())
        .raw("ktx2", ktx2::tail(ktx, from as usize).map_err(bad)?, 16)
        .raw("mips", chain.to_bytes(), 4);
    if let Some(o) = blob.raw_opt("orientation") {
        w.raw("orientation", o, 4);
    }
    let note = if side(from) > crate::runtime::MIP_TAIL {
        format!(
            "streamed: no level of its {levels} is at most {} texels (no mips), so its tail is the whole texture",
            crate::runtime::MIP_TAIL
        )
    } else {
        format!(
            "streamed: the tail is levels {from} to {} ({}x{}), #mips delta levels 0..{from} ({}x{}, {levels} total levels)",
            levels - 1,
            tail_meta.width,
            tail_meta.height,
            meta.width,
            meta.height
        )
    };
    Ok((w.finish(), note))
}

/// Delta `#mips` blob for a streamed texture: carries ONLY top mip levels
/// `0..from` (above the resident tail) plus the whole chain's [`MipChain`] in
/// the raw section `mips`, so the GPU splices the resident tail via
/// `copy_texture_to_texture` without re-transmitting or re-transcoding it.
pub fn head(whole: &[u8], stamp: u64) -> Result<Vec<u8>, CookError> {
    let bad = |e: String| CookError(format!("the whole chain's blob: {e}"));
    let blob = og_blob::Blob::parse(whole, "texture").map_err(|e| bad(e.to_string()))?;
    let meta = blob
        .table::<TextureMeta>("meta", row_hash::<TextureMeta>())
        .map_err(|e| bad(e.to_string()))?
        .first()
        .copied()
        .ok_or_else(|| bad("no meta row".into()))?;
    let ktx = blob.raw("ktx2").map_err(|e| bad(e.to_string()))?;
    let levels = ktx2::parse(ktx).map_err(bad)?.levels.len() as u32;
    let side = |l: u32| (meta.width >> l).max(1).max((meta.height >> l).max(1));
    let from = (0..levels)
        .find(|&l| side(l) <= crate::runtime::MIP_TAIL)
        .unwrap_or(levels.saturating_sub(1));
    if from == 0 {
        return Ok(whole.to_vec());
    }
    let head_meta = TextureMeta {
        levels: from,
        ..meta
    };
    let chain = crate::runtime::MipChain {
        width: meta.width,
        height: meta.height,
        levels,
    };
    let mut w = BlobWriter::new(format::Texture::type_hash(), stamp);
    w.table("meta", &[head_meta], row_hash::<TextureMeta>())
        .raw("ktx2", ktx2::head(ktx, from as usize).map_err(bad)?, 16)
        .raw("mips", chain.to_bytes(), 4);
    if let Some(o) = blob.raw_opt("orientation") {
        w.raw("orientation", o, 4);
    }
    Ok(w.finish())
}

/// Which encoder cooks textures, for the stamp and the report.
pub fn encoder_name(_opts: &TextureOptions) -> Result<String, CookError> {
    Ok(
        "basisu 1.16 (basis-universal crate, UASTC level as set, SSE colour distance fixed, fp-contract=off)"
            .into(),
    )
}

/// A level of [`dilate_transparent`]'s pyramid: width, height, colours and
/// whether each is known.
type Level = (usize, usize, Vec<[f32; 3]>, Vec<bool>);

/// Fills the colour of every fully transparent texel from its visible
/// neighbourhood (push-pull: a pyramid of the visible texels' mean colour,
/// read back from the finest level that has any). Unseen at full size, that
/// colour is what the mips average into the visible texels: left black (a
/// canvas export premultiplies, so alpha 0 comes out black), leaf and petal
/// cards darkened with distance. Visible texels are untouched. `None` when
/// no texel is transparent, or every one is.
pub(crate) fn dilate_transparent(img: &Image) -> Option<Image> {
    let texels = img.rgba.as_chunks::<4>().0;
    if !texels.iter().any(|p| p[3] == 0) || texels.iter().all(|p| p[3] == 0) {
        return None;
    }
    // Push: level 0 is the image, each next one its 2x2 visible means.
    let mut levels: Vec<Level> = vec![(
        img.width as usize,
        img.height as usize,
        texels
            .iter()
            .map(|p| [p[0] as f32, p[1] as f32, p[2] as f32])
            .collect(),
        texels.iter().map(|p| p[3] > 0).collect(),
    )];
    while let Some((w, h, c, k)) = levels.last().filter(|l| l.0 > 1 || l.1 > 1) {
        let (w, h) = (*w, *h);
        let (nw, nh) = (w.div_ceil(2), h.div_ceil(2));
        let mut nc = vec![[0.0f32; 3]; nw * nh];
        let mut nk = vec![false; nw * nh];
        for y in 0..nh {
            for x in 0..nw {
                let (mut sum, mut n) = ([0.0f32; 3], 0.0f32);
                for (dx, dy) in [(0, 0), (1, 0), (0, 1), (1, 1)] {
                    let (sx, sy) = ((2 * x + dx).min(w - 1), (2 * y + dy).min(h - 1));
                    let i = sy * w + sx;
                    if k[i] {
                        for j in 0..3 {
                            sum[j] += c[i][j];
                        }
                        n += 1.0;
                    }
                }
                if n > 0.0 {
                    nc[y * nw + x] = [sum[0] / n, sum[1] / n, sum[2] / n];
                    nk[y * nw + x] = true;
                }
            }
        }
        levels.push((nw, nh, nc, nk));
    }
    // Pull: unknown texels take their parent's colour, coarsest first.
    for l in (0..levels.len() - 1).rev() {
        let (finer, coarser) = levels.split_at_mut(l + 1);
        let (pw, _, pc, _) = &coarser[0];
        let (w, h, c, k) = &mut finer[l];
        for y in 0..*h {
            for x in 0..*w {
                let i = y * *w + x;
                if !k[i] {
                    c[i] = pc[(y / 2) * pw + x / 2];
                    k[i] = true;
                }
            }
        }
    }
    let c = &levels[0].2;
    let mut rgba = img.rgba.clone();
    for (p, c) in rgba.as_chunks_mut::<4>().0.iter_mut().zip(c) {
        if p[3] == 0 {
            p[0] = c[0].round() as u8;
            p[1] = c[1].round() as u8;
            p[2] = c[2].round() as u8;
        }
    }
    Some(Image {
        width: img.width,
        height: img.height,
        rgba,
    })
}

/// A cut-out's mips ([`TextureOptions::cutout`]), before [`keep_coverage`]: each level half the one before,
/// rounded down to at least 1, each texel the level before sampled bilinearly at its centre. That is the plain mean
/// of the 2 × 2 texels under it where a size is even, and the two texels nearest the centre where it is odd: a card
/// 8 texels by 3 whose middle row holds the leaves halves to 4 × 1 from that row, where a filter that reaches the
/// rows above and below (an area box, or the encoder's Kaiser, which also wraps round the edges) averages in two
/// nearly transparent ones and takes the alpha below the cut-off. Clamped at the edges, never wrapping round them;
/// colour in linear light on an sRGB map, alpha (and linear data) as stored. This is the chain a WebGL
/// `generateMipmap` gives on the GPUs measured (NVIDIA's linear blit). Levels 1 to 1 × 1.
#[cfg_attr(not(feature = "basis"), allow(dead_code))]
fn cutout_mips(img: &Image, srgb: bool) -> Vec<Image> {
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

/// Per texel of a line `to` texels long over one `from` long: the source
/// texels under it and the share of it each covers (an area filter), the
/// footprints every mip chain here halves by.
fn area_spans(from: usize, to: usize) -> Vec<Vec<(usize, f32)>> {
    (0..to)
        .map(|o| {
            let lo = (o * from) as f32 / to as f32;
            let hi = ((o + 1) * from) as f32 / to as f32;
            let inv = 1.0 / (hi - lo);
            (lo.floor() as usize..(hi.ceil() as usize).min(from))
                .map(|i| {
                    let a = (i as f32).max(lo);
                    let b = ((i + 1) as f32).min(hi);
                    (i, (b - a) * inv)
                })
                .collect()
        })
        .collect()
}

/// Renormalized tangent-space normal mip levels (levels 1..N) from an `RRRG`
/// (`[X, X, X, Y]`) level-0 image. Each level averages unit 3D normals over the
/// parent filter footprint, renormalizes to unit length, and re-packs `[X, X, X, Y]`
/// so UASTC/ASTC4x4 dual-plane and BC5/EAC_RG11 stay unit-length across mips.
#[cfg_attr(not(feature = "basis"), allow(dead_code))]
fn normal_mips_rrrg(img: &Image) -> Vec<Image> {
    let mut out = Vec::new();
    let (mut w, mut h) = (img.width as usize, img.height as usize);
    let mut px: Vec<[f32; 3]> = img
        .rgba
        .as_chunks::<4>()
        .0
        .iter()
        .map(|p| {
            let x = f32::from(p[0]) / 127.5 - 1.0;
            let y = f32::from(p[3]) / 127.5 - 1.0;
            let z = (1.0 - x * x - y * y).max(0.0).sqrt();
            [x, y, z]
        })
        .collect();
    while w > 1 || h > 1 {
        let (nw, nh) = ((w / 2).max(1), (h / 2).max(1));
        let (sx, sy) = (area_spans(w, nw), area_spans(h, nh));
        let mut next = vec![[0.0f32; 3]; nw * nh];
        for (y, ry) in sy.iter().enumerate() {
            for (x, rx) in sx.iter().enumerate() {
                let mut acc = [0.0f32; 3];
                for &(j, wy) in ry {
                    for &(i, wx) in rx {
                        let p = px[j * w + i];
                        let weight = wx * wy;
                        acc[0] += p[0] * weight;
                        acc[1] += p[1] * weight;
                        acc[2] += p[2] * weight;
                    }
                }
                let len = (acc[0] * acc[0] + acc[1] * acc[1] + acc[2] * acc[2]).sqrt();
                next[y * nw + x] = if len > 1e-6 {
                    [acc[0] / len, acc[1] / len, (acc[2] / len).max(0.0)]
                } else {
                    [0.0, 0.0, 1.0]
                };
            }
        }
        let rgba = next
            .iter()
            .flat_map(|n| {
                let xb = ((n[0] * 0.5 + 0.5).clamp(0.0, 1.0) * 255.0).round() as u8;
                let yb = ((n[1] * 0.5 + 0.5).clamp(0.0, 1.0) * 255.0).round() as u8;
                [xb, xb, xb, yb]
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

/// Offline linear mean RGB of an RGBA8 image (weighted over visible alpha
/// texels when any exist, falling back to unweighted mean otherwise), baked
/// into `TextureMeta` so real-time GI reads accurate albedo on compressed maps.
pub(super) fn mean_linear_rgb(rgba: &[u8], srgb: bool) -> [f32; 3] {
    let mut sum = [0.0f64; 3];
    let mut weight = 0.0f64;
    let mut all_sum = [0.0f64; 3];
    let mut count = 0.0f64;
    for p in rgba.as_chunks::<4>().0 {
        let decode = |b: u8| {
            if srgb {
                f64::from(og_core::color::srgb8_to_linear(b))
            } else {
                f64::from(b) / 255.0
            }
        };
        let r = decode(p[0]);
        let g = decode(p[1]);
        let b = decode(p[2]);
        let a = f64::from(p[3]) / 255.0;
        all_sum[0] += r;
        all_sum[1] += g;
        all_sum[2] += b;
        count += 1.0;
        if a > 0.0 {
            sum[0] += r * a;
            sum[1] += g * a;
            sum[2] += b * a;
            weight += a;
        }
    }
    if weight > 0.0 {
        [
            (sum[0] / weight) as f32,
            (sum[1] / weight) as f32,
            (sum[2] / weight) as f32,
        ]
    } else if count > 0.0 {
        [
            (all_sum[0] / count) as f32,
            (all_sum[1] / count) as f32,
            (all_sum[2] / count) as f32,
        ]
    } else {
        [1.0, 1.0, 1.0]
    }
}

/// Raises the alpha of each cut-out level that keeps fewer texels at or above the cut-off `cut` (the least alpha
/// byte the material keeps) than the first level does, in share (alpha-to-coverage mips: Castaño 2010, NVTT's
/// `scaleAlphaToCoverage`, here upwards only): the texel that brings the level to that share, rounded up to a
/// whole texel, comes to [`COVERAGE_MARGIN`] over the cut-off, and every alpha is scaled with it, so a
/// box-filtered card's thin leaves stay drawn when minified instead of fading under the cut-off. A level that
/// keeps the share is left as it is: the bilinear chain alone is what WebGL draws, so a game tuned there keeps its
/// look.
#[cfg_attr(not(feature = "basis"), allow(dead_code))]
fn keep_coverage(levels: &mut [Image], first: &Image, cut: u8, tiles: u32) {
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

/// Whether every texel on the image's border is fully transparent.
fn clear_border(img: &Image) -> bool {
    let (w, h) = (img.width as usize, img.height as usize);
    let a = |x: usize, y: usize| img.rgba[(y * w + x) * 4 + 3];
    w > 0
        && h > 0
        && (0..w).all(|x| a(x, 0) == 0 && a(x, h - 1) == 0)
        && (0..h).all(|y| a(0, y) == 0 && a(w - 1, y) == 0)
}

fn has_alpha(img: &Image) -> bool {
    img.rgba.as_chunks::<4>().0.iter().any(|p| p[3] != 255)
}

/// `levels`: the mips 1 to 1 × 1 to encode as they are
/// ([`cook_roughness`]'s), or `None` for the ones made here.
#[cfg(feature = "basis")]
fn encode_basisu(
    img: &Image,
    k: u32,
    opts: &TextureOptions,
    levels: Option<&[Image]>,
) -> Result<Vec<u8>, String> {
    use basis_universal::{BasisTextureFormat, ColorSpace, Compressor, CompressorParams};
    let mut params = CompressorParams::new();
    params.set_print_status_to_stdout(false);
    let uastc = opts.uastc(k);
    params.set_basis_format(if uastc {
        BasisTextureFormat::UASTC4x4
    } else {
        BasisTextureFormat::ETC1S
    });
    if uastc {
        params.set_uastc_quality_level(opts.uastc_level);
        params.set_rdo_uastc(opts.uastc_rdo);
    } else {
        params.set_etc1s_quality_level(opts.etc1s_quality);
    }
    let space = if k == kind::COLOR {
        ColorSpace::Srgb
    } else {
        ColorSpace::Linear
    };
    params.set_color_space(space);
    params.set_mip_color_space(space);
    if k == kind::NORMAL {
        params.tune_for_normal_maps();
    }
    params
        .source_image_mut(0)
        .init(&img.rgba, img.width, img.height, 4);
    let clear = clear_border(img);
    if let Some(levels) = levels.filter(|_| opts.mipmaps) {
        params.set_generate_mipmaps(false);
        for (i, l) in levels.iter().enumerate() {
            params
                .source_mipmap_image_mut(0, i as u32)
                .init(&l.rgba, l.width, l.height, 4);
        }
    } else if opts.mipmaps && k == kind::NORMAL {
        params.set_generate_mipmaps(false);
        let levels = normal_mips_rrrg(img);
        for (i, l) in levels.iter().enumerate() {
            params
                .source_mipmap_image_mut(0, i as u32)
                .init(&l.rgba, l.width, l.height, 4);
        }
    } else if opts.mipmaps && (opts.cutout.is_some() || clear) {
        // Our own levels, handed to basisu whole: a cut-out's keep their
        // coverage; an image with a clear border (a UI plate, a sprite)
        // keeps its clear texels clear, where basisu's Kaiser filter spreads
        // alpha a texel or two past every edge (a chamfer's clear corner
        // took alpha 39 at level 2, a dark line beside it on screen).
        params.set_generate_mipmaps(false);
        let mut levels = cutout_mips(img, k == kind::COLOR);
        if let Some(cut) = opts.cutout {
            keep_coverage(&mut levels, img, cut, opts.cutout_tiles);
        }
        for (i, l) in levels.iter().enumerate() {
            params
                .source_mipmap_image_mut(0, i as u32)
                .init(&l.rgba, l.width, l.height, 4);
        }
    } else {
        params.set_generate_mipmaps(opts.mipmaps);
        params.set_mipmap_smallest_dimension(1);
    }
    // UASTC on the threads `execute` allows this output
    // ([`with_encode_threads`]): each block is encoded alone, and the RDO
    // pass after them is one job at every count (the vendored wrapper's
    // `compressor_params_set_rdo_uastc`), so the bytes are the ones a
    // single thread writes. ETC1S stays on one thread: its codebooks are
    // built across the pool, which nothing here has shown reproducible.
    let threads = if uastc { ENCODE_THREADS.get().0 } else { 1 };
    let mut c = Compressor::new(threads);
    // SAFETY: `params` is fully initialized with valid source image buffers for the duration of `init`/`process`.
    unsafe {
        if !c.init(&params) {
            return Err("basisu rejected the parameters".into());
        }
        c.process().map_err(|e| format!("basisu: {e:?}"))?;
    }
    Ok(c.basis_file().to_vec())
}

/// Encodes an RGBA8 image into a standalone KTX2 Basis Universal file (ETC1S or
/// UASTC + Zstandard) using the workspace's single `basis-universal` encoder.
#[cfg(feature = "basis")]
pub fn encode_ktx2(img: &Image, color: bool, etc1s: bool, rdo: f64) -> Result<Vec<u8>, String> {
    let k = if color { kind::COLOR } else { kind::LINEAR };
    let opts = TextureOptions {
        color_uastc: !etc1s,
        data_etc1s: etc1s,
        uastc_rdo: (rdo > 0.0).then_some(rdo as f32),
        ..TextureOptions::default()
    };
    let basis = encode_basisu(img, k, &opts, None)?;
    ktx2::from_basis(&basis, color, !etc1s, format::KTX_WRITER)
}

/// Cooks an image into a texture blob.
pub fn cook(img: &Image, k: u32, opts: &TextureOptions, stamp: u64) -> Result<Vec<u8>, CookError> {
    cook_oriented(img, k, opts, stamp, 1)
}

/// [`cook`] for an image whose source carries EXIF orientation
/// `orientation` ([`orientation`]): kept in the raw section `orientation`
/// (a little-endian u32) when it is not 1, the texels as stored.
pub fn cook_oriented(
    img: &Image,
    k: u32,
    opts: &TextureOptions,
    stamp: u64,
    orientation: u32,
) -> Result<Vec<u8>, CookError> {
    cook_with(img, k, opts, stamp, orientation, None)
}

/// A material's occlusion-roughness-metallic map (`kind linear`) cooked with
/// the spread of its normal map folded into its roughness mips
/// ([`spread::fold`]; `scale` the normal map's, `factor` the material's
/// roughness factor, which the map then carries): the blob, and the
/// report's line. Through the basis-universal encoder only: `toktx` makes
/// its own mips, and the line says the spread is not folded.
pub fn cook_roughness(
    rough: &Image,
    normal: &Image,
    scale: f32,
    factor: f32,
    opts: &TextureOptions,
    stamp: u64,
) -> Result<(Vec<u8>, String), CookError> {
    if opts.fast {
        return cook_with(rough, kind::LINEAR, opts, stamp, 1, None)
            .map(|b| (b, "fast RGBA8 (roughness mips deferred to GPU)".into()));
    }
    let (first, levels, note) = spread::fold(rough, normal, scale, factor);
    let note = if !opts.mipmaps {
        "no mips, so no normal map spread to fold into its roughness".to_string()
    } else {
        note
    };
    cook_with(&first, kind::LINEAR, opts, stamp, 1, Some(&levels)).map(|b| (b, note))
}

/// An image resampled to whole 4 × 4 blocks, each side rounded up to a
/// multiple of 4 (conform/mesh.rs's area resample: colour in linear light,
/// normals renormalised), with the report's line; as it is when it already
/// is, or is pixel art (lossless RGBA8, never block-compressed). For a
/// texture sampled across its uv square (a mesh's): a block format takes
/// whole blocks, so one that is not loads as RGBA8, 4 to 8 times its
/// compressed size (og-bundle's `CookedTexture::whole_blocks`).
pub(crate) fn whole_blocks(img: Image, k: u32) -> (Image, Option<String>) {
    let (w, h) = (
        img.width.next_multiple_of(4),
        img.height.next_multiple_of(4),
    );
    if k == kind::PIXEL || (w, h) == (img.width, img.height) {
        return (img, None);
    }
    let note = format!(
        "{}x{} → {w}x{h}: whole 4x4 blocks, so it is block-compressed on the GPU",
        img.width, img.height
    );
    (super::conform::mesh::resample(&img, w, h, k), Some(note))
}

fn cook_with(
    img: &Image,
    k: u32,
    opts: &TextureOptions,
    stamp: u64,
    orientation: u32,
    levels: Option<&[Image]>,
) -> Result<Vec<u8>, CookError> {
    if img.width == 0 || img.height == 0 {
        return Err(CookError("image has no pixels".into()));
    }
    let alpha = has_alpha(img);
    let mean = mean_linear_rgb(&img.rgba, k == kind::COLOR || k == kind::PIXEL);
    if k == kind::PIXEL {
        // Pixel art: lossless RGBA8, sRGB, one level (the runtime samples
        // it nearest; mips would blur sprite sheets across frames).
        let ktx = ktx2::write_rgba8_lz4(
            img.width,
            img.height,
            &img.rgba,
            true,
            false,
            crate::format::KTX_WRITER,
        );
        let hash = blake3::hash(&ktx);
        let hw =
            og_bundle::format::geom_hash_words(hash.as_bytes()[..16].try_into().expect("16 bytes"));
        let meta = TextureMeta {
            width: img.width,
            height: img.height,
            levels: 1,
            kind: k,
            codec: codec::RGBA8,
            color_space: 0,
            has_alpha: alpha as u32,
            supercompression: 0,
            mean_r: mean[0],
            mean_g: mean[1],
            mean_b: mean[2],
            content_hash_0: hw[0],
            content_hash_1: hw[1],
            content_hash_2: hw[2],
            content_hash_3: hw[3],
        };
        let mut w = BlobWriter::new(format::Texture::type_hash(), stamp);
        w.table("meta", &[meta], row_hash::<TextureMeta>())
            .raw("ktx2", ktx, 16);
        if orientation != 1 {
            w.raw("orientation", orientation.to_le_bytes(), 4);
        }
        return Ok(w.finish());
    }
    let srgb = k == kind::COLOR;
    // GPU-generated mips also sample the RGB under transparent texels.
    let dilated = (srgb && alpha && opts.mipmaps)
        .then(|| dilate_transparent(img))
        .flatten();
    let img = dilated.as_ref().unwrap_or(img);
    if opts.fast {
        // A generic GPU box filter cannot preserve the material's alpha test.
        // Supply the cutout chain, leaving other maps to the upload path.
        let mut raw = vec![img.rgba.clone()];
        if opts.mipmaps
            && let Some(cut) = opts.cutout
        {
            let mut mips = cutout_mips(img, srgb);
            keep_coverage(&mut mips, img, cut, opts.cutout_tiles);
            raw.extend(mips.into_iter().map(|m| m.rgba));
        }
        let levels = raw.len() as u32;
        let ktx =
            ktx2::write_rgba8_raw(img.width, img.height, raw, srgb, crate::format::KTX_WRITER);
        let hash = blake3::hash(&ktx);
        let hw =
            og_bundle::format::geom_hash_words(hash.as_bytes()[..16].try_into().expect("16 bytes"));
        let meta = TextureMeta {
            width: img.width,
            height: img.height,
            levels,
            kind: k,
            codec: codec::RGBA8,
            color_space: if srgb { 0 } else { 1 },
            has_alpha: alpha as u32,
            supercompression: 0,
            mean_r: mean[0],
            mean_g: mean[1],
            mean_b: mean[2],
            content_hash_0: hw[0],
            content_hash_1: hw[1],
            content_hash_2: hw[2],
            content_hash_3: hw[3],
        };
        let mut w = BlobWriter::new(format::Texture::type_hash(), stamp);
        w.table("meta", &[meta], row_hash::<TextureMeta>())
            .raw("ktx2", ktx, 16);
        if orientation != 1 {
            w.raw("orientation", orientation.to_le_bytes(), 4);
        }
        return Ok(w.finish());
    }
    // Every Basis normal map uses dual-plane RRRG ([X, X, X, Y]): UASTC and
    // ASTC 4x4 assign independent weight grids to RGB (X) and A (Y), while
    // BC5 and EAC RG11 transcode R -> R and A -> G. Shaders reconstruct unit Z
    // on every backend.
    let normal;
    let (img, alpha) = if k == kind::NORMAL {
        let mut rgba = img.rgba.clone();
        for p in rgba.as_chunks_mut::<4>().0 {
            let x = p[0];
            let y = p[1];
            p[0] = x;
            p[1] = x;
            p[2] = x;
            p[3] = y;
        }
        normal = Image {
            width: img.width,
            height: img.height,
            rgba,
        };
        (&normal, true)
    } else {
        (img, alpha)
    };
    let ktx = encode_basisu(img, k, opts, levels)
        .and_then(|basis| ktx2::from_basis(&basis, srgb, opts.zstd, crate::format::KTX_WRITER))
        .map_err(CookError)?;
    let info = ktx2::parse(&ktx)
        .map_err(|e| CookError(format!("the encoder wrote an invalid KTX2: {e}")))?;
    let hash = blake3::hash(&ktx);
    let hw =
        og_bundle::format::geom_hash_words(hash.as_bytes()[..16].try_into().expect("16 bytes"));
    let meta = TextureMeta {
        width: img.width,
        height: img.height,
        levels: info.levels.len() as u32,
        kind: k,
        codec: if !opts.uastc(k) {
            codec::ETC1S
        } else {
            codec::UASTC
        },
        color_space: if srgb { 0 } else { 1 },
        has_alpha: alpha as u32,
        supercompression: info.supercompression,
        mean_r: mean[0],
        mean_g: mean[1],
        mean_b: mean[2],
        content_hash_0: hw[0],
        content_hash_1: hw[1],
        content_hash_2: hw[2],
        content_hash_3: hw[3],
    };
    let mut w = BlobWriter::new(format::Texture::type_hash(), stamp);
    w.table("meta", &[meta], row_hash::<TextureMeta>())
        .raw("ktx2", ktx, 16);
    if orientation != 1 {
        w.raw("orientation", orientation.to_le_bytes(), 4);
    }
    Ok(w.finish())
}

/// An image file, a `.ktx2` as it is, or a sprite's 2D normal map.
pub(crate) static TEXTURE: KindDef = KindDef {
    name: "texture",
    extensions: &["png", "jpg", "jpeg", "ktx2", "webp", "svg"],
    by_content: true,
    streams: true,
    plan: plan_texture,
};

/// The kinds this module cooks.
pub(crate) static KINDS: &[&KindDef] = &[&TEXTURE];

fn plan_texture<'a>(
    cx: &Cx<'a>,
    state: &mut PlanState,
    s: &'a Source,
    hash: [u8; 8],
    outs: &mut Vec<Out<'a>>,
) {
    let Cx {
        options,
        group_of,
        tex_desc,
        ..
    } = *cx;
    let PlanState { early_errors, .. } = state;
    match texture_kind(s).and_then(|k| Ok((k, texture_stream(s, k)?))) {
        Ok((k, stream)) => {
            // A mesh's texture under the art contract: its desc too.
            let mesh = mesh_texture(s, options)
                .map(|c| c.texture_desc())
                .unwrap_or_default();
            let kind = k.to_le_bytes();
            let st = |word: &[u8]| {
                let mut parts: Vec<&[u8]> = vec![b"texture", tex_desc.as_bytes(), &hash, &kind];
                if !mesh.is_empty() {
                    parts.push(mesh.as_bytes());
                }
                if !word.is_empty() {
                    parts.push(word);
                }
                stamp(&[Area::Texture], &parts)
            };
            let source = s.conformed.as_deref().map_or(&s.bytes[..], |b| &b[..]);
            match (!options.texture.fast && stream)
                .then(|| not_split(source, k, group_of.get(&s.rel)))
            {
                Some(None) => {
                    let mips = st(b"mips");
                    outs.push((
                        s.rel.clone(),
                        format::Texture::NAME,
                        st(b"tail"),
                        Box::new(TextureJob(s, k, Split::Tail(mips))),
                    ));
                    outs.push((
                        crate::runtime::mips_id(&s.rel),
                        format::Texture::NAME,
                        mips,
                        Box::new(TextureJob(s, k, Split::Mips)),
                    ));
                }
                why => outs.push((
                    s.rel.clone(),
                    format::Texture::NAME,
                    st(b""),
                    Box::new(TextureJob(s, k, Split::Whole(why.flatten()))),
                )),
            }
            // Its normal map for 2D lighting (`normal auto` or a file).
            match normal2d::setting(s.settings.texture()) {
                Ok(None) => {}
                Ok(Some(setting)) => {
                    let file = match &setting {
                        normal2d::NormalSetting::Auto => Ok(None),
                        normal2d::NormalSetting::File(name) => s
                            .settings
                            .read(name)
                            .map(Some)
                            .map_err(|e| format!("normal \"{name}\": {e}")),
                    };
                    match file {
                        Ok(file) => {
                            let st = stamp(
                                &[Area::Texture],
                                &[
                                    b"texture normal",
                                    tex_desc.as_bytes(),
                                    &hash,
                                    file.as_deref().unwrap_or(b"auto"),
                                ],
                            );
                            outs.push((
                                format!("{}#normal", s.rel),
                                format::Texture::NAME,
                                st,
                                Box::new(TextureNormalJob(s, file)),
                            ));
                        }
                        Err(e) => early_errors.push((s.rel.clone(), "texture", e)),
                    }
                }
                Err(e) => early_errors.push((s.rel.clone(), "texture", e)),
            }
            // Its parts for og.Wind (`sway clumps`, `sway tiers`, a map).
            match sway2d::setting(s.settings.texture()) {
                Ok(None) => {}
                Ok(Some(setting)) => {
                    let map = setting.map.as_ref().map_or(Ok(None), |name| {
                        s.settings
                            .read(name)
                            .map(Some)
                            .map_err(|e| format!("sway \"{name}\": {e}"))
                    });
                    match map {
                        Ok(map) => {
                            let st = stamp(
                                &[Area::Texture],
                                &[
                                    b"texture sway",
                                    tex_desc.as_bytes(),
                                    &hash,
                                    &kind,
                                    map.as_deref().unwrap_or(b"found"),
                                ],
                            );
                            outs.push((
                                crate::runtime::sway_id(&s.rel),
                                format::Texture::NAME,
                                st,
                                Box::new(TextureSwayJob(s, k, setting.plant, map)),
                            ));
                        }
                        Err(e) => early_errors.push((s.rel.clone(), "texture", e)),
                    }
                }
                Err(e) => early_errors.push((s.rel.clone(), "texture", e)),
            }
        }
        Err(e) => early_errors.push((s.rel.clone(), "texture", e)),
    }
}

/// An image file's or a `.ktx2`'s output: the whole chain, or its part
/// of a streamed one.
struct TextureJob<'a>(&'a Source, u32, Split);

impl Job for TextureJob<'_> {
    fn cook(&self, p: &Planned, ex: &Exec) -> Result<(Vec<u8>, Vec<String>), CookError> {
        let TextureJob(s, k, split) = self;
        let Exec { options, .. } = ex;
        if s.path
            .extension()
            .is_some_and(|e| e.eq_ignore_ascii_case("ktx2"))
        {
            let explicit = s
                .settings
                .texture()
                .and_then(|d| d.usage.as_ref())
                .map(|_| *k);
            return split_texture(s, 0, split, p, |stamp| {
                ktx2_source::cook(&s.bytes, explicit, &options.texture, stamp)
            });
        }
        split_texture(s, 0, split, p, |stamp| {
            let bytes = s.conformed.as_deref().unwrap_or(&s.bytes);
            let img = decode(bytes).map_err(CookError)?;
            if let Some(c) = mesh_texture(s, options) {
                let mut t = options.texture.clone();
                let (img, k, mips, note) = conform::mesh::texture(&c, None, img, *k, t.mipmaps);
                t.mipmaps = mips;
                // Sampled across its uv square: whole 4x4 blocks.
                let (img, blocks) = whole_blocks(img, k);
                let mut notes = vec![format!("{}x{} as a mesh's texture", img.width, img.height)];
                notes.extend(note.map(|n| match n.strip_prefix("conform: ") {
                    Some(w) if w != conform::mesh::UNCHANGED => {
                        format!("conform: {}; {w}", conform::mesh::DEFAULT_MESH_TEXTURE)
                    }
                    _ => n,
                }));
                notes.extend(blocks);
                return cook(&img, k, &t, stamp).map(|b| (b, notes));
            }
            let note = if options.texture.fast && *k != format::kind::PIXEL {
                format!("{}x{} fast (RGBA8)", img.width, img.height)
            } else {
                format!(
                    "{}x{} {}",
                    img.width,
                    img.height,
                    match *k {
                        format::kind::NORMAL => "normal (UASTC)",
                        format::kind::LINEAR => "linear (UASTC)",
                        format::kind::SINGLE => "single-channel (UASTC)",
                        format::kind::PIXEL => "pixel art (RGBA8, no mips)",
                        _ => "colour (ETC1S)",
                    }
                )
            };
            cook_oriented(&img, *k, &options.texture, stamp, orientation(bytes))
                .map(|b| (b, vec![note]))
        })
    }

    fn action(&self) -> ActionKey {
        let s = self.0;
        ActionKey::content(s.conformed.as_deref().unwrap_or(&s.bytes).as_slice(), true)
    }
    fn cost(&self, options: &super::CookOptions) -> u64 {
        let TextureJob(s, k, _) = self;
        // A `.ktx2` taken as it is encodes nothing.
        if s.path
            .extension()
            .is_some_and(|e| e.eq_ignore_ascii_case("ktx2"))
        {
            return 0;
        }
        let bytes = s.conformed.as_deref().unwrap_or(&s.bytes);
        encode_cost(bytes, *k, &options.texture)
    }
}

/// A sprite's 2D normal map: its own file's, or one made from its colour.
struct TextureNormalJob<'a>(&'a Source, Option<Vec<u8>>);

impl Job for TextureNormalJob<'_> {
    fn cook(&self, p: &Planned, ex: &Exec) -> Result<(Vec<u8>, Vec<String>), CookError> {
        let TextureNormalJob(s, file) = self;
        let Exec { options, .. } = ex;
        {
            let img = match file {
                Some(bytes) => decode(bytes).map_err(CookError)?,
                None => super::normal2d::auto(
                    &decode(s.conformed.as_deref().unwrap_or(&s.bytes)).map_err(CookError)?,
                ),
            };
            let note = format!(
                "{}x{} 2D normal map ({})",
                img.width,
                img.height,
                if file.is_some() { "its file" } else { "auto" }
            );
            cook(&img, format::kind::NORMAL, &options.texture, p.stamp).map(|b| (b, vec![note]))
        }
    }

    fn action(&self) -> ActionKey {
        let base = self.0.conformed.as_deref().unwrap_or(&self.0.bytes);
        match &self.1 {
            Some(extra) => ActionKey::input_set(&[("base", base), ("normal", extra)], true),
            None => ActionKey::content(base, true),
        }
    }
}

/// A 2D plant's wind parts (`sway`): the parts packed into one texture of
/// the source's kind, with their table in its `sway` section.
struct TextureSwayJob<'a>(&'a Source, u32, sway2d::Plant, Option<Vec<u8>>);

impl Job for TextureSwayJob<'_> {
    fn cook(&self, p: &Planned, ex: &Exec) -> Result<(Vec<u8>, Vec<String>), CookError> {
        let TextureSwayJob(s, k, plant, map) = self;
        let Exec { options, .. } = ex;
        let img = decode(s.conformed.as_deref().unwrap_or(&s.bytes)).map_err(CookError)?;
        let map = map
            .as_deref()
            .map(|b| decode(b).map_err(|e| CookError(format!("the parts map: {e}"))))
            .transpose()?;
        let (parts_img, parts) =
            sway2d::split(&img, *plant, map.as_ref(), *k == format::kind::PIXEL)
                .map_err(CookError)?;
        let moving = parts.parts.iter().filter(|p| p.flutter > 0.0).count();
        let note = format!(
            "{}x{} wind parts: {moving} {} ({}), {} that stand or bend",
            parts_img.width,
            parts_img.height,
            match plant {
                sway2d::Plant::Clumps => "clumps",
                sway2d::Plant::Tiers => "tiers",
            },
            if map.is_some() { "its map" } else { "found" },
            parts.parts.len() - moving,
        );
        let blob = cook(&parts_img, *k, &options.texture, p.stamp)?;
        with_sway(&blob, &parts, p.stamp).map(|b| (b, vec![note]))
    }

    fn action(&self) -> ActionKey {
        let base = self.0.conformed.as_deref().unwrap_or(&self.0.bytes);
        match &self.3 {
            Some(map) => ActionKey::input_set(&[("base", base), ("sway_map", map)], true),
            None => ActionKey::content(base, true),
        }
    }
}

/// A cooked texture's blob again with the parts table in its `sway`
/// section.
fn with_sway(
    texture: &[u8],
    parts: &crate::runtime::SwayParts,
    stamp: u64,
) -> Result<Vec<u8>, CookError> {
    let bad = |e: String| CookError(format!("the parts' texture blob: {e}"));
    let blob = og_blob::Blob::parse(texture, "texture").map_err(|e| bad(e.to_string()))?;
    let meta = blob
        .table::<TextureMeta>("meta", row_hash::<TextureMeta>())
        .map_err(|e| bad(e.to_string()))?
        .first()
        .copied()
        .ok_or_else(|| bad("no meta row".into()))?;
    let ktx = blob.raw("ktx2").map_err(|e| bad(e.to_string()))?;
    let mut w = BlobWriter::new(format::Texture::type_hash(), stamp);
    w.table("meta", &[meta], row_hash::<TextureMeta>())
        .raw("ktx2", ktx.to_vec(), 16)
        .raw("sway", parts.to_bytes(), 4);
    Ok(w.finish())
}

/// A texture output by how it stands to its source's mip chain:
/// `cook` makes the whole chain's blob under a stamp and its notes. A
/// streamed texture's tail and `#mips` share one cook of the whole chain
/// (under the `#mips` output's stamp, [`Source::whole_texture`]): `#mips`
/// is that blob as it is, without the notes, which its tail reports with
/// its own line.
pub(crate) fn split_texture(
    s: &Source,
    image: usize,
    split: &Split,
    p: &Planned,
    cook: impl FnOnce(u64) -> Result<(Vec<u8>, Vec<String>), CookError>,
) -> Result<(Vec<u8>, Vec<String>), CookError> {
    match split {
        Split::Whole(why) => cook(p.stamp).map(|(b, mut notes)| {
            notes.extend(why.iter().map(|w| format!("{}: {w}", p.id)));
            (b, notes)
        }),
        Split::Mips => {
            let (whole, _) = s.whole_texture(image, p.stamp, || cook(p.stamp))?;
            Ok((head(&whole, p.stamp)?, Vec::new()))
        }
        Split::Tail(mips) => {
            let (whole, mut notes) = s.whole_texture(image, *mips, || cook(*mips))?;
            let (tail, note) = tail(&whole, p.stamp)?;
            notes.push(format!("{}: {note}", p.id));
            Ok((tail, notes))
        }
    }
}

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
fn fast_cutouts_keep_their_coverage_chain() {
    // A single opaque texel per 2x2 block would disappear under a box filter.
    let image = Image {
        width: 4,
        height: 2,
        rgba: (0..8)
            .flat_map(|i| [15, 75, 25, if i == 0 || i == 2 { 255 } else { 0 }])
            .collect(),
    };
    for cutout in [None, Some(128)] {
        let options = TextureOptions {
            fast: true,
            cutout,
            mipmaps: true,
            ..Default::default()
        };
        let bytes = cook_oriented(&image, kind::COLOR, &options, 0, 1).unwrap();
        let blob = og_blob::Blob::parse(&bytes, "foliage").unwrap();
        let ktx = blob.raw("ktx2").unwrap();
        let count = ktx2::parse(ktx).unwrap().levels.len();
        if let Some(cut) = cutout {
            assert_eq!(count, 3);
            for level in 1..count {
                let (_, _, rgba) = ktx2::decode_rgba8(ktx, level).unwrap();
                assert!(rgba.as_chunks::<4>().0.iter().any(|p| p[3] >= cut));
            }
        } else {
            assert_eq!(count, 1);
        }
    }
}
