//! TEMPORARY (lighting work): acceptance views for the shadow atlas and
//! the lighting fixes, every engine default but what each names, from
//! `OG_LIGHTING_DEV` ("quality=low|medium|high"). Deleted before hand-off.
//!
//! - `lighting-dev-terminator`: a normal-mapped stone wall and block under
//!   a low sun that grazes the wall and lies just behind the block's
//!   front: the bumps must not light up where the face is turned away
//!   (shadow_terminator).
//! - `lighting-dev-casters`: closed boxes, a thin wall and a thin cloth
//!   panel nearly edge-on to the sun on a floor: no acne on the lit faces,
//!   no light leaking under the boxes, a clean shadow from the cloth.
//! - `lighting-dev-local`: a point light and a spot light among boxes in a
//!   closed room: cube faces, tiles and contact at the boxes' feet.

use crate::registry::{GfxScene, SceneDef};
use crate::stage::kit;
use crate::stage::light::physical_light_under;
use glam::{Mat4, Quat, Vec3};
use og_render::{Camera, LightDesc, LightKind, QualityPreset, RenderQuality, RenderScene};

pub const SCENES: &[SceneDef] = &[
    SceneDef {
        reference: false,
        ..SceneDef::new("lighting-dev-terminator", terminator)
    },
    SceneDef {
        reference: false,
        ..SceneDef::new("lighting-dev-casters", casters)
    },
    SceneDef {
        reference: false,
        ..SceneDef::new("lighting-dev-local", local)
    },
    SceneDef {
        reference: false,
        ..SceneDef::new("lighting-dev-livesky", livesky)
    },
    SceneDef {
        reference: false,
        ..SceneDef::new("lighting-dev-region", region)
    },
];

/// `gi-light-volume` with `OG_LIGHTING_DEV` "region=alone" (no camera
/// cascades) or "region=none" (the cascades alone).
fn region(g: &mut GfxScene) -> Result<(), String> {
    let spec = std::env::var("OG_LIGHTING_DEV").unwrap_or_default();
    *g = crate::registry::build("gi-light-volume")?;
    if spec.contains("region=alone") {
        g.scene.look.post.gi_probes = None;
    }
    if spec.contains("region=none") {
        g.scene.lighting.light_volumes.clear();
    }
    Ok(())
}

/// `ibl-live-sky` with `OG_LIGHTING_DEV` "clouds=none|noshadow".
fn livesky(g: &mut GfxScene) -> Result<(), String> {
    use og_render::{CloudLayer, Clouds, PhysicalAtmosphere};
    let spec = std::env::var("OG_LIGHTING_DEV").unwrap_or_default();
    let mut scene = RenderScene::new();
    crate::stage::colonnade::colonnade(&mut scene);
    crate::stage::light::physical_light(&mut scene, 14.0, PhysicalAtmosphere::EARTH);
    scene.frame.camera = crate::stage::colonnade::colonnade_camera();
    scene.frame.camera.position = Vec3::new(1.6, 3.4, 4.6);
    scene.frame.camera.target = Vec3::new(0.0, 1.3, -2.5);
    if !spec.contains("clouds=none") {
        let mut cover = Clouds {
            color: Vec3::new(1.0, 0.6, 0.62),
            ..crate::stage::sky::low_clouds(CloudLayer {
                coverage: 0.55,
                ..CloudLayer::default()
            })
        };
        if spec.contains("clouds=noshadow") {
            cover.shadows = 0.0;
        }
        cover.light_scene(&mut scene);
        scene.atmosphere.clouds = Some(cover);
    }
    if spec.contains("gi=off") {
        scene.frame.quality.global_illumination = false;
    }
    if spec.contains("ssgi=off") {
        scene.frame.quality.ssgi = false;
    }
    if spec.contains("ao=off") {
        scene.frame.quality.ambient_occlusion = false;
    }
    g.scene = scene;
    Ok(())
}

/// The quality `OG_LIGHTING_DEV` names (the default's otherwise).
fn quality() -> RenderQuality {
    let spec = std::env::var("OG_LIGHTING_DEV").unwrap_or_default();
    match spec
        .split_whitespace()
        .find_map(|p| p.strip_prefix("quality="))
    {
        Some("low") => RenderQuality::preset(QualityPreset::Low),
        Some("high") => RenderQuality::preset(QualityPreset::High),
        _ => RenderQuality::default(),
    }
}

fn terminator(g: &mut GfxScene) -> Result<(), String> {
    let mut scene = RenderScene::new();
    kit::ground(&mut scene, "cobbles", 60.0, 2.0);
    // The sun low in the west, a few degrees off the wall's plane.
    physical_light_under(&mut scene, Vec3::new(-1.0, 0.18, -0.05));
    let stone = kit::surface(&mut scene, "stone");
    let wall = scene.add_mesh(kit::block(
        Vec3::new(-6.0, 0.0, -4.0),
        Vec3::new(6.0, 3.5, -3.6),
        2.0,
    ));
    scene.add_instance(wall, stone, Mat4::IDENTITY);
    // A block whose face towards the camera looks away from the sun by a
    // few degrees.
    let block = scene.add_mesh(kit::block(
        Vec3::new(-1.2, 0.0, -1.0),
        Vec3::new(1.2, 1.4, 0.2),
        1.0,
    ));
    scene.add_instance(
        block,
        stone,
        Mat4::from_rotation_y(-0.12) * Mat4::from_translation(Vec3::new(1.5, 0.0, 0.0)),
    );
    scene.frame.camera = Camera {
        position: Vec3::new(4.5, 1.6, 5.5),
        target: Vec3::new(0.5, 1.2, -2.5),
        far: 2500.0,
        ..Default::default()
    };
    scene.frame.quality = quality();
    g.scene = scene;
    Ok(())
}

fn casters(g: &mut GfxScene) -> Result<(), String> {
    let mut scene = RenderScene::new();
    kit::ground(&mut scene, "planks", 60.0, 2.0);
    physical_light_under(&mut scene, Vec3::new(0.55, 0.45, 0.35));
    let plaster = kit::plaster(&mut scene, [0.8, 0.78, 0.74]);
    for (k, (lo, hi)) in [
        (Vec3::new(-3.0, 0.0, -1.0), Vec3::new(-2.0, 1.0, 0.0)),
        (Vec3::new(-0.5, 0.0, -1.5), Vec3::new(0.5, 0.3, -0.5)),
        (Vec3::new(1.5, 0.0, -0.8), Vec3::new(2.3, 2.0, -0.6)),
    ]
    .into_iter()
    .enumerate()
    {
        let mesh = scene.add_mesh(kit::block(lo, hi, 1.0 + k as f32));
        scene.add_instance(mesh, plaster, Mat4::IDENTITY);
    }
    // A thin cloth panel (1 cm), nearly edge-on to the sun.
    let cloth = kit::plaster(&mut scene, [0.7, 0.2, 0.2]);
    let panel = scene.add_mesh(kit::block(
        Vec3::new(-0.8, -0.005, -0.6),
        Vec3::new(0.8, 0.005, 0.6),
        1.0,
    ));
    scene.add_instance(
        panel,
        cloth,
        Mat4::from_rotation_translation(
            Quat::from_rotation_y(0.65) * Quat::from_rotation_x(std::f32::consts::FRAC_PI_2),
            Vec3::new(-0.5, 1.6, 1.2),
        ),
    );
    scene.frame.camera = Camera {
        position: Vec3::new(-1.0, 3.2, 6.0),
        target: Vec3::new(0.0, 0.4, -0.5),
        far: 2500.0,
        ..Default::default()
    };
    scene.frame.quality = quality();
    g.scene = scene;
    Ok(())
}

fn local(g: &mut GfxScene) -> Result<(), String> {
    let mut scene = RenderScene::new();
    let plaster = kit::plaster(&mut scene, [0.75, 0.73, 0.7]);
    // A closed room 8 m square, 3 m high.
    for (lo, hi) in [
        (Vec3::new(-4.0, -0.2, -4.0), Vec3::new(4.0, 0.0, 4.0)),
        (Vec3::new(-4.0, 3.0, -4.0), Vec3::new(4.0, 3.2, 4.0)),
        (Vec3::new(-4.2, 0.0, -4.0), Vec3::new(-4.0, 3.0, 4.0)),
        (Vec3::new(4.0, 0.0, -4.0), Vec3::new(4.2, 3.0, 4.0)),
        (Vec3::new(-4.0, 0.0, -4.2), Vec3::new(4.0, 3.0, -4.0)),
        (Vec3::new(-4.0, 0.0, 4.0), Vec3::new(4.0, 3.0, 4.2)),
    ] {
        let mesh = scene.add_mesh(kit::block(lo, hi, 2.0));
        scene.add_instance(mesh, plaster, Mat4::IDENTITY);
    }
    let stone = kit::surface(&mut scene, "stone");
    for (lo, hi) in [
        (Vec3::new(-1.5, 0.0, -1.0), Vec3::new(-0.7, 0.8, -0.2)),
        (Vec3::new(0.8, 0.0, 0.3), Vec3::new(1.4, 1.6, 0.9)),
        (Vec3::new(-2.6, 0.0, 1.2), Vec3::new(-1.8, 0.4, 2.0)),
    ] {
        let mesh = scene.add_mesh(kit::block(lo, hi, 1.0));
        scene.add_instance(mesh, stone, Mat4::IDENTITY);
    }
    scene.lighting.light.intensity = 0.0;
    scene.lighting.light.cast_shadows = false;
    scene.lighting.environment.intensity = 0.0;
    scene.lighting.lights.extend([
        LightDesc {
            kind: LightKind::Point,
            position: Vec3::new(0.0, 1.8, 0.0),
            color: Vec3::new(1.0, 0.85, 0.65),
            intensity: 12.0,
            range: 9.0,
            radius: 0.08,
            cast_shadows: true,
            ..Default::default()
        },
        LightDesc {
            kind: LightKind::Spot {
                direction: Vec3::new(0.5, -1.0, -0.3),
                angle_degrees: 30.0,
                penumbra: 0.3,
            },
            position: Vec3::new(-3.0, 2.8, 2.5),
            color: Vec3::new(0.7, 0.8, 1.0),
            intensity: 25.0,
            range: 9.0,
            cast_shadows: true,
            ..Default::default()
        },
    ]);
    scene.frame.camera = Camera {
        position: Vec3::new(2.8, 2.2, 3.4),
        target: Vec3::new(-0.6, 0.4, -0.4),
        ..Default::default()
    };
    scene.frame.quality = quality();
    g.scene = scene;
    Ok(())
}
