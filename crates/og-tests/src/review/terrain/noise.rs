//! og-core's noise as the terrain scenes shape their land with it.

/// og-core's fbm at `(x, y)` (one cycle a unit), about -0.5 to 0.5.
pub(super) fn fbm(x: f32, y: f32, octaves: u32, seed: u32) -> f32 {
    let f = og_core::noise::Fbm {
        seed,
        octaves,
        lacunarity: 2.03,
        ..Default::default()
    };
    0.5 * f.at(x, y, 0.0, true)
}

/// og-core's ridged noise at `(x, y)` (one cycle a unit), 0 to 1, its
/// crests sharpened: broken rock.
pub(super) fn ridged(x: f32, y: f32, octaves: u32, seed: u32) -> f32 {
    let f = og_core::noise::Fbm {
        seed,
        kind: og_core::noise::NoiseKind::Ridged,
        octaves,
        lacunarity: 2.1,
        ..Default::default()
    };
    let r = (f.at(x, y, 0.0, true) * 0.5 + 0.5).clamp(0.0, 1.0);
    r * r
}
