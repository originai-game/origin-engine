//! The courtyard the visual simulations stand in: an afternoon's light,
//! the clock they tick on, and the device without compute they fall back
//! on.

use crate::registry::GfxScene;
use glam::Vec3;
use og_render::{Background, Environment, ProceduralSky, RenderScene, StandardMaterial, day_night};

/// An empty scene in the courtyard's afternoon light.
pub(super) fn daylight() -> RenderScene {
    let mut scene = RenderScene::new();
    let look = day_night(15.5, 35.0, 55.0);
    scene.lighting.light = look.key();
    scene.lighting.environment = Environment {
        sky: ProceduralSky {
            sun_direction: look.sun_direction,
            sun_color: look.sun_color,
            look: Some(look.sky),
        },
        intensity: look.ambient,
        background: Background::Procedural {
            sun_direction: look.sun_direction,
            sun_color: look.sun_color,
        },
        ..Environment::default()
    };
    scene
}

/// A two-sided sheened cloth of `color`.
pub(super) fn cloth_material(
    scene: &mut RenderScene,
    color: Vec3,
    sheen: f32,
) -> og_render::MaterialHandle {
    scene.add_standard_material(StandardMaterial {
        color,
        roughness: 0.78,
        sheen,
        sheenColor: color * 0.6 + Vec3::splat(0.4),
        sheenRoughness: 0.6,
        side: 2,
        ..Default::default()
    })
}

/// A frame's update: the next tick.
pub(super) fn next_tick(scene: &mut RenderScene, frame: u32) {
    scene.frame.tick = u64::from(frame) + 1;
}

/// `@cpu`: the scene on a device without compute (`og_render::Tier::Gl`,
/// what WebGL2 gives), where the renderer simulates nothing and draws each
/// body's rest shape, the garment in its skin's pose and the fluid's spawn
/// box still.
pub(super) fn no_compute(g: &mut GfxScene) -> Result<(), String> {
    g.desc.tier = og_render::Tier::Gl;
    Ok(())
}
