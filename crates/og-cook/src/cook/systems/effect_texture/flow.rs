//! A planar gas field at cook time. XY velocity, density and heat share a
//! backtrace. The one-cell halo is open (zero incoming dye, zero pressure).
//! Only the resulting colour and emission sheets reach the renderer.
use super::Config;
use glam::{Vec2, Vec3, Vec4, Vec4Swizzles};
use og_core::{
    color::linear_to_srgb8,
    noise::{Fbm, NoiseKind},
};

fn sample(field: &[Vec4], stride: usize, p: Vec2) -> Vec4 {
    let p = p.clamp(Vec2::ZERO, Vec2::splat((stride - 2) as f32 + 0.999));
    let i = p.y as usize * stride + p.x as usize;
    let row = |j: usize| field[j].lerp(field[j + 1], p.x.fract());
    row(i).lerp(row(i + stride), p.y.fract())
}

pub(super) fn frames(c: &Config) -> Vec<u8> {
    let n = c.grid;
    let s = n + 2;
    let h = 1.0 / n as f32;
    let cells = || (1..=n).flat_map(|y| (1..=n).map(move |x| y * s + x));
    let mut field = vec![Vec4::ZERO; s * s];
    let mut next = field.clone();
    let mut curl = vec![0.0_f32; s * s];
    let mut div = curl.clone();
    let mut pressure = curl.clone();
    let mut tmp = curl.clone();
    let noise = Fbm {
        seed: c.seed,
        frequency: c.frequency,
        octaves: 3,
        kind: NoiseKind::Simplex,
        lacunarity: 2.0,
        gain: 0.5,
    };
    let keep = Vec4::new(1., 1., (-c.decay * c.dt).exp(), (-c.cooling * c.dt).exp());
    let views = c.directions.unwrap_or(1);
    let count = c.frames / views;
    let bytes = (c.size * c.size * 8) as usize;
    let mut out = vec![0; c.frames as usize * bytes];
    for frame in 0..count {
        for step in 0..c.steps {
            let tick = frame * c.steps + step;
            let time = tick as f32 * c.dt;
            // Zero duration is an impulse, with density and heat as amounts.
            let dt = if c.inject == 0.0 {
                f32::from(tick == 0)
            } else {
                (c.inject - time).clamp(0., c.dt)
            };
            for i in cells() {
                let p = Vec2::new((i % s) as f32, (i / s) as f32);
                let uv = (p - 0.5) * h;
                let mut a = sample(&field, s, p - field[i].xy() * (c.dt / h)) * keep;
                let d = uv - Vec2::new(c.source[0], c.source[1]);
                let [v, dx, dy, _] = noise.deriv3(uv.x, uv.y, time);
                if dt > 0.0 {
                    let w = (1.0 - d.length() / c.radius + c.detail * v).clamp(0., 1.);
                    a.z += w * dt * c.density;
                    a.w += w * dt * c.heat;
                    let radial = d.normalize_or_zero() * c.expansion;
                    a.x += (radial.x - a.x) * w;
                    a.y += (radial.y - a.y) * w;
                }
                a.x += c.dt * c.turbulence * dy;
                a.y += c.dt * (c.buoyancy * a.w - c.turbulence * dx);
                next[i] = a;
            }
            for i in cells() {
                curl[i] = (next[i + 1].y - next[i - 1].y - next[i + s].x + next[i - s].x) * 0.5;
            }
            for i in cells() {
                let grad = Vec2::new(
                    curl[i + 1].abs() - curl[i - 1].abs(),
                    curl[i + s].abs() - curl[i - s].abs(),
                )
                .normalize_or_zero();
                let k = c.dt * c.vorticity * curl[i];
                next[i].x += k * grad.y;
                next[i].y -= k * grad.x;
            }
            // Backward divergence and forward pressure gradient compose
            // to the five-point Laplacian. Solve in cell units.
            for i in cells() {
                div[i] = next[i].x - next[i - 1].x + next[i].y - next[i - s].y;
            }
            pressure.fill(0.);
            for _ in 0..c.pressure {
                for i in cells() {
                    tmp[i] =
                        (pressure[i + 1] + pressure[i - 1] + pressure[i + s] + pressure[i - s]
                            - div[i])
                            * 0.25;
                }
                std::mem::swap(&mut pressure, &mut tmp);
            }
            for i in cells() {
                field[i] = next[i];
                field[i].x -= pressure[i + 1] - pressure[i];
                field[i].y -= pressure[i + s] - pressure[i];
            }
        }
        for view in 0..views {
            let at = (view * count + frame) as usize * bytes;
            project(
                c,
                &field,
                view as f32 * std::f32::consts::TAU / views as f32,
                &mut out[at..at + bytes],
            );
        }
    }
    out
}

// Revolve the field by intersecting two orthogonal profiles through the
// source. No box silhouette at grazing angles. Composite in linear
// light, then store straight RGB with identical coverage for both passes.
fn project(c: &Config, field: &[Vec4], angle: f32, out: &mut [u8]) {
    let n = c.grid as f32;
    let (sin, cos) = angle.sin_cos();
    let light = Vec3::from(c.light).normalize();
    let size = c.size as usize;
    // Every horizontal ray shares the same Y interpolation.
    let mut profile = vec![Vec2::ZERO; c.grid + 2];
    for (row, line) in out.chunks_exact_mut(8 * size).enumerate() {
        let y = 1.0 - (row as f32 + 0.5) / size as f32;
        let fy = y * n + 0.5;
        for (x, pair) in profile.iter_mut().enumerate() {
            let at = fy as usize * (c.grid + 2) + x;
            *pair = field[at].zw().lerp(field[at + c.grid + 2].zw(), fy.fract());
        }
        let lookup = |x: f32| {
            let fx = x * n + 0.5;
            let i = fx as usize;
            profile[i].lerp(profile[i + 1], fx.fract())
        };
        for (i, px) in line.as_chunks_mut::<8>().0.iter_mut().enumerate() {
            let u = (i as f32 + 0.5) / size as f32 - 0.5;
            let mut alpha = 0.;
            let mut heat = 0.;
            let mut scatter = 0.;
            for j in 0..c.grid {
                let depth = 0.5 - (j as f32 + 0.5) / n;
                let x = 0.5 + u * cos + depth * sin;
                let z = 0.5 - u * sin + depth * cos;
                let side = c.source[0] + z - c.source[2];
                if !(0.0..=1.0).contains(&side) || !(0.0..=1.0).contains(&x) {
                    continue;
                }
                let gas = lookup(x).min(lookup(side));
                if gas.x <= 0.0 {
                    continue;
                }
                let tau = gas.x * c.absorption;
                let w = (1. - alpha) * (1. - (-tau / n).exp());
                alpha += w;
                heat += w * gas.y;
                let path =
                    (c.radius - (Vec3::new(x, y, z) - Vec3::from(c.source)).dot(light)).max(0.);
                scatter += w * (c.ambient + c.direct * (-tau * path).exp());
            }
            let edge = (0.5 - u.abs()).min(y.min(1. - y));
            let coverage = (255. * alpha * (edge * n * 0.5).min(1.)).round() as u8;
            if coverage > 0 {
                px[..3].copy_from_slice(&c.color.map(|v| linear_to_srgb8(v * scatter / alpha)));
                px[4..7].copy_from_slice(&c.emission.map(|v| linear_to_srgb8(v * heat / alpha)));
                px[3] = coverage;
                px[7] = coverage;
            }
        }
    }
}
