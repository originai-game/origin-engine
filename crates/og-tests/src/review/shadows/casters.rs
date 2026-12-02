//! How the casters' depth meets the receivers': closed boxes, a thin wall
//! and a thin panel nearly edge-on to the sun.

use crate::registry::GfxScene;
use crate::stage::kit;
use crate::stage::light::physical_light_under;
use glam::{Mat4, Quat, Vec3};
use og_render::{Camera, RenderScene};

/// `shadows-casters`: plaster boxes on a plank floor in the morning sun,
/// 27° up behind them on the right: a cube, a low slab and a 2 m wall
/// 20 cm thick, and a cloth panel 1 cm thick hung 1.6 m up nearly edge-on
/// to the sun. Every lit face is clean (no acne from the casters' own
/// depth), no light leaks under the boxes where they stand on the floor
/// (front faces cast, the receivers pushed off along their normals), and
/// the panel throws one clean, continuous sliver of shadow.
pub(super) fn casters(g: &mut GfxScene) -> Result<(), String> {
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
    g.scene = scene;
    Ok(())
}
