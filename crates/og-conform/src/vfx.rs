//! Deterministic VFX flipbook conformance and objective QA measurement (RFC-05 §3.4.1).

use crate::Image;
use crate::qa::AssetQaFacts;

/// Conformance parameters for [`normalize_vfx_flipbook`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct VfxNormalizeSpec {
    pub grid: [u32; 2],
    pub frame_px: u32,
    pub loopable: bool,
    pub premultiply_alpha: bool,
}

/// Applies deterministic alpha premultiplication (if requested) and computes
/// purely objective [`AssetQaFacts::VfxFlipbook`].
pub fn normalize_vfx_flipbook(sheet: &mut Image, spec: &VfxNormalizeSpec) -> AssetQaFacts {
    let cols = spec.grid[0].max(1) as usize;
    let rows = spec.grid[1].max(1) as usize;
    let frame_px = spec.frame_px.max(1) as usize;
    let w = sheet.width as usize;
    let h = sheet.height as usize;

    if spec.premultiply_alpha {
        for px in sheet.rgba.as_chunks_mut::<4>().0 {
            let a = px[3] as u32;
            px[0] = ((px[0] as u32 * a + 127) / 255) as u8;
            px[1] = ((px[1] as u32 * a + 127) / 255) as u8;
            px[2] = ((px[2] as u32 * a + 127) / 255) as u8;
        }
    }

    let frames = (cols * rows) as u32;
    let mut max_border_alpha = 0.0f32;
    let mut empty_frames = 0u32;

    let sample_rgba = |img: &Image, x: usize, y: usize| -> [u8; 4] {
        if x >= w || y >= h {
            return [0; 4];
        }
        let i = (y * w + x) * 4;
        if i + 4 > img.rgba.len() {
            return [0; 4];
        }
        [
            img.rgba[i],
            img.rgba[i + 1],
            img.rgba[i + 2],
            img.rgba[i + 3],
        ]
    };

    for fy in 0..rows {
        for fx in 0..cols {
            let x0 = fx * frame_px;
            let y0 = fy * frame_px;
            let mut max_alpha = 0u8;
            for ly in 0..frame_px {
                for lx in 0..frame_px {
                    let px = sample_rgba(sheet, x0 + lx, y0 + ly);
                    if px[3] > max_alpha {
                        max_alpha = px[3];
                    }
                    if lx == 0 || lx + 1 == frame_px || ly == 0 || ly + 1 == frame_px {
                        max_border_alpha = max_border_alpha.max(px[3] as f32 / 255.0);
                    }
                }
            }
            if max_alpha < 4 {
                empty_frames += 1;
            }
        }
    }

    let loop_end_delta = if spec.loopable && frames >= 2 {
        let last_fx = (cols * rows - 1) % cols;
        let last_fy = (cols * rows - 1) / cols;
        let lx0 = last_fx * frame_px;
        let ly0 = last_fy * frame_px;
        let mut sum = 0.0f32;
        let mut n = 0usize;
        for ly in 0..frame_px {
            for lx in 0..frame_px {
                let p0 = sample_rgba(sheet, lx, ly);
                let p1 = sample_rgba(sheet, lx0 + lx, ly0 + ly);
                for c in 0..4 {
                    sum += (p0[c] as f32 - p1[c] as f32).abs() / 255.0;
                }
                n += 4;
            }
        }
        Some(sum / n.max(1) as f32)
    } else {
        None
    };

    AssetQaFacts::VfxFlipbook {
        frames,
        frame_px: spec.frame_px,
        max_border_alpha,
        empty_frames,
        loop_end_delta,
    }
}
