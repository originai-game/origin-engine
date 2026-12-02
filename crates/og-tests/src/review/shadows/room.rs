//! A point and a spot light's shadows in a closed room: the cube faces'
//! seams, the tiles' edges and the contact at the casters' feet.

use crate::registry::GfxScene;
use crate::stage::kit;
use crate::stage::light::dark;
use glam::{Mat4, Vec3};
use og_render::{Camera, LightDesc, LightKind, RenderScene};

/// `shadows-local-room`: a closed plaster room 8 m square and 3 m high,
/// no daylight in it, lit by a warm point light hanging 1.8 m up in the
/// middle (8 cm across) and a cool spot light from the far left corner,
/// over three stone blocks. Each block's shadow runs out from the point
/// light across the floor and up the walls with no seam where the cube's
/// faces meet and nothing leaking at its tile's edges; the shadows tighten
/// at the blocks' feet; the spot's pool carries the blocks' second
/// shadows.
pub(super) fn local_room(g: &mut GfxScene) -> Result<(), String> {
    let mut scene = RenderScene::new();
    dark(&mut scene, 0.0);
    let plaster = kit::plaster(&mut scene, [0.75, 0.73, 0.7]);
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
    g.scene = scene;
    Ok(())
}
