//! The effects' on-screen budget: twenty campfires at once.

use crate::registry::GfxScene;
use crate::stage::campfire::{campfire, light_campfire};
use crate::stage::clock::tick_update;
use crate::stage::ground::terrain;
use crate::stage::light::night;
use glam::Vec3;
use og_render::{Camera, RenderScene};

/// `effects-busy`: twenty campfires on a 5 × 4 grid at night, 60 particle
/// systems in all (additive flame sheets, soft alpha smoke, embers
/// bouncing on the depth), every one in view, after 120 ticks.
pub(super) fn busy(g: &mut GfxScene) -> Result<(), String> {
    let mut scene = RenderScene::new();
    terrain(&mut scene, 40.0);
    night(&mut scene);
    let fire = campfire(&mut scene);
    for i in 0..20u64 {
        let at = Vec3::new((i % 5) as f32 * 3.0 - 6.0, 0.0, (i / 5) as f32 * -3.0 + 2.0);
        light_campfire(&mut scene, &fire, at, 100 + i * 10);
    }
    scene.frame.camera = Camera {
        position: Vec3::new(0.0, 6.5, 11.0),
        target: Vec3::new(0.0, 0.8, -2.5),
        ..Default::default()
    };
    g.scene = scene;
    g.frames = 120;
    g.update = Some(tick_update);
    Ok(())
}
