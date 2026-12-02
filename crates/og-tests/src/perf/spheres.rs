//! Instancing: 20,000 spheres submitted one by one.

use crate::registry::GfxScene;
use crate::review::showcase::spike::layout;
use glam::Vec3;
use og_render::{Material, RenderScene, shapes};

/// `spheres-20k`: 20,000 low-poly spheres of one mesh and one material
/// submitted one by one on the spike's grid (two batches in all, the
/// ground's and theirs): the per-instance submission cost.
pub(super) fn spheres(g: &mut GfxScene) -> Result<(), String> {
    let mut scene = RenderScene::new();
    let mesh = scene.add_mesh(shapes::sphere(16, 12));
    let material = scene.add_material(Material {
        base_color: [0.85, 0.35, 0.2, 1.0],
        metallic: 0.1,
        roughness: 0.45,
        ..Default::default()
    });
    layout(
        &mut scene,
        &[(vec![(mesh, material)], Vec3::splat(-0.5), Vec3::splat(0.5))],
        20_000,
        1.2,
    );
    g.scene = scene;
    Ok(())
}

/// `spheres-20k@moving`: every sphere bobbing each frame ([`bob`]): the
/// cost when every instance's transform changes.
pub(super) fn moving(g: &mut GfxScene) -> Result<(), String> {
    g.update = Some(bob);
    Ok(())
}

/// Moves every instance up or down on its own phase.
fn bob(scene: &mut RenderScene, frame: u32) {
    let t = frame as f32 / 60.0;
    for (i, inst) in scene.objects.instances.iter_mut().enumerate() {
        let speed = 1.0 + (i % 7) as f32 * 0.25;
        let phase = (i as f32 * 0.37) % std::f32::consts::TAU;
        let dy = (t * speed + phase).sin() - ((t - 1.0 / 60.0) * speed + phase).sin();
        inst.transform.w_axis.y += dy * 0.5;
    }
}
