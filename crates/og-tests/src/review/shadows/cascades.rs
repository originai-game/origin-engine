//! The sun's cascaded shadow maps over 200 m.

use crate::registry::GfxScene;
use crate::stage::ground::meadow;
use crate::stage::kit;
use crate::stage::light::physical_light_under;
use glam::{Mat4, Vec2, Vec3};
use og_render::{Camera, RenderScene};

/// `shadows-cascades`: an avenue of torii on a summer morning, a gate
/// every 6 m for 200 m up a flagged path through the lawn, under the
/// default three cascades reaching 220 m (the avenue's length is the
/// subject, so the shadows reach its end): the stone lanterns at the
/// camera's feet throw small sharp shadows in the first cascade, the near
/// gates' posts and lintels stripe the path in the middle ones, and the
/// far gates still shade it 190 m off in the last. A morning sun ahead on
/// the right throws each gate's shadow back across the path towards the
/// camera's left, a diagonal stripe every 6 m.
pub(super) fn cascades(g: &mut GfxScene) -> Result<(), String> {
    let mut scene = RenderScene::new();
    meadow(&mut scene, None, 0.0, None);
    let flags = kit::surface_tinted(&mut scene, "stone", [1.05, 0.98, 0.88]);
    let path = scene.add_mesh(kit::slab(
        Vec2::new(-2.8, -206.0),
        Vec2::new(2.8, 12.0),
        0.01,
        2.5,
    ));
    scene.add_instance(path, flags, Mat4::IDENTITY);
    let torii = kit::prop(&mut scene, "torii");
    for k in 0..34 {
        torii.place(&mut scene, Vec3::new(0.0, 0.0, -6.0 * k as f32), 0.0, 4.2);
    }
    let lantern = kit::prop(&mut scene, "toro");
    for (x, z) in [(-3.6f32, 4.0f32), (3.6, 4.0), (-3.6, -9.0), (3.6, -9.0)] {
        lantern.place(&mut scene, Vec3::new(x, 0.0, z), 0.0, 1.7);
    }
    physical_light_under(&mut scene, Vec3::new(0.55, 0.4, -0.73));
    scene.lighting.light.max_shadow_distance = 220.0;
    scene.frame.camera = Camera {
        position: Vec3::new(1.2, 1.6, 9.5),
        target: Vec3::new(-0.3, 2.6, -60.0),
        far: 2500.0,
        ..Default::default()
    };
    g.scene = scene;
    Ok(())
}

/// `shadows-cascades@4`: four cascades over the same distance (the high
/// quality's count): the near lanterns' and gates' shadows finer.
pub(super) fn four(g: &mut GfxScene) -> Result<(), String> {
    g.scene.frame.quality.shadow_cascades = 4;
    Ok(())
}
