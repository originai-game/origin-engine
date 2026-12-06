//! Deterministic 3D stable-fluids VFX flipbook generator (migrated from
//! `scripts/vfx-flipbooks.ts` into `og-generation`).
//!
//! Implements Stam (1999) semi-Lagrangian advection + Jacobi pressure projection,
//! Fedkiw/Stam/Jensen (2001) vorticity confinement + thermal buoyancy, separable
//! Gaussian shadow blur, shadowed single scattering, and blackbody emission ramp.
//! Uses `og_core::math::double` and `og_core::rng::Rng` for bit-exact cross-host
//! determinism.

use og_core::math::double::exp;
use og_core::rng::Rng;

/// Flipbook physical simulation preset.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FlipbookPreset {
    Smoke,
    Fire,
    Explosion,
    Steam,
}

/// Parameters for generating a deterministic VFX flipbook sprite sheet.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FluidFlipbookDesc {
    pub preset: FlipbookPreset,
    /// 3D fluid voxel grid resolution along each axis (e.g. 16..=64).
    pub grid_n: usize,
    /// Number of animation frames to pack (must be a square or packed into `cols * rows`).
    pub frames: usize,
    /// Output pixel width/height per frame cell in the sprite sheet.
    pub cell_px: usize,
    /// Deterministic RNG seed.
    pub seed: u32,
}

impl Default for FluidFlipbookDesc {
    fn default() -> Self {
        Self {
            preset: FlipbookPreset::Smoke,
            grid_n: 32,
            frames: 16,
            cell_px: 64,
            seed: 42,
        }
    }
}

/// Generated straight-alpha RGBA8 flipbook sheet.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FluidFlipbookSheet {
    pub width: u32,
    pub height: u32,
    pub cols: u32,
    pub rows: u32,
    pub rgba: Vec<u8>,
}

const BLACKBODY_STOPS: [[f64; 3]; 5] = [
    [0.0, 0.0, 0.0],
    [0.55, 0.05, 0.01],
    [1.6, 0.42, 0.06],
    [3.2, 1.6, 0.35],
    [5.0, 4.2, 2.6],
];

fn clamp01(v: f64) -> f64 {
    v.clamp(0.0, 1.0)
}

fn gaussian3d(input: &[f64], n: usize, sigma: f64) -> Vec<f64> {
    let nn = n * n;
    let size = nn * n;
    let radius = (4.0 * sigma + 0.5).floor() as isize;
    let len = (radius * 2 + 1) as usize;
    let mut weights = vec![0.0f64; len];
    let mut total = 0.0;
    for (i, w) in weights.iter_mut().enumerate() {
        let d = (i as isize - radius) as f64 / sigma;
        let val = exp(-0.5 * d * d);
        *w = val;
        total += val;
    }
    if total > 0.0 {
        for w in &mut weights {
            *w /= total;
        }
    }

    let mut src = input.to_vec();
    for stride in [nn, n, 1] {
        let mut out = vec![0.0f64; size];
        for (i, slot) in out.iter_mut().enumerate() {
            let c = ((i / stride) % n) as isize;
            let mut sum = 0.0;
            for k in -radius..=radius {
                let mut p = c + k;
                if p < 0 {
                    p = -p - 1;
                } else if p >= n as isize {
                    p = 2 * n as isize - p - 1;
                }
                let p = p.clamp(0, n as isize - 1);
                let idx = (i as isize + (p - c) * stride as isize) as usize;
                sum += src[idx] * weights[(k + radius) as usize];
            }
            *slot = sum;
        }
        src = out;
    }
    src
}

fn advect(src: &[f64], u: &[f64], v: &[f64], w: &[f64], n: usize, dt: f64) -> Vec<f64> {
    let nn = n * n;
    let mut out = vec![0.0f64; nn * n];
    let limit = (n - 1) as f64;
    let mut i = 0usize;
    for z in 0..n {
        for y in 0..n {
            for x in 0..n {
                let xx = x as f64 - dt * u[i];
                let yy = y as f64 - dt * v[i];
                let zz = z as f64 - dt * w[i];
                if xx >= 0.0 && xx <= limit && yy >= 0.0 && yy <= limit && zz >= 0.0 && zz <= limit
                {
                    let x0 = xx.floor() as usize;
                    let y0 = yy.floor() as usize;
                    let z0 = zz.floor() as usize;
                    let fx = xx - x0 as f64;
                    let fy = yy - y0 as f64;
                    let fz = zz - z0 as f64;
                    let mut val = 0.0;
                    for k in 0..2 {
                        let wz = if k == 1 { fz } else { 1.0 - fz };
                        let zi = (z0 + k).min(n - 1) * nn;
                        for j in 0..2 {
                            let wy = if j == 1 { fy } else { 1.0 - fy };
                            let yi = (y0 + j).min(n - 1) * n;
                            for h in 0..2 {
                                let wx = if h == 1 { fx } else { 1.0 - fx };
                                let xi = (x0 + h).min(n - 1);
                                val += src[zi + yi + xi] * wz * wy * wx;
                            }
                        }
                    }
                    out[i] = val;
                }
                i += 1;
            }
        }
    }
    out
}

fn project(u: &mut [f64], v: &mut [f64], w: &mut [f64], n: usize, iters: usize) {
    let nn = n * n;
    let size = nn * n;
    let mut div = vec![0.0f64; size];
    let mut p = vec![0.0f64; size];
    let mut next = vec![0.0f64; size];

    for z in 1..n - 1 {
        for y in 1..n - 1 {
            for x in 1..n - 1 {
                let i = z * nn + y * n + x;
                div[i] = -0.5 * (u[i + 1] - u[i - 1] + v[i + n] - v[i - n] + w[i + nn] - w[i - nn]);
            }
        }
    }
    for _ in 0..iters {
        for z in 1..n - 1 {
            for y in 1..n - 1 {
                for x in 1..n - 1 {
                    let i = z * nn + y * n + x;
                    next[i] = (div[i]
                        + p[i + 1]
                        + p[i - 1]
                        + p[i + n]
                        + p[i - n]
                        + p[i + nn]
                        + p[i - nn])
                        / 6.0;
                }
            }
        }
        core::mem::swap(&mut p, &mut next);
    }
    for z in 1..n - 1 {
        for y in 1..n - 1 {
            for x in 1..n - 1 {
                let i = z * nn + y * n + x;
                u[i] -= 0.5 * (p[i + 1] - p[i - 1]);
                v[i] -= 0.5 * (p[i + n] - p[i - n]);
                w[i] -= 0.5 * (p[i + nn] - p[i - nn]);
            }
        }
    }
}

fn gradient_axis(f: &[f64], n: usize, stride: usize) -> Vec<f64> {
    f.iter()
        .enumerate()
        .map(|(i, _)| {
            let c = (i / stride) % n;
            if c == 0 {
                f[i + stride] - f[i]
            } else if c == n - 1 {
                f[i] - f[i - stride]
            } else {
                0.5 * (f[i + stride] - f[i - stride])
            }
        })
        .collect()
}

fn apply_vorticity(u: &mut [f64], v: &mut [f64], w: &mut [f64], n: usize, eps: f64, dt: f64) {
    let nn = n * n;
    let size = nn * n;
    let dw_dy = gradient_axis(w, n, n);
    let dv_dz = gradient_axis(v, n, nn);
    let du_dz = gradient_axis(u, n, nn);
    let dw_dx = gradient_axis(w, n, 1);
    let dv_dx = gradient_axis(v, n, 1);
    let du_dy = gradient_axis(u, n, n);

    let mut wx = vec![0.0f64; size];
    let mut wy = vec![0.0f64; size];
    let mut wz = vec![0.0f64; size];
    let mut mag = vec![0.0f64; size];
    for i in 0..size {
        wx[i] = dw_dy[i] - dv_dz[i];
        wy[i] = du_dz[i] - dw_dx[i];
        wz[i] = dv_dx[i] - du_dy[i];
        mag[i] = (wx[i] * wx[i] + wy[i] * wy[i] + wz[i] * wz[i]).sqrt() + 1e-6;
    }
    let nx = gradient_axis(&mag, n, 1);
    let ny = gradient_axis(&mag, n, n);
    let nz = gradient_axis(&mag, n, nn);
    for i in 0..size {
        let nl = (nx[i] * nx[i] + ny[i] * ny[i] + nz[i] * nz[i]).sqrt() + 1e-6;
        let x = nx[i] / nl;
        let y = ny[i] / nl;
        let z = nz[i] / nl;
        u[i] += dt * eps * (y * wz[i] - z * wy[i]);
        v[i] += dt * eps * (z * wx[i] - x * wz[i]);
        w[i] += dt * eps * (x * wy[i] - y * wx[i]);
    }
}

fn render_slice(
    density: &[f64],
    temp: &[f64],
    n: usize,
    smoke_rgb: [f64; 3],
    absorb: f64,
    emit: f64,
) -> Vec<[u8; 4]> {
    let nn = n * n;
    let size = nn * n;
    let sigma: Vec<f64> = density
        .iter()
        .map(|&x| (absorb * x / n as f64) * 8.0)
        .collect();
    let mut shadow = vec![0.0f64; size];
    for (stride, weight) in [(n, 1.0), (1, 0.8), (nn, 0.05)] {
        let mut cumsum = vec![0.0f64; size];
        for i in (0..size).rev() {
            let c = (i / stride) % n;
            cumsum[i] = sigma[i] + if c + 1 < n { cumsum[i + stride] } else { 0.0 };
            shadow[i] += cumsum[i] * weight;
        }
    }
    let blurred = gaussian3d(&shadow, n, 1.2);
    let mut pixels = vec![[0u8; 4]; nn];
    for y in 0..n {
        for x in 0..n {
            let mut trans = 1.0f64;
            let mut col = [0.0f64; 3];
            for z in 0..n {
                let i = z * nn + y * n + x;
                let step_t = exp(-sigma[i]);
                let a = 1.0 - step_t;
                let lit = exp(-blurred[i]) + 0.16 + 0.12 * (y as f64 / n as f64);
                let t = clamp01(temp[i]) * 4.0;
                let k = (t.floor() as usize).min(3);
                let frac = t - k as f64;
                for c in 0..3 {
                    let bb = BLACKBODY_STOPS[k][c]
                        + (BLACKBODY_STOPS[k + 1][c] - BLACKBODY_STOPS[k][c]) * frac;
                    let src = smoke_rgb[c] * lit + bb * emit;
                    col[c] += trans * a * src;
                }
                trans *= step_t;
            }
            let alpha = clamp01(1.0 - trans);
            let out_row = (n - 1 - y) * n + x;
            let inv_a = if alpha > 1e-4 { 1.0 / alpha } else { 0.0 };
            pixels[out_row] = [
                (clamp01(col[0] * inv_a) * 255.0).round() as u8,
                (clamp01(col[1] * inv_a) * 255.0).round() as u8,
                (clamp01(col[2] * inv_a) * 255.0).round() as u8,
                (alpha * 255.0).round() as u8,
            ];
        }
    }
    pixels
}

/// Runs the deterministic 3D fluid solver and renders a packed RGBA8 flipbook sheet.
pub fn generate_fluid_flipbook(desc: &FluidFlipbookDesc) -> Result<FluidFlipbookSheet, String> {
    if desc.grid_n < 8 || desc.grid_n > 64 {
        return Err(format!("grid_n must be in 8..=64, got {}", desc.grid_n));
    }
    if desc.frames == 0 || desc.frames > 64 {
        return Err(format!("frames must be in 1..=64, got {}", desc.frames));
    }
    if desc.cell_px == 0 || desc.cell_px > 256 {
        return Err(format!("cell_px must be in 1..=256, got {}", desc.cell_px));
    }

    let n = desc.grid_n;
    let nn = n * n;
    let size = nn * n;
    let mut rng = Rng::new(desc.seed);

    let (smoke_rgb, absorb, emit, buoyancy, vort_eps, cool_rate, damp) = match desc.preset {
        FlipbookPreset::Smoke => ([0.62, 0.62, 0.64], 5.5, 0.0, 0.45, 1.8, 0.92, 0.985),
        FlipbookPreset::Fire => ([0.25, 0.22, 0.20], 4.8, 1.35, 0.85, 2.4, 0.84, 0.96),
        FlipbookPreset::Explosion => ([0.34, 0.31, 0.28], 6.4, 1.65, 0.65, 2.8, 0.88, 0.975),
        FlipbookPreset::Steam => ([0.88, 0.91, 0.94], 3.8, 0.0, 0.55, 1.4, 0.90, 0.97),
    };

    let mut u = vec![0.0f64; size];
    let mut v = vec![0.0f64; size];
    let mut w = vec![0.0f64; size];
    let mut d = vec![0.0f64; size];
    let mut temp = vec![0.0f64; size];

    let cols = ((desc.frames as f64).sqrt().ceil() as usize).max(1);
    let rows = desc.frames.div_ceil(cols);
    let width = cols * desc.cell_px;
    let height = rows * desc.cell_px;
    let mut rgba = vec![0u8; width * height * 4];
    let dt = 0.55;
    let cx = n as f64 * 0.5;
    let cy = match desc.preset {
        FlipbookPreset::Explosion => n as f64 * 0.42,
        _ => n as f64 * 0.22,
    };
    let cz = n as f64 * 0.5;
    let r_src = (n as f64 * 0.16).max(2.0);

    for frame in 0..desc.frames {
        let inject = match desc.preset {
            FlipbookPreset::Explosion => frame < (desc.frames / 4).max(1),
            _ => frame < (desc.frames * 3 / 4).max(1),
        };
        if inject {
            for z in 1..n - 1 {
                for y in 1..n - 1 {
                    for x in 1..n - 1 {
                        let dx = x as f64 - cx;
                        let dy = y as f64 - cy;
                        let dz = z as f64 - cz;
                        let dist = (dx * dx + dy * dy + dz * dz).sqrt();
                        if dist < r_src {
                            let falloff = 1.0 - dist / r_src;
                            let jitter = 0.75 + 0.5 * rng.next_f64();
                            let i = z * nn + y * n + x;
                            d[i] = (d[i] + 0.85 * falloff * jitter).min(2.0);
                            temp[i] = (temp[i] + 1.15 * falloff * jitter).min(1.5);
                            if desc.preset == FlipbookPreset::Explosion && dist > 1e-4 {
                                let push = 1.4 * falloff;
                                u[i] += dx / dist * push;
                                v[i] += dy / dist * push;
                                w[i] += dz / dist * push;
                            }
                        }
                    }
                }
            }
        }

        for i in 0..size {
            v[i] += dt * buoyancy * temp[i];
        }
        apply_vorticity(&mut u, &mut v, &mut w, n, vort_eps, dt);
        project(&mut u, &mut v, &mut w, n, 12);
        let nu = advect(&u, &u, &v, &w, n, dt);
        let nv = advect(&v, &u, &v, &w, n, dt);
        let nw = advect(&w, &u, &v, &w, n, dt);
        u = nu;
        v = nv;
        w = nw;
        project(&mut u, &mut v, &mut w, n, 12);
        d = advect(&d, &u, &v, &w, n, dt);
        temp = advect(&temp, &u, &v, &w, n, dt);
        for i in 0..size {
            d[i] *= damp;
            temp[i] *= cool_rate;
        }

        let cell_img = render_slice(&d, &temp, n, smoke_rgb, absorb, emit);
        let col = frame % cols;
        let row = frame / cols;
        let x0 = col * desc.cell_px;
        let y0 = row * desc.cell_px;
        // Bilinear resample from N x N to cell_px x cell_px.
        for py in 0..desc.cell_px {
            let sy = (py as f64 + 0.5) * (n as f64 / desc.cell_px as f64) - 0.5;
            let iy0 = (sy.floor() as isize).clamp(0, n as isize - 1) as usize;
            let iy1 = (iy0 + 1).min(n - 1);
            let fy = (sy - iy0 as f64).clamp(0.0, 1.0);
            for px in 0..desc.cell_px {
                let sx = (px as f64 + 0.5) * (n as f64 / desc.cell_px as f64) - 0.5;
                let ix0 = (sx.floor() as isize).clamp(0, n as isize - 1) as usize;
                let ix1 = (ix0 + 1).min(n - 1);
                let fx = (sx - ix0 as f64).clamp(0.0, 1.0);
                let c00 = cell_img[iy0 * n + ix0];
                let c10 = cell_img[iy0 * n + ix1];
                let c01 = cell_img[iy1 * n + ix0];
                let c11 = cell_img[iy1 * n + ix1];
                let dst = ((y0 + py) * width + (x0 + px)) * 4;
                for ch in 0..4 {
                    let top = c00[ch] as f64 + (c10[ch] as f64 - c00[ch] as f64) * fx;
                    let bot = c01[ch] as f64 + (c11[ch] as f64 - c01[ch] as f64) * fx;
                    rgba[dst + ch] = (top + (bot - top) * fy).round().clamp(0.0, 255.0) as u8;
                }
            }
        }
    }

    Ok(FluidFlipbookSheet {
        width: width as u32,
        height: height as u32,
        cols: cols as u32,
        rows: rows as u32,
        rgba,
    })
}
