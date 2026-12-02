#![cfg(not(target_arch = "wasm32"))]

//! The meshlet path (og-render's `meshlet` and `meshlet_gpu`): the kit's
//! pine (og-tests/assets/kit/README.md; 9,037 triangles, cooked with the
//! default `lods 1 0.5 0.25` and cut into clusters) planted as a plantation
//! in an orchard's rolling country, its instances drawn at level 0's mesh
//! so the GPU picks each one's level and culls its clusters. Where a scene
//! shows the levels, it shows them in an inset in the top right corner
//! ([`INSET`], `View::lod_debug`), as an editor's overlay beside the
//! untinted shot. Native only: the pine is cooked as the scene is built.

use crate::registry::{GfxScene, SceneDef, Variant};
use glam::{Mat4, Quat, Vec3};
use og_cook::runtime::Bundle;
use og_render::{
    Camera, DirectionalLight, LightDesc, LightKind, MaterialHandle, MeshHandle, ReflectionProbe,
    RenderScene, StandardMaterial, View, ViewTarget, shapes,
};

#[cfg(not(target_arch = "wasm32"))]
pub const NATIVE: &[SceneDef] = &[
    SceneDef::new("meshlet-forest", forest).variants(&[Variant::look("far", far)]),
    SceneDef::new("meshlet-occlusion", occlusion),
    SceneDef::new("meshlet-shadows", shadows),
    SceneDef::new("meshlet-views", views),
    SceneDef::new("meshlet-sway", sway),
];

/// A model's parts: each mesh, its material and its place in the model.
type Parts = Vec<(MeshHandle, MaterialHandle, Mat4)>;

/// The tree's parts in a new scene with its ground, sun and camera.
fn base() -> Result<(RenderScene, Parts), String> {
    let root = crate::cooked::depth_render_scenes::cooked()?;
    let bundle = Bundle::open(&root.join("cooked")).map_err(|e| e.to_string())?;
    let (model, textures) = bundle
        .load_model_with_textures(crate::cooked::depth_render_scenes::PINE)
        .map_err(|e| e.to_string())?;
    let mut scene = RenderScene::new();
    scene.lighting.light = DirectionalLight {
        direction_to_light: Vec3::new(-0.4, 0.7, 0.5),
        ..Default::default()
    };
    scene.frame.camera = Camera {
        position: Vec3::new(0.0, 1.7, 0.0),
        target: Vec3::new(0.0, 1.5, -20.0),
        ..Default::default()
    };
    scene.frame.camera.far = 4000.0;
    // An orchard in rolling country: a terrain of the kit's grass (its
    // repeat broken by anti-tiling), level within 150 m and rising into
    // the kit's hills (just under them, where they take over), under the
    // fair afternoon's physical sky and cumulus. The hills are the
    // scene's first instance; the tree's parts follow.
    orchard_ground(&mut scene);
    crate::stage::kit::hills(&mut scene, None);
    crate::terrain_scenes::fair_sky(&mut scene, 8.6);
    let parts = model.add_to(&mut scene, &textures).parts;
    if !parts
        .iter()
        .any(|&(m, _, _)| scene.mesh_clusters(m).is_some())
    {
        return Err("the cooked pine has no clusters".into());
    }
    Ok((scene, parts))
}

/// The orchard's ground: 512 m of terrain, level within 150 m of the
/// middle, then easing into the kit's hills 0.6 m under them.
fn orchard_ground(scene: &mut RenderScene) {
    use og_render::{Terrain, TerrainData, TerrainLayer};
    let (n, size) = (257u32, 512.0f32);
    let cell = size / (n - 1) as f32;
    let heights: Vec<f32> = (0..n * n)
        .map(|i| {
            let (x, z) = (
                (i % n) as f32 * cell - size * 0.5,
                (i / n) as f32 * cell - size * 0.5,
            );
            let t = ((x.hypot(z) - 150.0) / 50.0).clamp(0.0, 1.0);
            let t = t * t * (3.0 - 2.0 * t);
            t * (crate::stage::kit::hills_height(x, z, None) - 0.6)
        })
        .collect();
    let h = scene.add_terrain(TerrainData {
        heights: std::sync::Arc::from(heights),
        ..TerrainData::flat(glam::Vec2::splat(size), n, n)
    });
    let (grass, grass_normal) = crate::stage::kit::layer_maps(scene, "grass");
    scene.world.terrains.push(Terrain {
        layers: vec![TerrainLayer {
            albedo: Some(grass),
            normal: Some(grass_normal),
            roughness: 0.95,
            tile: 3.5,
            anti_tiling: 0.6,
            macro_tint: 0.6,
            macro_relief: 0.6,
            ..Default::default()
        }],
        fade_in: false,
        ..Terrain::new(h)
    });
}

/// The farm round the orchard, for the views that see past it: a dry
/// stone wall round the forest's plot (open at the camera's end), stands
/// of the kit's pines beyond it and a watchtower on the far side. Its
/// pines are plain props, never tinted by level.
fn farmland(scene: &mut RenderScene) {
    use crate::stage::kit;
    let stone = kit::surface_tinted(scene, "cobbles", [0.95, 0.9, 0.78]);
    let mut wall = |min: Vec3, max: Vec3| {
        let m = scene.add_mesh(kit::block(min, max, 1.6));
        scene.add_instance(m, stone, Mat4::IDENTITY);
    };
    let (x0, x1, z0, z1, h) = (-32.0f32, 32.0f32, 0.0f32, -124.0f32, 1.2f32);
    wall(Vec3::new(x0, -0.2, z1), Vec3::new(x1, h, z1 + 0.7));
    wall(Vec3::new(x0, -0.2, z1), Vec3::new(x0 + 0.7, h, z0));
    wall(Vec3::new(x1 - 0.7, -0.2, z1), Vec3::new(x1, h, z0));
    wall(Vec3::new(x0, -0.2, z0 - 0.7), Vec3::new(-4.0, h, z0));
    wall(Vec3::new(4.0, -0.2, z0 - 0.7), Vec3::new(x1, h, z0));
    let hash = |k: u32, i: u32| {
        let mut v = k.wrapping_mul(0x8da6_b343) ^ i.wrapping_mul(0xd816_3841) ^ 0x3c1;
        v = (v ^ (v >> 13)).wrapping_mul(0x85eb_ca6b);
        ((v ^ (v >> 16)) & 0xffff) as f32 / 65536.0
    };
    let pine = kit::prop(scene, "pine");
    for k in 0..900u32 {
        let (x, z) = (-170.0 + 340.0 * hash(k, 1), 60.0 - 230.0 * hash(k, 2));
        // In stands, clear of the walled plot and the lane to its gate.
        let stand = (x * 0.045).sin() + (z * 0.06 + 1.3).cos();
        if stand < 0.3 || (x.abs() < 44.0 && z > -136.0) {
            continue;
        }
        pine.place(
            scene,
            Vec3::new(x, -0.2, z),
            6.3 * hash(k, 3),
            10.0 + 9.0 * hash(k, 4),
        );
    }
    kit::prop(scene, "watchtower").place(scene, Vec3::new(-54.0, -0.3, -70.0), 0.6, 17.0);
}

/// The cooked pine's height in its own units (its foot at the origin).
const PINE_UNITS: f32 = 1.898;

/// A hash of `k` and `i` to 0..1 (the plantation's jitter).
fn hash(k: u32, i: u32) -> f32 {
    let mut v = k.wrapping_mul(0x8da6_b343) ^ i.wrapping_mul(0xd816_3841) ^ 0x3c1;
    v = (v ^ (v >> 13)).wrapping_mul(0x85eb_ca6b);
    ((v ^ (v >> 16)) & 0xffff) as f32 / 65536.0
}

/// A pine standing at (`x`, `z`), turned `yaw`, `height` metres tall.
fn pine(x: f32, z: f32, yaw: f32, height: f32) -> Mat4 {
    Mat4::from_scale_rotation_translation(
        Vec3::splat(height / PINE_UNITS),
        Quat::from_rotation_y(yaw),
        Vec3::new(x, 0.0, z),
    )
}

fn place(scene: &mut RenderScene, parts: &[(MeshHandle, MaterialHandle, Mat4)], at: Mat4) {
    for &(mesh, material, local) in parts {
        scene.add_instance(mesh, material, at * local);
    }
}

/// The plantation: 11 rows across (5 m apart), 12 deep (10 m apart from
/// 6 m), each pine a little off its mark, turned its own way and 8 to
/// 12 m tall.
fn plant_forest(scene: &mut RenderScene, parts: &[(MeshHandle, MaterialHandle, Mat4)]) {
    for row in 0..12u32 {
        for col in 0..11u32 {
            let k = row * 11 + col;
            let at = pine(
                -25.0 + col as f32 * 5.0 + 2.0 * hash(k, 1) - 1.0,
                -6.0 - row as f32 * 10.0 + 3.0 * hash(k, 2) - 1.5,
                0.7 * k as f32,
                8.0 + 4.0 * hash(k, 3),
            );
            place(scene, parts, at);
        }
    }
}

/// The level-of-detail inset: a second view small in the top right
/// corner, its clustered pines tinted by the level it picked
/// (`View::lod_debug`): an editor's overlay beside the untinted shot.
pub const INSET: [f32; 4] = [0.6, 0.04, 0.37, 0.37];

fn lod_inset(scene: &mut RenderScene, camera: Camera) {
    scene.frame.views.push(View {
        camera,
        target: ViewTarget::Viewport(INSET),
        lod_debug: true,
        ..Default::default()
    });
}

/// `meshlet-forest`: the meshlet path's GPU level selection per instance
/// and its cluster culling, with the levels shown (`View::lod_debug`) at a
/// lower quality setting's LOD bias (0.4). 132 pines 8 to 12 m tall, 11
/// rows across and 12 deep from 6 m to 116 m (the front row's full mesh,
/// level 0, as near as the path draws it), seen from the lane's end at the
/// walled plot's gate; the inset looks down the same rows from 30 m up,
/// its near rows green (the full mesh), the next rows level 1's yellow and
/// its far rows level 2's orange, no tree missing or cut open (a cluster
/// culled wrongly shows as a hole in a crown).
pub fn forest(g: &mut GfxScene) -> Result<(), String> {
    let (mut scene, parts) = base()?;
    plant_forest(&mut scene, &parts);
    farmland(&mut scene);
    // From the lane's end at the plot's gate, a little raised: the rows
    // run away from the camera to the far wall.
    scene.frame.camera.position = Vec3::new(1.0, 4.5, 16.0);
    scene.frame.camera.target = Vec3::new(-1.0, 3.0, -60.0);
    // The inset looks down the same rows from 30 m up, so every row
    // shows: the near ones low in it, the far ones high.
    let camera = Camera {
        position: Vec3::new(1.0, 30.0, 16.0),
        target: Vec3::new(-1.0, 0.0, -70.0),
        ..scene.frame.camera
    };
    lod_inset(&mut scene, camera);
    // The pine's level 1 (half its triangles) stands 0.092 of its units
    // from the full mesh, under a pixel only where a pine is 21 px tall,
    // which in the inset is past the last row. At a bias of 0.4, a lower
    // quality setting's, the rows switch from 44 m, where the inset's
    // pines are 50 px tall and a level's tint is thousands of pixels.
    scene.objects.lod_bias = 0.4;
    g.scene = scene;
    Ok(())
}

/// `meshlet-forest@far`: the plantation from 40 m up and 54 m behind the
/// lane's end at the default LOD bias, so nearly every cluster covers a few
/// pixels and goes through the visibility buffer (rasterised in compute,
/// shaded by each batch's resolve): 132 whole pines with their shadows, no
/// holes, specks or seams between a tree's compute and hardware clusters.
pub fn far(g: &mut GfxScene) -> Result<(), String> {
    let scene = &mut g.scene;
    scene.frame.views.clear();
    // The default bias.
    scene.objects.lod_bias = 1.0;
    scene.frame.camera.position = Vec3::new(0.0, 40.0, 54.0);
    scene.frame.camera.target = Vec3::new(0.0, 12.0, -50.0);
    Ok(())
}

/// `meshlet-occlusion`: the meshlet path's two-phase occlusion culling (the
/// clusters visible the frame before drawn into the occluders' depth, the
/// rest culled against the pyramid built again from it). The plantation
/// behind its old curtain wall, 6 m high, run at a slant across the left of
/// the view to a broken end: the wall hides the lower two thirds of the
/// rows behind it on the left; the crowns over the wall and the rows past
/// its broken end show whole.
pub fn occlusion(g: &mut GfxScene) -> Result<(), String> {
    let (mut scene, parts) = base()?;
    plant_forest(&mut scene, &parts);
    // The plantation's old curtain wall, 6 m high and 1.2 m thick, run
    // from the left of the view across it at a slant to its broken end a
    // little right of the line of sight: buttresses on its face, merlons
    // along its walk, fallen blocks at its foot.
    use crate::stage::kit;
    let stone = kit::surface_tinted(&mut scene, "cobbles", [1.0, 0.93, 0.8]);
    let turn =
        Mat4::from_rotation_translation(Quat::from_rotation_y(-0.42), Vec3::new(0.9, 0.0, -9.0));
    let mut block = |min: Vec3, max: Vec3| {
        let m = scene.add_mesh(kit::block(min, max, 1.8));
        scene.add_instance(m, stone, turn);
    };
    block(Vec3::new(-22.0, -0.3, -0.6), Vec3::new(0.0, 6.0, 0.6));
    for k in 0..9 {
        let x = -21.5 + k as f32 * 2.4;
        block(Vec3::new(x, 6.0, -0.6), Vec3::new(x + 1.3, 7.1, 0.6));
    }
    for x in [-17.0f32, -9.5] {
        block(Vec3::new(x, -0.3, 0.6), Vec3::new(x + 1.6, 4.6, 2.0));
    }
    // The broken end: steps down in courses.
    block(Vec3::new(0.0, -0.3, -0.6), Vec3::new(1.2, 4.2, 0.6));
    block(Vec3::new(1.2, -0.3, -0.6), Vec3::new(2.3, 2.1, 0.6));
    let boulder = kit::prop(&mut scene, "boulder");
    let foot = |x: f32, z: f32| turn.transform_point3(Vec3::new(x, -0.1, z));
    boulder.place(&mut scene, foot(3.4, 1.4), 0.4, 0.9);
    boulder.place(&mut scene, foot(-4.0, 2.2), 1.9, 0.6);
    farmland(&mut scene);
    scene.frame.camera.position = Vec3::new(1.5, 2.2, 1.0);
    scene.frame.camera.target = Vec3::new(-1.0, 3.2, -20.0);
    g.scene = scene;
    Ok(())
}

/// `meshlet-shadows`: the meshlet path's shadow views, each cascade's and a
/// shadowed spot light's face. Five pines under the evening's low sun in the
/// west and the spot over the middle tree, seen from above so their long
/// shadows and the spot's lie on the grass.
pub fn shadows(g: &mut GfxScene) -> Result<(), String> {
    let (mut scene, parts) = base()?;
    // Evening: the sun low in the west, its long shadows over the grass.
    scene.lighting.light.direction_to_light = Vec3::new(-0.8, 0.35, 0.3);
    crate::terrain_scenes::fair_sky(&mut scene, 7.6);
    farmland(&mut scene);
    for (k, x) in [-8.0f32, -4.0, 0.0, 4.0, 8.0].into_iter().enumerate() {
        let at = pine(
            x,
            -14.0 - 2.0 * k as f32,
            0.9 * k as f32,
            7.0 + hash(k as u32, 5) * 3.0,
        );
        place(&mut scene, &parts, at);
    }
    // A spot over the middle tree, its shadow cast forward on the ground.
    scene.lighting.lights.push(LightDesc {
        kind: LightKind::Spot {
            direction: Vec3::new(0.0, -1.0, 0.35).normalize(),
            angle_degrees: 40.0,
            penumbra: 0.3,
        },
        position: Vec3::new(0.0, 9.0, -21.0),
        color: Vec3::new(1.0, 0.85, 0.7),
        intensity: 120.0,
        range: 25.0,
        radius: 0.0,
        cast_shadows: true,
        mobility: og_render::LightMobility::Movable,
    });
    scene.frame.camera.position = Vec3::new(0.0, 9.0, 2.0);
    scene.frame.camera.target = Vec3::new(0.0, 0.0, -18.0);
    g.scene = scene;
    Ok(())
}

/// `meshlet-views`: the meshlet path in a second view (its own culling and
/// level choice) and in a reflection probe's capture. The plantation from
/// the lawn, a chrome gazing ball before its first row reflecting it
/// through a probe captured from the ball's centre (the capture sees out
/// through the ball's back faces, so the ball reflects the plantation, not
/// itself), and a view from a watchtower's height in the inset, tinted by
/// the levels its own culling picked.
pub fn views(g: &mut GfxScene) -> Result<(), String> {
    let (mut scene, parts) = base()?;
    plant_forest(&mut scene, &parts);
    let chrome = scene.add_standard_material(StandardMaterial {
        color: Vec3::splat(0.95),
        metalness: 1.0,
        roughness: 0.05,
        ..Default::default()
    });
    let ball = scene.add_mesh(shapes::sphere(32, 16));
    let centre = Vec3::new(-1.3, 0.8, -4.5);
    scene.add_instance(
        ball,
        chrome,
        // 1.6 m across the unit sphere's 1 (radius 0.5).
        Mat4::from_scale_rotation_translation(Vec3::splat(1.6), Quat::IDENTITY, centre),
    );
    scene.lighting.reflection_probes.push(ReflectionProbe::new(
        1,
        centre,
        Vec3::new(14.0, 6.0, 14.0),
    ));
    farmland(&mut scene);
    lod_inset(
        &mut scene,
        Camera {
            position: Vec3::new(0.0, 70.0, -30.0),
            target: Vec3::new(0.0, 0.0, -62.0),
            far: 4000.0,
            ..Default::default()
        },
    );
    g.scene = scene;
    Ok(())
}

/// Each part of the tree's foliage: one pivot at the root, bending
/// easily, every vertex its own anchor without flutter (bark).
fn give_foliage(scene: &mut RenderScene, parts: &[(MeshHandle, MaterialHandle, Mat4)]) {
    let top = parts
        .iter()
        .flat_map(|&(m, _, local)| {
            let mesh = scene.mesh(m).expect("live").clone();
            mesh.vertices
                .iter()
                .map(move |v| local.transform_point3(Vec3::from(v.position)).y)
                .collect::<Vec<_>>()
        })
        .fold(0.0f32, f32::max);
    let mut seen = std::collections::HashSet::new();
    for &(m, _, _) in parts {
        if !seen.insert(m) {
            continue;
        }
        let vertices = scene
            .mesh(m)
            .expect("live")
            .vertices
            .iter()
            .map(|v| og_render::foliage::FoliageVertex {
                branch: [0.0, 0.0, 0.0, 0.2],
                leaf: [v.position[0], v.position[1], v.position[2], 0.0],
            })
            .collect();
        let f = og_render::meshlet::MeshFoliage {
            vertices,
            top,
            canopy_center: Vec3::new(0.0, top * 0.7, 0.0),
            leaves: false,
            ..Default::default()
        };
        assert!(scene.set_mesh_foliage(m, Some(f)), "foliage refused");
    }
}

/// `meshlet-sway`: the meshlet path's foliage transport (`set_mesh_foliage`
/// with `Instance.sway`) in og.Wind. One pine given foliage (a pivot at its
/// root, stiffness 0.2, each vertex its own anchor) in a strong wind
/// blowing towards +x (screen right) 1.5 s in, seen from the side: the
/// crown leans right of its trunk's foot and its shadow leans with it, the
/// trunk's base stays where it was.
pub fn sway(g: &mut GfxScene) -> Result<(), String> {
    let (mut scene, parts) = base()?;
    let at = pine(0.0, -9.0, 0.3, 7.0);
    for &(mesh, material, local) in &parts {
        scene.add_instance(mesh, material, at * local);
        scene.objects.instances.last_mut().expect("added").sway = 1.0;
    }
    give_foliage(&mut scene, &parts);
    scene.atmosphere.wind = Some(og_render::Wind {
        strength: 0.5,
        direction: Vec3::X,
        speed: 3.0,
        gust: 0.3,
        ..og_render::Wind::default()
    });
    scene.frame.tick = 90;
    scene.frame.tick_rate = 60.0;
    scene.frame.camera.position = Vec3::new(0.0, 2.5, 0.0);
    scene.frame.camera.target = Vec3::new(0.0, 3.4, -9.0);
    g.scene = scene;
    Ok(())
}
