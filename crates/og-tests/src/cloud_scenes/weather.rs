//! Weather's cloudscapes from the ground: an overcast of stratocumulus,
//! broken stratocumulus, storm towers with their anvils far off, and
//! nimbostratus with its rain shafts. Each sets only its kind of cloud,
//! its cover, its rain and its wind; the rest is og.Clouds' defaults.

use super::sky_view;
use crate::sky_scenes::{clouded, physical_light_under, physical_sky_scene};
use glam::{Vec2, Vec3};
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
        // A closed deck of stratocumulus at noon: dark cores and light seams.
        "cloudscape-overcast" => sky_view(
            clouded(
                physical_sky_scene(13.0, earth, false),
                under(CloudLayer {
                    kind: CloudKind::Stratocumulus,
                    mix: 0.0,
                    coverage: 0.92,
                    ..CloudLayer::default()
                }),
            ),
            14.0,
            20.0,
        ),
        // A broken sheet of stratocumulus in the middle of the morning.
        "cloudscape-stratocumulus" => sky_view(
            clouded(
                physical_sky_scene(10.0, earth, false),
                under(CloudLayer {
                    kind: CloudKind::Stratocumulus,
                    mix: 0.0,
                    coverage: 0.7,
                    ..CloudLayer::default()
                }),
            ),
            14.0,
            24.0,
        ),
        // Storm towers among fair cumulus, far off over the hills, their
        // anvils streaming downwind and rain falling from them; the sun 40
        // degrees up behind the camera's right shoulder.
        "cloudscape-cumulonimbus" => sky_view(
            clouded(
                {
                    let mut scene = physical_sky_scene(12.5, earth, false);
                    let camera = scene.frame.camera;
                    let view = camera.target - camera.position;
                    let back = -Vec3::new(view.x, 0.0, view.z).normalize_or(Vec3::Z);
                    let side = Vec3::new(-back.z, 0.0, back.x);
                    let level = (back * 0.87 + side * 0.5).normalize();
                    physical_light_under(&mut scene, level * 0.766 + Vec3::Y * 0.643);
                    scene
                },
                under(CloudLayer {
                    mix_kind: CloudKind::Cumulonimbus,
                    mix: 0.45,
                    coverage: 0.3,
                    wind: Vec2::new(8.0, 3.0),
                    rain: 0.7,
                    ..CloudLayer::default()
                }),
            ),
            14.0,
            16.0,
        ),
        // A nimbostratus deck over the plain, rain falling from it in
        // shafts slanted by the wind to the horizon.
        "cloudscape-nimbostratus" => sky_view(
            clouded(
                physical_sky_scene(14.0, earth, true),
                under(CloudLayer {
                    kind: CloudKind::Nimbostratus,
                    coverage: 0.85,
                    wind: Vec2::new(6.0, 2.0),
                    rain: 0.8,
                    ..CloudLayer::default()
                }),
            ),
            14.0,
            6.0,
        ),
        _ => return None,
    })
}
