//! Holes cut in a terrain (`TerrainData::holes`): `terrain-holes`.

use super::island::camera_at;
use super::meadow::island_meadow;
use crate::registry::GfxScene;
use crate::stage::island::{ISLAND_SAMPLES, ISLAND_SIZE, island_height};
use crate::stage::light::fair_sky;
use glam::{Mat4, Vec2, Vec3};
use std::sync::Arc;

/// The pit cut out of the island's meadow in `terrain-holes`: its world
/// x and z ranges (whole 2 m cells).
pub(super) const PIT_X: [f32; 2] = [-60.0, -44.0];
pub(super) const PIT_Z: [f32; 2] = [110.0, 122.0];

/// The pit's centre on the surface it was cut from.
fn pit_center() -> Vec3 {
    let (x, z) = ((PIT_X[0] + PIT_X[1]) * 0.5, (PIT_Z[0] + PIT_Z[1]) * 0.5);
    Vec3::new(x, island_height(x, z), z)
}

/// The cave floor under the pit: 8 m below the pit's lowest corner.
fn pit_floor() -> f32 {
    [PIT_X[0], PIT_X[1]]
        .iter()
        .flat_map(|&x| [PIT_Z[0], PIT_Z[1]].map(|z| island_height(x, z)))
        .fold(f32::MAX, f32::min)
        - 8.0
}

/// The pit's corners on the surface: their lowest and highest heights.
fn pit_rim() -> (f32, f32) {
    [PIT_X[0], PIT_X[1]]
        .iter()
        .flat_map(|&x| [PIT_Z[0], PIT_Z[1]].map(|z| island_height(x, z)))
        .fold((f32::MAX, f32::MIN), |(lo, hi), h| (lo.min(h), hi.max(h)))
}

/// `terrain-holes`: holes in a terrain (`TerrainData::holes`, set again
/// with `set_terrain`), drawn, shadowed and lit as open. The island's
/// meadow with a 16 × 12 m pit cut out of it, a shaft of the ruins walled
/// and floored in cobbles with a kerb round its mouth, a ladder down its
/// north wall, a fallen column and rubble on its floor, seen from over its
/// corner 12 m above the meadow with the sun 75° up: the floor shows
/// through the hole with the sunlight falling through it (the hole casts no
/// shadow; only the walls shade their foot), the meadow round it unbroken.
pub fn holes(g: &mut GfxScene) -> Result<(), String> {
    use crate::stage::kit;
    let mut scene = island_meadow()?;
    let handle = scene.world.terrains[0].terrain;
    let mut data = scene.terrain(handle).expect("the island").clone();
    let (cx, cz) = data.cells();
    let cell = ISLAND_SIZE / (ISLAND_SAMPLES - 1) as f32;
    let mut holes = vec![0u8; (cx * cz) as usize];
    let cells = |r: [f32; 2]| {
        let a = ((r[0] + ISLAND_SIZE * 0.5) / cell) as u32;
        let b = ((r[1] + ISLAND_SIZE * 0.5) / cell) as u32;
        a..b
    };
    for r in cells(PIT_Z) {
        for c in cells(PIT_X) {
            holes[(r * cx + c) as usize] = 1;
        }
    }
    data.holes = Some(Arc::from(holes));
    assert!(scene.set_terrain(handle, data));

    let c = pit_center();
    let floor = pit_floor();
    let kerb = pit_rim().1 + 0.45;
    let stone = kit::surface(&mut scene, "cobbles");
    let paving = scene.add_mesh(kit::slab(
        Vec2::new(PIT_X[0], PIT_Z[0]),
        Vec2::new(PIT_X[1], PIT_Z[1]),
        floor,
        3.0,
    ));
    scene.add_instance(paving, stone, Mat4::IDENTITY);
    // The walls stand outside the hole, 1.2 m thick, the corners closed
    // by the two along x.
    let thick = 1.2;
    for (min, max) in [
        (
            Vec2::new(PIT_X[0] - thick, PIT_Z[0] - thick),
            Vec2::new(PIT_X[1] + thick, PIT_Z[0]),
        ),
        (
            Vec2::new(PIT_X[0] - thick, PIT_Z[1]),
            Vec2::new(PIT_X[1] + thick, PIT_Z[1] + thick),
        ),
        (
            Vec2::new(PIT_X[0] - thick, PIT_Z[0]),
            Vec2::new(PIT_X[0], PIT_Z[1]),
        ),
        (
            Vec2::new(PIT_X[1], PIT_Z[0]),
            Vec2::new(PIT_X[1] + thick, PIT_Z[1]),
        ),
    ] {
        let wall = scene.add_mesh(kit::block(
            Vec3::new(min.x, floor - 0.5, min.y),
            Vec3::new(max.x, kerb, max.y),
            3.0,
        ));
        scene.add_instance(wall, stone, Mat4::IDENTITY);
    }
    let broken = kit::prop(&mut scene, "column_broken");
    broken.place(&mut scene, Vec3::new(c.x - 3.5, floor, c.z - 2.0), 0.8, 2.8);
    let boulder = kit::boulder(&mut scene);
    boulder.place(
        &mut scene,
        Vec3::new(c.x + 2.5, floor - 0.4, c.z + 1.5),
        2.3,
        2.4,
    );
    // Rubble fallen into the north-west corner, and a ladder up the north
    // wall: four lengths end to end, leaning 12° onto the kerb.
    for (i, (dx, dz, r)) in [
        (1.6, 1.4, 1.5),
        (3.4, 1.2, 1.0),
        (1.3, 3.3, 1.1),
        (2.6, 2.6, 0.7),
        (4.8, 1.0, 0.6),
        (1.0, 5.0, 0.6),
    ]
    .into_iter()
    .enumerate()
    {
        boulder.place(
            &mut scene,
            Vec3::new(PIT_X[0] + dx, floor - 0.25 * r, PIT_Z[0] + dz),
            1.7 * i as f32,
            r * 1.3,
        );
    }
    let ladder = kit::prop(&mut scene, "ladder");
    let length = 2.6;
    let lean = Mat4::from_translation(Vec3::new(c.x + 3.0, floor, PIT_Z[0] + 2.2))
        * Mat4::from_rotation_x(-12f32.to_radians());
    for i in 0..4 {
        let along = Mat4::from_translation(Vec3::Y * (i as f32 * length));
        ladder.place_by(
            &mut scene,
            lean * along * ladder.transform(Vec3::ZERO, 0.0, length),
        );
    }
    let column = kit::prop(&mut scene, "column");
    let rim = |x: f32, z: f32| Vec3::new(x, island_height(x, z), z);
    column.place(&mut scene, rim(PIT_X[0] - 3.5, PIT_Z[0] - 3.0), 0.3, 7.0);
    broken.place(&mut scene, rim(PIT_X[1] + 3.5, PIT_Z[0] - 3.0), 1.9, 2.8);

    // The sun 75° up, so it reaches the pit's floor.
    let sun = Vec3::new(0.2, 0.95, 0.15).normalize();
    scene.lighting.light.direction_to_light = sun;
    fair_sky(&mut scene, 11.0);
    scene.frame.camera = camera_at(
        c + Vec3::new(13.0, 12.0, 12.0),
        Vec3::new(c.x - 2.0, floor + 1.5, c.z - 2.0),
    );
    g.scene = scene;
    Ok(())
}
