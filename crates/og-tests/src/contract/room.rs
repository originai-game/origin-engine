//! The GI room `tests/presentation.rs` captures: an open-topped room
//! whose coloured walls bounce the sun ([`gi_scene`]), and the probe
//! settings it is lit by there ([`room_probes`]).

use crate::stage::ground::ground;
use crate::stage::light::physical_light_under;
use glam::{Mat4, Vec3};
use og_render::{Camera, Material, RenderScene, shapes};

/// An open-topped room under a high sun from the front right: a red wall
/// on the left, a green one on the right, a white back wall and floor, a
/// white block and sphere in the middle, screen-space GI on. The sunlit
/// floor lights the walls and the block, and the coloured walls tint the
/// floor and the white faces beside them.
pub fn gi_scene() -> RenderScene {
    let mut scene = RenderScene::new();
    ground(&mut scene, 30.0, 1.0, 0.9);
    let cube = scene.add_mesh(shapes::cuboid(Vec3::ONE));
    let sphere = scene.add_mesh(shapes::sphere(32, 24));
    let matte = |s: &mut RenderScene, c: [f32; 3]| {
        s.add_material(Material {
            base_color: [c[0], c[1], c[2], 1.0],
            roughness: 0.9,
            ..Default::default()
        })
    };
    let white = matte(&mut scene, [0.8, 0.8, 0.8]);
    let red = matte(&mut scene, [0.8, 0.08, 0.06]);
    let green = matte(&mut scene, [0.08, 0.7, 0.1]);
    for (mesh, material, at, size) in [
        (
            cube,
            white,
            Vec3::new(0.0, 1.5, -2.5),
            Vec3::new(6.0, 3.0, 0.2),
        ),
        (
            cube,
            red,
            Vec3::new(-2.9, 1.5, 0.0),
            Vec3::new(0.2, 3.0, 5.0),
        ),
        (
            cube,
            green,
            Vec3::new(2.9, 1.5, 0.0),
            Vec3::new(0.2, 3.0, 5.0),
        ),
        (
            cube,
            white,
            Vec3::new(-1.0, 0.6, -0.8),
            Vec3::new(1.0, 1.2, 1.0),
        ),
        (sphere, white, Vec3::new(1.1, 0.5, 0.2), Vec3::ONE),
    ] {
        scene.add_instance(
            mesh,
            material,
            Mat4::from_translation(at) * Mat4::from_scale(size),
        );
    }
    // The floor and the red wall in sun, the green wall's inside in shade.
    physical_light_under(&mut scene, Vec3::new(0.45, 0.8, 0.4));
    scene.look.post.gi = Some(og_render::ScreenSpaceGlobalIllumination::default());
    scene.frame.camera = Camera {
        position: Vec3::new(0.0, 2.2, 6.0),
        target: Vec3::new(0.0, 0.9, -1.0),
        ..Default::default()
    };
    scene
}

/// The probe GI's settings the room is lit by: probes 0.75 m apart, two
/// cascades (12 × 6 × 12 m, then twice that), so the room and the floor
/// around it are inside the first.
pub fn room_probes() -> og_render::ProbeGlobalIllumination {
    og_render::ProbeGlobalIllumination {
        spacing: 0.75,
        cascades: 2,
        ..Default::default()
    }
}
