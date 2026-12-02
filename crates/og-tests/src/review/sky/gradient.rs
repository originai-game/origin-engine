//! The gradient sky (og.DayNight's palettes, `SkyLook` without
//! `physical`) over the colonnade: a day in distance and height fog, the
//! same fog at dusk, and the night with its stars and a moon.

use crate::registry::GfxScene;
use crate::stage::colonnade::{colonnade, colonnade_camera};
use glam::Vec3;
use og_render::{
    Background, DayNightLook, Environment, Fog, ProceduralSky, RenderScene, day_night,
};

/// `sky-gradient-fog`: the colonnade at 10:30 under the gradient sky in
/// fog of its horizon's colour, uniform from 8 m out (0.012/m) and thicker
/// near the ground (0.05/m falling off over about a metre): the columns
/// fade down the road, the arch at its end and the hills are gone into it,
/// and a third of it veils the sky over them.
pub(super) fn fog(g: &mut GfxScene) -> Result<(), String> {
    g.scene = fogged(10.5);
    Ok(())
}

/// `sky-gradient-fog@dusk`: the same fog at 18:12, the sun low over the
/// west: the gradient's golden palette in the sky and in the fog.
pub(super) fn dusk(g: &mut GfxScene) -> Result<(), String> {
    g.scene = fogged(18.2);
    Ok(())
}

/// `sky-gradient-night`: the colonnade at 23:00 under the gradient night:
/// its stars, and a waxing gibbous moon (phase 0.35) up and right of the
/// view down the road, drawn 2.4° across so its phase reads (the real moon
/// is a tenth of that), lighting the land from where it hangs as
/// og.DayNight's moonlight (`DayNightLook::with_moon`).
pub(super) fn night(g: &mut GfxScene) -> Result<(), String> {
    let camera = colonnade_camera();
    let forward = (camera.target - camera.position).normalize();
    let right = forward.cross(Vec3::Y).normalize();
    let mut look = clock(23.0);
    look.sky.moon_direction = (forward + Vec3::Y * 0.24 + right * 0.18).normalize();
    g.scene = gradient_scene(look.with_moon(2.4, 0.35));
    Ok(())
}

/// The day-night look at `hours` on the colonnade's sun path (tilted 25°,
/// rising at 70°: it sets over the open west).
fn clock(hours: f32) -> DayNightLook {
    day_night(hours, 25.0, 70.0)
}

/// The colonnade at `hours` under the gradient sky.
pub(crate) fn day_night_scene(hours: f32) -> RenderScene {
    gradient_scene(clock(hours))
}

/// The colonnade under `look`'s gradient sky: its key light, the sky drawn
/// and lighting the land at the look's ambient.
fn gradient_scene(look: DayNightLook) -> RenderScene {
    let mut scene = RenderScene::new();
    colonnade(&mut scene);
    scene.lighting.light = look.key();
    scene.lighting.environment = Environment {
        sky: ProceduralSky {
            sun_direction: look.sun_direction,
            sun_color: look.sun_color,
            look: Some(look.sky),
        },
        intensity: look.ambient,
        background: Background::Procedural {
            sun_direction: look.sun_direction,
            sun_color: look.sun_color,
        },
        ..Environment::default()
    };
    scene.atmosphere.adaptation = look.adaptation;
    scene.frame.camera = colonnade_camera();
    scene
}

/// The colonnade at `hours` in the fog `sky-gradient-fog` is about.
fn fogged(hours: f32) -> RenderScene {
    let look = clock(hours);
    let mut scene = gradient_scene(look);
    scene.atmosphere.fog = Some(Fog {
        color: look.fog_color,
        density: 0.012,
        start: 8.0,
        height_density: 0.05,
        height: 0.0,
        falloff: 0.8,
        sky: 0.35,
        ..Default::default()
    });
    scene
}
