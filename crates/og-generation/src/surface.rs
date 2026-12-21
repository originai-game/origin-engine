//! Periodic material fields. Sample once for colour, relief and finish; differentiate
//! the unquantized field across the wrap before packing the tangent-space normals.
use og_api::wire::{self, SurfaceDesc, SurfaceMaps, SurfacePattern};
use og_core::color::linear_to_srgb8;
use og_core::math::smoothstep;
use og_core::noise::{perlin2_periodic, worley2_periodic};

struct Grain {
    height: f32,
    tint: [f32; 3],
    roughness: f32,
}

fn sample(pattern: SurfacePattern, seed: u32, u: f32, v: f32) -> Grain {
    let noise = |key, x, y, nx: u32, ny: u32| {
        perlin2_periodic(seed ^ key, x * nx as f32, y * ny as f32, nx, ny)
    };
    let drift = noise(1, u, v, 4, 3);
    let x = u + 0.035 * drift;
    let y = v + 0.035 * noise(2, u, v, 3, 5);
    let fine = noise(3, x, y, 137, 137);
    if pattern == SurfacePattern::Blade {
        let across = u + 0.012 * noise(4, u, v, 3, 2);
        let rib = 1. - smoothstep(0., 0.065, (across - 0.5).abs());
        let fibre = noise(5, across, v, 21, 3) + 0.45 * noise(6, across, v, 55, 7);
        let wax = 0.86 + 0.35 * fibre + 0.27 * rib + 0.13 * drift;
        return Grain {
            height: 0.38 + 0.4 * rib + 0.19 * fibre + 0.025 * fine,
            tint: [wax + 0.13 * rib, wax, wax - 0.11 * rib],
            roughness: 0.55 - 0.12 * fibre + 0.09 * fine,
        };
    }
    let clod = noise(7, x, y, 15, 15);
    let chips = noise(8, x, y, 47, 47);
    let grit = worley2_periodic(seed ^ 9, x * 83., y * 83., 83, 83);
    let mineral = (grit.cell >> 16) as f32 / 65535.;
    let fleck = (1. - smoothstep(0.09, 0.38, grit.f1)) * smoothstep(0.62, 0.94, mineral);
    let rock = pattern == SurfacePattern::Stone;
    let cells = if rock { 7 } else { 23 };
    let warp = 0.008 * chips + 0.002 * fine;
    let patch = worley2_periodic(
        seed ^ 10,
        (x + warp) * cells as f32,
        (y - warp) * cells as f32,
        cells,
        cells,
    );
    let seam = 1. - smoothstep(0., if rock { 0.045 } else { 0.21 }, patch.edge());
    if rock {
        let vein = seam * smoothstep(-0.1, 0.35, drift + 0.3 * chips);
        let fracture = seam - vein;
        let shade = 0.82
            + 0.44 * drift
            + 0.32 * clod
            + 0.35 * chips
            + 0.49 * fine
            + 0.65 * fleck
            + 0.55 * vein
            - 0.5 * fracture;
        Grain {
            height: 0.52 + 0.26 * clod + 0.14 * chips + 0.09 * fine + 0.075 * fleck
                - 0.18 * fracture,
            tint: [
                shade,
                shade + 0.08 * vein,
                shade + 0.14 * vein - 0.17 * drift,
            ],
            roughness: 0.76 + 0.13 * fine + 0.12 * fracture - 0.24 * fleck - 0.16 * vein,
        }
    } else {
        let pore = smoothstep(0.54, 0.91, grit.f1 + 0.22 * chips);
        let h = 0.52 + 0.26 * drift + 0.3 * clod + 0.18 * chips + 0.11 * fine + 0.18 * fleck
            - 0.19 * pore
            - 0.13 * seam;
        let shade = 0.9 + 1.26 * (h - 0.5) + 0.44 * fine + 0.54 * fleck;
        Grain {
            height: h,
            tint: [
                shade + 0.18 * clod,
                shade,
                shade + 0.28 * fleck - 0.22 * clod,
            ],
            roughness: 0.9 + 0.1 * chips - 0.22 * fleck,
        }
    }
}

fn byte(x: f32) -> u8 {
    (x * 255.).round() as u8
}

pub fn og_procgen_surface(desc: Option<&[u8]>) -> Result<SurfaceMaps, String> {
    let d: SurfaceDesc = wire::decode(desc, "desc")?;
    let base = [d.color.r, d.color.g, d.color.b];
    if !(32..=2048).contains(&d.side)
        || ![d.size.x, d.size.y]
            .iter()
            .all(|s| s.is_finite() && *s > 0.)
        || !d.relief.is_finite()
        || d.relief < 0.
        || !base
            .into_iter()
            .chain([d.moisture])
            .all(|x| (0. ..=1.).contains(&x))
    {
        return Err("surface needs side 32..2048, positive size, nonnegative relief and colour and moisture in 0..1".into());
    }
    let n = d.side as usize;
    let mut height = Vec::with_capacity(n * n);
    let mut albedo = Vec::with_capacity(n * n * 4);
    let mut normal = Vec::with_capacity(n * n * 4);
    let mut orm = Vec::with_capacity(n * n * 4);
    let uv = |i: usize| (i as f32 + 0.5) / n as f32;
    for y in 0..n {
        for x in 0..n {
            let grain = sample(d.pattern, d.seed, uv(x), uv(y));
            let h = grain.height.clamp(0., 1.);
            let wet = smoothstep(0., 1., d.moisture * (2. - h));
            height.push(h);
            for (color, tint) in base.into_iter().zip(grain.tint) {
                albedo.push(linear_to_srgb8(color * tint.max(0.) * (1. - 0.52 * wet)));
            }
            albedo.push(byte(h));
            orm.extend([255, byte(grain.roughness * (1. - 0.73 * wet)), 0, 255]);
        }
    }
    // f64 keeps even extreme finite metre/texel ratios normalizable.
    let slope = |extent: f32| f64::from(d.relief) * n as f64 / (2. * f64::from(extent));
    let (sx, sy) = (slope(d.size.x), slope(d.size.y));
    for i in 0..n * n {
        let (x, y) = (i % n, i / n);
        let l = height[y * n + (x + n - 1) % n];
        let r = height[y * n + (x + 1) % n];
        let t = height[((y + n - 1) % n) * n + x];
        let b = height[((y + 1) % n) * n + x];
        let dx = f64::from(l - r) * sx;
        let dy = f64::from(t - b) * sy;
        let length = (dx * dx + dy * dy + 1.).sqrt();
        normal.extend([dx, dy, 1.].map(|v| byte(0.5 + 0.5 * (v / length) as f32)));
        normal.push(255);
        let cavity = (f64::from(l + r - 2. * height[i]) * sx
            + f64::from(t + b - 2. * height[i]) * sy)
            .max(0.);
        orm[4 * i] = byte((1. / (1. + 0.65 * cavity)) as f32);
    }
    Ok(SurfaceMaps {
        side: d.side,
        albedo,
        normal,
        orm,
    })
}
