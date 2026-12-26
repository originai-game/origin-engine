//! Objects with materials of their own standing in the terrain, their feet
//! blending into it (`InstanceFx::seam`): `terrain-seam`.

use super::island::camera_at;
use super::noise::fbm;
use crate::registry::{GfxScene, Variant};
use crate::stage::textures::smooth;
use crate::stage::{kit, light};
use glam::{Mat4, Vec2, Vec3};
use og_render::{
    RenderScene, ScatterDraw, Terrain, TerrainControl, TerrainData, TerrainLayer, TerrainScatter,
};
use std::sync::Arc;

pub(super) const VARIANTS: &[Variant] = &[
    Variant::look("wall", |g| look(g, [-1.6, 1.0, 3.3], [-3.6, 0.35, 0.4])),
    Variant::look("boulder", |g| look(g, [3.6, 1.2, 4.2], [2.6, 0.3, 1.2])),
    Variant::look("stones", |g| look(g, [7.4, 1.1, 3.4], [6.4, 0.3, 0.8])),
    Variant::look("steps", |g| look(g, [-7.6, 1.2, 5.9], [-9.0, 0.3, 2.6])),
    Variant::look("strewn", |g| look(g, [-2.0, 0.9, 7.6], [-3.2, 0.1, 4.6])),
    Variant::look("overcast", overcast),
    Variant::look("dissolving", dissolving),
];

/// The field's side in metres and its samples across.
const SIZE: f32 = 64.0;
const SAMPLES: u32 = 257;

fn height(x: f32, z: f32) -> f32 {
    0.5 * fbm(x / 9.0, z / 9.0, 3, 211)
}

fn on_ground(x: f32, z: f32) -> Vec3 {
    Vec3::new(x, height(x, z), z)
}

fn look(g: &mut GfxScene, from: [f32; 3], to: [f32; 3]) -> Result<(), String> {
    let up = |[x, y, z]: [f32; 3]| on_ground(x, z) + Vec3::Y * y;
    g.scene.frame.camera = camera_at(up(from), up(to));
    g.scene.frame.camera.near = 0.05;
    Ok(())
}

/// The meadow (red) with a path of trodden earth (green) along z past the
/// steps' foot.
fn meadow(scene: &mut RenderScene) {
    let cell = SIZE / (SAMPLES - 1) as f32;
    let at = |i: u32| i as f32 * cell - SIZE * 0.5;
    let heights: Vec<f32> = (0..SAMPLES * SAMPLES)
        .map(|i| height(at(i % SAMPLES), at(i / SAMPLES)))
        .collect();
    let side = 512u32;
    let mut rgba = Vec::with_capacity((side * side * 4) as usize);
    for i in 0..side * side {
        let p = (Vec2::new((i % side) as f32, (i / side) as f32) + 0.5) / side as f32 * SIZE
            - SIZE * 0.5;
        let off = (p.x + 9.0 + 1.2 * fbm(p.y / 6.0, 0.4, 2, 223)).abs()
            + 0.5 * fbm(p.x / 0.9, p.y / 0.9, 3, 227);
        let earth = ((1.0 - smooth(1.5, 2.1, off)) * 255.0) as u8;
        rgba.extend_from_slice(&[255 - earth, earth, 0, 0]);
    }
    let handle = scene.add_terrain(TerrainData {
        size: Vec2::splat(SIZE),
        columns: SAMPLES,
        rows: SAMPLES,
        heights: Arc::from(heights),
        control: Some(TerrainControl {
            width: side,
            height: side,
            rgba: rgba.into(),
            tracks: false,
        }),
        holes: None,
        halo: None,
        start: [0, 0],
    });
    let (grass, grass_normal) = kit::layer_maps(scene, "grass");
    let (rock, rock_normal) = kit::layer_maps(scene, "rock");
    scene.world.terrains.push(Terrain {
        layers: vec![
            TerrainLayer {
                albedo: Some(grass),
                normal: Some(grass_normal),
                color: Vec3::new(0.72, 1.05, 0.5),
                roughness: 0.95,
                tile: 2.0,
                ..Default::default()
            },
            TerrainLayer {
                albedo: Some(rock),
                normal: Some(rock_normal),
                color: Vec3::new(0.78, 0.55, 0.36),
                roughness: 0.95,
                tile: 1.6,
                ..Default::default()
            },
        ],
        height_blend: 0.5,
        ..Terrain::new(handle)
    });
}

/// `terrain-seam`: a rubble wall standing in grass, a boulder sunk to its
/// middle, two stones leaning through each other, stone steps down to a
/// path of trodden earth and stones strewn by the scatter, each with a
/// material of its own (no terrain stamp): their feet take the ground's
/// colour, normal and roughness over the material's default seam width.
pub(super) fn seam(g: &mut GfxScene) -> Result<(), String> {
    let mut scene = RenderScene::new();
    meadow(&mut scene);
    let first = scene.objects.instances.len();
    let stone = kit::surface(&mut scene, "stone");
    let block = |scene: &mut RenderScene, min: Vec3, max: Vec3| {
        let mesh = scene.add_mesh(kit::block(min, max, 1.6));
        scene.add_instance(mesh, stone, Mat4::IDENTITY);
    };
    block(
        &mut scene,
        Vec3::new(-6.6, -0.8, -0.2),
        Vec3::new(-0.6, 1.15, 0.3),
    );
    for k in 0..4 {
        let (z, top) = (2.6 - 0.36 * k as f32, 0.16 * (k + 1) as f32);
        let base = height(-9.0, 2.6);
        block(
            &mut scene,
            Vec3::new(-10.1, base - 0.8, -0.6),
            Vec3::new(-7.9, base + top, z),
        );
    }
    let boulder = kit::boulder(&mut scene);
    let mut sunk = |x: f32, z: f32, size: f32, depth: f32, yaw: f32, tip: f32| {
        let stand = boulder.transform(Vec3::ZERO, yaw, size);
        let at = on_ground(x, z) - Vec3::Y * size * depth;
        boulder.place_by(
            &mut scene,
            Mat4::from_translation(at) * Mat4::from_rotation_z(tip) * stand,
        );
    };
    sunk(2.4, 0.8, 1.7, 0.5, 0.6, 0.1);
    sunk(6.0, 0.6, 1.3, 0.4, 2.1, 0.2);
    sunk(6.9, 0.9, 1.1, 0.4, 4.0, -0.25);
    for i in &mut scene.objects.instances[first..] {
        i.fx.seam = 15;
    }
    // Stones strewn over the meadow, by the terrain's scatter.
    let (mesh, material) = boulder.rooted(&mut scene, 0.35);
    scene.world.scatters.push(ScatterDraw {
        id: 1,
        terrain: 0,
        mesh,
        material,
        scatter: TerrainScatter {
            density: 0.12,
            scale: [0.5, 1.6],
            tilt: 0.3,
            sink: 0.12,
            align: 1.0,
            footprint: 1.0,
            seam: true,
            ..Default::default()
        },
        impostor: None,
        with: None,
        lods: Default::default(),
        lod_materials: Default::default(),
        instances: None,
    });
    light::afternoon(&mut scene);
    scene.lighting.light.max_shadow_distance = 60.0;
    light::fair_sky(&mut scene, 8.2);
    g.scene = scene;
    look(g, [-1.5, 2.2, 8.0], [-1.5, 0.2, 0.0])
}

/// Going while they blend: the wall and the steps by the screen's dither,
/// the stones in holes over their own surfaces.
fn dissolving(g: &mut GfxScene) -> Result<(), String> {
    for (k, i) in g.scene.objects.instances.iter_mut().enumerate() {
        i.fx.reveal = 0.6;
        i.fx.grain = if k < 5 { 0.0 } else { 0.12 };
    }
    look(g, [1.4, 1.6, 5.2], [0.8, 0.3, 0.4])
}

/// Under a closed deck of cloud: no sun, so nothing but the surfaces'
/// own colours and the sky's light tells them apart.
fn overcast(g: &mut GfxScene) -> Result<(), String> {
    let clouds = crate::stage::sky::deck_of(0.95, 900.0);
    light::physical_light(&mut g.scene, 10.2, og_render::PhysicalAtmosphere::EARTH);
    clouds.light_scene(&mut g.scene);
    g.scene.atmosphere.clouds = Some(clouds);
    Ok(())
}
