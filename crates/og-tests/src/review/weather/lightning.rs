//! `weather-lightning`: a lightning strike over the colonnade in a
//! thunderstorm at night.

use crate::registry::GfxScene;

/// `weather-lightning`: `og_render::add_lightning` on the wet colonnade in
/// og.Weather's storm at 22:30 (its own deck, no og.Clouds), 0.03 s after
/// a strike 300 m down the way over the arch at its end: the bolt's
/// ribbons standing in the vista between the rows, the channel's light on
/// the stone faces towards the camera, the deck lit from inside
/// (`Clouds.flash`) and its glowing underside lighting the land. After the
/// frame the storm goes on (`og-gfx --sequence`): the double flash, the
/// bolt dying and a new strike every two thirds of a second
/// (`crate::stage::sky::storm_update`).
pub(super) fn weather_lightning(g: &mut GfxScene) -> Result<(), String> {
    g.scene = crate::stage::sky::storm();
    g.frames = crate::stage::sky::WEATHER_FRAMES;
    g.update = Some(crate::stage::sky::storm_update);
    Ok(())
}
