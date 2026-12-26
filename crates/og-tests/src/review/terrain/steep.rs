//! A terrain's steep walls (biplanar rock, displacement and stamps):
//! `terrain-steep`.

use super::island::{camera_at, fair_afternoon};
use super::noise::fbm;
use crate::registry::GfxScene;
use crate::stage::textures::{hash2, smooth};
use glam::{Mat4, Vec2, Vec3};
use og_render::{RenderScene, ScatterDraw, Terrain, TerrainData, TerrainLayer, TerrainScatter};
use std::sync::Arc;

/// The rock layer's tile, in metres.
const ROCK_TILE: f32 = 4.0;

/// Where `terrain-steep`'s cliff stands at z 0 (its foot along x) and its
/// height above the valley.
const STEEP_FOOT: f32 = 0.0;
const STEEP_HEIGHT: f32 = 60.0;

/// Where `terrain-steep`'s camera stands along the cliff (z).
const STEEP_EYE_Z: f32 = 100.0;

/// `terrain-steep`'s cliff line: where the wall's foot stands along x at
/// `z`. It bends round the valley (1 m further out every 16 m along z at
/// 64 m, so the cliff closes the view either way) and stands out in
/// buttresses 20 m proud between bays.
fn steep_foot(z: f32) -> f32 {
    STEEP_FOOT
        + z * z / 2048.0
        + 56.0 * fbm(z / 130.0, 0.3, 2, 77)
        + 12.0 * fbm(z / 30.0, 1.7, 2, 78)
}

/// The plateau's height above the valley at `z` (45 to 75 m).
fn steep_top(z: f32) -> f32 {
    STEEP_HEIGHT + 40.0 * fbm(z / 110.0, 4.4, 2, 79)
}

/// The scree's height against the wall at `z`: fans up to 20 m in some
/// bays, none in others.
fn steep_fan(z: f32) -> f32 {
    (9.0 + 30.0 * fbm(z / 55.0, 7.3, 2, 84)).max(0.0)
}

/// `terrain-steep`'s ground: a valley for x past the cliff's foot, scree
/// fans against the wall falling at 32°, and an 85° wall up to the
/// plateau in three steps, the two ledges between them at heights and of
/// widths that change along it (each there over about half its length).
fn steep_height(x: f32, z: f32) -> f32 {
    let top = steep_top(z);
    let valley = 1.6 * fbm(x / 45.0, z / 45.0, 3, 83);
    // Metres into the wall from its foot.
    let t = steep_foot(z) - x;
    let scree = (steep_fan(z) - 0.62 * (-t).max(0.0)).max(0.0);
    let rubble = 1.4 * fbm(x / 4.0, z / 4.0, 2, 87) * smooth(0.0, 3.0, scree);
    let rise = 85f32.to_radians().tan();
    let ledges = [
        (
            0.34 + 0.3 * fbm(z / 50.0, 2.2, 2, 86),
            (16.0 * fbm(z / 45.0, 5.1, 2, 85) + 1.5).max(0.0),
        ),
        (
            0.7 + 0.22 * fbm(z / 38.0, 8.2, 2, 88),
            (14.0 * fbm(z / 52.0, 9.1, 2, 89) + 1.0).max(0.0),
        ),
    ];
    let (mut wall, mut left) = (0.0, t.max(0.0));
    for (at, width) in ledges {
        let up = (at * top - wall).max(0.0);
        if left <= up / rise {
            break;
        }
        wall += up;
        left -= up / rise;
        let on = left.min(width);
        wall += on * 0.3;
        left -= on;
    }
    wall += left * rise;
    valley + (scree + rubble + wall).min(top.max(scree))
}

/// Where `terrain-steep`'s wall stands along x at `z`, `height` metres above
/// the valley (the first half metre in from its foot that reaches it).
fn steep_face(z: f32, height: f32) -> f32 {
    let foot = steep_foot(z);
    (0..160)
        .map(|i| foot - i as f32 * 0.5)
        .find(|&x| steep_height(x, z) >= height)
        .unwrap_or(foot - 80.0)
}

/// `terrain-steep`: a height field's sheer walls drawn by a terrain's slope
/// layers (biplanar past 45°, up to overhanging), its layers' displacement
/// out to `Terrain.displacement_distance`, terrain stamps (crags) and a
/// scatter of rocks on the scree. A cliff 45 to 75 m high round a valley
/// (85° walls in steps, facing +x), seen along its foot from the valley
/// floor: buttresses and bays, ledges, scree fans with their stones, crags
/// standing out of the wall and over its edge, pines below for its size,
/// og.Grass on the flat. The two projections facing a wall keep its cracks
/// the shape they have on a boulder, not streaks down it.
pub fn steep(g: &mut GfxScene) -> Result<(), String> {
    use crate::stage::kit;
    let mut scene = RenderScene::new();
    let n = 1025u32;
    let size = 512.0;
    let cell = size / (n - 1) as f32;
    let mut heights = Vec::with_capacity((n * n) as usize);
    for r in 0..n {
        for c in 0..n {
            heights.push(steep_height(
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
        halo: None,
        start: [0, 0],
    });
    let (grass, grass_normal) = kit::layer_maps(&mut scene, "grass");
    let (rock, rock_normal) = kit::layer_maps(&mut scene, "rock");
    let stone = TerrainLayer {
        albedo: Some(rock),
        normal: Some(rock_normal),
        roughness: 0.85,
        anti_tiling: 0.6,
        macro_tint: 0.5,
        macro_relief: 0.5,
        slope_fade: 6.0,
        displacement: 0.35,
        ..Default::default()
    };
    scene.world.terrains.push(Terrain {
        layers: vec![
            TerrainLayer {
                albedo: Some(grass),
                normal: Some(grass_normal),
                color: Vec3::new(0.72, 1.05, 0.5),
                roughness: 0.95,
                tile: 3.5,
                anti_tiling: 0.5,
                slope: [0.0, 24.0],
                slope_fade: 6.0,
                ..Default::default()
            },
            // The walls, and the undersides of the crags that overhang
            // them (a face turned down is past 90° from flat).
            TerrainLayer {
                color: Vec3::new(0.9, 0.86, 0.82),
                tile: ROCK_TILE * 2.5,
                slope: [44.0, 180.0],
                ..stone
            },
            // The scree and the ledges' edges: the same rock broken small.
            TerrainLayer {
                color: Vec3::new(1.05, 1.0, 0.96),
                tile: ROCK_TILE,
                slope: [24.0, 44.0],
                ..stone
            },
        ],
        height_blend: 0.6,
        displacement_distance: 70.0,
        ..Terrain::new(handle)
    });
    let ground = |x: f32, z: f32| Vec3::new(x, steep_height(x, z), z);
    // A cliff block: slabby, stepped ledges and chipped edges.
    let boulder = kit::rock(
        &mut scene,
        &og_shape::generators::Rock {
            size: Vec3::new(1.0, 1.1, 1.0).as_dvec3(),
            seed: 3,
            facets: 18,
            anisotropy: 0.7,
            ledges: 4,
            ledge_depth: 0.4,
            chips: 16,
            ..Default::default()
        },
        6.0,
        [0.9, 0.87, 0.83],
    );
    let (rock_mesh, rock_material) = boulder.parts()[0];
    let unit = boulder.max - boulder.min;
    let mid = (boulder.min + boulder.max) * 0.5;
    // Crags: the boulder's shape as a terrain stamp `size` metres along
    // x, y and z, its middle at `at`, turned and tipped, taking the
    // ground's look over its lowest `blend` metres.
    let crag = |scene: &mut RenderScene, at: Vec3, size: Vec3, yaw: f32, tip: f32, blend: f32| {
        scene
            .world
            .terrain_stamps
            .push(og_render::TerrainStampDraw {
                terrain: 0,
                mesh: rock_mesh,
                transform: Mat4::from_translation(at)
                    * Mat4::from_rotation_y(yaw)
                    * Mat4::from_rotation_z(tip)
                    * Mat4::from_scale(size / unit)
                    * Mat4::from_translation(-mid),
                blend,
                layer: None,
                aged: None,
                strata: og_render::Strata::None,
                join: 0.0,
                cast_shadows: true,
            });
    };
    for k in 0..26 {
        let h = |i: i32| hash2(k, i, 0xc7a9);
        let z = -170.0 + 300.0 * (k as f32 + h(0)) / 26.0;
        let top = steep_top(z);
        // A third over the plateau's edge, the rest out of the walls.
        let level = if k % 3 == 0 { 0.96 } else { 0.18 + 0.66 * h(1) };
        let across = 13.0 + 20.0 * h(2);
        let size = Vec3::new(across * 0.7, 10.0 + 16.0 * h(3), across);
        let base = steep_height(steep_foot(z) + 30.0, z);
        // Its middle a fifth of its depth inside the wall.
        let at = Vec3::new(
            steep_face(z, base + level * top) - size.x * 0.2,
            base + level * top,
            z,
        );
        crag(&mut scene, at, size, 6.3 * h(4), 0.5 * (h(5) - 0.5), 1.5);
    }
    // Blocks fallen onto the fans and the valley's edge, half sunk.
    for k in 0..22 {
        let h = |i: i32| hash2(k, i, 0xb10c);
        let z = -150.0 + 270.0 * h(0);
        let x = steep_foot(z) + 2.0 + 30.0 * h(1) * h(1);
        let across = 2.5 + 7.0 * h(2) * h(2);
        let size = Vec3::new(
            across,
            across * (0.6 + 0.5 * h(3)),
            across * (0.8 + 0.5 * h(4)),
        );
        // Clear of where the camera stands.
        if (z - STEEP_EYE_Z).abs() < 16.0 && x - steep_foot(z) > 24.0 {
            continue;
        }
        let at = ground(x, z) + Vec3::Y * size.y * 0.18;
        crag(&mut scene, at, size, 6.3 * h(5), 0.6 * (h(6) - 0.5), 0.4);
    }
    // The scree's stones.
    scene.world.scatters.push(ScatterDraw {
        id: 0,
        terrain: 0,
        mesh: rock_mesh,
        material: rock_material,
        lod_materials: Default::default(),
        instances: None,
        scatter: TerrainScatter {
            layers: 1 << 2,
            density: 0.3,
            scale: [0.25 / unit.y, 1.3 / unit.y],
            align: 0.7,
            seed: 21,
            sway: 0.0,
            ..Default::default()
        },
        impostor: None,
        with: None,
        lods: Default::default(),
    });
    // The valley: pines in stands clear of the fans.
    let pine = kit::prop(&mut scene, "pine");
    for k in 0..40 {
        let h = |i: i32| hash2(k, i, 0x57ee);
        let z = -160.0 + 260.0 * h(0);
        let x = steep_foot(z) + steep_fan(z) / 0.62 + 6.0 + 60.0 * h(1) * h(1);
        // Clear of the camera and its line along the wall.
        if (z - STEEP_EYE_Z).abs() < 34.0 && x - steep_foot(z) < 70.0 {
            continue;
        }
        pine.place(
            &mut scene,
            ground(x, z) - Vec3::Y * 0.3,
            h(3) * 6.3,
            10.0 + 7.0 * h(2),
        );
    }
    // The valley's meadow.
    scene.world.grass.push(og_render::GrassDraw {
        terrain: 0,
        grass: og_render::Grass {
            ..Default::default()
        },
    });
    fair_afternoon(&mut scene);
    scene.frame.camera = camera_at(
        ground(steep_foot(STEEP_EYE_Z) + 42.0, STEEP_EYE_Z) + Vec3::Y * 1.8,
        Vec3::new(steep_foot(-40.0) - 4.0, STEEP_HEIGHT * 0.8, -40.0),
    );
    g.scene = scene;
    Ok(())
}
