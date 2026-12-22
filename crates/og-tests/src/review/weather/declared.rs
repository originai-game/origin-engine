//! `weather-hail`, `weather-ash`: weathers no kind of og.Weather names,
//! declared in numbers alone (`og_render::WeatherForm`: their facts;
//! `og_render::WeatherBody`: their deck, air and what falls), over the
//! colonnade at intensity 1 with no og.Clouds, no og.Wind and no og.Fog.

use super::kinds::colonnade;
use crate::registry::GfxScene;
use crate::stage::sky::{WEATHER_FRAMES, add_weather_of};
use glam::Vec3;
use og_render::{
    CloudForm, CloudKind, ParticleNoise, SurfaceWeather, WeatherAir, WeatherBody, WeatherDeck,
    WeatherFall, WeatherForm,
};

/// `weather-hail`: a hailstorm at 15:00. Ten millimetres of water an hour
/// as stones about a centimetre across, falling 11 m/s on a gusty 8 m/s
/// wind from a deck of towers of the scene's own form (congestus grown to
/// 7 km under a small anvil), lightning three times a minute, 3 km to see;
/// the stones melt where they land, so the stone is wet.
pub(super) fn hail(g: &mut GfxScene) -> Result<(), String> {
    let form = WeatherForm {
        id: 100,
        cover: 1.0,
        haze: 0.0,
        murk: 0.3,
        precipitation: 10.0,
        growth: 2.0,
        wind: 8.0,
        gust: 0.8,
        lightning: 3.0,
        fall: Some(og_env::weather::Fall {
            // Stones are few and large: they hide far less than rain of
            // the same water.
            veil: 0.1,
            veil_power: 0.7,
            wet: 1.0,
            snow: 0.0,
            dust: 0.0,
        }),
    };
    let towers = CloudForm {
        height: 7000.0,
        anvil: 0.5,
        density: 1.3,
        ..CloudKind::Congestus.form()
    };
    let body = WeatherBody {
        deck: Some(WeatherDeck {
            form: towers,
            base: 900.0,
            thickness: 9000.0,
            density: 0.05,
            veil: Some(CloudKind::Altostratus.form()),
        }),
        towers: Some(CloudKind::Cumulonimbus.form()),
        air: WeatherAir {
            albedo: Vec3::new(0.9, 0.91, 0.93),
            phase: 0.7,
            ground: 0.0,
            depth: 0.0,
            sky: 0.6,
            patches: 0.4,
            patch_size: 50.0,
        },
        fall: Some(WeatherFall {
            count: 6.0,
            count_power: 1.0,
            reach: 14.0,
            speed: 11.0,
            speed_power: 0.1,
            slab: 0.0,
            drag: 1.0,
            size: [0.008, 0.016],
            size_power: 0.2,
            color: [0.96, 0.97, 1.0, 0.95],
            fade: [0.05, 0.95],
            noise: ParticleNoise::default(),
            phase: 0.4,
            // A stone is a pellet, not a streak: a short exposure's.
            streak: 1.0 / 240.0,
            life: 3.0,
        }),
    };
    let mut scene = colonnade(
        15.0,
        SurfaceWeather {
            wetness: 0.8,
            puddles: 0.2,
            ..SurfaceWeather::default()
        },
    );
    add_weather_of(&mut scene, &form, &body, 1.0, Vec3::ZERO, 18.0);
    g.scene = scene;
    g.frames = WEATHER_FRAMES;
    g.update = Some(crate::stage::clock::tick_update);
    Ok(())
}

/// `weather-ash`: an ash fall at 13:00. Nothing precipitates: the air
/// itself is the weather, 1.2 km to see through a dark grey-brown murk
/// that takes most of the light it scatters, and its flakes are as many as
/// the air is thick, drifting down 0.7 m/s on a light wind under a pall of
/// the scene's own form of cloud (a deep, wispy sheet); the ash lies grey
/// on what faces up, as dust does.
pub(super) fn ash(g: &mut GfxScene) -> Result<(), String> {
    let form = WeatherForm {
        id: 101,
        cover: 1.0,
        haze: 0.0,
        murk: 2.5,
        precipitation: 0.0,
        growth: 1.0,
        wind: 1.5,
        gust: 0.2,
        lightning: 0.0,
        fall: Some(og_env::weather::Fall {
            veil: 0.0,
            veil_power: 1.0,
            wet: 0.0,
            snow: 0.0,
            dust: 1.0,
        }),
    };
    let pall = CloudForm {
        height: 1800.0,
        density: 1.3,
        wisps: 0.9,
        waves: 0.2,
        ..CloudKind::Stratus.form()
    };
    let body = WeatherBody {
        deck: Some(WeatherDeck {
            form: pall,
            base: 800.0,
            thickness: 2500.0,
            density: 0.08,
            veil: None,
        }),
        towers: None,
        air: WeatherAir {
            albedo: Vec3::new(0.42, 0.4, 0.38),
            phase: 0.5,
            ground: 0.2,
            depth: 200.0,
            sky: 0.95,
            patches: 0.5,
            patch_size: 60.0,
        },
        fall: Some(WeatherFall {
            count: 1.2,
            count_power: 1.0,
            reach: 0.0,
            speed: 0.7,
            speed_power: 0.0,
            slab: 0.0,
            drag: 0.8,
            size: [0.012, 0.035],
            size_power: 0.0,
            color: [0.4, 0.39, 0.38, 0.9],
            fade: [0.1, 0.85],
            noise: ParticleNoise {
                strength: 1.0,
                frequency: 0.4,
                scroll: 0.2,
            },
            phase: 0.2,
            streak: 0.0,
            life: 7.0,
        }),
    };
    let mut scene = colonnade(
        13.0,
        SurfaceWeather {
            dust: 0.7,
            dust_color: Vec3::new(0.3, 0.3, 0.31),
            ..SurfaceWeather::default()
        },
    );
    add_weather_of(&mut scene, &form, &body, 1.0, Vec3::ZERO, 18.0);
    g.scene = scene;
    g.frames = WEATHER_FRAMES;
    g.update = Some(crate::stage::clock::tick_update);
    Ok(())
}
