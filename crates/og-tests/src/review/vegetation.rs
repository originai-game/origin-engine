//! Vegetation: og.Grass, wind on models and grass, the island's woods,
//! whole plants scattered with their impostor cards, fades between levels,
//! cards and streamed models, and the plants the cook grows. Native only: every scene stands
//! among the cook's plants (`crate::stage::plants`).

#![cfg(not(target_arch = "wasm32"))]

use crate::registry::{SceneDef, Tier, Variant};

pub mod fade;
pub mod grass;
pub mod plants;
pub mod scatter;
pub mod wind;
pub mod woods;

pub const NATIVE: &[SceneDef] = &[
    SceneDef::new("vegetation-grass", grass::grass).variants(&[
        Variant::look("mid", grass::mid),
        Variant::look("far", grass::far),
        Variant::look("backlit", grass::backlit),
        Variant::look("cards", grass::cards),
    ]),
    SceneDef::new("vegetation-wind", wind::wind),
    SceneDef::new("vegetation-woods", woods::woods).variants(&[
        Variant::look("under", woods::under),
        Variant::look("canopy", woods::canopy),
        Variant::look("shore", woods::shore),
    ]),
    SceneDef::new("vegetation-scatter", scatter::scatter)
        .variants(&[
            Variant::look("autumn", scatter::autumn),
            Variant::look("winter", scatter::winter),
            Variant::path("toon", scatter::toon),
        ])
        .tiers(&[Tier::Compat, Tier::MiniGame]),
    SceneDef::new("vegetation-fade", fade::fade),
    SceneDef::new("vegetation-plants", plants::plants),
];
