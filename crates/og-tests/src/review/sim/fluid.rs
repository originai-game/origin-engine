//! `sim-fluid`: a basin of water simulated on the GPU.

use super::stage::{daylight, next_tick};
use crate::registry::GfxScene;
use glam::{Mat4, Quat, Vec3};
use og_render::{Camera, Material, SceneCollider, shapes};
use std::sync::Arc;

/// The ticks the fluid runs before its frame.
const FLUID_TICKS: u32 = 150;

/// `sim-fluid`: a visual fluid on the GPU (`VisualFluid`, MLS-MPM, with a
/// spout emitting into it) drawn as one screen-space surface (`Fluid3d`),
/// after [`FLUID_TICKS`] ticks: a dam break in a stone basin, a block of
/// 60 000 particles at its left end fallen, run round a brass ball and up
/// the far wall, while a brass spout pours more in from the right.
pub(super) fn sim_fluid(g: &mut GfxScene) -> Result<(), String> {
    let mut scene = daylight();
    scene.frame.camera = Camera {
        position: Vec3::new(0.6, 2.6, 4.4),
        target: Vec3::new(0.0, 0.35, 0.0),
        ..Default::default()
    };
    let stone = scene.add_material(Material {
        base_color: [0.56, 0.52, 0.47, 1.0],
        roughness: 0.9,
        ..Default::default()
    });
    let brass = scene.add_material(Material {
        base_color: [0.78, 0.6, 0.3, 1.0],
        metallic: 1.0,
        roughness: 0.35,
        ..Default::default()
    });
    let ground = scene.add_mesh(shapes::plane(30.0, 10.0));
    scene.add_instance(ground, stone, Mat4::IDENTITY);
    scene.world.colliders.push(SceneCollider::Plane {
        normal: Vec3::Y,
        offset: 0.0,
    });
    // The basin's walls, 3 x 2 m inside, 0.9 m high.
    let (inside, high, thick) = (Vec3::new(3.0, 0.9, 2.0), 0.9, 0.12);
    let cube = scene.add_mesh(shapes::cuboid(Vec3::ONE));
    for (at, size) in [
        (
            Vec3::new(-(inside.x + thick) * 0.5, high * 0.5, 0.0),
            Vec3::new(thick, high, inside.z + 2.0 * thick),
        ),
        (
            Vec3::new((inside.x + thick) * 0.5, high * 0.5, 0.0),
            Vec3::new(thick, high, inside.z + 2.0 * thick),
        ),
        (
            Vec3::new(0.0, high * 0.5, -(inside.z + thick) * 0.5),
            Vec3::new(inside.x, high, thick),
        ),
        (
            Vec3::new(0.0, high * 0.5, (inside.z + thick) * 0.5),
            Vec3::new(inside.x, high * 0.35, thick),
        ),
    ] {
        let at = if size.y < high {
            at - Vec3::Y * (high - size.y) * 0.5
        } else {
            at
        };
        let transform = Mat4::from_scale_rotation_translation(size, Quat::IDENTITY, at);
        scene.add_instance(cube, stone, transform);
        scene.world.colliders.push(SceneCollider::Box {
            transform,
            half_extents: Vec3::splat(0.5),
        });
    }
    let ball = scene.add_mesh(shapes::sphere(32, 20));
    let (ball_at, ball_r) = (Vec3::new(0.2, 0.3, -0.1), 0.3);
    scene.add_instance(
        ball,
        brass,
        Mat4::from_scale_rotation_translation(Vec3::splat(ball_r * 2.0), Quat::IDENTITY, ball_at),
    );
    scene.world.colliders.push(SceneCollider::Sphere {
        center: ball_at,
        radius: ball_r,
    });
    // A brass spout over the basin's right end, pouring from its mouth.
    let spout = Mat4::from_scale_rotation_translation(
        Vec3::new(1.2, 0.17, 0.17),
        Quat::IDENTITY,
        Vec3::new(1.64, 1.78, 0.3),
    );
    scene.add_instance(cube, brass, spout);
    let fluid = og_render::VisualFluid {
        key: 1,
        count: 60_000,
        centre: Vec3::new(-1.0, 0.45, 0.0),
        size: Vec3::new(1.0, 0.9, 2.0),
        // The basin, from the block's centre, with room above it.
        bounds: Vec3::new(5.0, 3.0, 2.0),
        cell: 0.05,
        max_count: 110_000,
        substeps: 2,
        seed: 7,
        // The spout's mouth: 1500 particles a second leave it at 1.6 m/s
        // about 16 cm across and land at over 5 m/s, the stream arcing
        // out and narrowing as it falls.
        emit_rate: 1500.0,
        emit_at: Vec3::new(1.02, 1.76, 0.3),
        emit_radius: 0.07,
        emit_velocity: Vec3::new(-1.0, -1.2, 0.0),
        ..og_render::VisualFluid::default()
    };
    let volume = 1.0 * 0.9 * 2.0 / 60_000.0;
    let drawn = og_render::Fluid3d {
        // Basin water: clear where shallow, deep blue-green where it is
        // thick, the spacing (3 cm) covered twice over so thin sheets stay
        // whole.
        color: Vec3::new(0.06, 0.32, 0.42),
        opacity: 0.93,
        radius: 0.065,
        smoothing: 1.3,
        volume,
        visual: Some(Arc::new(fluid)),
        ..og_render::Fluid3d::default()
    };
    scene.world.fluids_3d.push(drawn);
    g.scene = scene;
    g.frames = FLUID_TICKS;
    g.update = Some(next_tick);
    Ok(())
}
