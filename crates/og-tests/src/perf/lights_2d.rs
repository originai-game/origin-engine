//! 2D lighting at scale: 64 shadowed 2D lights over 128 occluders.

use crate::registry::GfxScene;
use crate::scenes::texture;
use glam::{Vec2, Vec3};
use og_render::{
    Background, Camera, ColorSpace, Light2d, Light2dKind, Lighting2d, Occluder2d, RenderScene,
    Sprite,
};

/// `lights-2d-64`: 64 shadow-casting 2D lights (points and spots) over a
/// 64 × 36 room of 128 occluders (boxes, turned boxes and concave
/// polygons), each a crate sprite, every shadow row traced at the default
/// 1024 angles; the lights drift each frame ([`drift_lights`]), so every
/// frame traces its shadow rows anew.
pub(super) fn lights_2d(g: &mut GfxScene) -> Result<(), String> {
    let mut scene = RenderScene::new();
    scene.add_sprite(Sprite {
        size: Vec2::new(64.0, 36.0),
        color: [0.7, 0.7, 0.7, 1.0],
        ..Default::default()
    });
    let crate_tex = scene.add_texture(texture(64, ColorSpace::Srgb, |u, v| {
        let edge = u.min(v).min(1.0 - u).min(1.0 - v) < 0.08;
        if edge {
            [90, 60, 30, 255]
        } else {
            [170, 120, 70, 255]
        }
    }));
    for i in 0..128 {
        let (col, row) = ((i % 16) as f32, (i / 16) as f32);
        let center = Vec2::new(-30.0 + col * 4.0, -15.5 + row * 4.4);
        let occluder = match i % 3 {
            0 => Occluder2d {
                center,
                half_size: Vec2::new(0.6, 0.6),
                ..Default::default()
            },
            1 => Occluder2d {
                center,
                half_size: Vec2::new(0.9, 0.3),
                rotation: 0.4 + i as f32 * 0.1,
                ..Default::default()
            },
            _ => Occluder2d::polygon(
                center,
                i as f32 * 0.3,
                &[
                    (-0.7, -0.5),
                    (0.7, -0.5),
                    (0.7, 0.6),
                    (0.2, 0.6),
                    (0.2, 0.0),
                    (-0.2, 0.0),
                    (-0.2, 0.6),
                    (-0.7, 0.6),
                ]
                .map(|(x, y)| Vec2::new(x, y)),
            ),
        };
        scene.sprite.occluders_2d.push(occluder);
        scene.add_sprite(Sprite {
            texture: Some(crate_tex),
            position: center.extend(0.0),
            size: Vec2::splat(1.2),
            layer: 1,
            ..Default::default()
        });
    }
    scene.sprite.lighting_2d = Some(Lighting2d {
        ambient: Vec3::splat(0.08),
        ..Default::default()
    });
    for i in 0..64 {
        let t = i as f32 / 64.0;
        scene.sprite.lights_2d.push(Light2d {
            position: Vec2::new(-30.0 + 60.0 * t, 14.0 * (t * 37.0).sin()),
            color: Vec3::new(1.0, 0.6 + 0.4 * (t * 9.0).sin().abs(), 0.5 + 0.5 * t),
            radius: 6.0 + 4.0 * (t * 13.0).cos().abs(),
            intensity: 0.8,
            kind: if i % 4 == 3 {
                Light2dKind::Spot
            } else {
                Light2dKind::Point
            },
            direction: Vec2::from_angle(t * 20.0),
            ..Default::default()
        });
    }
    scene.frame.camera = Camera::orthographic_2d(Vec2::ZERO, 18.0);
    scene.flat();
    scene.lighting.environment.background = Background::Color(Vec3::ZERO);
    g.scene = scene;
    g.update = Some(drift_lights);
    Ok(())
}

/// `lights-2d-64@4096`: every shadow row traced at 4096 angles.
pub(super) fn angles_4096(g: &mut GfxScene) -> Result<(), String> {
    if let Some(lighting) = &mut g.scene.sprite.lighting_2d {
        lighting.shadow_angles = 4096;
    }
    Ok(())
}

/// `lights-2d-64@normal`: the crates carry a dome normal map, so the frame
/// also draws the light directions.
pub(super) fn normal_maps(g: &mut GfxScene) -> Result<(), String> {
    let crate_tex = g.scene.sprite.sprites[1]
        .texture
        .ok_or("lights-2d-64: the crates' texture")?;
    let map = g.scene.add_texture(texture(64, ColorSpace::Linear, |u, v| {
        let (x, y) = (u * 2.0 - 1.0, 1.0 - v * 2.0);
        let n = Vec3::new(x * 0.6, y * 0.6, 1.0).normalize();
        let enc = |c: f32| ((c * 0.5 + 0.5) * 255.0).round() as u8;
        [enc(n.x), enc(n.y), enc(n.z), 255]
    }));
    g.scene.set_texture_normal(crate_tex, Some(map));
    Ok(())
}

/// Moves the lights a little each frame.
fn drift_lights(scene: &mut RenderScene, frame: u32) {
    for (i, l) in scene.sprite.lights_2d.iter_mut().enumerate() {
        let a = frame as f32 * 0.02 + i as f32;
        l.position += Vec2::new(a.cos(), a.sin()) * 0.05;
    }
}
