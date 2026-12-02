//! A height-field water (og.WaterSurface over og.Lake): `water-heights`.
//!
//! The body is og-runtime's for og.Water and og.Lake at their defaults
//! (`super::forms`) but for the lake's size (40 by 90 m, the pool between
//! the banks) and the og.WaterSurface field, the subject.

use crate::registry::GfxScene;
use glam::{Mat4, Vec2, Vec3};
use og_render::{
    Background, Camera, DirectionalLight, Environment, Material, ProceduralSky, WaterBody,
    WaterHeights, shapes,
};
use std::sync::Arc;

/// Ripples from three drops on a `n` x `n` field over `size` metres.
pub(super) fn ripples(n: u32, size: f32) -> WaterHeights {
    let drops = [(-2.5f32, 1.5f32, 0.0f32), (3.0, -1.0, 1.6), (0.5, 3.5, 3.1)];
    let mut h = Vec::with_capacity((n * n) as usize);
    for row in 0..n {
        for col in 0..n {
            let x = (col as f32 / (n - 1) as f32 - 0.5) * size;
            let z = (row as f32 / (n - 1) as f32 - 0.5) * size;
            let mut y = 0.0;
            for (dx, dz, phase) in drops {
                let d = ((x - dx).powi(2) + (z - dz).powi(2)).sqrt();
                y += 0.16 * (d * 2.4 - phase * 2.0).cos() * (-d * 0.3).exp();
            }
            h.push(y);
        }
    }
    WaterHeights {
        resolution: n,
        size,
        heights: Arc::from(h),
    }
}

/// `water-heights`: og.WaterSurface's heights (`WaterBody::heights`, a CPU
/// height field: a game's own simulation) displacing a lake's surface,
/// with the medium's colour by depth and the contact foam round what
/// breaks it. A pool under an afternoon sky: a sand bed sloping
/// from 0.5 m under the surface at the near edge to 4 m at the far one
/// (shallow to deep colour), grass banks either side, four posts and a red
/// ball breaking the surface with foam round them, the rings of three drops
/// rippling it, the sky and the posts reflected.
pub fn heights(g: &mut GfxScene) -> Result<(), String> {
    let scene = &mut g.scene;
    let sand = scene.add_material(Material {
        base_color: [0.76, 0.68, 0.5, 1.0],
        roughness: 0.9,
        ..Default::default()
    });
    let grass = scene.add_material(Material {
        base_color: [0.3, 0.42, 0.2, 1.0],
        roughness: 0.95,
        ..Default::default()
    });
    let wood = scene.add_material(Material {
        base_color: [0.42, 0.28, 0.16, 1.0],
        roughness: 0.7,
        ..Default::default()
    });
    let red = scene.add_material(Material {
        base_color: [0.8, 0.16, 0.1, 1.0],
        roughness: 0.4,
        ..Default::default()
    });
    // The bed: a slab sloping from 0.5 m below the surface at the near
    // edge to 4 m at the far one; grass banks on both sides.
    let bed = scene.add_mesh(shapes::cuboid(Vec3::new(60.0, 0.4, 60.0)));
    scene.add_instance(
        bed,
        sand,
        Mat4::from_translation(Vec3::new(0.0, -2.8, -22.0)) * Mat4::from_rotation_x(-0.07),
    );
    let bank = scene.add_mesh(shapes::cuboid(Vec3::new(20.0, 2.0, 60.0)));
    for x in [-17.0f32, 17.0] {
        scene.add_instance(
            bank,
            grass,
            Mat4::from_translation(Vec3::new(x * 1.12, -1.6, -22.0))
                * Mat4::from_rotation_z(x.signum() * 0.35),
        );
    }
    let post = scene.add_mesh(shapes::cuboid(Vec3::new(0.35, 4.0, 0.35)));
    for (x, z) in [(-3.0f32, -2.0f32), (-1.0, -5.0), (2.5, -3.0), (4.0, -8.0)] {
        scene.add_instance(post, wood, Mat4::from_translation(Vec3::new(x, 0.6, z)));
    }
    let ball = scene.add_mesh(shapes::sphere(24, 16));
    scene.add_instance(
        ball,
        red,
        Mat4::from_translation(Vec3::new(0.6, 0.15, -1.0)) * Mat4::from_scale(Vec3::splat(1.2)),
    );
    let sun = Vec3::new(-0.5, 0.45, -0.75);
    scene.lighting.light = DirectionalLight {
        direction_to_light: sun,
        color: Vec3::new(1.0, 0.92, 0.8),
        ..Default::default()
    };
    scene.lighting.environment = Environment {
        sky: ProceduralSky {
            sun_direction: sun,
            sun_color: Vec3::new(1.0, 0.9, 0.75),
            look: None,
        },
        background: Background::Sky,
        ..Environment::default()
    };
    scene.world.water.push(WaterBody {
        heights: Some(ripples(64, 22.0)),
        ..super::forms::lake(Vec3::new(0.0, 0.0, -6.0), Vec2::new(40.0, 90.0))
    });
    scene.frame.camera = Camera {
        position: Vec3::new(0.0, 2.6, 6.0),
        target: Vec3::new(0.0, 0.0, -6.0),
        ..Default::default()
    };
    Ok(())
}
