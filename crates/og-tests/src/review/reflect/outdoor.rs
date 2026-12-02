//! A reflection probe outdoors: what its capture draws besides the static
//! opaque world.

use crate::fx_scenes::{walker_mesh, walker_palette};
use crate::registry::GfxScene;
use crate::stage::kit;
use crate::terrain_scenes::{grass_scatter, grass_tuft, island_layers};
use glam::{Mat4, Quat, Vec2, Vec3};
use og_render::{
    Camera, Material, ProbeMode, ReflectionProbe, RenderScene, ScatterDraw, SkinnedInstance,
    StandardMaterial, Terrain, TerrainControl, TerrainData, shapes,
};
use std::sync::Arc;

/// The meadow's side (m) and its samples per side.
const MEADOW: f32 = 48.0;
const MEADOW_SAMPLES: u32 = 97;

/// The meadow's height at (x, z): gentle rolls under a metre.
fn meadow_height(x: f32, z: f32) -> f32 {
    0.35 * (x * 0.23).sin() * (z * 0.17).cos() + 0.2 * (x * 0.11 + z * 0.07).sin()
}

/// The meadow: its terrain (the island's layers, all grass) and the
/// island's grass to 15 m, under a low sun.
fn meadow() -> RenderScene {
    let mut scene = RenderScene::new();
    let n = MEADOW_SAMPLES;
    let cell = MEADOW / (n - 1) as f32;
    let mut heights = Vec::with_capacity((n * n) as usize);
    for r in 0..n {
        for c in 0..n {
            let (x, z) = (
                -MEADOW * 0.5 + c as f32 * cell,
                -MEADOW * 0.5 + r as f32 * cell,
            );
            heights.push(meadow_height(x, z));
        }
    }
    let handle = scene.add_terrain(TerrainData {
        size: Vec2::splat(MEADOW),
        columns: n,
        rows: n,
        heights: Arc::from(heights),
        // All grass (red): the island's control map elsewhere paints sand.
        control: Some(TerrainControl {
            width: 2,
            height: 2,
            rgba: Arc::from([255u8, 0, 0, 0].repeat(4)),
        }),
        holes: None,
    });
    let layers = island_layers(&mut scene);
    scene.world.terrains.push(Terrain {
        layers,
        height_blend: 0.6,
        ..Terrain::new(handle)
    });
    let tuft = scene.add_mesh(grass_tuft());
    let grass = scene.add_material(Material {
        base_color: [0.2, 0.33, 0.08, 1.0],
        roughness: 0.85,
        ..Default::default()
    });
    scene.world.scatters.push(ScatterDraw {
        id: 0,
        terrain: 0,
        mesh: tuft,
        material: grass,
        lod_materials: [None; 2],
        instances: None,
        cast_shadows: true,
        scatter: og_render::TerrainScatter {
            distance: 15.0,
            ..grass_scatter()
        },
        impostor: None,
        impostor_distance: 0.0,
        with: None,
        lods: [None; 2],
    });
    crate::sky_scenes::physical_light_under(&mut scene, Vec3::new(0.62, 0.45, 0.4));
    scene
}

/// The probe's position: 1.6 m over the meadow's middle.
fn outdoor_probe() -> Vec3 {
    Vec3::new(0.0, meadow_height(0.0, 0.0) + 1.6, 0.0)
}

/// A baked reflection probe's capture of what is not static opaque mesh:
/// skinned meshes in their current pose, a terrain with grass scattered
/// over it, and a translucent pane; and the terrain and grass inside the
/// probe's box lit by it, blended with the environment towards its
/// faces. A cottage garden on a small rolling meadow (a 48 m terrain with
/// the island's layers, all grass, and the island's grass to 15 m), a
/// silvered gazing ball 1 m across on a plinth beside the probe's capture
/// point, five villagers striding past on the probe's +x side (skinned,
/// each at its own phase of the walk), a red stained-glass screen between
/// two columns on its -z side, pines and a ruined arch behind. The ball
/// reflects the villagers in their pose, the meadow and grass, and the
/// screen over what is behind it.
pub(super) fn reflect_probes_outdoor(g: &mut GfxScene) -> Result<(), String> {
    let mut scene = meadow();
    let p = outdoor_probe();
    let ground = meadow_height;
    let ball = Vec3::new(p.x - 1.2, ground(p.x - 1.2, p.z) + 1.05, p.z);
    // The meadow runs on past the terrain into the hills.
    let grass = kit::surface_tinted(&mut scene, "grass", [0.86, 1.0, 0.72]);
    let h = MEADOW * 0.5 - 0.5;
    for (min, max) in [
        (Vec2::new(-260.0, -260.0), Vec2::new(-h, 260.0)),
        (Vec2::new(h, -260.0), Vec2::new(260.0, 260.0)),
        (Vec2::new(-h, -260.0), Vec2::new(h, -h)),
        (Vec2::new(-h, h), Vec2::new(h, 260.0)),
    ] {
        let m = scene.add_mesh(kit::slab(min, max, -0.05, 7.0));
        scene.add_instance(m, grass, Mat4::IDENTITY);
    }
    kit::hills(&mut scene, None);
    let stone = kit::surface_tinted(&mut scene, "stone", [0.95, 0.9, 0.84]);
    let plinth = scene.add_mesh(kit::block(
        Vec3::new(ball.x - 0.3, ground(ball.x, ball.z) - 0.2, ball.z - 0.3),
        Vec3::new(ball.x + 0.3, ball.y - 0.48, ball.z + 0.3),
        1.0,
    ));
    scene.add_instance(plinth, stone, Mat4::IDENTITY);
    let sphere = scene.add_mesh(shapes::sphere(48, 24));
    let chrome = scene.add_standard_material(StandardMaterial {
        color: Vec3::splat(0.95),
        metalness: 1.0,
        roughness: 0.02,
        ..Default::default()
    });
    scene.add_instance(
        sphere,
        chrome,
        Mat4::from_scale_rotation_translation(Vec3::splat(1.0), Quat::IDENTITY, ball),
    );
    // The villagers on the path past the probe's +x side.
    let (mesh, skin) = walker_mesh(16, 4);
    let walker = scene.add_skinned_mesh(mesh, skin);
    for i in 0..5 {
        let z = p.z - 3.2 + i as f32 * 1.5;
        let x = p.x + 2.6 + (i as f32 * 1.7).sin() * 0.3;
        let cloth = scene.add_material(Material {
            base_color: [
                [0.55, 0.18, 0.12, 1.0],
                [0.2, 0.3, 0.45, 1.0],
                [0.45, 0.4, 0.25, 1.0],
                [0.3, 0.42, 0.22, 1.0],
                [0.5, 0.45, 0.4, 1.0],
            ][i],
            roughness: 0.8,
            ..Default::default()
        });
        scene.objects.joint_palettes.push(og_render::JointPalette {
            matrices: walker_palette(i as f32 * 0.21),
        });
        scene.objects.skinned_instances.push(SkinnedInstance::new(
            walker,
            cloth,
            Mat4::from_translation(Vec3::new(x, ground(x, z), z))
                * Mat4::from_rotation_y(std::f32::consts::PI),
            i as u32,
        ));
    }
    // The stained-glass screen between two columns on the -z side.
    let pane = scene.add_mesh(shapes::cuboid(Vec3::new(3.0, 2.4, 0.05)));
    let glass = scene.add_standard_material(StandardMaterial {
        color: Vec3::new(1.0, 0.08, 0.05),
        emissive: Vec3::new(0.5, 0.03, 0.02),
        transparent: 1,
        opacity: 0.6,
        roughness: 0.2,
        ..Default::default()
    });
    let screen = Vec3::new(p.x, p.y + 0.2, p.z - 2.4);
    scene.add_instance(pane, glass, Mat4::from_translation(screen));
    let column = kit::prop(&mut scene, "column");
    for dx in [-1.75f32, 1.75] {
        let x = screen.x + dx;
        column.place(
            &mut scene,
            Vec3::new(x, ground(x, screen.z) - 0.1, screen.z),
            0.3,
            3.6,
        );
    }
    let lintel = scene.add_mesh(kit::block(
        Vec3::new(screen.x - 2.0, screen.y + 1.25, screen.z - 0.25),
        Vec3::new(screen.x + 2.0, screen.y + 1.55, screen.z + 0.25),
        1.0,
    ));
    scene.add_instance(lintel, stone, Mat4::IDENTITY);
    // Pines along the garden's back, an arch and boulders.
    let pine = kit::prop(&mut scene, "pine");
    for (x, z, hgt) in [
        (-9.0f32, -12.0f32, 11.0f32),
        (-4.0, -15.0, 13.0),
        (3.0, -13.0, 10.0),
        (8.0, -16.0, 12.0),
        (13.0, -10.0, 11.0),
        (-14.0, -6.0, 12.0),
    ] {
        pine.place(
            &mut scene,
            Vec3::new(x, ground(x, z) - 0.1, z),
            x * 0.3,
            hgt,
        );
    }
    kit::prop(&mut scene, "arch").place(
        &mut scene,
        Vec3::new(-7.0, ground(-7.0, -6.0) - 0.1, -6.0),
        0.5,
        5.0,
    );
    let boulder = kit::boulder(&mut scene);
    boulder.place(
        &mut scene,
        Vec3::new(-3.4, ground(-3.4, 1.2) - 0.2, 1.2),
        1.0,
        0.7,
    );
    boulder.place(
        &mut scene,
        Vec3::new(4.8, ground(4.8, -3.0) - 0.2, -3.0),
        2.3,
        0.9,
    );
    scene.frame.camera = Camera {
        position: Vec3::new(p.x - 1.4, ground(p.x - 1.4, p.z + 4.6) + 1.9, p.z + 4.6),
        target: Vec3::new(p.x + 0.5, ground(p.x + 0.5, p.z - 0.8) + 1.1, p.z - 0.8),
        far: 2500.0,
        ..Default::default()
    };
    let mut r = ReflectionProbe::new(7, p, Vec3::new(8.0, 5.0, 8.0));
    r.mode = ProbeMode::Baked;
    r.fade = 0.5;
    scene.lighting.reflection_probes.push(r);
    g.scene = scene;
    Ok(())
}
