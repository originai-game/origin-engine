//! og.Fog under the sky over the colonnade: a lit medium, by day and at
//! dusk.

use crate::registry::GfxScene;
use crate::stage::sky::physical_sky_scene;
use og_render::{Fog, PhysicalAtmosphere, RenderScene};

/// `sky-fog`: the colonnade at 10:30 in a fog seeing some 250 m (its
/// default albedo, a water mist), thicker near the ground (a metre deep,
/// 60 m to see through): the columns fade down the road into the fog's
/// light, the arch at its end and the hills gone into it, and a third of
/// it veils the sky over them.
pub(super) fn fog(g: &mut GfxScene) -> Result<(), String> {
    g.scene = fogged(10.5);
    Ok(())
}

/// `sky-fog@dusk`: the same fog at 18:12, the sun low over the west: the
/// fog lit by the low sun and the sky, dimmer and warmer, darker than the
/// sky behind it.
pub(super) fn dusk(g: &mut GfxScene) -> Result<(), String> {
    g.scene = fogged(18.2);
    Ok(())
}

/// The colonnade at `hours` in the fog `sky-fog` is about.
fn fogged(hours: f32) -> RenderScene {
    let mut scene = physical_sky_scene(hours, PhysicalAtmosphere::EARTH, false);
    scene.atmosphere.fog = Some(Fog {
        density: Fog::per_metre(250.0),
        start: 8.0,
        height_density: Fog::per_metre(60.0),
        falloff: 0.8,
        sky: 0.35,
        ..Default::default()
    });
    scene
}
