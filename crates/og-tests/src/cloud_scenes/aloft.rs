//! Cloudscapes from up in the air, og.Clouds' defaults unless the intent
//! names a cover or a kind: over broken cumulus, inside a field of towering
//! cumulus, and over a sea of stratus.

use super::sky_view;
use crate::sky_scenes::{clouded, physical_sky_scene};
use og_render::{CloudKind, CloudLayer, Clouds, PhysicalAtmosphere, RenderScene};

/// Clouds whose low layer is `low`, the rest as the defaults.
fn under(low: CloudLayer) -> Clouds {
    Clouds {
        low,
        ..Clouds::default()
    }
}

/// The scene called `name` of this theme, if it is one.
pub(super) fn scene(name: &str) -> Option<RenderScene> {
    let earth = PhysicalAtmosphere::EARTH;
    Some(match name {
        // Over broken cumulus from 3600 m, looking down 15 degrees.
        "cloudscape-aloft" => sky_view(
            clouded(
                physical_sky_scene(15.0, earth, false),
                under(CloudLayer {
                    coverage: 0.55,
                    ..CloudLayer::default()
                }),
            ),
            3600.0,
            -15.0,
        ),
        // Inside a field of towering cumulus 2300 m up, between the towers.
        "cloudscape-inside" => sky_view(
            clouded(
                physical_sky_scene(14.0, earth, false),
                under(CloudLayer {
                    kind: CloudKind::Congestus,
                    ..CloudLayer::default()
                }),
            ),
            2300.0,
            4.0,
        ),
        // Over a sea of stratus from 2400 m.
        "cloudscape-stratus" => sky_view(
            clouded(
                physical_sky_scene(15.0, earth, false),
                under(CloudLayer {
                    kind: CloudKind::Stratus,
                    mix: 0.0,
                    coverage: 0.9,
                    ..CloudLayer::default()
                }),
            ),
            2400.0,
            -8.0,
        ),
        _ => return None,
    })
}
