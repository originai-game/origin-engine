//! `2d-fluid`: 2D fluids drawn as metaballs (`Metaballs`), alone and in
//! groups.

use super::set::backdrop;
use crate::registry::GfxScene;
use glam::{Vec2, Vec3, Vec4};
use og_render::{Background, Camera, Metaballs, RenderScene, Sprite};
use std::sync::Arc;

/// A disc of particles on a jittered hex grid, `spacing` apart.
fn disc(centre: Vec2, radius: f32, spacing: f32, seed: u32) -> Vec<Vec2> {
    let jitter = |i: u32| {
        let mut h = i.wrapping_mul(0x9e37_79b9) ^ seed;
        h = (h ^ (h >> 15)).wrapping_mul(0x85eb_ca6b);
        ((h & 0xffff) as f32 / 65535.0 - 0.5) * 0.04
    };
    let n = (radius / spacing).ceil() as i32 + 1;
    let mut out = Vec::new();
    let mut k = 0;
    for row in -n..=n {
        for col in -n..=n {
            let x = col as f32 * spacing + if row % 2 != 0 { spacing * 0.5 } else { 0.0 };
            let y = row as f32 * spacing * 0.87;
            if x * x + y * y <= radius * radius {
                out.push(centre + Vec2::new(x + jitter(k), y + jitter(k + 1)));
            }
            k += 2;
        }
    }
    out
}

/// Ten fluids in one frame (more than four, packed four channels to a
/// field), on an alchemist's workbench at night before a painted workshop:
/// - top: six lone potions in corked flasks on the shelf, each its own
///   fluid and colour, the glass (layer 2) drawn over the fluid (layer 1);
/// - bottom left, in an oak tray: a group of two (`Metaballs::group`),
///   blue water and orange oil drawn as one surface, a band where their
///   particles are half and half (`mix`) blended between them;
/// - bottom right, in a second tray: a group of two unmixed, green over
///   purple (`lane`), layered with a sharp colour boundary.
///
/// Timed by `og-gfx --costs`.
pub(super) fn fluid(g: &mut GfxScene) -> Result<(), String> {
    let mut scene = RenderScene::new();
    let colors = [
        Vec4::new(0.9, 0.2, 0.2, 0.9),
        Vec4::new(0.95, 0.65, 0.1, 0.9),
        Vec4::new(0.3, 0.8, 0.25, 0.9),
        Vec4::new(0.15, 0.6, 0.9, 0.9),
        Vec4::new(0.55, 0.3, 0.9, 0.9),
        Vec4::new(0.9, 0.35, 0.7, 0.9),
    ];
    for (i, c) in colors.iter().enumerate() {
        scene.sprite.metaballs.push(Metaballs {
            particles: Arc::from(disc(
                Vec2::new(-5.0 + i as f32 * 2.0, 2.4),
                0.7,
                0.14,
                i as u32,
            )),
            radius: 0.24,
            color: *c,
            rim: Vec3::new(1.0, 1.0, 1.0),
            layer: 1,
            ..Default::default()
        });
    }
    // The blend: a pool from x -5.8 to 0.9, water on the left, oil on the
    // right, their mix ramping from x -3.5 to -1.5.
    let pool: Vec<Vec2> = (0..40)
        .flat_map(|col| (0..8).map(move |row| (col, row)))
        .map(|(col, row)| {
            Vec2::new(
                -5.8 + col as f32 * 0.17 + if row % 2 == 1 { 0.085 } else { 0.0 },
                -1.6 + row as f32 * 0.15,
            )
        })
        .collect();
    let share = |p: &Vec2| ((p.x + 3.5) / 2.0).clamp(0.0, 1.0);
    let (left, right): (Vec<Vec2>, Vec<Vec2>) = pool.iter().partition(|p| share(p) < 0.5);
    let mix_of = |ps: &[Vec2]| -> Arc<[[f32; 4]]> {
        ps.iter()
            .map(|p| [1.0 - share(p), share(p), 0.0, 0.0])
            .collect()
    };
    scene.sprite.metaballs.push(Metaballs {
        particles: Arc::from(left.clone()),
        radius: 0.24,
        color: Vec4::new(0.12, 0.45, 0.9, 0.9),
        group: 1,
        lane: 0,
        mix: mix_of(&left),
        layer: 1,
        ..Default::default()
    });
    scene.sprite.metaballs.push(Metaballs {
        particles: Arc::from(right.clone()),
        radius: 0.24,
        color: Vec4::new(1.0, 0.55, 0.1, 0.9),
        group: 1,
        lane: 1,
        mix: mix_of(&right),
        layer: 1,
        ..Default::default()
    });
    // The layers: green (light) over purple (heavy), each pure.
    let tank = |y0: f32, rows: i32| -> Vec<Vec2> {
        (0..16)
            .flat_map(|col| (0..rows).map(move |row| (col, row)))
            .map(|(col, row)| {
                Vec2::new(
                    2.4 + col as f32 * 0.17 + if row % 2 == 1 { 0.085 } else { 0.0 },
                    y0 + row as f32 * 0.15,
                )
            })
            .collect()
    };
    let (heavy, light) = (tank(-1.6, 5), tank(-0.85, 4));
    for (lane, (ps, c)) in [
        (heavy, Vec4::new(0.5, 0.15, 0.6, 0.9)),
        (light, Vec4::new(0.35, 0.85, 0.3, 0.9)),
    ]
    .into_iter()
    .enumerate()
    {
        let n = ps.len();
        let mut m = [0.0; 4];
        m[lane] = 1.0;
        scene.sprite.metaballs.push(Metaballs {
            particles: Arc::from(ps),
            radius: 0.24,
            color: c,
            group: 2,
            lane: lane as u32,
            mix: Arc::from(vec![m; n]),
            layer: 1,
            ..Default::default()
        });
    }
    // Each lone fluid is a potion in a corked flask on the shelf, the
    // glass drawn over it.
    let flask = crate::stage::kit::picture(&mut scene, "sprites2d/flask.png", true);
    for i in 0..6 {
        scene.add_sprite(Sprite {
            texture: Some(flask),
            position: Vec3::new(-5.0 + i as f32 * 2.0, 2.85, 0.0),
            size: Vec2::new(1.9, 2.85),
            layer: 2,
            ..Default::default()
        });
    }
    // The mixing and the layering lie in oak trays on the bench.
    let oak = [0.07, 0.035, 0.02, 1.0];
    for (p, size) in [
        (Vec2::new(-1.0, -2.1), Vec2::new(11.6, 0.4)),
        (Vec2::new(5.4, -2.1), Vec2::new(1.0, 0.4)),
    ] {
        scene.add_sprite(Sprite {
            position: p.extend(0.0),
            size,
            color: oak,
            layer: 2,
            ..Default::default()
        });
    }
    backdrop(
        &mut scene,
        "sprites2d/workshop.jpg",
        Vec2::new(-0.4, 0.9),
        7.0,
        [0.8, 0.78, 0.78, 1.0],
    );
    scene.frame.camera = Camera::orthographic_2d(Vec2::new(-0.4, 0.9), 7.0);
    // A 2D project's look (`RenderScene::flat`).
    scene.flat();
    scene.lighting.environment.background = Background::Color(Vec3::new(0.08, 0.08, 0.1));
    g.scene = scene;
    Ok(())
}
