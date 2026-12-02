//! Wind on placed models and grass (og-render's `wind_shader`, og-runtime's
//! `og.Model.sway`, og.Grass in og.Wind): `vegetation-wind`.

use crate::registry::GfxScene;
use crate::stage::kit;
use crate::terrain_scenes::fair_sky;
use glam::{Mat4, Vec3};
use og_render::{
    Camera, DirectionalLight, Grass, GrassDraw, MaterialHandle, MeshHandle, Projection,
    RenderScene, Terrain, TerrainData, TerrainLayer, Wind,
};

/// Where the first swaying pine and the still column stand (their roots),
/// and the pine's height.
const SWAYING_AT: Vec3 = Vec3::new(-5.0, 0.0, 0.0);
const STILL_AT: Vec3 = Vec3::new(6.5, 0.0, 2.0);
const PINE: f32 = 12.0;
/// The pines' `og.Model.sway`: how much of og.Wind's lean they take.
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
    let rise = 1.0 - crate::fx_scenes::smooth(0.0, 130.0, (x * x + z * z).sqrt());
    0.5 * (x * 0.06 + 0.4).sin() * (z * 0.05).cos() + 3.0 * rise
}

/// The kit's pine `height` metres tall with its root at its origin, the
/// size in its vertices: the wind hook leans a model by its own units
/// (`og.Wind.strength` a metre of height), so a model that sways is one
/// made in metres. Its material is a copy running the wind shader, its
/// parameters `w`'s at `tick` and the pine's top.
fn swaying_pine(
    scene: &mut RenderScene,
    height: f32,
    w: &Wind,
    tick: u64,
) -> (MeshHandle, MaterialHandle) {
    let pine = kit::prop(scene, "pine");
    let (mesh, material) = pine.rooted(scene, height);
    let look = scene.material(material).expect("the pine's bark").clone();
    let material = scene.add_material(look);
    let shader = scene.add_shader(og_render::wind_shader());
    scene.set_material_shader(material, Some(shader));
    let phase = og_render::wind_phases(w, tick, 60.0);
    let k = std::f32::consts::TAU / og_render::WIND_WAVELENGTH;
    scene.set_shader_param(material, "wind", &[1.0, 0.0, w.strength * SWAY, w.gust]);
    scene.set_shader_param(material, "wave", &[phase[0], phase[1], k, height]);
    (mesh, material)
}

/// `vegetation-wind`: og.Wind bending placed models through their
/// material's wind hook (`og_render::wind_shader`, the parameters
/// `og.Model.sway` sets: `wind_phases` at the tick) and og.Grass with them.
/// A hilltop meadow in a gale along +x 1.5 s in: pines leaning downwind (to
/// the right), their tops about two metres over, the grass leaning with
/// them, a ruin's column, arch and stones upright among them; the pines'
/// shadows lean with them.
pub fn wind(g: &mut GfxScene) -> Result<(), String> {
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
            macro_variation: 0.5,
            ..Default::default()
        }],
        ..Terrain::new(terrain)
    });
    scene.world.grass.push(GrassDraw {
        terrain: 0,
        grass: Grass {
            cast_shadows: true,
            ..Default::default()
        },
    });
    let w = gale();
    scene.atmosphere.wind = Some(w);
    let ground = |at: Vec3| Vec3::new(at.x, hill(at.x, at.z), at.z);

    let column = kit::prop(scene, "column");
    column.place(scene, ground(STILL_AT), 0.4, 6.0);
    let (tall, tall_bark) = swaying_pine(scene, PINE, &w, TICK);
    scene.add_instance(tall, tall_bark, Mat4::from_translation(ground(SWAYING_AT)));
    let (short, short_bark) = swaying_pine(scene, 8.5, &w, TICK);
    for (at, yaw, mesh, bark) in [
        (Vec3::new(-11.5, 0.0, -6.0), 2.1f32, short, short_bark),
        (Vec3::new(1.5, 0.0, -11.0), 4.0, tall, tall_bark),
        (Vec3::new(-19.0, 0.0, -16.0), 0.9, tall, tall_bark),
        (Vec3::new(15.0, 0.0, -21.0), 5.2, short, short_bark),
        (Vec3::new(-28.0, 0.0, -30.0), 3.0, short, short_bark),
        (Vec3::new(26.0, 0.0, -34.0), 1.4, tall, tall_bark),
    ] {
        scene.add_instance(
            mesh,
            bark,
            Mat4::from_translation(ground(at)) * Mat4::from_rotation_y(yaw),
        );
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
