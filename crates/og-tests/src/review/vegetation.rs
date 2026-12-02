//! Vegetation: og.Grass, wind on models and grass, whole plants scattered
//! with their impostor cards, fades between levels, cards and streamed
//! models, and the plants the cook grows.

use crate::registry::{SceneDef, Variant};

#[cfg(not(target_arch = "wasm32"))]
pub mod fade;
pub mod grass;
#[cfg(not(target_arch = "wasm32"))]
pub mod plants;
#[cfg(not(target_arch = "wasm32"))]
pub mod scatter;
pub mod wind;

pub const SCENES: &[SceneDef] = &[
    SceneDef::new("vegetation-grass", grass::grass).variants(&[
        Variant::look("mid", grass::mid),
        Variant::look("far", grass::far),
        Variant::look("backlit", grass::backlit),
    ]),
    SceneDef::new("vegetation-wind", wind::wind),
];

#[cfg(not(target_arch = "wasm32"))]
pub const NATIVE: &[SceneDef] = &[
    SceneDef::new("vegetation-scatter", scatter::scatter)
        .variants(&[
            Variant::look("autumn", scatter::autumn),
            Variant::look("winter", scatter::winter),
            Variant::path("toon", scatter::toon),
        ])
        .tiers(&[crate::registry::Tier::Compat]),
    SceneDef::new("vegetation-fade", fade::fade),
    SceneDef::new("vegetation-plants", plants::plants),
];
