//! Antialiasing and temporal resolve over thin geometry: one scene, `aa`
//! (TAA settled on a still camera), and a variant for each other method
//! and each temporal path a game can take: TAA under motion with and
//! without its sharpening, FXAA, SMAA, SMAA T2x, and the two upscalers
//! at render scale 0.5 under motion (TAAU, FSR 3).

use crate::registry::{GfxScene, SceneDef, Variant};
use crate::sky_scenes::physical_light_under;
use crate::stage::kit;
use glam::{Mat4, Quat, Vec2, Vec3};
use og_render::{Antialias, Camera, Material, RenderScene, Upscaler, shapes};

pub const SCENES: &[SceneDef] = &[SceneDef::new("aa", aa).variants(&[
    Variant::path("moving", moving),
    Variant::path("moving-sharpen", moving_sharpen),
    Variant::path("fxaa", fxaa),
    Variant::path("smaa", smaa),
    Variant::path("smaa-t2x", smaa_t2x),
    Variant::path("taau-moving", taau_moving),
    Variant::path("fsr3-moving", fsr3_moving),
])];

/// `aa`: the default antialiasing (TAA) after 16 frames on a still
/// camera, its history converged. The frame is [`railings_scene`]: the
/// 2 cm iron bars, their finials and the sagging telegraph wires against
/// the sky are where aliasing shows (stair-stepped or crawling), the
/// cobbles' fine texture where a resolve blurs.
fn aa(g: &mut GfxScene) -> Result<(), String> {
    g.scene = railings_scene();
    g.frames = 16;
    Ok(())
}

/// `aa@moving`: the game's default TAA (no sharpening) with the camera
/// sliding sideways ([`pan_thin_geometry`]): the history resampled every
/// frame with Catmull-Rom, the bars kept steady rather than smeared.
fn moving(g: &mut GfxScene) -> Result<(), String> {
    g.update = Some(pan_thin_geometry);
    Ok(())
}

/// `aa@moving-sharpen`: `@moving` with TAA's sharpening at 0.5
/// (`RenderDesc::taa_sharpen`, contrast-adaptive in the tonemap pass).
fn moving_sharpen(g: &mut GfxScene) -> Result<(), String> {
    moving(g)?;
    g.desc.taa_sharpen = 0.5;
    Ok(())
}

/// `aa@fxaa`: FXAA over the tonemapped frame (what `Msaa4` draws where
/// the HDR target cannot be multisampled): no jitter, no history.
fn fxaa(g: &mut GfxScene) -> Result<(), String> {
    g.desc.antialias = Antialias::Fxaa;
    Ok(())
}

/// `aa@smaa`: SMAA 1x, its edge, weight and blend passes.
fn smaa(g: &mut GfxScene) -> Result<(), String> {
    g.desc.antialias = Antialias::Smaa;
    Ok(())
}

/// `aa@smaa-t2x`: SMAA T2x at full size, resolved from its two jittered
/// frames.
fn smaa_t2x(g: &mut GfxScene) -> Result<(), String> {
    g.desc.antialias = Antialias::SmaaT2x;
    g.frames = 2;
    Ok(())
}

/// The upscaler variants: TAA at render scale 0.5 through `upscaler`,
/// the camera sliding and the boulder rolling across the lane with its
/// previous transform ([`pan_and_roll_sphere`]), so the prepass's motion
/// vectors reproject it, after 24 frames.
fn upscaled_moving(g: &mut GfxScene, upscaler: Upscaler) {
    g.desc.antialias = Antialias::Taa;
    g.scene.frame.quality.upscaler = upscaler;
    g.render_scale = 0.5;
    g.frames = 24;
    g.update = Some(pan_and_roll_sphere);
}

/// `aa@taau-moving`: TAAU, the upscaler where FSR does not run.
fn taau_moving(g: &mut GfxScene) -> Result<(), String> {
    upscaled_moving(g, Upscaler::Taau);
    Ok(())
}

/// `aa@fsr3-moving`: FSR 3.1's upscaler (compute).
fn fsr3_moving(g: &mut GfxScene) -> Result<(), String> {
    upscaled_moving(g, Upscaler::Fsr3);
    Ok(())
}

/// A lane past a park's wrought-iron railings on a bright noon: the bars
/// 2 cm wide every 12 cm with a ball finial each on a stone plinth,
/// telegraph wires sagging across the sky, pines in the park and a
/// terrace of townhouses behind; a 2 m boulder on the lane, the scene's
/// last instance, which [`pan_and_roll_sphere`] rolls. Framed about
/// x = 0, which [`pan_thin_geometry`] slides.
fn railings_scene() -> RenderScene {
    let mut scene = RenderScene::new();
    let setts = kit::surface_tinted(&mut scene, "cobbles", [0.88, 0.86, 0.82]);
    let lane = scene.add_mesh(kit::slab(
        Vec2::new(-60.0, -0.6),
        Vec2::new(60.0, 40.0),
        0.0,
        1.6,
    ));
    scene.add_instance(lane, setts, Mat4::IDENTITY);
    let grass = kit::surface_tinted(&mut scene, "grass", [0.86, 1.0, 0.72]);
    for (min, max) in [
        (Vec2::new(-260.0, -260.0), Vec2::new(260.0, -0.6)),
        (Vec2::new(-260.0, -0.6), Vec2::new(-60.0, 260.0)),
        (Vec2::new(60.0, -0.6), Vec2::new(260.0, 260.0)),
        (Vec2::new(-60.0, 40.0), Vec2::new(60.0, 260.0)),
    ] {
        let m = scene.add_mesh(kit::slab(min, max, 0.0, 7.0));
        scene.add_instance(m, grass, Mat4::IDENTITY);
    }
    kit::hills(&mut scene, None);
    let iron = scene.add_material(Material {
        base_color: [0.03, 0.03, 0.035, 1.0],
        metallic: 0.6,
        roughness: 0.45,
        ..Default::default()
    });
    // The railings: a low stone plinth, bars every 12 cm with a ball
    // finial each, two rails.
    let stone = kit::surface_tinted(&mut scene, "stone", [0.9, 0.86, 0.8]);
    let plinth = scene.add_mesh(kit::block(
        Vec3::new(-30.0, 0.0, -1.0),
        Vec3::new(30.0, 0.35, -0.6),
        1.2,
    ));
    scene.add_instance(plinth, stone, Mat4::IDENTITY);
    let bar = scene.add_mesh(shapes::cuboid(Vec3::new(0.02, 1.7, 0.02)));
    let knob = scene.add_mesh(shapes::sphere(8, 6));
    for i in 0..500 {
        let x = -30.0 + 0.12 * i as f32;
        scene.add_instance(
            bar,
            iron,
            Mat4::from_translation(Vec3::new(x, 0.35 + 0.85, -0.8)),
        );
        scene.add_instance(
            knob,
            iron,
            Mat4::from_translation(Vec3::new(x, 2.07, -0.8)) * Mat4::from_scale(Vec3::splat(0.05)),
        );
    }
    let rail = scene.add_mesh(shapes::cuboid(Vec3::new(60.0, 0.03, 0.03)));
    for y in [0.55, 1.85] {
        scene.add_instance(rail, iron, Mat4::from_translation(Vec3::new(0.0, y, -0.8)));
    }
    // The park behind them: pines, and the terrace across it.
    let pine = kit::prop(&mut scene, "pine");
    for k in 0..14 {
        let h = |n: i32| crate::fx_scenes::hash2(k, n, 0x7a1);
        pine.place(
            &mut scene,
            Vec3::new(-24.0 + 3.6 * k as f32 + h(0) * 2.0, 0.0, -9.0 - h(1) * 8.0),
            h(2) * 6.0,
            7.0 + h(3) * 5.0,
        );
    }
    let house = kit::prop(&mut scene, "townhouse");
    for k in 0..9 {
        let height = 11.5 + 2.5 * ((k as f32 * 2.3).sin() * 0.5 + 0.5);
        house.place(
            &mut scene,
            Vec3::new(-31.0 + 7.8 * k as f32, 0.0, -30.0),
            0.0,
            height,
        );
    }
    // Telegraph poles along the lane's far side and their four wires,
    // sagging and crossing the sky at a slant.
    let wood = kit::surface_tinted(&mut scene, "planks", [0.55, 0.45, 0.38]);
    let pole = scene.add_mesh(kit::block(
        Vec3::new(-0.09, 0.0, -0.09),
        Vec3::new(0.09, 7.5, 0.09),
        2.0,
    ));
    let arm = scene.add_mesh(shapes::cuboid(Vec3::new(0.08, 0.08, 1.4)));
    let wire = scene.add_mesh(shapes::cuboid(Vec3::new(1.0, 0.012, 0.012)));
    let poles = [-22.0f32, -8.0, 6.0, 20.0];
    for (k, x) in poles.iter().enumerate() {
        let z = -2.0 - 0.8 * k as f32;
        scene.add_instance(pole, wood, Mat4::from_translation(Vec3::new(*x, 0.0, z)));
        scene.add_instance(arm, wood, Mat4::from_translation(Vec3::new(*x, 7.1, z)));
    }
    for k in 0..poles.len() - 1 {
        for w in 0..4 {
            let off = -0.6 + 0.4 * w as f32;
            let a = Vec3::new(poles[k], 7.15, -2.0 - 0.8 * k as f32 + off);
            let b = Vec3::new(poles[k + 1], 7.15, -2.0 - 0.8 * (k + 1) as f32 + off);
            // Each span as eight straight pieces along a sag of 0.5 m.
            for s in 0..8 {
                let at = |t: f32| a.lerp(b, t) - Vec3::Y * (0.5 * 4.0 * t * (1.0 - t));
                let (p, q) = (at(s as f32 / 8.0), at((s + 1) as f32 / 8.0));
                let d = q - p;
                let turn = Quat::from_rotation_arc(Vec3::X, d.normalize());
                scene.add_instance(
                    wire,
                    iron,
                    Mat4::from_scale_rotation_translation(
                        Vec3::new(d.length(), 1.0, 1.0),
                        turn,
                        (p + q) * 0.5,
                    ),
                );
            }
        }
    }
    physical_light_under(&mut scene, Vec3::new(0.45, 0.8, 0.35));
    // The boulder, last: the kit's rock layer (colour and normal), rough.
    let (rock_color, rock_normal) = kit::layer_maps(&mut scene, "rock");
    let rock = scene.add_material(Material {
        base_color_texture: Some(rock_color),
        normal_texture: Some(rock_normal),
        roughness: 0.9,
        ..Default::default()
    });
    let ball = scene.add_mesh(shapes::sphere(48, 32));
    scene.add_instance(
        ball,
        rock,
        Mat4::from_translation(Vec3::new(2.0, 1.0, 1.0)) * Mat4::from_scale(Vec3::splat(2.0)),
    );
    scene.frame.camera = Camera {
        position: Vec3::new(0.0, 1.6, 6.0),
        target: Vec3::new(0.0, 3.0, -4.0),
        far: 2500.0,
        ..Default::default()
    };
    scene
}

/// The camera sliding sideways 2 cm a frame: TAA's history is resampled
/// every frame.
fn pan_thin_geometry(scene: &mut RenderScene, frame: u32) {
    let x = frame as f32 * 0.02;
    scene.frame.camera.position.x = x;
    scene.frame.camera.target.x = x;
}

/// [`pan_thin_geometry`] with the boulder (the last instance) rolling
/// 8 cm to the right a frame, its previous transform set for the motion
/// vectors.
fn pan_and_roll_sphere(scene: &mut RenderScene, frame: u32) {
    pan_thin_geometry(scene, frame);
    let at = |f: u32| {
        Mat4::from_translation(Vec3::new(1.0 + 0.08 * f as f32, 1.0, 1.0))
            * Mat4::from_rotation_z(-0.04 * f as f32)
            * Mat4::from_scale(Vec3::splat(2.0))
    };
    let sphere = scene.objects.instances.len() - 1;
    scene.objects.instances[sphere].transform = at(frame);
    scene.objects.previous_transforms = scene
        .objects
        .instances
        .iter()
        .map(|i| i.transform)
        .collect();
    scene.objects.previous_transforms[sphere] = at(frame.saturating_sub(1));
}
