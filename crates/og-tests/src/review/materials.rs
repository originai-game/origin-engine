//! Materials: the standard and physical materials, texture arrays, alpha to coverage, material shader hooks.

use crate::registry::{SceneDef, Tier, Variant};

mod coverage;
mod hooks;
mod physical;
mod standard;

pub const SCENES: &[SceneDef] = &[
    SceneDef::new("materials", standard::materials).tiers(&[Tier::MiniGame]),
    SceneDef::new("materials-physical", physical::materials_physical)
        .timed()
        .variants(&[Variant::path("character", physical::character)])
        .tiers(&[Tier::Compat]),
    SceneDef::new(
        "materials-alpha-to-coverage",
        coverage::materials_alpha_to_coverage,
    ),
    SceneDef::new("materials-hooks", hooks::materials_hooks),
];
