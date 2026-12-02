//! The clouds' shafts through the air (aerial.wgsl `air_shafts` and the
//! shadowed march of `air_along`): the colonnade late in the afternoon,
//! facing the low sun under the default fair-weather cumulus, so the
//! clouds round the sun cast their shadows and their gaps' light through
//! the kilometres of air under them.

use crate::registry::GfxScene;
use crate::stage::sky::{clouded, physical_sky_scene};
use og_render::{Clouds, PhysicalAtmosphere, QualityPreset, RenderScene};

/// `sky-shafts`: 17:15 facing the sun some ten degrees up, the camera
/// tilted to the clouds (`clouded`), engine defaults throughout: the
/// shafts fan out from the sun through the gaps in the cumulus, the air in
/// the clouds' shadows darker between them.
pub(super) fn shafts(g: &mut GfxScene) -> Result<(), String> {
    g.scene = shafts_scene();
    Ok(())
}

/// `sky-shafts@low`: the same at the sky's low quality, which marches no
/// shafts against the sky (the air in front of the scene keeps its
/// shadowed march).
pub(super) fn low(g: &mut GfxScene) -> Result<(), String> {
    let mut scene = shafts_scene();
    scene.frame.quality.sky = QualityPreset::Low;
    g.scene = scene;
    Ok(())
}

fn shafts_scene() -> RenderScene {
    clouded(
        physical_sky_scene(17.25, PhysicalAtmosphere::EARTH, true),
        Clouds::default(),
    )
}
