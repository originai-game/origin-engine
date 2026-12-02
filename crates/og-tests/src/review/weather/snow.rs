//! `weather-snow`: snow falling and lying on the colonnade, kept off the
//! ground under a market stall; `@meshlet` with the stall's roof and posts
//! drawn into the shelter map through the meshlet path.

use crate::registry::GfxScene;
use glam::Vec3;
use og_render::{PhysicalAtmosphere, RenderScene, SurfaceWeather};

/// `weather-snow`: snowfall as og.Weather and og.WeatherState compose it
/// (`crate::stage::sky::add_weather`), on the colonnade at 11:00 under a grey
/// deck, the camera low along the road. Snow lies on what faces up (the
/// road, the column stumps' tops, the stall's roof, the crates' lids) and
/// thins where faces steepen, absent from walls; under the market stall in
/// front of the camera the ground is bare (the weather's shelter map, its
/// top-down depth view of the scene). The flakes fill the view over the
/// frames (`WEATHER_FRAMES`).
pub(super) fn weather_snow(g: &mut GfxScene) -> Result<(), String> {
    g.scene = snowing(false);
    g.frames = crate::stage::sky::WEATHER_FRAMES;
    g.update = Some(crate::stage::clock::tick_update);
    Ok(())
}

/// `weather-snow@meshlet`: the stall's slab and posts as clustered meshes
/// (one level, a cluster per 64 triangles): the meshlet path draws them
/// into the shelter map through a shadow view of its dispatch, and the
/// ground under the roof stays bare as with plain meshes.
pub(super) fn meshlet(g: &mut GfxScene) -> Result<(), String> {
    g.scene = snowing(true);
    Ok(())
}

/// The colonnade in the snow at 11:00, the market stall in front of the
/// camera (`clustered`: its slab and posts through the meshlet path).
fn snowing(clustered: bool) -> RenderScene {
    let mut scene = crate::stage::sky::physical_sky_scene(11.0, PhysicalAtmosphere::EARTH, false);
    scene.atmosphere.clouds = Some(crate::stage::sky::deck_of(0.9, 900.0));
    scene.atmosphere.surface_weather = Some(SurfaceWeather {
        snow: 0.8,
        ..SurfaceWeather::default()
    });
    // Low along the road, the ground under the stall in view.
    scene.frame.camera.position = Vec3::new(1.5, 1.6, 4.0);
    scene.frame.camera.target = Vec3::new(-1.0, 0.2, -30.0);
    crate::stage::square::canopy(&mut scene, clustered);
    crate::stage::sky::add_weather(
        &mut scene,
        og_render::WeatherKind::Snow,
        1.0,
        Vec3::ZERO,
        18.0,
    );
    scene
}
