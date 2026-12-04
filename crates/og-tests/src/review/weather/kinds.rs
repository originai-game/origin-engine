//! `weather-overcast`, `weather-drizzle`, `weather-blizzard`: kinds of
//! og.Weather over the colonnade as a game names them, at intensity 1 with
//! no overrides, no og.Clouds, no og.Wind and no og.Fog: the deck, the
//! air, the wind and what falls are the weather's own.

use crate::registry::GfxScene;
use crate::stage::sky::{WEATHER_FRAMES, add_weather, physical_sky_scene};
use glam::Vec3;
use og_render::{PhysicalAtmosphere, RenderScene, SurfaceWeather, WeatherKind};

/// The colonnade at `hours` under `kind`, what lies on it `lying`, the
/// camera low along the road with the deck in view.
fn colonnade_under(kind: WeatherKind, hours: f32, lying: SurfaceWeather) -> RenderScene {
    let mut scene = colonnade(hours, lying);
    add_weather(&mut scene, kind, 1.0, Vec3::ZERO, 18.0);
    scene
}

/// The colonnade at `hours`, what lies on it `lying`, the camera low along
/// the road with the sky in view: no weather yet.
pub(super) fn colonnade(hours: f32, lying: SurfaceWeather) -> RenderScene {
    let mut scene = physical_sky_scene(hours, PhysicalAtmosphere::EARTH, false);
    scene.atmosphere.surface_weather = Some(lying);
    scene.frame.camera.position = Vec3::new(1.5, 1.6, 4.0);
    scene.frame.camera.target = Vec3::new(-1.0, 5.0, -30.0);
    scene
}

/// `weather-overcast`: a closed stratus deck at 11:00: no sun, the light
/// flat and shadowless, the distance greying out at 10 km.
pub(super) fn overcast(g: &mut GfxScene) -> Result<(), String> {
    g.scene = colonnade_under(WeatherKind::Overcast, 11.0, SurfaceWeather::default());
    g.frames = WEATHER_FRAMES;
    g.update = Some(crate::stage::clock::tick_update);
    Ok(())
}

/// `weather-drizzle`: drizzle at 14:00 under a low stratus deck: the fine
/// drops a few metres round the camera drifting on the air more than
/// falling, the far end of the colonnade misting out, the stone damp.
pub(super) fn drizzle(g: &mut GfxScene) -> Result<(), String> {
    g.scene = colonnade_under(
        WeatherKind::Drizzle,
        14.0,
        SurfaceWeather {
            wetness: 0.7,
            ..SurfaceWeather::default()
        },
    );
    g.frames = WEATHER_FRAMES;
    g.update = Some(crate::stage::clock::tick_update);
    Ok(())
}

/// `weather-blizzard`: a blizzard at 13:00: fine snow flying level on its
/// 15 m/s gale, the colonnade gone white 200 m down the way, snow lying.
pub(super) fn blizzard(g: &mut GfxScene) -> Result<(), String> {
    g.scene = colonnade_under(
        WeatherKind::Blizzard,
        13.0,
        SurfaceWeather {
            snow: 0.9,
            ..SurfaceWeather::default()
        },
    );
    g.frames = WEATHER_FRAMES;
    g.update = Some(crate::stage::clock::tick_update);
    Ok(())
}
