//! A normal map's spread folded into its material's roughness mips (Toksvig
//! 2005, the measure terrain.wgsl's `toksvig_roughness` reads): a level of
//! the normal map averages the normals under each texel and the renderer
//! renormalises the mean, so the bumps a minified surface still has are no
//! longer in its normals. The mean's shortfall from unit length is their
//! spread, σ² = 1 / |m| − 1, which widens the roughness level the renderer
//! samples alongside: α'² = α² + σ² (α = roughness², perceptual roughness
//! stored, as lighting.wgsl's `specular_aa` adds its kernel), σ² held to
//! [`MAX_VARIANCE`]. Level 0 keeps its roughness: one normal, no spread.

use super::{Image, area_spans};

/// The most a level's spread adds to α²: terrain.wgsl's
/// `toksvig_roughness` bound, lighting.wgsl's `specular_aa` kernel bound.
const MAX_VARIANCE: f32 = 0.18;

/// The next level of a `w` × `h` level whose texel `i` is `at(i)`: half
/// its size (rounded down, at least 1), each texel the area mean of the
/// texels under it (texture.rs's footprints).
fn halve<const N: usize>(w: usize, h: usize, at: impl Fn(usize) -> [f32; N]) -> Vec<[f32; N]> {
    let (nw, nh) = ((w / 2).max(1), (h / 2).max(1));
    let (sx, sy) = (area_spans(w, nw), area_spans(h, nh));
    let mut next = vec![[0.0f32; N]; nw * nh];
    for (y, ry) in sy.iter().enumerate() {
        for (x, rx) in sx.iter().enumerate() {
            let acc = &mut next[y * nw + x];
            for &(j, wy) in ry {
                for &(i, wx) in rx {
                    let p = at(j * w + i);
                    for c in 0..N {
                        acc[c] += p[c] * wx * wy;
                    }
                }
            }
        }
    }
    next
}

/// One level of a normal map's spread: its size and σ² per texel.
struct Spread {
    width: usize,
    height: usize,
    variance: Vec<f32>,
}

impl Spread {
    /// σ² at `(u, v)` in 0..1, bilinear between texel centres, clamped at
    /// the edges.
    fn at(&self, u: f32, v: f32) -> f32 {
        let (w, h) = (self.width, self.height);
        let x = (u * w as f32 - 0.5).clamp(0.0, (w - 1) as f32);
        let y = (v * h as f32 - 0.5).clamp(0.0, (h - 1) as f32);
        let (x0, y0) = (x.floor() as usize, y.floor() as usize);
        let (x1, y1) = ((x0 + 1).min(w - 1), (y0 + 1).min(h - 1));
        let (fx, fy) = (x - x0 as f32, y - y0 as f32);
        let s = |x: usize, y: usize| self.variance[y * w + x];
        let top = s(x0, y0) * (1.0 - fx) + s(x1, y0) * fx;
        let bottom = s(x0, y1) * (1.0 - fx) + s(x1, y1) * fx;
        top * (1.0 - fy) + bottom * fy
    }
}

/// Per level of the chain texture.rs's `normal_mips_rrrg` makes of
/// `normal` (a tangent-space map as stored: x in R, y in G, z rebuilt from
/// them, as the renderer does), from level 1 (level 0 has none): the
/// spread of level 0's normals, x and y scaled by `scale` (glTF
/// `normalTexture.scale`, as the renderer scales them), under each texel.
fn spreads(normal: &Image, scale: f32) -> Vec<Spread> {
    let texels = normal.rgba.as_chunks::<4>().0;
    let unit = |i: usize| {
        let p = texels[i];
        let x = f32::from(p[0]) / 127.5 - 1.0;
        let y = f32::from(p[1]) / 127.5 - 1.0;
        let z = (1.0 - x * x - y * y).max(0.0).sqrt();
        let n = [x * scale, y * scale, z];
        let len = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt();
        if len > 1e-6 {
            n.map(|c| c / len)
        } else {
            [0.0, 0.0, 1.0]
        }
    };
    let (mut w, mut h) = (normal.width as usize, normal.height as usize);
    let mut out = Vec::new();
    // The mean of level 0's unit normals under each texel: the children's
    // means, weighted by area, never renormalised.
    let mut means: Vec<[f32; 3]> = Vec::new();
    while w > 1 || h > 1 {
        let next = if means.is_empty() {
            halve(w, h, unit)
        } else {
            halve(w, h, |i| means[i])
        };
        (w, h) = ((w / 2).max(1), (h / 2).max(1));
        let variance = next
            .iter()
            .map(|m| {
                let len = (m[0] * m[0] + m[1] * m[1] + m[2] * m[2]).sqrt();
                (1.0 / len.max(1e-3) - 1.0).clamp(0.0, MAX_VARIANCE)
            })
            .collect();
        out.push(Spread {
            width: w,
            height: h,
            variance,
        });
        means = next;
    }
    out
}

/// A roughness map's chain with `normal`'s spread folded in: `rough` holds
/// occlusion in R, roughness in G and metallic in B (glTF's packing), its
/// roughness scaled by the material's `factor` here (the material then
/// draws it at factor 1, so a glossy material can widen past its factor).
/// Level 0 (`first`) is `rough` so scaled; each next level the area mean of
/// the one before (texture.rs's footprints), its roughness widened by the
/// spread of the normal map's level the renderer samples with it: level
/// `L` of the roughness map with level `L + d` of the normal map (its last
/// past its chain), `d` the levels between their sizes (the normal map's
/// longest side over the roughness map's, a power of two rounded), the
/// spread read at the roughness texel's centre. With the report's line.
pub(crate) fn fold(
    rough: &Image,
    normal: &Image,
    scale: f32,
    factor: f32,
) -> (Image, Vec<Image>, String) {
    let spread = spreads(normal, scale);
    let longest = |i: &Image| i.width.max(i.height).max(1) as f32;
    let d = (longest(normal) / longest(rough)).log2().round() as i32;
    let factor = factor.clamp(0.0, 1.0);
    let byte = |c: f32| (c.clamp(0.0, 1.0) * 255.0).round() as u8;
    let texels = rough.rgba.as_chunks::<4>().0;
    let scaled = |i: usize| {
        let f = texels[i].map(|c| f32::from(c) / 255.0);
        [f[0], f[1] * factor, f[2], f[3]]
    };
    let first = Image {
        width: rough.width,
        height: rough.height,
        rgba: (0..texels.len())
            .flat_map(|i| scaled(i).map(byte))
            .collect(),
    };
    let (mut w, mut h) = (rough.width as usize, rough.height as usize);
    let mut levels = Vec::new();
    let mut widest = (0.0f32, 0usize);
    // The level before, unfolded (the first: `scaled`).
    let mut px: Vec<[f32; 4]> = Vec::new();
    while w > 1 || h > 1 {
        let next = if px.is_empty() {
            halve(w, h, scaled)
        } else {
            halve(w, h, |i| px[i])
        };
        (w, h) = ((w / 2).max(1), (h / 2).max(1));
        let level = levels.len() + 1;
        // The normal map's level `level + d` (`spread` starts at 1).
        let at = level as i32 + d;
        let s = usize::try_from(at - 1)
            .ok()
            .and_then(|l| spread.get(l.min(spread.len().saturating_sub(1))));
        let mut most = 0.0f32;
        let rgba = next
            .iter()
            .enumerate()
            .flat_map(|(i, p)| {
                let (x, y) = (i % w, i / w);
                let v = s.map_or(0.0, |s| {
                    s.at((x as f32 + 0.5) / w as f32, (y as f32 + 0.5) / h as f32)
                });
                most = most.max(v);
                let a = p[1] * p[1];
                let r = (a * a + v).min(1.0).sqrt().sqrt().max(p[1]);
                [p[0], r, p[2], p[3]].map(byte)
            })
            .collect();
        if most > widest.0 {
            widest = (most, level);
        }
        levels.push(Image {
            width: w as u32,
            height: h as u32,
            rgba,
        });
        px = next;
    }
    let note = if widest.0 > 0.0 {
        format!(
            "roughness mips widened by its spread (Toksvig, α² + σ²): σ² up to {:.3} (level {})",
            widest.0, widest.1
        )
    } else {
        "paired with its roughness mips: no spread to fold".into()
    };
    (first, levels, note)
}
