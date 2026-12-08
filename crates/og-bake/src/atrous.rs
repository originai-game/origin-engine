//! 4-pass SVGF variance-guided edge-stopping à-trous wavelet denoiser guided by
//! UV chart ID, world normal, plane distance, and online Welford luminance variance.
//!
//! Features:
//! - Real 3×3 chart-isolated Gaussian variance pre-filter before each à-trous octave.
//! - Multi-scale variance propagation (`var_next = sum(w^2 * var) / (sum w)^2`).
//! - Dedicated `denoise_direction` for signed world-space directional lightmaps
//!   (`[-1, 1]`) using vector similarity instead of luminance (which would clamp
//!   negative direction components).
//! - Deterministic row-chunked parallel execution (bit-identical across thread counts).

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
/// 3×3 Gaussian weights for SVGF variance pre-filtering (`[1, 2, 1] / 4` separable).
const GAUSS3_KERNEL: [f32; 3] = [0.25, 0.5, 0.25];
/// 4 wavelet octaves.
const ATROUS_STEPS: [i32; 4] = [1, 2, 4, 8];

const SIGMA_NORMAL: f32 = 0.08;
const SIGMA_PLANE: f32 = 1.5;
const SIGMA_LUMA: f32 = 2.0;
const SIGMA_DIR: f32 = 0.5;

/// Chart-isolated 3×3 Gaussian variance estimate around `(x, y)` (SVGF §4.2).
#[inline]
#[allow(clippy::too_many_arguments)]
fn filtered_variance(
    cur: &[[f32; 4]],
    cur_var: &[f32],
    charts: &[u32],
    w: usize,
    h: usize,
    x: usize,
    y: usize,
    c0: u32,
) -> f32 {
    let mut sum = 0.0f32;
    let mut sum_w = 0.0f32;
    for ky in -1i32..=1 {
        let yy = y as i32 + ky;
        if yy < 0 || yy >= h as i32 {
            continue;
        }
        let wy = GAUSS3_KERNEL[(ky + 1) as usize];
        for kx in -1i32..=1 {
            let xx = x as i32 + kx;
            if xx < 0 || xx >= w as i32 {
                continue;
            }
            let j = yy as usize * w + xx as usize;
            if cur[j][3] <= 0.0 || charts[j] != c0 {
                continue;
            }
            let kw = wy * GAUSS3_KERNEL[(kx + 1) as usize];
            sum += cur_var[j].max(0.0) * kw;
            sum_w += kw;
        }
    }
    if sum_w > 0.0 {
        (sum / sum_w).max(0.0)
    } else {
        cur_var[y * w + x].max(0.0)
    }
}

/// Runs the 4-pass SVGF variance-guided edge-stopping à-trous wavelet filter
/// over irradiance `page` (`w × h`).
///
/// Only traced texels (`alpha > 0.0`) participate; texels from different UV
/// charts (`charts[j] != charts[i]`) always receive weight `0.0`.
/// Execution is row-parallel and strictly bit-identical across thread counts.
pub fn denoise(page: &[[f32; 4]], guide: &DenoiseGuide<'_>, w: usize, h: usize) -> Vec<[f32; 4]> {
    if w == 0 || h == 0 || page.len() != w * h {
        return page.to_vec();
    }
    let plane_scale = (SIGMA_PLANE * guide.texel_size.max(1e-4)).max(1e-4);

    let mut cur = page.to_vec();
    let mut next = page.to_vec();
    let mut cur_var = guide.variance.to_vec();
    let mut next_var = vec![0.0f32; w * h];

    let threads = std::thread::available_parallelism()
        .map_or(1, |n| n.get())
        .min(h.max(1));
    let rows_per_chunk = h.div_ceil(threads).max(1);

    for &step in &ATROUS_STEPS {
        let step_plane = plane_scale * step as f32;
        let cur_ref: &[[f32; 4]] = &cur;
        let cur_var_ref: &[f32] = &cur_var;
        let normals = guide.normals;
        let positions = guide.positions;
        let charts = guide.charts;

        std::thread::scope(|s| {
            for (chunk_idx, (next_rows, next_var_rows)) in next
                .chunks_mut(rows_per_chunk * w)
                .zip(next_var.chunks_mut(rows_per_chunk * w))
                .enumerate()
            {
                let y_start = chunk_idx * rows_per_chunk;
                let n_rows = next_rows.len() / w;
                s.spawn(move || {
                    for ry in 0..n_rows {
                        let y = y_start + ry;
                        for x in 0..w {
                            let i = y * w + x;
                            let li = ry * w + x;
                            if cur_ref[i][3] <= 0.0 {
                                next_rows[li] = cur_ref[i];
                                next_var_rows[li] = 0.0;
                                continue;
                            }

                            let c0 = charts[i];
                            let n0 = normals[i];
                            let p0 = positions[i];
                            let col0 = Vec3::new(cur_ref[i][0], cur_ref[i][1], cur_ref[i][2]);
                            let l0 = luminance(col0);
                            let var0 =
                                filtered_variance(cur_ref, cur_var_ref, charts, w, h, x, y, c0);
                            let luma_denom = SIGMA_LUMA * var0.sqrt() + 1e-3;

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
                                    if cur_ref[j][3] <= 0.0 || charts[j] != c0 {
                                        continue;
                                    }

                                    let h_w = B3_KERNEL[(kx + 2) as usize] * wy;
                                    let w_total = if j == i {
                                        h_w
                                    } else {
                                        let nj = normals[j];
                                        let n_dot = n0.dot(nj).clamp(0.0, 1.0);
                                        if n_dot < 0.25 {
                                            continue;
                                        }
                                        let w_n = exp(-(1.0 - n_dot) / SIGMA_NORMAL);

                                        let dp = positions[j] - p0;
                                        let plane_dist = dp.dot(n0).abs();
                                        let w_p = exp(-plane_dist / step_plane);

                                        let col_j =
                                            Vec3::new(cur_ref[j][0], cur_ref[j][1], cur_ref[j][2]);
                                        let l_j = luminance(col_j);
                                        let w_l = exp(-(l0 - l_j).abs() / luma_denom);

                                        h_w * w_n * w_p * w_l
                                    };

                                    if w_total > 0.0 {
                                        let col_j =
                                            Vec3::new(cur_ref[j][0], cur_ref[j][1], cur_ref[j][2]);
                                        sum_col += col_j * w_total;
                                        sum_w += w_total;
                                        sum_w2_var += w_total * w_total * cur_var_ref[j].max(0.0);
                                    }
                                }
                            }

                            if sum_w > 0.0 {
                                let inv = 1.0 / sum_w;
                                let filtered = sum_col * inv;
                                next_rows[li] = [filtered.x, filtered.y, filtered.z, cur_ref[i][3]];
                                next_var_rows[li] = sum_w2_var * inv * inv;
                            } else {
                                next_rows[li] = cur_ref[i];
                                next_var_rows[li] = cur_var_ref[i];
                            }
                        }
                    }
                });
            }
        });
        std::mem::swap(&mut cur, &mut next);
        std::mem::swap(&mut cur_var, &mut next_var);
    }

    cur
}

/// Runs a 4-pass edge-stopping à-trous wavelet filter tailored for signed
/// world-space directional lightmaps (`xyz` in `[-1, 1]`, length `<= 1.0`).
///
/// Unlike [`denoise`], this uses Euclidean vector difference rather than
/// `luminance().max(0.0)` so negative axis directions are preserved intact.
pub fn denoise_direction(
    page: &[[f32; 4]],
    guide: &DenoiseGuide<'_>,
    w: usize,
    h: usize,
) -> Vec<[f32; 4]> {
    if w == 0 || h == 0 || page.len() != w * h {
        return page.to_vec();
    }
    let plane_scale = (SIGMA_PLANE * guide.texel_size.max(1e-4)).max(1e-4);

    let mut cur = page.to_vec();
    let mut next = page.to_vec();

    let threads = std::thread::available_parallelism()
        .map_or(1, |n| n.get())
        .min(h.max(1));
    let rows_per_chunk = h.div_ceil(threads).max(1);

    for &step in &ATROUS_STEPS {
        let step_plane = plane_scale * step as f32;
        let cur_ref: &[[f32; 4]] = &cur;
        let normals = guide.normals;
        let positions = guide.positions;
        let charts = guide.charts;

        std::thread::scope(|s| {
            for (chunk_idx, next_rows) in next.chunks_mut(rows_per_chunk * w).enumerate() {
                let y_start = chunk_idx * rows_per_chunk;
                let n_rows = next_rows.len() / w;
                s.spawn(move || {
                    for ry in 0..n_rows {
                        let y = y_start + ry;
                        for x in 0..w {
                            let i = y * w + x;
                            let li = ry * w + x;
                            if cur_ref[i][3] <= 0.0 {
                                next_rows[li] = cur_ref[i];
                                continue;
                            }

                            let c0 = charts[i];
                            let n0 = normals[i];
                            let p0 = positions[i];
                            let d0 = Vec3::new(cur_ref[i][0], cur_ref[i][1], cur_ref[i][2]);

                            let mut sum_dir = Vec3::ZERO;
                            let mut sum_w = 0.0f32;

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
                                    if cur_ref[j][3] <= 0.0 || charts[j] != c0 {
                                        continue;
                                    }

                                    let h_w = B3_KERNEL[(kx + 2) as usize] * wy;
                                    let dj = Vec3::new(cur_ref[j][0], cur_ref[j][1], cur_ref[j][2]);
                                    let w_total = if j == i {
                                        h_w
                                    } else {
                                        let nj = normals[j];
                                        let n_dot = n0.dot(nj).clamp(0.0, 1.0);
                                        if n_dot < 0.25 {
                                            continue;
                                        }
                                        let w_n = exp(-(1.0 - n_dot) / SIGMA_NORMAL);

                                        let dp = positions[j] - p0;
                                        let plane_dist = dp.dot(n0).abs();
                                        let w_p = exp(-plane_dist / step_plane);

                                        let diff = (d0 - dj).length();
                                        let w_d = exp(-diff / SIGMA_DIR);

                                        h_w * w_n * w_p * w_d
                                    };

                                    if w_total > 0.0 {
                                        sum_dir += dj * w_total;
                                        sum_w += w_total;
                                    }
                                }
                            }

                            if sum_w > 0.0 {
                                let mut filtered = sum_dir / sum_w;
                                let len = filtered.length();
                                if len > 1.0 {
                                    filtered /= len;
                                }
                                next_rows[li] = [filtered.x, filtered.y, filtered.z, cur_ref[i][3]];
                            } else {
                                next_rows[li] = cur_ref[i];
                            }
                        }
                    }
                });
            }
        });
        std::mem::swap(&mut cur, &mut next);
    }

    cur
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn denoise_direction_preserves_negative_axes_and_chart_isolation() {
        let (w, h) = (8, 4);
        let mut page = vec![[0.0f32; 4]; w * h];
        let mut charts = vec![0u32; w * h];
        let normals = vec![Vec3::Y; w * h];
        let mut positions = vec![Vec3::ZERO; w * h];
        let variance = vec![0.1f32; w * h];
        for y in 0..h {
            for x in 0..w {
                let i = y * w + x;
                positions[i] = Vec3::new(x as f32 * 0.1, 0.0, y as f32 * 0.1);
                if x < 4 {
                    charts[i] = 1;
                    // Negative axis directions with slight jitter around [-0.8, 0.0, -0.6]
                    let jitter = if (x + y) % 2 == 0 { 0.05 } else { -0.05 };
                    let v = Vec3::new(-0.8 + jitter, 0.0, -0.6 - jitter).normalize();
                    page[i] = [v.x, v.y, v.z, 1.0];
                } else {
                    charts[i] = 2;
                    page[i] = [0.6, 0.8, 0.0, 1.0];
                }
            }
        }
        let guide = DenoiseGuide {
            normals: &normals,
            positions: &positions,
            charts: &charts,
            variance: &variance,
            texel_size: 0.1,
        };
        let out = denoise_direction(&page, &guide, w, h);
        for y in 0..h {
            for x in 0..4 {
                let d = out[y * w + x];
                assert!(
                    d[0] < -0.7 && d[2] < -0.5,
                    "negative axis direction must be preserved, got {d:?}"
                );
                let len = Vec3::new(d[0], d[1], d[2]).length();
                assert!(len <= 1.0 + 1e-5, "direction length must stay <= 1.0");
            }
            for x in 4..w {
                let d = out[y * w + x];
                assert!(
                    (d[0] - 0.6).abs() < 1e-4 && (d[1] - 0.8).abs() < 1e-4 && d[2].abs() < 1e-4,
                    "chart 2 must remain isolated from chart 1, got {d:?}"
                );
            }
        }
    }
}
