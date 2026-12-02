//! Clouds over the colonnade from the ground at noon: og.Clouds' defaults
//! (a fair day), a closed deck of stratocumulus, and storm towers raining.

use super::view::sky_view;
use crate::registry::GfxScene;
use crate::stage::colonnade::WEST;
use crate::stage::sky::{clouded, deck_of, physical_sky_scene};
use glam::{Vec2, Vec3};
use og_render::{CloudKind, CloudLayer, Clouds, PhysicalAtmosphere, Projection, RenderScene};

/// `clouds-fair`: og.Clouds' defaults over the colonnade at 12:30, as a
/// game gets them: cumulus two fifths over the sky (a few towering), the
/// altocumulus over them, cirrus streaks high up. The camera stands 14 m
/// over the road looking west 12° up, over the plain to the open horizon:
/// the frame runs from the land (its lower third) past the horizon, where
/// the far heaps crowd into a bank, to the near bases 37° up. Their
/// shadows lie on the land as baked along the sun (`clouds/shadow.rs`),
/// and the light under them is dimmed by their cover as the runtime dims
/// it (`Clouds::light_scene`).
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
/// (`CloudLayer::rain`). Seen level from 6 km up at 15:00 through a 45°
/// lens, so a storm's base, tower and flat-topped anvil stand in one frame
/// and its rain shafts reach the ground under it.
pub(super) fn storm(g: &mut GfxScene) -> Result<(), String> {
    let mut scene = clouded(
        physical_sky_scene(15.0, PhysicalAtmosphere::EARTH, false),
        Clouds {
            low: CloudLayer {
                mix_kind: CloudKind::Cumulonimbus,
                mix: 0.45,
                coverage: 0.3,
                wind: Vec2::new(8.0, 3.0),
                rain: 0.7,
                ..CloudLayer::default()
            },
            ..Clouds::default()
        },
    );
    scene.frame.camera.projection = Projection::Perspective {
        fov_y_degrees: 45.0,
    };
    g.scene = sky_view(scene, 6000.0, 4.0);
    Ok(())
}

/// The colonnade at 12:30 under `clouds`, seen from 14 m over the road
/// looking west 12° up, over the plain to the open horizon.
fn overhead(clouds: Clouds) -> RenderScene {
    let mut scene = clouded(
        physical_sky_scene(12.5, PhysicalAtmosphere::EARTH, false),
        clouds,
    );
    let camera = &mut scene.frame.camera;
    camera.target = camera.position + Vec3::new(WEST.x, 0.0, WEST.y);
    sky_view(scene, 14.0, 12.0)
}
