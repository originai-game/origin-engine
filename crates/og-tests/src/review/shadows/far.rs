//! The sun's shadow past its cascades: the far static view.

use crate::registry::GfxScene;
use crate::stage::kit;
use crate::stage::light::physical_light_under;
use glam::Vec3;
use og_render::{Camera, RenderScene};

/// `shadows-far`: a grass plain in the late afternoon under the default
/// shadow distance (200 m), seen from 60 m up, with townhouses and
/// watchtowers standing from 120 m to 960 m down it and the sun 20° up on
/// the right throwing their shadows across the grass to the left. The near
/// ones shade in the
/// cascades; past 200 m every building keeps its shadow, from the far
/// static view (a 2 km square of the static casters round the camera,
/// coarser, drawn once), with no seam where the cascades hand over.
pub(super) fn far(g: &mut GfxScene) -> Result<(), String> {
    let mut scene = RenderScene::new();
    kit::ground(&mut scene, "grass", 3000.0, 6.0);
    physical_light_under(&mut scene, Vec3::new(0.9, 0.36, 0.25));
    let house = kit::prop(&mut scene, "townhouse");
    let tower = kit::prop(&mut scene, "watchtower");
    for (k, (x, z)) in [
        (-14.0f32, -60.0f32),
        (22.0, -110.0),
        (-30.0, -170.0),
        (12.0, -240.0),
        (-46.0, -300.0),
        (40.0, -380.0),
        (-20.0, -460.0),
        (70.0, -560.0),
        (-80.0, -660.0),
        (20.0, -780.0),
        (-40.0, -900.0),
    ]
    .into_iter()
    .enumerate()
    {
        let yaw = 0.4 + k as f32 * 0.9;
        if k % 2 == 0 {
            house.place(&mut scene, Vec3::new(x, 0.0, z), yaw, 16.0);
        } else {
            tower.place(&mut scene, Vec3::new(x, 0.0, z), yaw, 28.0);
        }
    }
    scene.frame.camera = Camera {
        position: Vec3::new(30.0, 60.0, 60.0),
        target: Vec3::new(-10.0, 0.0, -380.0),
        far: 2500.0,
        ..Default::default()
    };
    g.scene = scene;
    Ok(())
}

/// `shadows-far@off`: without the far static view (the low preset's), the
/// shadows end at the shadow distance.
pub(super) fn off(g: &mut GfxScene) -> Result<(), String> {
    g.scene.frame.quality.far_shadows = false;
    Ok(())
}
