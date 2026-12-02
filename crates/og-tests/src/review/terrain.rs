//! Terrain: the island's clipmap from three distances and its grass, eight
//! layers, holes, steep walls, horizon shadows, stamps, displacement close
//! up, a hidden terrain holding its plants, and footprints in snow.

use crate::registry::{SceneDef, Tier, Variant};

pub mod cliff;
pub mod displaced;
pub mod hidden;
pub mod holes;
pub mod horizon;
pub mod island;
pub mod layers;
mod noise;
pub mod snow;
pub mod steep;

pub const SCENES: &[SceneDef] = &[
    SceneDef::new("terrain-mid", island::mid).variants(&[Variant::look("tiling", island::tiling)]),
    SceneDef::new("terrain-far", island::far),
    SceneDef::new("terrain-grass", island::grass).tiers(&[Tier::Compat]),
    SceneDef::new("terrain-layers", layers::layers),
    SceneDef::new("terrain-holes", holes::holes),
    SceneDef::new("terrain-steep", steep::steep),
    SceneDef::new("terrain-horizon", horizon::horizon),
    SceneDef::new("terrain-displaced", displaced::displaced)
        .variants(&[Variant::look("rain", displaced::rain)]),
    SceneDef::new("terrain-cliff", cliff::cliff).variants(&[Variant::look("blend", cliff::blend)]),
    SceneDef::new("terrain-hidden", hidden::hidden),
    SceneDef::new("terrain-snow-track", snow::snow_track),
];
