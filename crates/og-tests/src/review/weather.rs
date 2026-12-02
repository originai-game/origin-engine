//! Weather: rain, snow, surface weather, lightning, dust, and the kinds of
//! og.Weather at their defaults (overcast, drizzle, blizzard, sandstorm).

use crate::registry::{SceneDef, Tier, Variant};

mod dust;
mod ground;
mod kinds;
mod lightning;
mod rain;
mod snow;

pub const SCENES: &[SceneDef] = &[
    SceneDef::new("weather-rain", rain::weather_rain)
        .variants(&[Variant::look("drying", rain::drying)])
        .tiers(&[Tier::Compat, Tier::MiniGame]),
    SceneDef::new("weather-snow", snow::weather_snow)
        .variants(&[Variant::path("meshlet", snow::meshlet)]),
    SceneDef::new("weather-lightning", lightning::weather_lightning),
    SceneDef::new("weather-dust", dust::weather_dust),
    SceneDef::new("weather-overcast", kinds::overcast),
    SceneDef::new("weather-drizzle", kinds::drizzle),
    SceneDef::new("weather-blizzard", kinds::blizzard),
    SceneDef::new("weather-sandstorm", dust::sandstorm),
];
