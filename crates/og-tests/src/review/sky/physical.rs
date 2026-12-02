//! The physical sky (`DayNightLook::with_atmosphere`, the sky scattered
//! through the air) over the colonnade: at noon, into the setting sun, in
//! the twilight after it, and into the afternoon sun through hazy air.

use crate::registry::GfxScene;
use crate::sky_scenes::physical_sky_scene;
use og_render::PhysicalAtmosphere;

/// `sky-physical`: the colonnade at 12:30 under Earth's air, looking down
/// the road: the scattered blue deepening up from a pale horizon, the
/// distance (the arch, the hills, the far pines) fading into the air's
/// own light, the sun high behind the frame's top.
pub(super) fn physical(g: &mut GfxScene) -> Result<(), String> {
    g.scene = physical_sky_scene(12.5, PhysicalAtmosphere::EARTH, false);
    Ok(())
}

/// `sky-physical@sunset`: 17:51 facing the setting sun (the camera turned
/// to its bearing, as the low sun is the subject): the disc reddened by the
/// air it crosses, the horizon's glow round it, the land in its light.
pub(super) fn sunset(g: &mut GfxScene) -> Result<(), String> {
    g.scene = physical_sky_scene(17.85, PhysicalAtmosphere::EARTH, true);
    Ok(())
}

/// `sky-physical@twilight`: 18:27 facing where the sun has set, the sky's
/// light ten stops below noon's: the afterglow over the west, the eye
/// adapted to the shade (`DayNightLook::adaptation`).
pub(super) fn twilight(g: &mut GfxScene) -> Result<(), String> {
    g.scene = physical_sky_scene(18.45, PhysicalAtmosphere::EARTH, true);
    Ok(())
}

/// `sky-physical@hazy`: 15:30 facing the sun through air of eight times
/// Earth's aerosol (its Mie scattering and absorption): a pale sky, a wide
/// bright aureole round the sun and the distance whitened.
pub(super) fn hazy(g: &mut GfxScene) -> Result<(), String> {
    let earth = PhysicalAtmosphere::EARTH;
    let air = PhysicalAtmosphere {
        mie: earth.mie * 8.0,
        mie_absorption: earth.mie_absorption * 8.0,
        ..earth
    };
    g.scene = physical_sky_scene(15.5, air, true);
    Ok(())
}
