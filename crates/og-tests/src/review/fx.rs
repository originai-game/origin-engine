//! Effects: GPU and CPU particles, lit particles, effect materials, trails and beams, decals.

use crate::registry::{SceneDef, Variant};

mod decals;
mod lit;
mod particles;
mod shrine;

pub const SCENES: &[SceneDef] = &[
    SceneDef::new("fx-particles", particles::fx_particles)
        .variants(&[Variant::path("cpu", particles::cpu)]),
    SceneDef::new("fx-particles-lit", lit::fx_particles_lit),
    SceneDef::new("fx-shrine", shrine::fx_shrine),
    SceneDef::new("fx-decals", decals::fx_decals).variants(&[Variant::look("many", decals::many)]),
];
