//! Particle fluid drawn as a screen-space surface (`Fluid3d`):
//! `water-fluid-3d`.

use crate::registry::GfxScene;
use crate::stage::textures::hash01;
use glam::{Mat4, Vec3};
use og_render::{Camera, LightDesc, Material, shapes};

/// The fluid's pool: `spacing` apart on a jittered
/// lattice filling a basin's floor to a gently waving surface, as
/// og-physics' og.Fluid3D leaves particles at rest (about half its radius
/// apart).
fn pool(spacing: f32) -> Vec<Vec3> {
    let mut out = Vec::new();
    let (nx, nz) = ((3.0 / spacing) as i32, (1.8 / spacing) as i32);
    let mut i = 0;
    for gx in 0..=nx {
        for gz in 0..=nz {
            let x = -1.5 + gx as f32 * spacing;
            let z = -0.9 + gz as f32 * spacing;
            let top = 0.42 + 0.06 * (x * 2.3).sin() * (z * 3.1).cos();
            let mut y = 0.06;
            while y <= top {
                let j = |salt| (hash01(i, salt) - 0.5) * spacing * 0.3;
                out.push(Vec3::new(x + j(1), y + j(2), z + j(3)));
                y += spacing;
                i += 1;
            }
        }
    }
    out
}

/// A falling drop of radius `r` at `centre`, `spacing` apart.
fn drop(centre: Vec3, r: f32, spacing: f32) -> Vec<Vec3> {
    let n = (r / spacing).ceil() as i32;
    let mut out = Vec::new();
    for x in -n..=n {
        for y in -n..=n {
            for z in -n..=n {
                let p = Vec3::new(x as f32, y as f32, z as f32) * spacing;
                if p.length() <= r {
                    out.push(centre + p);
                }
            }
        }
    }
    out
}

/// `water-fluid-3d`: `Fluid3d`, particle fluids drawn as one screen-space
/// surface each (smoothed depth, refraction of what lies under it,
/// per-particle colours). A stone basin in the shrine court on a clear
/// afternoon: the pool's surface over a glazed mosaic of sea glass, indigo
/// and white rings round a gold star, which shows through it tinted and
/// bent; a drop of amber, shading to red down its particles' own colours,
/// falling into it under a stone lantern's light; a rubble wall behind.
pub fn fluid(g: &mut GfxScene) -> Result<(), String> {
    use crate::stage::kit;
    let scene = &mut g.scene;
    let rubble = crate::stage::court::court(scene);
    let coping = kit::surface_tinted(scene, "stone", [0.62, 0.58, 0.52]);
    // The basin: a raised rim round the pool (the pool spans x ±1.5,
    // z ±0.9).
    for (min, max) in [
        (Vec3::new(-1.9, 0.0, -1.3), Vec3::new(1.9, 0.6, -0.95)),
        (Vec3::new(-1.9, 0.0, -0.95), Vec3::new(-1.55, 0.6, 0.95)),
        (Vec3::new(1.55, 0.0, -0.95), Vec3::new(1.9, 0.6, 0.95)),
        (Vec3::new(-1.9, 0.0, 0.95), Vec3::new(1.9, 0.3, 1.3)),
    ] {
        let wall = scene.add_mesh(kit::block(min, max, 1.0));
        scene.add_instance(wall, coping, Mat4::IDENTITY);
    }
    // The basin's floor: glazed tiles, sea glass to indigo and white.
    let glazes: Vec<_> = [
        [0.1, 0.42, 0.45],
        [0.75, 0.78, 0.74],
        [0.06, 0.16, 0.42],
        [0.18, 0.55, 0.5],
        [0.85, 0.62, 0.22],
    ]
    .into_iter()
    .map(|c| {
        scene.add_material(Material {
            base_color: [c[0], c[1], c[2], 1.0],
            roughness: 0.25,
            ..Default::default()
        })
    })
    .collect();
    let tile = scene.add_mesh(shapes::cuboid(Vec3::new(0.27, 0.03, 0.27)));
    for gx in 0..10 {
        for gz in 0..6 {
            let (x, z) = (-1.35 + gx as f32 * 0.3, -0.75 + gz as f32 * 0.3);
            // Rings of colour round the middle, a gold star at its heart.
            let ring = ((x * x + z * z * 2.2).sqrt() / 0.45) as usize;
            let glaze = if ring == 0 { 4 } else { ring % 4 };
            scene.add_instance(
                tile,
                glazes[glaze],
                Mat4::from_translation(Vec3::new(x, 0.015, z)),
            );
        }
    }
    let spacing = 0.1;
    scene.world.fluids_3d.push(og_render::Fluid3d {
        particles: pool(spacing).into(),
        color: Vec3::new(0.12, 0.45, 0.55),
        opacity: 0.5,
        radius: 0.12,
        volume: spacing.powi(3),
        ..Default::default()
    });
    let falling = drop(Vec3::new(0.35, 1.25, 0.1), 0.3, spacing);
    let colors: Vec<Vec3> = falling
        .iter()
        .map(|p| {
            Vec3::new(1.0, 0.62, 0.1).lerp(Vec3::new(0.8, 0.18, 0.04), (1.25 - p.y) / 0.6 + 0.5)
        })
        .collect();
    scene.world.fluids_3d.push(og_render::Fluid3d {
        particles: falling.into(),
        colors: Some(colors.into()),
        color: Vec3::new(0.95, 0.5, 0.1),
        opacity: 0.95,
        radius: 0.12,
        volume: spacing.powi(3),
        ..Default::default()
    });
    // A stone lantern at the basin's corner, its light on the drop.
    let toro = kit::prop(scene, "toro");
    let fire = crate::stage::court::toro(scene, &toro, Vec3::new(-2.6, 0.0, 0.6), 0.6, 1.6);
    scene.lighting.lights.push(LightDesc {
        position: fire,
        color: Vec3::new(1.0, 0.6, 0.3),
        intensity: 5.0,
        range: 5.0,
        ..Default::default()
    });
    // A low rubble wall behind the basin, closing the view.
    let back = scene.add_mesh(kit::block(
        Vec3::new(-4.5, 0.0, -2.6),
        Vec3::new(4.5, 1.1, -2.2),
        1.5,
    ));
    scene.add_instance(back, rubble, Mat4::IDENTITY);
    // Afternoon: the sun 35° up over the left shoulder.
    crate::stage::light::physical_light_under(scene, Vec3::new(-0.45, 0.6, 0.65));
    scene.lighting.light.cast_shadows = true;
    scene.frame.camera = Camera {
        position: Vec3::new(0.5, 1.9, 2.9),
        target: Vec3::new(0.05, 0.5, -0.4),
        far: 2500.0,
        ..Default::default()
    };
    Ok(())
}
