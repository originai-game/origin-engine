//! The checked file declares the layout. A bake stores uncompressed
//! frame-major scattering + emission RGBA8 pairs followed by a BLAKE3 digest
//! binding the pixels to that declaration, before any platform encoding.
pub use og_author::source_schemas::procedural::EffectTextureInput as Config;

pub fn path(id: &str) -> String {
    format!("assets/effect-textures/{id}.ogfx")
}

// Output selection changes neither the source bake nor the simulated pixels.
pub(super) fn pixel_config(c: &Config) -> Vec<u8> {
    let mut config = c.clone();
    config.sheet_only = None;
    serde_json::to_vec(&config).expect("finite configuration")
}

pub fn digest(c: &Config, pixels: &[u8]) -> blake3::Hash {
    let mut hash = blake3::Hasher::new();
    hash.update(&pixel_config(c));
    hash.update(pixels);
    hash.finalize()
}

/// Domain relationships beyond the reflected structural constraints. Keep the
/// same checks on every native entry, including a cached author IR.
pub fn validate(c: &Config) -> Result<(), String> {
    if !matches!(
        c.mode.as_str(),
        "smoke" | "fire" | "explosion" | "noise" | "worley" | "curl" | "fluid2d"
    ) || !(8..=1024).contains(&c.size)
        || !(1..=256).contains(&c.frames)
        || !(1..=c.frames).contains(&c.columns)
        || !(8..=96).contains(&c.grid)
        || !(1..=64).contains(&c.steps)
        || !(1..=128).contains(&c.pressure)
        || !(0.0 < c.dt && c.dt <= 0.1)
        || c.frequency <= 0.0
        || c.range <= 0.0
        || [
            c.dt,
            c.frequency,
            c.range,
            c.turbulence,
            c.detail,
            c.vorticity,
            c.ambient,
            c.direct,
            c.radius,
            c.inject,
            c.density,
            c.heat,
            c.buoyancy,
            c.expansion,
            c.draught.unwrap_or(0.),
            c.decay,
            c.cooling,
            c.absorption,
        ]
        .iter()
        .any(|v| !v.is_finite())
        || !(0.0..=1.0).contains(&c.detail)
        || c.light.iter().any(|v| !v.is_finite())
        || !c.light.iter().map(|v| v * v).sum::<f32>().is_normal()
        || !(0.0 < c.radius && c.radius <= 0.5)
        || c.source
            .iter()
            .chain(c.color.iter())
            .chain(c.emission.iter())
            .any(|v| !(0.0..=1.0).contains(v))
        || [
            c.turbulence,
            c.vorticity,
            c.ambient,
            c.direct,
            c.inject,
            c.density,
            c.heat,
            c.expansion,
            c.draught.unwrap_or(0.),
            c.decay,
            c.cooling,
            c.absorption,
        ]
        .iter()
        .any(|v| *v < 0.0)
        || c.size * c.columns > 8192
        || c.size * c.frames.div_ceil(c.columns) > 8192
        || u64::from(c.size).pow(2) * u64::from(c.frames) > 16_777_216
    {
        return Err("effect-texture parameters outside documented ranges".into());
    }
    if let Some(views) = c.directions
        && (c.mode != "fluid2d" || views == 0 || !c.frames.is_multiple_of(views))
    {
        return Err("directions requires fluid2d and must divide total frames".into());
    }
    if c.draught.is_some() && c.mode != "fluid2d" {
        return Err("draught requires fluid2d".into());
    }
    if c.mode == "fluid2d" {
        let steps = u64::from(c.frames / c.directions.unwrap_or(1) * c.steps);
        if (c.grid as u64).pow(2) * steps * u64::from(c.pressure) > 268_435_456 {
            return Err("fluid2d exceeds 268435456 pressure cell updates".into());
        }
    }
    Ok(())
}
