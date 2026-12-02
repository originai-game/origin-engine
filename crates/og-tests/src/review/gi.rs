//! Ambient occlusion and indirect light: GTAO/SSAO, screen AO, SSGI, probe GI, the realtime light volume, baked lightmaps.

use crate::registry::{SceneDef, Variant};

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
    SceneDef::new("gi-probes", probes::gi_probes),
    SceneDef::new("gi-light-volume", light_volume::gi_light_volume),
];

#[cfg(not(target_arch = "wasm32"))]
pub const NATIVE: &[SceneDef] = &[SceneDef::new("gi-baked", baked::gi_baked)];
