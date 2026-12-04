//! Clouds into the setting sun: every layer lit from behind, and the high
//! sheet a veil of cirrostratus with its halo.

use crate::registry::GfxScene;
use crate::stage::sky::{clouded, physical_sky_scene};
use og_render::{CirrusKind, CirrusLayer, CloudLayer, Clouds, PhysicalAtmosphere};

/// `clouds-sunset`: the colonnade at 17:42 facing the low sun under all
/// three layers, the camera tilted up to them. Fair cumulus low, lit from
/// behind: dark bodies with bright rims where the light scatters forward
/// through their edges. Altocumulus over half the sky in the middle, its
/// undersides coloured by the sunset. High up a veil of cirrostratus
/// (some fibres of cirrus in it) that draws the 22° halo round the sun
/// (clouds_cirrus.wgsl).
pub(super) fn sunset(g: &mut GfxScene) -> Result<(), String> {
    g.scene = clouded(
        physical_sky_scene(17.7, PhysicalAtmosphere::EARTH, true),
        Clouds {
            low: CloudLayer {
                coverage: 0.5,
                ..CloudLayer::default()
            },
            middle: CloudLayer {
                coverage: 0.55,
                ..CloudLayer::middle()
            },
            high: CirrusLayer {
                form: CirrusKind::Cirrostratus.form(),
                mix_form: CirrusKind::Cirrus.form(),
                coverage: 0.8,
                ..CirrusLayer::default()
            },
            ..Clouds::default()
        },
    );
    Ok(())
}
