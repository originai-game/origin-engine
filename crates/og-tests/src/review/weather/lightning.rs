//! `weather-lightning`: a lightning strike over the colonnade in the rain
//! at night.

use crate::registry::GfxScene;

/// `weather-lightning`: `og_render::add_lightning` on the wet colonnade in
/// the rain at 22:30, 0.03 s after a strike 300 m down the way over the
/// arch at its end: the bolt's ribbons standing in the vista between the
/// rows, its 600 m point light on the stone faces towards the camera, the
/// deck lit from inside (`Clouds.flash`). After the frame the storm goes
/// on (`og-gfx --sequence`): the double flash, the bolt dying and a new
/// strike every two thirds of a second (`sky_scenes::storm_update`).
pub(super) fn weather_lightning(g: &mut GfxScene) -> Result<(), String> {
    g.scene = crate::sky_scenes::storm(true);
    g.frames = crate::atmo_scenes::WEATHER_FRAMES;
    g.update = Some(crate::sky_scenes::storm_update);
    Ok(())
}
