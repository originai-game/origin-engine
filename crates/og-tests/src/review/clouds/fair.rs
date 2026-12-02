//! Clouds over the colonnade from the ground at noon: og.Clouds' defaults
//! (a fair day), a closed deck of stratocumulus, and storm towers raining.

use crate::registry::GfxScene;
use crate::sky_scenes::{clouded, deck_of, physical_sky_scene};
use glam::Vec2;
use og_render::{CloudKind, CloudLayer, Clouds, PhysicalAtmosphere, RenderScene};

/// `clouds-fair`: og.Clouds' defaults over the colonnade at 12:30, as a
/// game gets them: cumulus two fifths over the sky (a few towering), the
/// altocumulus over them, cirrus streaks high up. The camera stands on the
/// road tilted 19° up: from the land along the horizon, where the far
/// heaps crowd into a bank over the hills, up past the near bases to
/// about 45°. Their shadows lie on the land as baked along the sun
/// (`clouds/shadow.rs`), and the light under them is dimmed by their cover
/// as the runtime dims it (`Clouds::light_scene`).
pub(super) fn fair(g: &mut GfxScene) -> Result<(), String> {
    g.scene = overhead(Clouds::default());
    Ok(())
}

/// `clouds-fair@overcast`: a closed deck of stratocumulus 900 m up and
/// nothing over it: dark cores and light seams under it, the land in its
/// shade, the sun's light dimmed to the deck's.
pub(super) fn overcast(g: &mut GfxScene) -> Result<(), String> {
    g.scene = overhead(deck_of(0.92, 900.0));
    Ok(())
}

/// `clouds-fair@storm`: storm towers (cumulonimbus, near half of the low
/// layer's clouds) among the fair day's cumulus, the wind shearing their
/// anvils downwind, rain falling from their bases in shafts to the ground
/// (`CloudLayer::rain`).
pub(super) fn storm(g: &mut GfxScene) -> Result<(), String> {
    g.scene = overhead(Clouds {
        low: CloudLayer {
            mix_kind: CloudKind::Cumulonimbus,
            mix: 0.45,
            coverage: 0.3,
            wind: Vec2::new(8.0, 3.0),
            rain: 0.7,
            ..CloudLayer::default()
        },
        ..Clouds::default()
    });
    Ok(())
}

/// The colonnade at 12:30 under `clouds`, the camera tilted up to them.
fn overhead(clouds: Clouds) -> RenderScene {
    clouded(
        physical_sky_scene(12.5, PhysicalAtmosphere::EARTH, false),
        clouds,
    )
}
