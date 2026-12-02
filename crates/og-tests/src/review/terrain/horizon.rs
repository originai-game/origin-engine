//! The terrain's horizon shadows past the cascades: `terrain-horizon`.

use super::island::camera_at;
use super::noise::{fbm, ridged};
use crate::fx_scenes::hash2;
use crate::registry::GfxScene;
use crate::terrain_scenes::{afternoon, fair_sky};
use glam::{Vec2, Vec3};
use og_render::{Camera, Projection, RenderScene, Terrain, TerrainData, TerrainLayer};
use std::sync::Arc;

/// `terrain-horizon`'s ridge: where it stands along x, its height at its
/// highest and half-width (m), and the sun's elevation (degrees) from +x
/// behind it.
const HORIZON_RIDGE: f32 = 2000.0;
const HORIZON_RIDGE_HEIGHT: f32 = 300.0;
const HORIZON_RIDGE_WIDTH: f32 = 160.0;
const HORIZON_SUN: f32 = 8.0;
/// The hill `terrain-horizon` is seen from: its top (x, z) and its height.
const HORIZON_HILL: (f32, f32, f32) = (-1500.0, 0.0, 300.0);

/// `terrain-horizon`'s ground: a rolling plain, the ridge along z (its
/// crest between half its height and all of it, its flanks furrowed) and
/// the hill.
fn horizon_height(x: f32, z: f32) -> f32 {
    let d = (x - HORIZON_RIDGE) / HORIZON_RIDGE_WIDTH;
    let crest = 0.5 + 0.53 * ridged(z / 800.0, 0.7, 4, 91).min(0.94);
    let furrows = 0.8 + 0.4 * ridged(x / 260.0, z / 260.0, 3, 95);
    let (kx, kz, kh) = HORIZON_HILL;
    let k = Vec2::new(x - kx, z - kz).length() / 520.0;
    14.0 * fbm(x / 500.0, z / 500.0, 4, 93)
        + HORIZON_RIDGE_HEIGHT * (crest * furrows).min(1.0) * (-d * d).exp()
        + kh * (-k * k).exp()
}

/// `terrain-horizon`: the terrain's horizon map (`Terrain.horizon_shadows`)
/// shading the land past the cascades' 400 m. An 8 km plain with one ridge
/// about 300 m high running along z at x 2 km, the sun 8° up behind it, so
/// the plain in front of it lies in its shade for up to 2 km, the crest's
/// outline along the shade's edge; seen at sunset through a long lens from a
/// hill as high 3.5 km west of it, a ruined gate and pines on the hill's
/// brow.
pub fn horizon(g: &mut GfxScene) -> Result<(), String> {
    use crate::stage::kit;
    let mut scene = RenderScene::new();
    let (n, size) = (1025u32, 8192.0f32);
    let cell = size / (n - 1) as f32;
    let mut heights = Vec::with_capacity((n * n) as usize);
    for r in 0..n {
        for c in 0..n {
            heights.push(horizon_height(
                c as f32 * cell - size * 0.5,
                r as f32 * cell - size * 0.5,
            ));
        }
    }
    let handle = scene.add_terrain(TerrainData {
        size: Vec2::splat(size),
        columns: n,
        rows: n,
        heights: Arc::from(heights),
        control: None,
        holes: None,
    });
    let (grass, grass_normal) = kit::layer_maps(&mut scene, "grass");
    let (rock, rock_normal) = kit::layer_maps(&mut scene, "rock");
    scene.world.terrains.push(Terrain {
        layers: vec![
            TerrainLayer {
                albedo: Some(grass),
                normal: Some(grass_normal),
                color: Vec3::new(0.82, 1.0, 0.5),
                roughness: 0.95,
                tile: 3.5,
                anti_tiling: 0.5,
                macro_variation: 0.6,
                slope: [0.0, 30.0],
                slope_fade: 8.0,
                ..Default::default()
            },
            TerrainLayer {
                albedo: Some(rock),
                normal: Some(rock_normal),
                color: Vec3::new(0.86, 0.84, 0.82),
                roughness: 0.85,
                tile: 18.0,
                triplanar: true,
                anti_tiling: 0.5,
                macro_variation: 0.4,
                slope: [24.0, 90.0],
                slope_fade: 8.0,
                ..Default::default()
            },
        ],
        height_blend: 0.6,
        ..Terrain::new(handle)
    });
    // The brow's set, below the camera: the gate left of the view, pines
    // either side of it down the slope.
    let (kx, kz, _) = HORIZON_HILL;
    let ground = |ahead: f32, right: f32| {
        let (x, z) = (kx + ahead, kz + right);
        Vec3::new(x, horizon_height(x, z), z)
    };
    let arch = kit::prop(&mut scene, "arch");
    let column = kit::prop(&mut scene, "column");
    let broken = kit::prop(&mut scene, "column_broken");
    arch.place(&mut scene, ground(104.0, -15.0), 1.2, 9.5);
    column.place(&mut scene, ground(98.0, -23.0), 0.4, 7.0);
    broken.place(&mut scene, ground(110.0, -8.0), 2.1, 2.8);
    let boulder = kit::boulder(&mut scene);
    boulder.place(&mut scene, ground(92.0, 13.0) - Vec3::Y * 0.6, 0.9, 3.4);
    boulder.place(&mut scene, ground(124.0, 20.0) - Vec3::Y * 0.4, 2.6, 2.2);
    let pine = kit::prop(&mut scene, "pine");
    for k in 0..60 {
        let h = |i: i32| hash2(k, i, 0x4071);
        let side = if k % 2 == 0 { -1.0 } else { 1.0 };
        let ahead = 90.0 + 420.0 * h(0);
        let right = side * (22.0 + (ahead - 60.0) * 0.12 + 150.0 * h(1));
        pine.place(
            &mut scene,
            ground(ahead, right) - Vec3::Y * 0.3,
            h(2) * 6.3,
            10.0 + 7.0 * h(3),
        );
    }
    // The hill's meadow: its blades against the sun.
    scene.world.grass.push(og_render::GrassDraw {
        terrain: 0,
        grass: og_render::Grass {
            cast_shadows: true,
            ..Default::default()
        },
    });
    afternoon(&mut scene);
    let e = HORIZON_SUN.to_radians();
    scene.lighting.light.direction_to_light = Vec3::new(e.cos(), e.sin(), 0.0);
    fair_sky(&mut scene, 6.0 + HORIZON_SUN / 15.0);
    // A clear evening, so the horizon map's shade is what darkens the plain:
    // thin haze, and no cloud's shadow on it.
    if let Some(fog) = &mut scene.atmosphere.fog {
        fog.density = 0.00003;
        fog.height_density = 0.0001;
    }
    if let Some(clouds) = &mut scene.atmosphere.clouds {
        clouds.low.coverage = 0.3;
        clouds.shadows = 0.0;
    }
    scene.frame.camera = Camera {
        projection: Projection::Perspective {
            fov_y_degrees: 40.0,
        },
        ..camera_at(
            ground(62.0, 0.0) + Vec3::Y * 1.8,
            Vec3::new(HORIZON_RIDGE, 0.0, 0.0),
        )
    };
    g.scene = scene;
    Ok(())
}
