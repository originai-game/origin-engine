//! 4-pass edge-stopping à-trous wavelet denoiser guided by UV chart ID,
//! world normal, plane distance, and online Welford luminance variance.
//!
//! Replaces the single-pass 3×3 box filter in `lightmap.rs`, preserving UV
//! chart seam isolation, thin-wall separation, and crisp contact shadows
//! while eliminating Monte Carlo variance across 4 octaves (`step = 1, 2, 4, 8`).

use crate::sky::luminance;
use glam::Vec3;
use og_core::math::exp;

/// Online Welford accumulator for per-texel sample luminance mean and variance.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct WelfordLuma {
    pub mean: f32,
    pub m2: f32,
    pub count: u32,
}

impl WelfordLuma {
    /// Incorporates one sample luminance `x` into the running mean and M2.
    #[inline]
    pub fn update(&mut self, x: f32) {
        self.count = self.count.saturating_add(1);
        let delta = x - self.mean;
        self.mean += delta / self.count as f32;
        let delta2 = x - self.mean;
        self.m2 += delta * delta2;
    }

    /// Returns the population variance of accumulated samples (`0.0` if `< 2`).
    #[inline]
    pub fn variance(&self) -> f32 {
        if self.count < 2 {
            0.0
        } else {
            (self.m2 / self.count as f32).max(0.0)
        }
    }
}

/// Per-texel geometric and statistical guide buffers for one lightmap page.
pub struct DenoiseGuide<'a> {
    pub normals: &'a [Vec3],
    pub positions: &'a [Vec3],
    pub charts: &'a [u32],
    pub variance: &'a [f32],
    /// Approximate world-space size of one texel (metres).
    pub texel_size: f32,
}

/// 5-tap B3 spline weights `[1, 4, 6, 4, 1] / 16`.
const B3_KERNEL: [f32; 5] = [1.0 / 16.0, 4.0 / 16.0, 6.0 / 16.0, 4.0 / 16.0, 1.0 / 16.0];
/// 4 wavelet octaves.
const ATROUS_STEPS: [i32; 4] = [1, 2, 4, 8];

const SIGMA_NORMAL: f32 = 0.08;
const SIGMA_PLANE: f32 = 1.5;
const SIGMA_LUMA: f32 = 2.0;

/// Runs the 4-pass edge-stopping à-trous wavelet filter over `page` (`w × h`).
///
/// Only traced texels (`alpha > 0.0`) participate; texels from different UV
/// charts (`charts[j] != charts[i]`) always receive weight `0.0`.
pub fn denoise(page: &[[f32; 4]], guide: &DenoiseGuide<'_>, w: usize, h: usize) -> Vec<[f32; 4]> {
    if w == 0 || h == 0 || page.len() != w * h {
        return page.to_vec();
    }
    let plane_scale = (SIGMA_PLANE * guide.texel_size.max(1e-4)).max(1e-4);

    let mut cur = page.to_vec();
    let mut next = page.to_vec();
    let mut cur_var = guide.variance.to_vec();
    let mut next_var = vec![0.0f32; w * h];

    for &step in &ATROUS_STEPS {
        for y in 0..h {
            for x in 0..w {
                let i = y * w + x;
                if cur[i][3] <= 0.0 {
                    next[i] = cur[i];
                    next_var[i] = 0.0;
                    continue;
                }

                let c0 = guide.charts[i];
                let n0 = guide.normals[i];
                let p0 = guide.positions[i];
                let col0 = Vec3::new(cur[i][0], cur[i][1], cur[i][2]);
                let l0 = luminance(col0);
                // Local 3×3 filtered variance estimate stabilizes edge stopping.
                let var0 = cur_var[i].max(0.0);
                let luma_denom = SIGMA_LUMA * var0.sqrt() + 1e-3;
                let step_plane = plane_scale * step as f32;

                let mut sum_col = Vec3::ZERO;
                let mut sum_w = 0.0f32;
                let mut sum_w2_var = 0.0f32;

                for ky in -2i32..=2 {
                    let yy = y as i32 + ky * step;
                    if yy < 0 || yy >= h as i32 {
                        continue;
                    }
                    let wy = B3_KERNEL[(ky + 2) as usize];
                    for kx in -2i32..=2 {
                        let xx = x as i32 + kx * step;
                        if xx < 0 || xx >= w as i32 {
                            continue;
                        }
                        let j = yy as usize * w + xx as usize;
                        if cur[j][3] <= 0.0 || guide.charts[j] != c0 {
                            continue;
                        }

                        let h_w = B3_KERNEL[(kx + 2) as usize] * wy;
                        let w_total = if j == i {
                            h_w
                        } else {
                            let nj = guide.normals[j];
                            let n_dot = n0.dot(nj).clamp(0.0, 1.0);
                            if n_dot < 0.25 {
                                continue;
                            }
                            let w_n = exp(-(1.0 - n_dot) / SIGMA_NORMAL);

                            let dp = guide.positions[j] - p0;
                            let plane_dist = dp.dot(n0).abs();
                            let w_p = exp(-plane_dist / step_plane);

                            let col_j = Vec3::new(cur[j][0], cur[j][1], cur[j][2]);
                            let l_j = luminance(col_j);
                            let w_l = exp(-(l0 - l_j).abs() / luma_denom);

                            h_w * w_n * w_p * w_l
                        };

                        if w_total > 0.0 {
                            let col_j = Vec3::new(cur[j][0], cur[j][1], cur[j][2]);
                            sum_col += col_j * w_total;
                            sum_w += w_total;
                            sum_w2_var += w_total * w_total * cur_var[j].max(0.0);
                        }
                    }
                }

                if sum_w > 0.0 {
                    let inv = 1.0 / sum_w;
                    let filtered = sum_col * inv;
                    next[i] = [filtered.x, filtered.y, filtered.z, cur[i][3]];
                    next_var[i] = sum_w2_var * inv * inv;
                } else {
                    next[i] = cur[i];
                    next_var[i] = cur_var[i];
                }
            }
        }
        std::mem::swap(&mut cur, &mut next);
        std::mem::swap(&mut cur_var, &mut next_var);
    }

    cur
}
