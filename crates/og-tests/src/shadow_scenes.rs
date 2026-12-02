//! The shrine's stage: the lawn under hills ([`meadow`]), the flagged
//! court inside its rubble wall ([`court`]), and its stone lanterns
//! ([`toro`], lit by [`light_toro`]).

use glam::{Mat4, Vec3};
use og_render::{LightDesc, MaterialHandle, RenderScene, shapes};

/// A lawn 520 m across under hills all round (low towards `open`, a
/// bearing in xz, for a low sun to stand on the horizon), the ground the
/// lighting and shadows scenes stand on.
pub(crate) fn meadow(scene: &mut RenderScene, open: Option<glam::Vec2>) {
    use crate::stage::kit;
    use glam::Vec2;
    let grass = kit::surface_tinted(scene, "grass", [0.82, 0.95, 0.66]);
    let lawn = scene.add_mesh(kit::slab(Vec2::splat(-260.0), Vec2::splat(260.0), 0.0, 7.0));
    scene.add_instance(lawn, grass, Mat4::IDENTITY);
    kit::hills(scene, open);
}

/// The shrine court the lighting and shadows scenes stand in: pale stone
/// flags 32 m wide inside a low rubble wall at its back (z = -9), a lawn
/// beyond running out to hills all round. Lit by nothing: the scenes light
/// it. Returns the wall's stone, for what else a scene builds of it.
pub(crate) fn court(scene: &mut RenderScene) -> MaterialHandle {
    use crate::stage::kit;
    use glam::Vec2;
    meadow(scene, None);
    let flags = kit::surface_tinted(scene, "stone", [1.05, 0.98, 0.88]);
    let court = scene.add_mesh(kit::slab(
        Vec2::new(-16.0, -9.0),
        Vec2::new(16.0, 30.0),
        0.01,
        2.5,
    ));
    scene.add_instance(court, flags, Mat4::IDENTITY);
    let rubble = kit::surface_tinted(scene, "stone", [0.75, 0.7, 0.62]);
    let wall = scene.add_mesh(kit::block(
        Vec3::new(-16.0, 0.0, -9.6),
        Vec3::new(16.0, 1.3, -9.0),
        1.5,
    ));
    scene.add_instance(wall, rubble, Mat4::IDENTITY);
    rubble
}

/// How high a stone lantern's fire box sits, as a share of its height.
const TORO_FIRE: f32 = 0.66;

/// Stands the kit's stone lantern (`toro`, added once by the caller) on
/// `foot`, `height` metres tall, and returns the middle of its fire box.
pub(crate) fn toro(
    scene: &mut RenderScene,
    toro: &crate::stage::kit::Prop,
    foot: Vec3,
    yaw: f32,
    height: f32,
) -> Vec3 {
    toro.place(scene, foot, yaw, height);
    foot + Vec3::Y * (height * TORO_FIRE)
}

/// Lights a stone lantern's fire box at `fire`: a flame glowing in it
/// (casting nothing) and a warm point light of `intensity` there.
pub(crate) fn light_toro(scene: &mut RenderScene, fire: Vec3, intensity: f32, shadowed: bool) {
    let flame = scene.add_mesh(shapes::sphere(12, 8));
    let glow = scene.add_standard_material(og_render::StandardMaterial {
        color: Vec3::ZERO,
        emissive: Vec3::new(1.0, 0.62, 0.3),
        emissiveIntensity: 3.0,
        ..Default::default()
    });
    scene.objects.instances.push(og_render::Instance {
        mesh: flame,
        material: glow,
        transform: Mat4::from_scale_rotation_translation(
            Vec3::new(0.14, 0.2, 0.14),
            glam::Quat::IDENTITY,
            fire,
        ),
        material_layer: None,
        fx: og_render::InstanceFx::NONE,
        cast_shadows: false,
        receive_shadows: false,
        sway: 0.0,
    });
    scene.lighting.lights.push(LightDesc {
        position: fire,
        color: Vec3::new(1.0, 0.62, 0.32),
        intensity,
        range: 14.0,
        cast_shadows: shadowed,
        ..Default::default()
    });
}
