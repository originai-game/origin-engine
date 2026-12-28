//! One reflection probe over a whole yard, far larger than what glows in it.

use crate::registry::GfxScene;
use crate::stage::kit;
use glam::{Mat4, Vec2, Vec3};
use og_render::{
    Background, Camera, Environment, Exposure, LightDesc, LightKind, ProbeMode, ReflectionProbe,
    RenderScene, StandardMaterial, shapes,
};

/// Where the lamps hang, each a glowing globe and its light.
const LAMPS: [Vec3; 3] = [
    Vec3::new(-7.0, 4.2, -3.0),
    Vec3::new(0.4, 3.9, -1.0),
    Vec3::new(11.0, 4.2, -4.0),
];

/// A baked probe whose box is far larger than what it holds: a yard at
/// night, 90 × 16 × 23 m, its ground a flat film of water, crates and a
/// warehouse front round it, lit by three glowing globes, one a step from
/// the capture point. The box covers the whole view. Each globe is mirrored
/// in the ground once, below itself and at its own size (read off the box
/// alone, the near one is a white patch metres wide beside its post). What
/// that globe hides from the capture stays unknown: a small dark patch with
/// a fleck of light right of its post.
pub(super) fn reflect_probes_yard(g: &mut GfxScene) -> Result<(), String> {
    let mut scene = RenderScene::new();
    let wet = scene.add_standard_material(StandardMaterial {
        color: Vec3::splat(0.03),
        roughness: 0.12,
        ..Default::default()
    });
    let ground = scene.add_mesh(kit::slab(
        Vec2::new(-60.0, -30.0),
        Vec2::new(60.0, 30.0),
        0.0,
        2.0,
    ));
    scene.add_instance(ground, wet, Mat4::IDENTITY);
    let brick = kit::surface_tinted(&mut scene, "stone", [0.7, 0.5, 0.42]);
    let front = scene.add_mesh(kit::block(
        Vec3::new(-45.0, 0.0, -11.5),
        Vec3::new(45.0, 9.0, -11.0),
        2.0,
    ));
    scene.add_instance(front, brick, Mat4::IDENTITY);
    let crate_ = kit::prop(&mut scene, "crate");
    for (x, z, turn) in [
        (-10.5f32, -6.0f32, 0.2f32),
        (-9.0, -6.4, -0.1),
        (6.0, -6.0, 0.4),
        (7.6, -5.4, 0.0),
        (14.0, 0.5, 0.7),
        (-3.0, -8.0, 0.1),
    ] {
        crate_.place(&mut scene, Vec3::new(x, 0.0, z), turn, 1.3);
    }
    let globe = scene.add_mesh(shapes::sphere(32, 16));
    let glow = scene.add_standard_material(StandardMaterial {
        color: Vec3::ZERO,
        emissive: Vec3::new(1.0, 0.72, 0.42) * 60.0,
        ..Default::default()
    });
    let post = kit::surface_tinted(&mut scene, "stone", [0.2, 0.2, 0.2]);
    for at in LAMPS {
        scene.add_instance(
            globe,
            glow,
            Mat4::from_translation(at) * Mat4::from_scale(Vec3::splat(0.5)),
        );
        let pole = scene.add_mesh(kit::block(
            Vec3::new(at.x - 0.06, 0.0, at.z - 0.06),
            Vec3::new(at.x + 0.06, at.y - 0.2, at.z + 0.06),
            1.0,
        ));
        scene.add_instance(pole, post, Mat4::IDENTITY);
        scene.lighting.lights.push(LightDesc {
            kind: LightKind::Point,
            position: at,
            color: Vec3::new(1.0, 0.72, 0.42),
            intensity: 30.0,
            range: 16.0,
            radius: 0.25,
            cast_shadows: false,
            sheltered: false,
            exposure_weight: 1.0,
            mobility: og_render::LightMobility::Movable,
        });
    }
    scene.lighting.light.intensity = 0.0;
    scene.lighting.environment = Environment {
        intensity: 0.02,
        background: Background::Color(Vec3::new(0.002, 0.003, 0.006)),
        ..Default::default()
    };
    let mut p = ReflectionProbe::new(1, Vec3::new(0.0, 3.0, 0.0), Vec3::new(90.0, 16.0, 23.0));
    p.mode = ProbeMode::Baked;
    scene.lighting.reflection_probes.push(p);
    scene.frame.camera = Camera {
        position: Vec3::new(0.0, 2.2, 9.5),
        target: Vec3::new(0.0, 1.2, 0.0),
        exposure: Exposure::Manual { ev: 0.0 },
        far: 300.0,
        ..Default::default()
    };
    g.scene = scene;
    Ok(())
}
