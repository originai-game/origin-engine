//! Fair days' cloudscapes from the ground, every one og.Clouds' defaults
//! (cumulus two fifths over the sky, a few towering, altocumulus over them,
//! cirrus high up) unless its intent is another cover or kind: at noon
//! looking up and away from the sun, straight up under the noon sun, into
//! the sun, along the horizon, a scattered sky, into a sunset, a
//! cirrostratus veil with its halo, a sunset of every layer, and the fair
//! day by moonlight.

use super::sky_view;
use crate::sky_scenes::{clouded, moon_sky_scene, physical_sky_scene};
use og_render::{CirrusKind, CirrusLayer, CloudLayer, Clouds, PhysicalAtmosphere, RenderScene};

/// The scene called `name` of this theme, if it is one.
pub(super) fn scene(name: &str) -> Option<RenderScene> {
    let earth = PhysicalAtmosphere::EARTH;
    let fair = Clouds::default;
    Some(match name {
        "cloudscape-noon" => sky_view(
            clouded(physical_sky_scene(12.5, earth, false), fair()),
            14.0,
            26.0,
        ),
        // Straight up at the bases under the noon sun.
        "cloudscape-overhead" => sky_view(
            clouded(physical_sky_scene(12.5, earth, false), fair()),
            14.0,
            80.0,
        ),
        // Into the afternoon sun.
        "cloudscape-backlit" => sky_view(
            clouded(physical_sky_scene(15.0, earth, true), fair()),
            14.0,
            25.0,
        ),
        // Level along the horizon at noon.
        "cloudscape-horizon" => sky_view(
            clouded(physical_sky_scene(12.5, earth, false), fair()),
            14.0,
            3.0,
        ),
        // A fair sky a fifth covered: cumulus apart.
        "cloudscape-scattered" => sky_view(
            clouded(
                physical_sky_scene(12.5, earth, false),
                Clouds {
                    low: CloudLayer {
                        coverage: 0.2,
                        ..CloudLayer::default()
                    },
                    ..fair()
                },
            ),
            14.0,
            26.0,
        ),
        "cloudscape-sunset" => sky_view(
            clouded(physical_sky_scene(17.7, earth, true), fair()),
            14.0,
            12.0,
        ),
        // A veil of cirrostratus over the afternoon sun, the 22-degree halo
        // round it.
        "cloudscape-halo" => {
            let scene = physical_sky_scene(15.3, earth, true);
            let elevation = scene
                .lighting
                .environment
                .sky
                .sun_direction
                .y
                .asin()
                .to_degrees();
            sky_view(
                clouded(
                    scene,
                    Clouds {
                        high: CirrusLayer {
                            kind: CirrusKind::Cirrostratus,
                            coverage: 0.9,
                            ..CirrusLayer::default()
                        },
                        ..fair()
                    },
                ),
                14.0,
                elevation - 6.0,
            )
        }
        // A sunset of every layer, the middle and high ones broad.
        "cloudscape-layers-sunset" => sky_view(
            clouded(
                physical_sky_scene(17.8, earth, true),
                Clouds {
                    middle: CloudLayer {
                        coverage: 0.55,
                        ..CloudLayer::middle()
                    },
                    high: CirrusLayer {
                        coverage: 0.55,
                        ..CirrusLayer::default()
                    },
                    ..fair()
                },
            ),
            14.0,
            15.0,
        ),
        "cloudscape-night" => {
            let mut scene = clouded(moon_sky_scene(1.6, 0.5), fair());
            scene.frame.camera.far = 100_000.0;
            scene
        }
        _ => return None,
    })
}
