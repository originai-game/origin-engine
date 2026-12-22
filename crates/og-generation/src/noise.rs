use og_api::wire;
use og_core::glam::{Vec2, Vec3};
use og_core::noise::{self, Fbm, NoiseKind};

/// An FbmDesc off the wire, refused outside the ranges its IDL states
/// instead of clamped or answered with NaN.
fn fbm_desc(desc: &[u8], name: &str) -> Result<wire::FbmDesc, String> {
    let d: wire::FbmDesc = wire::decode(Some(desc), name)?;
    check_fbm(&d, name)?;
    Ok(d)
}

fn check_fbm(d: &wire::FbmDesc, name: &str) -> Result<(), String> {
    let range = |field: &str, ok: bool, value: String, want: &str| {
        if ok {
            Ok(())
        } else {
            Err(format!("{name}.{field} is {value}: {want}"))
        }
    };
    let at_least = |v: f32, min: f32| v.is_finite() && v >= min;
    range(
        "octaves",
        (1..=16).contains(&d.octaves),
        d.octaves.to_string(),
        "1 to 16",
    )?;
    range(
        "frequency",
        at_least(d.frequency, 0.0),
        d.frequency.to_string(),
        "a finite number, at least 0",
    )?;
    range(
        "lacunarity",
        at_least(d.lacunarity, 1.0),
        d.lacunarity.to_string(),
        "a finite number, at least 1",
    )?;
    range(
        "gain",
        (0.0..=1.0).contains(&d.gain),
        d.gain.to_string(),
        "0 to 1",
    )?;
    range(
        "pingPong",
        at_least(d.ping_pong, 0.0),
        d.ping_pong.to_string(),
        "a finite number, at least 0",
    )?;
    range(
        "heightWeight",
        (0.0..=1.0).contains(&d.height_weight),
        d.height_weight.to_string(),
        "0 to 1",
    )?;
    range(
        "warp",
        at_least(d.warp, 0.0),
        d.warp.to_string(),
        "a finite number, at least 0",
    )?;
    range(
        "warpFrequency",
        at_least(d.warp_frequency, 0.0),
        d.warp_frequency.to_string(),
        "a finite number, at least 0",
    )?;
    range(
        "warpOctaves",
        (1..=8).contains(&d.warp_octaves),
        d.warp_octaves.to_string(),
        "1 to 8",
    )
}

pub(super) fn noise_kind(k: wire::NoiseKind) -> NoiseKind {
    match k {
        wire::NoiseKind::Perlin => NoiseKind::Perlin,
        wire::NoiseKind::Simplex => NoiseKind::Simplex,
        wire::NoiseKind::Worley => NoiseKind::Worley,
        wire::NoiseKind::WorleyEdge => NoiseKind::WorleyEdge,
        wire::NoiseKind::Ridged => NoiseKind::Ridged,
        wire::NoiseKind::Billow => NoiseKind::Billow,
    }
}

/// A checked FbmDesc as og-core's generator.
pub(super) fn fbm(d: &wire::FbmDesc) -> Fbm {
    Fbm {
        seed: d.seed,
        kind: noise_kind(d.kind),
        octaves: d.octaves,
        frequency: d.frequency,
        lacunarity: d.lacunarity,
        gain: d.gain,
        ping_pong: d.ping_pong,
        height_weight: d.height_weight,
    }
}

/// Evaluates `FbmDesc` with its domain warp (og-core's `Fbm::at_warped`).
fn eval_fbm(d: &wire::FbmDesc, x: f32, y: f32, z: f32) -> f32 {
    fbm(d).at_warped(
        x,
        y,
        z,
        !d.three_d,
        d.warp,
        d.warp_frequency,
        d.warp_octaves,
    )
}

pub fn og_procgen_noise(desc: &[u8], x: f64, y: f64, z: f64) -> Result<f32, String> {
    let d = fbm_desc(desc, "desc")?;
    Ok(eval_fbm(&d, x as f32, y as f32, z as f32))
}

/// Finite-difference step scaled to the noise's highest spatial frequency.
fn grad_step(d: &wire::FbmDesc) -> f32 {
    let mut freq = d.frequency.abs().max(1e-4);
    let lac = d.lacunarity.abs().max(1.0);
    for _ in 1..d.octaves {
        freq *= lac;
    }
    (1e-3 / freq).clamp(1e-5, 1e-2)
}

/// Value and gradient of `eval_fbm`, using analytic Perlin derivatives when
/// unwarped Perlin and central differences otherwise so `kind` and `warp*`
/// are never silently dropped.
fn eval_fbm_grad(d: &wire::FbmDesc, x: f32, y: f32, z: f32) -> [f32; 4] {
    let warped = d.warp > 0.0;
    if !warped && matches!(d.kind, wire::NoiseKind::Perlin) {
        let noise_gen = fbm(d);
        if d.three_d {
            return noise_gen.deriv3(x, y, z);
        }
        let g = noise_gen.deriv2(x, y);
        return [g[0], g[1], g[2], 0.0];
    }
    let h = grad_step(d);
    let inv = 0.5 / h;
    let v = eval_fbm(d, x, y, z);
    let dx = (eval_fbm(d, x + h, y, z) - eval_fbm(d, x - h, y, z)) * inv;
    let dy = (eval_fbm(d, x, y + h, z) - eval_fbm(d, x, y - h, z)) * inv;
    let dz = if d.three_d {
        (eval_fbm(d, x, y, z + h) - eval_fbm(d, x, y, z - h)) * inv
    } else {
        0.0
    };
    [v, dx, dy, dz]
}

pub fn og_procgen_noise_grad(
    desc: &[u8],
    x: f64,
    y: f64,
    z: f64,
) -> Result<wire::NoiseGrad, String> {
    let d = fbm_desc(desc, "desc")?;
    let g = eval_fbm_grad(&d, x as f32, y as f32, z as f32);
    Ok(wire::NoiseGrad {
        value: g[0],
        dx: g[1],
        dy: g[2],
        dz: g[3],
    })
}

pub fn og_procgen_curl_noise(desc: &[u8], x: f64, y: f64, z: f64) -> Result<Vec3, String> {
    let d = fbm_desc(desc, "desc")?;
    let (x, y, z) = (x as f32, y as f32, z as f32);
    if !d.three_d {
        let g = eval_fbm_grad(&d, x, y, z);
        return Ok(Vec3::new(g[2], -g[1], 0.0));
    }
    let a = eval_fbm_grad(&d, x, y, z);
    let b = eval_fbm_grad(
        &wire::FbmDesc {
            seed: d.seed.wrapping_add(0x9e37_79b9),
            ..d
        },
        x,
        y,
        z,
    );
    let c = eval_fbm_grad(
        &wire::FbmDesc {
            seed: d.seed.wrapping_add(0x3c6e_f372),
            ..d
        },
        x,
        y,
        z,
    );
    Ok(Vec3::new(c[2] - b[3], a[3] - c[1], b[1] - a[2]))
}

pub fn og_procgen_worley(
    seed: u32,
    x: f64,
    y: f64,
    z: f64,
    three_d: bool,
    sites: Option<&[u8]>,
) -> Result<Vec2, String> {
    if let Some(sites) = sites {
        let sites: Vec<Vec3> = wire::decode(Some(sites), "sites")?;
        let sites: Vec<_> = sites.iter().map(|p| p.to_array()).collect();
        return noise::worley_sites([x as f32, y as f32, z as f32], &sites, !three_d)
            .map(|s| Vec2::new(s.f1, s.f2))
            .ok_or_else(|| {
                "sites needs at least two points, and the point and sites must be finite"
                    .to_string()
            });
    }
    let s = if three_d {
        noise::worley3(seed, x as f32, y as f32, z as f32)
    } else {
        noise::worley2(seed, x as f32, y as f32)
    };
    Ok(Vec2::new(s.f1, s.f2))
}

pub fn og_procgen_noise_grid(desc: Option<&[u8]>) -> Result<Vec<f32>, String> {
    let d: wire::NoiseGridDesc = wire::decode(desc, "desc")?;
    let (w, h) = (d.width, d.height);
    if !(1..=4096).contains(&w) || !(1..=4096).contains(&h) {
        return Err(format!(
            "desc.width x desc.height is {w} x {h}: each must be 1 to 4096"
        ));
    }
    check_fbm(&d.noise, "desc.noise")?;
    if !(d.step.is_finite()
        && d.step >= 0.0
        && d.x.is_finite()
        && d.y.is_finite()
        && d.z.is_finite())
    {
        return Err(
            "desc.x, desc.y and desc.z must be finite and desc.step finite and at least 0".into(),
        );
    }
    let n = &d.noise;
    Ok(fbm(n).grid_warped(
        w,
        h,
        d.x,
        d.y,
        d.step,
        d.z,
        !n.three_d,
        n.warp,
        n.warp_frequency,
        n.warp_octaves,
    ))
}
