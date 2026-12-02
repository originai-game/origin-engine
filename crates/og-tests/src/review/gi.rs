//! Ambient occlusion and indirect light: GTAO/SSAO, screen AO, SSGI, the irradiance field (its cascades, a live region),
//! baked lightmaps; the field on the low preset and the compatibility and mini-game tiers.

use crate::registry::{GfxScene, SceneDef, Tier, Variant};

mod ao;
#[cfg(not(target_arch = "wasm32"))]
mod baked;
mod light_volume;
mod probes;
mod ssgi;

pub const SCENES: &[SceneDef] = &[
    SceneDef::new("gi-ao", ao::gi_ao).variants(&[Variant::path("ssao", ao::ssao)]),
    SceneDef::new("gi-ao-screen", ao::gi_ao_screen),
    SceneDef::new("gi-ssgi", ssgi::gi_ssgi),
    SceneDef::new("gi-probes", probes::gi_probes)
        .variants(&[Variant::path("low", low)])
        .tiers(&[Tier::Compat, Tier::MiniGame]),
    SceneDef::new("gi-light-volume", light_volume::gi_light_volume)
        .variants(&[Variant::path("low", low)])
        .tiers(&[Tier::Compat, Tier::MiniGame]),
];

/// `@low`: the low preset (one cascade of 32 rays, no AO).
fn low(g: &mut GfxScene) -> Result<(), String> {
    g.scene.frame.quality = og_render::RenderQuality::preset(og_render::QualityPreset::Low);
    Ok(())
}

#[cfg(not(target_arch = "wasm32"))]
pub const NATIVE: &[SceneDef] = &[SceneDef::new("gi-baked", baked::gi_baked)];
