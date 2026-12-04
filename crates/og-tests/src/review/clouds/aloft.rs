//! Clouds from up in the air: over a low layer, inside a field of towering
//! cumulus, and over storms' anvils.

use super::view::sky_view;
use crate::registry::GfxScene;
use crate::stage::sky::{clouded, physical_sky_scene};
use og_render::{CloudKind, CloudLayer, Clouds, PhysicalAtmosphere};

/// `clouds-aloft`: from 3600 m over the low layer at 15:00, looking down
/// 15° along the colonnade's bearing: a sea of stratus (half of the layer)
/// with cumulus heaps standing out of it, their tops lit, the sea's flat
/// top shaded where the heaps cast on it, the land through its gaps far
/// below: the march from over the layer (clouds_march.wgsl `cloud_shell`,
/// a viewer over the layer's top).
pub(super) fn aloft(g: &mut GfxScene) -> Result<(), String> {
    g.scene = sky_view(
        clouded(
            physical_sky_scene(15.0, PhysicalAtmosphere::EARTH, false),
            low(CloudLayer {
                mix_form: CloudKind::Stratus.form(),
                mix: 0.5,
                coverage: 0.6,
                ..CloudLayer::default()
            }),
        ),
        3600.0,
        -15.0,
    );
    Ok(())
}

/// `clouds-aloft@inside`: 2300 m up inside a field of towering cumulus
/// (congestus) at 14:00, looking 4° up between the towers: the march from
/// a point inside the layer (`cloud_shell` with the viewer between its base
/// and top, clouds_temporal.wgsl's texels for a pixel inside it): the near
/// towers' sides close by, the far ones fading into the layer's own light.
pub(super) fn inside(g: &mut GfxScene) -> Result<(), String> {
    g.scene = sky_view(
        clouded(
            physical_sky_scene(14.0, PhysicalAtmosphere::EARTH, false),
            low(CloudLayer {
                form: CloudKind::Congestus.form(),
                ..CloudLayer::default()
            }),
        ),
        2300.0,
        4.0,
    );
    Ok(())
}

/// `clouds-aloft@anvil`: 16 km over the storm towers of
/// `clouds-fair@storm` at 12:30 (no middle layer or cirrus), looking down
/// 60°: their anvils spread downwind from their tops in wedges, their
/// shadows on the land.
pub(super) fn anvil(g: &mut GfxScene) -> Result<(), String> {
    let mut clouds = super::fair::storm_clouds();
    clouds.middle.coverage = 0.0;
    clouds.high.coverage = 0.0;
    g.scene = sky_view(
        clouded(
            physical_sky_scene(12.5, PhysicalAtmosphere::EARTH, false),
            clouds,
        ),
        16000.0,
        -60.0,
    );
    Ok(())
}

/// og.Clouds' defaults with `low` for the low layer.
fn low(low: CloudLayer) -> Clouds {
    Clouds {
        low,
        ..Clouds::default()
    }
}
