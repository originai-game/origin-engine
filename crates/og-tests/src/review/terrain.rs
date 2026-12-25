//! Terrain: the island's clipmap from three distances and its grass, eight
//! layers, holes, steep walls, horizon shadows, stamps, displacement close
//! up, a hidden terrain holding its plants, and footprints in snow. The
//! scenes on the island's meadow (its woods the cook's trees) are native
//! only.

use crate::registry::{SceneDef, Variant};

pub mod cliff;
pub mod displaced;
pub mod hidden;
#[cfg(not(target_arch = "wasm32"))]
pub mod holes;
pub mod horizon;
pub mod island;
#[cfg(not(target_arch = "wasm32"))]
pub mod layers;
#[cfg(not(target_arch = "wasm32"))]
pub mod meadow;
mod noise;
pub mod seam;
pub mod snow;
pub mod steep;

pub const SCENES: &[SceneDef] = &[
    SceneDef::new("terrain-steep", steep::steep),
    SceneDef::new("terrain-horizon", horizon::horizon),
    SceneDef::new("terrain-displaced", displaced::displaced)
        .variants(&[Variant::look("rain", displaced::rain)]),
    SceneDef::new("terrain-cliff", cliff::cliff).variants(&[Variant::look("blend", cliff::blend)]),
    SceneDef::new("terrain-seam", seam::seam)
        .variants(seam::VARIANTS)
        .tiers(&[crate::registry::Tier::Compat]),
    SceneDef::new("terrain-hidden", hidden::hidden),
    SceneDef::new("terrain-snow-track", snow::snow_track),
];

#[cfg(not(target_arch = "wasm32"))]
pub const NATIVE: &[SceneDef] = &[
    SceneDef::new("terrain-mid", meadow::mid).variants(&[Variant::look("tiling", meadow::tiling)]),
    SceneDef::new("terrain-far", meadow::far),
    SceneDef::new("terrain-grass", meadow::grass).tiers(&[crate::registry::Tier::Compat]),
    SceneDef::new("terrain-layers", layers::layers),
    SceneDef::new("terrain-holes", holes::holes),
];
