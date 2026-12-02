//! Clouds under the gradient sky.

use crate::registry::GfxScene;
use crate::review::sky::gradient::day_night_scene;
use crate::stage::sky::clouded;
use og_render::Clouds;

/// `clouds-gradient`: og.Clouds' defaults over the colonnade at 10:30
/// under the gradient (not the physical) sky, the camera tilted up to
/// them: keyed by the scene's directional light (`Clouds::key_direction`
/// under any sky but the physical one) and lit by the gradient's sky.
pub(super) fn gradient(g: &mut GfxScene) -> Result<(), String> {
    g.scene = clouded(day_night_scene(10.5), Clouds::default());
    Ok(())
}
