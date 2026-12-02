//! `stylise-toon`: the per-material stylised fields of `StandardMaterial`.

use super::sets::toon_square;
use crate::registry::GfxScene;

/// The per-material stylised fields and the post outline, end to end:
/// the market corner ([`toon_square`]) with every material toon through a
/// four-band `gradientMap`, a rim and a hull outline (`outlineWidth`); the
/// barrel by the stall right of centre flashed white (`flash`); the
/// trickster left of centre half gone through a glowing blue `dissolve`;
/// the gold ring pickup in the foreground; and the post `Outline` over the
/// whole frame. Every outline goes through the one JFA outline pass.
pub(super) fn toon(g: &mut GfxScene) -> Result<(), String> {
    g.scene = toon_square()?;
    Ok(())
}
