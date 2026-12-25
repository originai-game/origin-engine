//! `geometry-join`: things of stone run into each other where they touch
//! (`InstanceFx::join`): three boulders heaped, and steps against a wall.

use super::masonry::look;
use crate::registry::{GfxScene, Variant};
use crate::stage::{kit, light};
use glam::{Mat4, Quat, Vec2, Vec3};
use og_render::{MaterialHandle, RenderScene};

pub(super) const VARIANTS: &[Variant] = &[Variant::look("steps", steps)];

/// Over the whole of their material's seam width.
const WHOLE: u8 = 7;

pub(super) fn join(g: &mut GfxScene) -> Result<(), String> {
    ground(g);
    let mut width = 0.0;
    // Each one's middle, in its heights over the ground and its widths along
    // it; its turn and its size.
    for (at, turn, scale) in [
        ([0.0, 0.3, 0.0], 0.3, 1.0),
        ([0.62, 0.22, 0.12], 1.9, 0.8),
        ([0.28, 0.62, -0.3], 4.0, 0.75),
    ] {
        let rock = kit::boulder(&mut g.scene);
        let mesh = g.scene.mesh(rock.parts()[0].0).expect("just added");
        let (lo, hi) = mesh.bounds().expect("it has vertices");
        let size = hi - lo;
        width = size.x;
        let place = Mat4::from_scale_rotation_translation(
            Vec3::splat(scale),
            Quat::from_rotation_y(turn),
            Vec3::from(at) * Vec3::new(size.x, size.y, size.x),
        ) * Mat4::from_translation((lo + hi) * -0.5);
        for &(mesh, material) in rock.parts() {
            g.scene.add_instance(mesh, material, place);
        }
    }
    let eye = [-0.1, 0.9, 1.7].map(|x| x * width);
    finish(g, eye, [0.3 * width, 0.3 * width, 0.0])
}

fn steps(g: &mut GfxScene) -> Result<(), String> {
    ground(g);
    let stone = kit::surface(&mut g.scene, "stone");
    block(g, [-3.0, 0.0, -2.3], [3.0, 1.8, -2.0], stone);
    for i in 0..4 {
        let k = i as f32;
        let (from, to) = ([-0.9 + k * 0.35, 0.0, -2.0], [1.2, 0.2 + 0.2 * k, -1.0]);
        block(g, from, to, stone);
    }
    finish(g, [-1.8, 1.3, 0.6], [0.0, 0.45, -1.8])
}

fn ground(g: &mut GfxScene) {
    g.scene = RenderScene::new();
    let grass = kit::surface(&mut g.scene, "grass");
    let slab = kit::slab(Vec2::splat(-8.0), Vec2::splat(8.0), 0.0, 2.0);
    let slab = g.scene.add_mesh(slab);
    g.scene.add_instance(slab, grass, Mat4::IDENTITY);
}

/// Told from the others by its place, as things in a game are.
fn block(g: &mut GfxScene, min: [f32; 3], max: [f32; 3], material: MaterialHandle) {
    let (min, max) = (Vec3::from(min), Vec3::from(max));
    let mesh = g.scene.add_mesh(kit::block(Vec3::ZERO, max - min, 1.6));
    g.scene
        .add_instance(mesh, material, Mat4::from_translation(min));
}

/// All but the ground joins.
fn finish(g: &mut GfxScene, eye: [f32; 3], target: [f32; 3]) -> Result<(), String> {
    for i in g.scene.objects.instances.iter_mut().skip(1) {
        i.fx.join = WHOLE;
    }
    light::afternoon(&mut g.scene);
    g.scene.lighting.light.max_shadow_distance = 20.0;
    light::fair_sky(&mut g.scene, 8.2);
    look(g, eye, target, 45.0)
}
