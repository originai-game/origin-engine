//! Weather: rain, snow, surface weather, lightning, dust.

use crate::registry::{SceneDef, Variant};

mod dust;
mod ground;
mod lightning;
mod rain;
mod snow;

pub const SCENES: &[SceneDef] = &[
    SceneDef::new("weather-rain", rain::weather_rain)
        .variants(&[Variant::look("drying", rain::drying)]),
    SceneDef::new("weather-snow", snow::weather_snow)
        .variants(&[Variant::path("meshlet", snow::meshlet)]),
    SceneDef::new("weather-lightning", lightning::weather_lightning),
    SceneDef::new("weather-dust", dust::weather_dust),
];
