//! The aurora over the colonnade on a clear moonless night under the
//! physical sky: a substorm's breakup, and two quiet arcs.

use crate::registry::GfxScene;
use crate::stage::colonnade::{colonnade, colonnade_camera};
use crate::stage::light::physical_look;
use glam::Vec3;
use og_render::{Aurora, PhysicalAtmosphere, RenderScene, day_night};

/// `sky-aurora`: a substorm's breakup of soft electrons 200 km out
/// (activity 0.95, energy 0.9: red tops over the green): seen from the
/// side its curtains stand as rays over the hills, fold over each other
/// and fill the sky above the colonnade, the camera tilted 19° up to them.
/// The land lies in the sky's light as drawn, the aurora's with it.
pub(super) fn aurora(g: &mut GfxScene) -> Result<(), String> {
    g.scene = auroral(
        Aurora {
            activity: 0.95,
            energy: 0.9,
            intensity: 1.5,
            distance: 200_000.0,
            ..Aurora::default()
        },
        14.0,
    );
    Ok(())
}

/// `sky-aurora@arcs`: two quiet, faintly rayed arcs 280 and 480 km out:
/// far enough that a nearly level camera (tilted 13° up) holds the nearer
/// over the colonnade and the farther low over the hills.
pub(super) fn arcs(g: &mut GfxScene) -> Result<(), String> {
    g.scene = auroral(
        Aurora {
            activity: 0.3,
            intensity: 1.6,
            curtains: 2,
            distance: 280_000.0,
            spread: 200_000.0,
            ..Aurora::default()
        },
        9.0,
    );
    Ok(())
}

/// The colonnade at 23:30 at new moon (no disc, no moonlight) under
/// Earth's physical sky and `aurora` (its arcs out along -z, where the
/// camera looks down the road), the camera's target 44 m out raised by
/// `lift` metres.
fn auroral(aurora: Aurora, lift: f32) -> RenderScene {
    let mut scene = RenderScene::new();
    colonnade(&mut scene);
    let look = day_night(23.5, 25.0, 70.0)
        .with_moon(0.0, 0.0)
        .with_atmosphere(&PhysicalAtmosphere::EARTH);
    physical_look(&mut scene, look);
    scene.frame.camera = colonnade_camera();
    scene.frame.camera.target += Vec3::Y * lift;
    scene.atmosphere.aurora = Some(aurora);
    scene
}
