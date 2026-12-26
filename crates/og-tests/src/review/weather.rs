//! Weather: rain, snow, surface weather, lightning, dust, the kinds of
//! og.Weather at their defaults (overcast, drizzle, blizzard, sandstorm) and
//! weathers a scene declares in numbers (hail, ash).

use crate::registry::{SceneDef, Tier, Variant};

mod declared;
mod dust;
mod ground;
mod kinds;
mod lightning;
mod paving;
mod rain;
mod snow;

pub const SCENES: &[SceneDef] = &[
    SceneDef::new("weather-rain", rain::weather_rain)
        .variants(&[Variant::look("drying", rain::drying)])
        .tiers(&[Tier::Compat, Tier::MiniGame]),
    SceneDef::new("weather-paving", paving::rain).variants(&[
        Variant::look("physical", paving::physical),
        Variant::look("scattered", paving::scattered),
        Variant::look("drying", paving::drying),
        Variant::look("snow", paving::snow),
        Variant::look("dust", paving::dust),
    ]),
    SceneDef::new("weather-snow", snow::weather_snow)
        .variants(&[Variant::path("meshlet", snow::meshlet)]),
    SceneDef::new("weather-lightning", lightning::weather_lightning),
    SceneDef::new("weather-dust", dust::weather_dust),
    SceneDef::new("weather-overcast", kinds::overcast),
    SceneDef::new("weather-drizzle", kinds::drizzle),
    SceneDef::new("weather-blizzard", kinds::blizzard),
    SceneDef::new("weather-sandstorm", dust::sandstorm),
    SceneDef::new("weather-hail", declared::hail),
    SceneDef::new("weather-ash", declared::ash),
];
