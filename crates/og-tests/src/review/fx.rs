//! Effects: what they draw with every default, GPU and CPU particles, lit particles, effect materials, trails and beams, decals.

use crate::registry::{SceneDef, Tier, Variant};

mod decals;
mod defaults;
mod drawn;
mod lit;
mod particles;
mod shrine;

pub const SCENES: &[SceneDef] = &[
    SceneDef::new("fx-defaults", defaults::fx_defaults),
    SceneDef::new("fx-particles", particles::fx_particles)
        .variants(&[Variant::path("cpu", particles::cpu)])
        .tiers(&[Tier::Compat, Tier::MiniGame]),
    SceneDef::new("fx-particles-lit", lit::fx_particles_lit),
    SceneDef::new("fx-shrine", shrine::fx_shrine),
    SceneDef::new("fx-shapes", drawn::scene).tiers(&[Tier::Compat, Tier::MiniGame]),
    SceneDef::new("fx-shape-cost", drawn::cost),
    SceneDef::new("fx-shape-pair", drawn::pair),
    SceneDef::new("fx-decals", decals::fx_decals).variants(&[Variant::look("many", decals::many)]),
];
