//! Wind on placed models and grass (the cook's trees as og.Model with
//! `og.Model.sway`, their trunks, branches and leaves swinging about the
//! pivots the cook gave them; og.Grass in og.Wind): `vegetation-wind`.

use crate::registry::GfxScene;
use crate::stage::kit;
use crate::stage::light::fair_sky;
use crate::stage::plants::{bundle, plant};
use glam::{Mat4, Vec3};
use og_render::{
    Camera, DirectionalLight, Grass, GrassDraw, Projection, Terrain, TerrainData, TerrainLayer,
    Wind,
};

/// Where the first swaying pine and the still column stand (their roots).
const SWAYING_AT: Vec3 = Vec3::new(-5.0, 0.0, 0.0);
const STILL_AT: Vec3 = Vec3::new(6.5, 0.0, 2.0);
/// The trees' `og.Model.sway`: how much of og.Wind's lean they take.
const SWAY: f32 = 1.0;
/// The wind's tick (60 Hz): 1.5 s in.
const TICK: u64 = 90;

/// The wind of `vegetation-wind`: along +x, a strong lean in gusts.
fn gale() -> Wind {
    Wind {
        strength: 0.15,
        direction: Vec3::X,
        speed: 3.0,
        gust: 0.5,
        ..Wind::default()
    }
}

/// The hilltop: a gentle swell over a rise of 3 m that is level again
/// 130 m out, where the kit's hills take over (m).
fn hill(x: f32, z: f32) -> f32 {
    let rise = 1.0 - crate::stage::textures::smooth(0.0, 130.0, (x * x + z * z).sqrt());
    0.5 * (x * 0.06 + 0.4).sin() * (z * 0.05).cos() + 3.0 * rise
}

/// `vegetation-wind`: og.Wind bending placed models (their instances'
/// sway, `og.Model.sway`) and og.Grass with them.
/// A hilltop meadow in a gale along +x 1.5 s in: the cook's pines and an
/// oak leaning downwind (to the right), their branches and leaves swinging
/// at their own frequencies, the grass leaning with them, a ruin's column,
/// arch and stones upright among them; the trees' shadows lean with them.
pub fn wind(g: &mut GfxScene) -> Result<(), String> {
    let bundle = bundle()?;
    let scene = &mut g.scene;
    scene.lighting.light = DirectionalLight {
        direction_to_light: Vec3::new(-0.45, 0.5, 0.62).normalize(),
        max_shadow_distance: 90.0,
        ..Default::default()
    };
    fair_sky(scene, 8.3);
    // Out past where the kit's hills leave the ground.
    let (n, size) = (257u32, 512.0f32);
    let cell = size / (n - 1) as f32;
    let heights: Vec<f32> = (0..n * n)
        .map(|i| {
            let (c, r) = ((i % n) as f32, (i / n) as f32);
            hill(c * cell - size * 0.5, r * cell - size * 0.5)
        })
        .collect();
    let terrain = scene.add_terrain(TerrainData {
        heights: heights.into(),
        ..TerrainData::flat(glam::Vec2::splat(size), n, n)
    });
    let (grass, grass_normal) = kit::layer_maps(scene, "grass");
    scene.world.terrains.push(Terrain {
        layers: vec![TerrainLayer {
            albedo: Some(grass),
            normal: Some(grass_normal),
            roughness: 0.95,
            tile: 3.5,
            anti_tiling: 0.5,
            macro_tint: 0.5,
            macro_relief: 0.5,
            ..Default::default()
        }],
        ..Terrain::new(terrain)
    });
    scene.world.grass.push(GrassDraw {
        terrain: 0,
        grass: Grass {
            ..Default::default()
        },
    });
    let w = gale();
    scene.atmosphere.wind = Some(w);
    let ground = |at: Vec3| Vec3::new(at.x, hill(at.x, at.z), at.z);

    let column = kit::prop(scene, "column");
    column.place(scene, ground(STILL_AT), 0.4, 6.0);
    let pine = plant(scene, &bundle, "pine")?;
    let oak = plant(scene, &bundle, "oak")?;
    pine.place(scene, Mat4::from_translation(ground(SWAYING_AT)), SWAY);
    // (where, turn, the tree, its scale: young pines at 0.65 of the grown)
    for (at, yaw, tree, size) in [
        (Vec3::new(-11.5, 0.0, -6.0), 2.1f32, &pine, 0.65f32),
        (Vec3::new(1.5, 0.0, -11.0), 4.0, &pine, 1.0),
        (Vec3::new(-19.0, 0.0, -16.0), 0.9, &pine, 1.0),
        (Vec3::new(15.0, 0.0, -21.0), 5.2, &oak, 1.0),
        (Vec3::new(-28.0, 0.0, -30.0), 3.0, &pine, 0.65),
        (Vec3::new(26.0, 0.0, -34.0), 1.4, &pine, 1.0),
    ] {
        let m = Mat4::from_translation(ground(at))
            * Mat4::from_rotation_y(yaw)
            * Mat4::from_scale(Vec3::splat(size));
        tree.place(scene, m, SWAY);
    }
    // What is left of the ruin: stones the wind does not move.
    let arch = kit::prop(scene, "arch");
    arch.place(scene, ground(Vec3::new(11.5, 0.0, -5.0)), 0.5, 7.0);
    let broken = kit::prop(scene, "column_broken");
    broken.place(scene, ground(Vec3::new(9.5, 0.0, 4.5)), 2.6, 2.2);
    let boulder = kit::boulder(scene);
    for (x, z, height, yaw) in [
        (-8.5f32, 3.5f32, 1.3f32, 0.7f32),
        (2.5, 2.0, 0.8, 3.9),
        (-2.0, -5.5, 1.7, 5.0),
    ] {
        let foot = ground(Vec3::new(x, 0.0, z)) - Vec3::Y * 0.25 * height;
        boulder.place(scene, foot, yaw, height);
    }
    kit::hills(scene, None);
    scene.frame.tick = TICK;
    crate::stage::clock::blow(scene);
    let eye = ground(Vec3::new(1.0, 0.0, 21.0));
    scene.frame.camera = Camera {
        position: eye + Vec3::Y * 1.7,
        target: Vec3::new(0.5, 5.6, 0.0),
        projection: Projection::Perspective {
            fov_y_degrees: 45.0,
        },
        ..Default::default()
    };
    Ok(())
}
