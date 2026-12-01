use super::*;

fn srgb_to_linear(v: f32) -> f32 {
    if v <= 0.04045 {
        v / 12.92
    } else {
        ((v + 0.055) / 1.055).powf(2.4)
    }
}

pub(super) fn linear_to_srgb(v: f32) -> f32 {
    let v = v.clamp(0.0, 1.0);
    if v <= 0.003_130_8 {
        v * 12.92
    } else {
        1.055 * v.powf(1.0 / 2.4) - 0.055
    }
}

pub(super) fn byte(v: f32) -> u8 {
    (v.clamp(0.0, 1.0) * 255.0 + 0.5) as u8
}

/// RGBA8 as the transfer's texels: colour decoded from sRGB when `srgb`.
pub(super) fn texels(width: u32, height: u32, rgba: &[u8], srgb: bool) -> Texels {
    let table: Vec<f32> = (0..256)
        .map(|i| {
            let v = i as f32 / 255.0;
            if srgb { srgb_to_linear(v) } else { v }
        })
        .collect();
    Texels {
        width,
        height,
        texels: rgba
            .as_chunks::<4>()
            .0
            .iter()
            .map(|p| {
                [
                    table[p[0] as usize],
                    table[p[1] as usize],
                    table[p[2] as usize],
                    p[3] as f32 / 255.0,
                ]
            })
            .collect(),
    }
}

/// An image no longer than [`IMAGE_SIDE`] a side: box filtered down by a
/// whole factor.
pub(super) fn bounded(img: Image) -> Image {
    let f = img.width.max(img.height).div_ceil(IMAGE_SIDE).max(1);
    if f == 1 {
        return img;
    }
    let (w, h) = ((img.width / f).max(1), (img.height / f).max(1));
    let mut rgba = Vec::with_capacity((w * h * 4) as usize);
    for y in 0..h {
        for x in 0..w {
            let mut sum = [0u32; 4];
            let mut n = 0;
            for yy in (y * f)..((y + 1) * f).min(img.height) {
                for xx in (x * f)..((x + 1) * f).min(img.width) {
                    let at = ((yy * img.width + xx) * 4) as usize;
                    for k in 0..4 {
                        sum[k] += img.rgba[at + k] as u32;
                    }
                    n += 1;
                }
            }
            rgba.extend(sum.map(|s| (s / n.max(1)) as u8));
        }
    }
    Image {
        width: w,
        height: h,
        rgba,
    }
}
