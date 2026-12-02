//! Footprints packed into lying snow (og.GrassPusher's trample map on the
//! weather's snow): `terrain-snow-track`.

use crate::fx_scenes::hash2;
use crate::registry::GfxScene;
use glam::{Vec2, Vec3};
use og_render::{Camera, RenderScene, Terrain, TerrainData, TerrainLayer};

/// `terrain-snow-track`'s footprints: one pressed each tick (a tick a
/// second), its frames.
const SNOW_TRACK_STEPS: u32 = 20;

/// The snowfield's gentle swell (m).
fn snowfield_height(x: f32, z: f32) -> f32 {
    0.35 * (x * 0.17).sin() * (z * 0.13 + 0.6).cos() + 0.2 * (x * 0.05 - z * 0.09).sin()
}

/// Where `terrain-snow-track`'s foot comes down on step `k`: left and right
/// of a line that weaves from the ruined gate towards the camera, 0.75 m a
/// stride.
fn snow_track_foot(k: u32) -> Vec3 {
    let z = -12.6 + 0.75 * k as f32;
    let x = 0.5 * (z * 0.21).sin() + if k % 2 == 0 { 0.2 } else { -0.2 };
    Vec3::new(x, snowfield_height(x, z), z)
}

/// `terrain-snow-track`: og.GrassPusher's trample map (the pushers of each
/// tick packing the ground, the old prints refilling) on the weather's
/// lying snow (`SurfaceWeather.snow`), driven tick by tick over
/// [`SNOW_TRACK_STEPS`] frames ([`snow_track_update`]): a deterministic
/// update. A snowfield under a low morning sun after a night's fall (lying
/// snow on the ground, the stones, the ruin and the pines), and the
/// walker's own footprints behind them: from a ruined gate to where the
/// camera stands, each footprint packed darker with its sides shaded as a
/// hollow, the first ones by the gate already filling in. A watchtower and
/// snowed hills beyond.
pub fn snow_track(g: &mut GfxScene) -> Result<(), String> {
    use crate::stage::kit;
    let (size, samples) = (512.0f32, 257u32);
    let cell = size / (samples - 1) as f32;
    let heights: Vec<f32> = (0..samples * samples)
        .map(|i| {
            let (c, r) = ((i % samples) as f32, (i / samples) as f32);
            snowfield_height(-size / 2.0 + c * cell, -size / 2.0 + r * cell)
        })
        .collect();
    let mut scene = RenderScene::new();
    crate::sky_scenes::physical_light(&mut scene, 8.0, og_render::PhysicalAtmosphere::EARTH);
    let h = scene.add_terrain(TerrainData {
        heights: heights.into(),
        ..TerrainData::flat(Vec2::splat(size), samples, samples)
    });
    scene.world.terrains.push(Terrain {
        layers: vec![TerrainLayer {
            color: Vec3::new(0.32, 0.3, 0.27),
            roughness: 0.9,
            ..Default::default()
        }],
        fade_in: false,
        ..Terrain::new(h)
    });
    let ground = |x: f32, z: f32| Vec3::new(x, snowfield_height(x, z), z);
    // Stones by the trail, half under the snow.
    let boulder = kit::boulder(&mut scene);
    for (x, z, height, yaw) in [
        (-2.9f32, -1.6f32, 1.1f32, 0.4f32),
        (3.7, -5.2, 1.7, 2.1),
        (-5.6, -8.4, 2.3, 4.0),
        (2.2, 2.4, 0.7, 5.2),
    ] {
        boulder.place(
            &mut scene,
            ground(x, z) - Vec3::Y * 0.25 * height,
            yaw,
            height,
        );
    }
    // The ruined gate the trail comes through, and what is left of its
    // colonnade.
    let arch = kit::prop(&mut scene, "arch");
    arch.place(&mut scene, ground(0.3, -16.0), std::f32::consts::PI, 6.5);
    let column = kit::prop(&mut scene, "column");
    let broken = kit::prop(&mut scene, "column_broken");
    column.place(&mut scene, ground(-7.5, -18.5), 0.7, 5.2);
    broken.place(&mut scene, ground(-4.6, -15.2), 1.9, 2.0);
    broken.place(&mut scene, ground(6.2, -17.4), 3.3, 2.3);
    column.place(&mut scene, ground(9.5, -20.0), 5.0, 5.2);
    let tower = kit::prop(&mut scene, "watchtower");
    tower.place(&mut scene, ground(34.0, -78.0) - Vec3::Y * 0.4, 2.2, 22.0);
    // Pines either side of the trail's line and out to the hills.
    let pine = kit::prop(&mut scene, "pine");
    for k in 0..110 {
        let h = |i: i32| hash2(k, i, 0x5a0e);
        let (d, a) = (14.0 + 190.0 * h(0) * h(0), 6.3 * h(1));
        let (x, z) = (d * a.cos(), -20.0 + d * a.sin());
        // The trail's line and the view along it stay open, and so does
        // the sun's side of it (the camera's right): the footprints lie
        // in the light.
        let open = x.abs() < 5.0 + 0.12 * z.abs() && z < 12.0;
        let sunward = x > -4.0 && z > -14.0 && Vec2::new(x, z + 4.0).length() < 60.0;
        if open || sunward {
            continue;
        }
        pine.place(
            &mut scene,
            ground(x, z) - Vec3::Y * 0.3,
            6.3 * h(2),
            8.0 + 8.0 * h(3),
        );
    }
    kit::hills(&mut scene, None);
    scene.atmosphere.surface_weather = Some(og_render::SurfaceWeather {
        snow: 1.0,
        snow_depth: 0.1,
        shelter: 0.0,
        ..Default::default()
    });
    scene.frame.tick_rate = 1.0;
    scene.frame.camera = Camera {
        position: ground(0.9, 4.8) + Vec3::Y * 1.55,
        target: ground(0.0, -7.0) + Vec3::Y * 0.5,
        ..Default::default()
    };
    g.scene = scene;
    g.frames = SNOW_TRACK_STEPS;
    g.update = Some(snow_track_update);
    Ok(())
}

/// `terrain-snow-track` at `frame`: tick `frame + 1`, the foot down on
/// step `frame`.
fn snow_track_update(scene: &mut RenderScene, frame: u32) {
    scene.frame.tick = u64::from(frame) + 1;
    scene.atmosphere.grass_pushers = vec![og_render::GrassPusher {
        position: snow_track_foot(frame),
        radius: 0.32,
        height: 1.8,
        strength: 1.0,
    }];
}
