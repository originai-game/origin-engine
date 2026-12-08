//! Physical sky & HDR equirectangular environment models for deterministic
//! light baking.
//!
//! Uses `og_core::math` transcendentals exclusively so `CanonicalCpu` bakes
//! remain bit-identical across CPU architectures and operating systems.

use glam::{Vec2, Vec3};
use og_core::math::{acos, atan2, cos, exp, pow, sin, sin_cos};
use std::f32::consts::{PI, TAU};
use std::sync::Arc;

/// Rec. 709 linear RGB luminance.
#[inline]
pub(crate) fn luminance(c: Vec3) -> f32 {
    c.dot(Vec3::new(0.2126, 0.7152, 0.0722)).max(0.0)
}

/// HDR equirectangular environment map with a deterministic 2D
/// piecewise-constant importance sampling CDF.
#[derive(Clone, Debug, PartialEq)]
pub struct EquirectEnv {
    width: u32,
    height: u32,
    pixels: Vec<Vec3>,
    /// Marginal CDF over rows (`height` entries, normalized to `[0, 1]`).
    marginal_cdf: Vec<f32>,
    /// Row weights normalized by `total_weight`.
    marginal_pdf: Vec<f32>,
    /// Conditional CDF per row (`height * width` entries, normalized per row).
    conditional_cdf: Vec<f32>,
    /// Per-texel joint weight `luminance * sin(theta)` normalized by `total_weight`.
    joint_weight: Vec<f32>,
    total_weight: f32,
}

impl EquirectEnv {
    /// Builds an importance-sampled equirectangular environment from row-major
    /// top-to-bottom linear HDR RGB pixels (`width * height` elements).
    pub fn new(width: u32, height: u32, pixels: Vec<Vec3>) -> Self {
        let w = width.max(1) as usize;
        let h = height.max(1) as usize;
        let expected = w * h;
        let pixels = if pixels.len() == expected {
            pixels
        } else {
            let mut p = pixels;
            p.resize(expected, Vec3::ZERO);
            p
        };

        let mut raw_weights = vec![0.0f32; expected];
        let mut row_sums = vec![0.0f32; h];
        let mut total_weight = 0.0f32;

        for (y, slot) in row_sums.iter_mut().enumerate() {
            let theta = ((y as f32 + 0.5) / h as f32) * PI;
            let sin_theta = sin(theta).max(1e-4);
            let mut row_sum = 0.0f32;
            for x in 0..w {
                let idx = y * w + x;
                let lum = luminance(pixels[idx]).max(1e-6);
                let weight = lum * sin_theta;
                raw_weights[idx] = weight;
                row_sum += weight;
            }
            *slot = row_sum;
            total_weight += row_sum;
        }

        let inv_total = if total_weight > 0.0 {
            1.0 / total_weight
        } else {
            0.0
        };
        let mut marginal_cdf = vec![0.0f32; h];
        let mut marginal_pdf = vec![0.0f32; h];
        let mut running = 0.0f32;
        for y in 0..h {
            let p = row_sums[y] * inv_total;
            marginal_pdf[y] = p;
            running += p;
            marginal_cdf[y] = running;
        }
        if let Some(last) = marginal_cdf.last_mut() {
            *last = 1.0;
        }

        let mut conditional_cdf = vec![0.0f32; expected];
        let mut joint_weight = vec![0.0f32; expected];
        for y in 0..h {
            let inv_row = if row_sums[y] > 0.0 {
                1.0 / row_sums[y]
            } else {
                1.0 / w as f32
            };
            let mut row_acc = 0.0f32;
            for x in 0..w {
                let idx = y * w + x;
                joint_weight[idx] = raw_weights[idx] * inv_total;
                let step = if row_sums[y] > 0.0 {
                    raw_weights[idx] * inv_row
                } else {
                    inv_row
                };
                row_acc += step;
                conditional_cdf[idx] = row_acc;
            }
            conditional_cdf[y * w + w - 1] = 1.0;
        }

        Self {
            width: w as u32,
            height: h as u32,
            pixels,
            marginal_cdf,
            marginal_pdf,
            conditional_cdf,
            joint_weight,
            total_weight,
        }
    }

    pub fn width(&self) -> u32 {
        self.width
    }

    pub fn height(&self) -> u32 {
        self.height
    }

    #[cfg(feature = "gpu-preview")]
    #[inline]
    pub(crate) fn pixels(&self) -> &[Vec3] {
        &self.pixels
    }

    /// Evaluates bilinear-filtered linear radiance for unit direction `dir`.
    pub fn eval(&self, dir: Vec3) -> Vec3 {
        let d = dir.normalize_or(Vec3::Y);
        let (u, v) = dir_to_uv(d);
        let w = self.width as usize;
        let h = self.height as usize;

        let x = u * w as f32 - 0.5;
        let y = v * h as f32 - 0.5;
        let x0 = x.floor() as i64;
        let y0 = y.floor() as i64;
        let fx = x - x0 as f32;
        let fy = y - y0 as f32;

        let sample = |ix: i64, iy: i64| -> Vec3 {
            let xx = ix.rem_euclid(w as i64) as usize;
            let yy = iy.clamp(0, h as i64 - 1) as usize;
            self.pixels[yy * w + xx]
        };

        let c00 = sample(x0, y0);
        let c10 = sample(x0 + 1, y0);
        let c01 = sample(x0, y0 + 1);
        let c11 = sample(x0 + 1, y0 + 1);
        let top = c00 + (c10 - c00) * fx;
        let bot = c01 + (c11 - c01) * fx;
        (top + (bot - top) * fy).max(Vec3::ZERO)
    }

    /// Solid-angle PDF for sampling direction `dir`.
    pub fn pdf(&self, dir: Vec3) -> f32 {
        if self.total_weight <= 0.0 {
            return 1.0 / (4.0 * PI);
        }
        let d = dir.normalize_or(Vec3::Y);
        let (u, v) = dir_to_uv(d);
        let w = self.width as usize;
        let h = self.height as usize;
        let x = ((u * w as f32) as usize).min(w - 1);
        let y = ((v * h as f32) as usize).min(h - 1);
        let sin_theta = sin(v * PI).max(1e-4);
        let pmf = self.joint_weight[y * w + x];
        let pdf_uv = pmf * (w * h) as f32;
        pdf_uv / (2.0 * PI * PI * sin_theta)
    }

    /// Importance-samples a direction from the 2D piecewise-constant CDF.
    /// Returns `(dir, radiance, pdf)`.
    pub fn sample(&self, u: Vec2) -> (Vec3, Vec3, f32) {
        let w = self.width as usize;
        let h = self.height as usize;
        let u0 = u.x.clamp(0.0, 0.999_999);
        let u1 = u.y.clamp(0.0, 0.999_999);

        let y = self
            .marginal_cdf
            .partition_point(|&c| c <= u0)
            .min(h.saturating_sub(1));
        let row_start = y * w;
        let row_cdf = &self.conditional_cdf[row_start..row_start + w];
        let x = row_cdf
            .partition_point(|&c| c <= u1)
            .min(w.saturating_sub(1));

        let prev_m = if y == 0 {
            0.0
        } else {
            self.marginal_cdf[y - 1]
        };
        let dv = ((u0 - prev_m) / (self.marginal_cdf[y] - prev_m).max(1e-8)).clamp(0.0, 1.0);
        let prev_c = if x == 0 { 0.0 } else { row_cdf[x - 1] };
        let du = ((u1 - prev_c) / (row_cdf[x] - prev_c).max(1e-8)).clamp(0.0, 1.0);

        let uv_u = (x as f32 + du) / w as f32;
        let uv_v = (y as f32 + dv) / h as f32;
        let dir = uv_to_dir(uv_u, uv_v);
        let radiance = self.pixels[row_start + x].max(Vec3::ZERO);
        let sin_theta = sin(uv_v * PI).max(1e-4);
        let pmf = self.joint_weight[row_start + x];
        let pdf = (pmf * (w * h) as f32) / (2.0 * PI * PI * sin_theta);
        (dir, radiance, pdf.max(1e-6))
    }
}

/// Sky / environment radiance model for `og-bake` v2.
#[derive(Clone, Debug, PartialEq)]
pub enum SkyModel {
    /// Constant omnidirectional linear radiance (replaces legacy `sky: Vec3`).
    Constant(Vec3),
    /// Deterministic single-scattering physical Nishita atmosphere model
    /// (matching `og-render`'s procedural sky scale, using `og_core::math`).
    Nishita {
        sun_dir: Vec3,
        sun_radiance: Vec3,
        turbidity: f32,
        rayleigh_scale: f32,
        mie_scale: f32,
        ground_albedo: Vec3,
    },
    /// HDR equirectangular environment map with 2D importance sampling CDF.
    Equirect(Arc<EquirectEnv>),
}

impl Default for SkyModel {
    fn default() -> Self {
        Self::Constant(Vec3::ZERO)
    }
}

impl SkyModel {
    /// Evaluates linear sky radiance arriving from unit direction `dir`.
    pub fn eval(&self, dir: Vec3) -> Vec3 {
        let d = dir.normalize_or(Vec3::Y);
        match self {
            Self::Constant(c) => c.max(Vec3::ZERO),
            Self::Nishita {
                sun_dir,
                sun_radiance,
                turbidity,
                rayleigh_scale,
                mie_scale,
                ground_albedo,
            } => eval_nishita(
                d,
                sun_dir.normalize_or(Vec3::Y),
                sun_radiance.max(Vec3::ZERO),
                turbidity.clamp(1.0, 10.0),
                rayleigh_scale.max(0.0),
                mie_scale.max(0.0),
                ground_albedo.clamp(Vec3::ZERO, Vec3::ONE),
            ),
            Self::Equirect(env) => env.eval(d),
        }
    }

    /// Importance-samples a sky direction and returns `(dir, radiance, pdf)`.
    pub fn sample(&self, u: Vec2) -> (Vec3, Vec3, f32) {
        match self {
            Self::Constant(c) => {
                let dir = uniform_sphere(u);
                (dir, c.max(Vec3::ZERO), 1.0 / (4.0 * PI))
            }
            Self::Nishita { .. } => {
                // Sample upper hemisphere uniformly (where sky energy lives).
                let z = u.x.clamp(0.0, 1.0);
                let r = (1.0 - z * z).max(0.0).sqrt();
                let phi = TAU * u.y;
                let (s, c) = sin_cos(phi);
                let dir = Vec3::new(r * c, z, r * s).normalize_or(Vec3::Y);
                let rad = self.eval(dir);
                (dir, rad, 1.0 / (2.0 * PI))
            }
            Self::Equirect(env) => env.sample(u),
        }
    }

    /// Solid-angle sampling PDF for `dir` matching [`Self::sample`].
    pub fn pdf(&self, dir: Vec3) -> f32 {
        match self {
            Self::Constant(_) => 1.0 / (4.0 * PI),
            Self::Nishita { .. } => {
                if dir.y >= 0.0 {
                    1.0 / (2.0 * PI)
                } else {
                    0.0
                }
            }
            Self::Equirect(env) => env.pdf(dir),
        }
    }
}

fn dir_to_uv(dir: Vec3) -> (f32, f32) {
    let phi = atan2(dir.z, dir.x);
    let u = (phi / TAU).rem_euclid(1.0);
    let theta = acos(dir.y.clamp(-1.0, 1.0));
    let v = (theta / PI).clamp(0.0, 1.0);
    (u, v)
}

fn uv_to_dir(u: f32, v: f32) -> Vec3 {
    let phi = u * TAU;
    let theta = v * PI;
    let (sin_t, cos_t) = sin_cos(theta);
    let (sin_p, cos_p) = sin_cos(phi);
    Vec3::new(sin_t * cos_p, cos_t, sin_t * sin_p).normalize_or(Vec3::Y)
}

fn uniform_sphere(u: Vec2) -> Vec3 {
    let z = 1.0 - 2.0 * u.x.clamp(0.0, 1.0);
    let r = (1.0 - z * z).max(0.0).sqrt();
    let phi = TAU * u.y;
    let (s, c) = sin_cos(phi);
    Vec3::new(r * c, z, r * s).normalize_or(Vec3::Y)
}

/// Deterministic single-scattering Rayleigh + Henyey-Greenstein Mie sky.
fn eval_nishita(
    dir: Vec3,
    sun_dir: Vec3,
    sun_radiance: Vec3,
    turbidity: f32,
    rayleigh_scale: f32,
    mie_scale: f32,
    ground_albedo: Vec3,
) -> Vec3 {
    // Ground hemisphere: diffuse bounce of zenith sky + direct sun irradiance.
    if dir.y < 0.0 {
        let sun_elev = sun_dir.y.max(0.0);
        let zenith = eval_nishita_upper(
            Vec3::Y,
            sun_dir,
            sun_radiance,
            turbidity,
            rayleigh_scale,
            mie_scale,
        );
        let ground_e = sun_radiance * (sun_elev * 0.15) + zenith * 0.5;
        return (ground_albedo * ground_e / PI).max(Vec3::ZERO);
    }
    eval_nishita_upper(
        dir,
        sun_dir,
        sun_radiance,
        turbidity,
        rayleigh_scale,
        mie_scale,
    )
}

fn eval_nishita_upper(
    dir: Vec3,
    sun_dir: Vec3,
    sun_radiance: Vec3,
    turbidity: f32,
    rayleigh_scale: f32,
    mie_scale: f32,
) -> Vec3 {
    // Sea-level Rayleigh & Mie optical coefficients (m^-1 * scale height).
    let beta_r = Vec3::new(0.0464, 0.1080, 0.2648) * rayleigh_scale;
    let beta_m = Vec3::splat(0.021 * (0.5 + 0.5 * turbidity)) * mie_scale;

    // Kasten-Young optical air mass along view and sun rays.
    let air_mass = |cos_z: f32| -> f32 {
        let c = cos_z.clamp(0.02, 1.0);
        let deg = acos(c) * (180.0 / PI);
        let denom = c + 0.15 * pow((93.885 - deg).max(0.1), -1.253);
        (1.0 / denom).min(38.0)
    };
    let m_view = air_mass(dir.y);
    let m_sun = air_mass(sun_dir.y.max(0.02));

    let tau_view = beta_r * m_view + beta_m * (m_view * 0.6);
    let tau_sun = beta_r * m_sun + beta_m * (m_sun * 0.6);

    let exp_v = |v: Vec3| Vec3::new(exp(-v.x), exp(-v.y), exp(-v.z));
    let trans_view = exp_v(tau_view);
    let trans_sun = exp_v(tau_sun);

    let cos_theta = dir.dot(sun_dir).clamp(-1.0, 1.0);
    // Rayleigh phase function.
    let phase_r = (3.0 / (16.0 * PI)) * (1.0 + cos_theta * cos_theta);
    // Cornette-Shanks / Henyey-Greenstein Mie phase (g = 0.76).
    let g = 0.76f32;
    let g2 = g * g;
    let denom = (1.0 + g2 - 2.0 * g * cos_theta).max(1e-4);
    let phase_m = (1.0 / (4.0 * PI)) * ((1.0 - g2) / (denom * denom.sqrt()));

    let total_beta = (beta_r + beta_m).max(Vec3::splat(1e-5));
    let in_scatter = (beta_r * phase_r + beta_m * phase_m) / total_beta;
    let sun_fade = (sun_dir.y + 0.12).clamp(0.0, 1.0);
    let scatter = sun_radiance * trans_sun * (Vec3::ONE - trans_view) * in_scatter * sun_fade;

    // Subtle night/twilight zenith floor so sunset/night skies stay finite & smooth.
    let horizon = pow(1.0 - dir.y.clamp(0.0, 1.0), 3.0);
    let twilight = Vec3::new(0.008, 0.012, 0.024) * (1.0 - 0.5 * horizon);
    let sun_above = cos(acos(sun_dir.y.clamp(-1.0, 1.0))).max(0.0);
    (scatter + twilight * (1.0 - 0.8 * sun_above)).max(Vec3::ZERO)
}
