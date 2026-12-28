//! The split-sum BRDF table (Karis, "Real Shading in Unreal Engine 4",
//! 2013): per n·v and perceptual roughness, the GGX lobe's directional
//! albedo split into the scale and bias of its Fresnel reflectance at
//! normal incidence (with the direct light's height-correlated visibility,
//! ggx.wgsl `v_ggx`), and the sheen's directional albedo (sheen.wgsl, Estevez
//! and Kulla 2017). Integrated once a process on the CPU, it is held in the
//! irradiance field's buffer's header ([`AT`], brdf_table.wgsl
//! `brdf_table`), which every lit pipeline binds, so it takes no texture
//! slot from them; the lit passes read it bilinearly between its nodes.

use std::f32::consts::PI;
use std::sync::OnceLock;

/// Its nodes along n·v and along roughness (`BRDF_SIDE`), from 0 to 1.
const SIDE: usize = 32;
/// Its rows: a node each, x the scale, y the bias, z the sheen's albedo.
pub(crate) const ROWS: usize = SIDE * SIDE;
/// Where it sits in the buffer's header (`BRDF_AT`): after the reflection
/// probes' table.
pub(crate) const AT: usize =
    crate::reflection_atlas::REFLECT_AT + crate::reflection_atlas::REFLECT_ROWS;
const _: () = assert!(AT == 100, "BRDF_AT in brdf_table.wgsl");
/// The samples a node integrates the GGX lobe and the sheen with.
const GGX_SAMPLES: u32 = 256;
const SHEEN_SAMPLES: u32 = 512;

/// The table's rows, integrated on first asking.
pub(crate) fn rows() -> &'static [[f32; 4]] {
    static ROWS_CELL: OnceLock<Vec<[f32; 4]>> = OnceLock::new();
    ROWS_CELL.get_or_init(|| {
        let mut out = Vec::with_capacity(ROWS);
        for j in 0..SIDE {
            let roughness = (j as f32 / (SIDE - 1) as f32).clamp(0.02, 1.0);
            for i in 0..SIDE {
                let n_dot_v = (i as f32 / (SIDE - 1) as f32).max(1e-3);
                let (scale, bias) = ggx_albedo(n_dot_v, roughness);
                out.push([
                    scale.clamp(0.0, 1.0),
                    bias.clamp(0.0, 1.0),
                    sheen_albedo(n_dot_v, roughness).clamp(0.0, 1.0),
                    0.0,
                ]);
            }
        }
        out
    })
}

/// Hammersley point `i` of `n`.
fn hammersley(i: u32, n: u32) -> (f32, f32) {
    (
        i as f32 / n as f32,
        i.reverse_bits() as f32 * 2.328_306_4e-10,
    )
}

/// The GGX lobe of `roughness` seen at `n_dot_v` (z up): the scale and the
/// bias of F0 in its directional albedo, by importance sampling its
/// distribution.
fn ggx_albedo(n_dot_v: f32, roughness: f32) -> (f32, f32) {
    let v = [(1.0 - n_dot_v * n_dot_v).sqrt(), 0.0, n_dot_v];
    let a = roughness * roughness;
    let (mut scale, mut bias) = (0.0, 0.0);
    for i in 0..GGX_SAMPLES {
        let (x, y) = hammersley(i, GGX_SAMPLES);
        let phi = 2.0 * PI * x;
        let cos_t = ((1.0 - y) / (1.0 + (a * a - 1.0) * y)).sqrt();
        let sin_t = (1.0 - cos_t * cos_t).max(0.0).sqrt();
        let h = [phi.cos() * sin_t, phi.sin() * sin_t, cos_t];
        let v_dot_h = (v[0] * h[0] + v[2] * h[2]).clamp(0.0, 1.0);
        let n_dot_l = 2.0 * v_dot_h * h[2] - v[2];
        if n_dot_l <= 0.0 {
            continue;
        }
        // The lobe's D V over the samples' pdf, D n.h / (4 v.h), times n.l.
        let g_vis = 4.0 * v_ggx(n_dot_v, n_dot_l, a) * n_dot_l * v_dot_h / (h[2] + 1e-5);
        let fc = (1.0 - v_dot_h).powi(5);
        scale += (1.0 - fc) * g_vis;
        bias += fc * g_vis;
    }
    (scale / GGX_SAMPLES as f32, bias / GGX_SAMPLES as f32)
}

/// ggx.wgsl `v_ggx`.
fn v_ggx(n_dot_v: f32, n_dot_l: f32, alpha: f32) -> f32 {
    let a2 = alpha * alpha;
    let lambda_v = n_dot_l * (n_dot_v * n_dot_v * (1.0 - a2) + a2).sqrt();
    let lambda_l = n_dot_v * (n_dot_l * n_dot_l * (1.0 - a2) + a2).sqrt();
    0.5 / (lambda_v + lambda_l).max(1e-6)
}

/// The sheen's directional albedo E(n.v, alpha), over the hemisphere
/// sampled evenly in cos(theta) (pdf 1 / 2 pi): what the fibres reflect of
/// light from everywhere, which the layers under the sheen give up and
/// which lights it under the image-based light.
fn sheen_albedo(n_dot_v: f32, roughness: f32) -> f32 {
    let alpha = roughness * roughness;
    let v = [(1.0 - n_dot_v * n_dot_v).sqrt(), 0.0, n_dot_v];
    let mut e = 0.0;
    for i in 0..SHEEN_SAMPLES {
        let (x, y) = hammersley(i, SHEEN_SAMPLES);
        let cos_l = 1.0 - y;
        let sin_l = (1.0 - cos_l * cos_l).max(0.0).sqrt();
        let phi = 2.0 * PI * x;
        let l = [phi.cos() * sin_l, phi.sin() * sin_l, cos_l];
        let h = [v[0] + l[0], v[1] + l[1], v[2] + l[2]];
        let len = (h[0] * h[0] + h[1] * h[1] + h[2] * h[2]).sqrt().max(1e-6);
        e += d_charlie(alpha, h[2] / len) * v_charlie(alpha, n_dot_v, cos_l) * cos_l;
    }
    e * 2.0 * PI / SHEEN_SAMPLES as f32
}

/// sheen.wgsl `d_charlie`.
fn d_charlie(alpha: f32, n_dot_h: f32) -> f32 {
    let inv = 1.0 / alpha.max(1e-3);
    let sin2h = (1.0 - n_dot_h * n_dot_h).max(0.007_812_5);
    (2.0 + inv) * sin2h.powf(inv * 0.5) / (2.0 * PI)
}

/// sheen.wgsl `sheen_l`.
fn sheen_l(alpha: f32, x: f32) -> f32 {
    let t = (1.0 - alpha) * (1.0 - alpha);
    let mix = |a: f32, b: f32| a + (b - a) * t;
    let a = mix(21.5473, 25.3245);
    let b = mix(3.82987, 3.32435);
    let c = mix(0.19823, 0.16801);
    let d = mix(-1.97760, -1.27393);
    let e = mix(-4.32054, -4.85967);
    a / (1.0 + b * x.max(0.0).powf(c)) + d * x + e
}

/// sheen.wgsl `sheen_lambda`.
fn sheen_lambda(alpha: f32, cos_theta: f32) -> f32 {
    if cos_theta < 0.5 {
        return sheen_l(alpha, cos_theta).exp();
    }
    (2.0 * sheen_l(alpha, 0.5) - sheen_l(alpha, 1.0 - cos_theta)).exp()
}

/// sheen.wgsl `v_charlie`.
fn v_charlie(alpha: f32, n_dot_v: f32, n_dot_l: f32) -> f32 {
    let lv = sheen_lambda(alpha, n_dot_v);
    let k = 1.0 - n_dot_l;
    let ll = sheen_lambda(alpha, n_dot_l).powf(1.0 + 2.0 * k.powi(8));
    1.0 / ((1.0 + lv + ll) * 4.0 * (n_dot_v * n_dot_l).max(1e-4))
}
