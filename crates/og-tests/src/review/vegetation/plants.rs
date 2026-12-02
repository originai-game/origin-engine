//! Plants the cook grows (a checked `file.model` plant item, og-shape's
//! `plant`): og-tests' assets/plants, the plant kinds (each asset a `kind`
//! and nothing else, two with a colour of their own), cooked in a project
//! of their own, the oak, the pine and the shrub with their impostors; the
//! glade they are shown in; and every kind in one garden
//! (`vegetation-plants`).

use crate::registry::GfxScene;
use glam::{Mat4, Vec2, Vec3};
use og_cook::runtime::Bundle;
use og_render::{
    Camera, Grass, GrassDraw, Impostor, MaterialHandle, MeshHandle, Projection, RenderScene,
    StandardMaterial, Terrain, TerrainControl, TerrainData, TerrainLayer, TextureSource,
};
use std::path::PathBuf;
use std::sync::{Arc, OnceLock};

/// The plants cooked once per process; each source owns its mesh options.
const PLANTS: [&str; 14] = [
    "oak",
    "pine",
    "bush",
    "daisy",
    "palm",
    "birch",
    "willow",
    "bamboo",
    "cactus",
    "fern",
    "reed",
    "tulip",
    "tulip-yellow",
    "birch-autumn",
];

/// The plants' project, cooked once per process.
fn cooked() -> Result<&'static PathBuf, String> {
    static ROOT: OnceLock<Result<PathBuf, String>> = OnceLock::new();
    ROOT.get_or_init(|| {
        let root = std::env::temp_dir().join(format!("og-tests-plants-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let dir = root.join("content/plants");
        std::fs::create_dir_all(&dir).map_err(|e| format!("{}: {e}", dir.display()))?;
        std::fs::create_dir_all(root.join("src")).map_err(|e| e.to_string())?;
        for (file, text) in [
            ("og-project.json", r#"{"engine":"0.9.0"}"#),
            ("project.ts", "import {defineProject} from '@origingame/engine/author';export default defineProject({name:'plants',id:'plants',entry:'src/main.ts'});"),
            ("src/main.ts", ""),
        ] {
            std::fs::write(root.join(file), text).map_err(|e| e.to_string())?;
        }
        for name in PLANTS {
            let file = format!("{name}.ts");
            std::fs::write(
                dir.join(&file),
                crate::stage::assets::asset(&format!("plants/{file}"))?,
            )
            .map_err(|e| format!("{file}: {e}"))?;
        }
        let report = og_cook::cook_project(&root, &og_cook::CookOptions::default())
            .map_err(|e| format!("cook: {e}"))?;
        if !report.ok() {
            return Err(format!("cook: {:?}", report.errors()));
        }
        Ok(root)
    })
    .as_ref()
    .map_err(Clone::clone)
}

/// The cooked plants' bundle.
pub(super) fn bundle() -> Result<Bundle, String> {
    Bundle::open(&cooked()?.join("cooked")).map_err(|e| e.to_string())
}

/// A cooked plant in a scene: its parts (the wood first) and its impostor
/// when it was cooked with one.
pub(super) struct Plant {
    pub(super) parts: Vec<(MeshHandle, MaterialHandle, Mat4)>,
    /// Per part, its mesh's coarser levels ([`ScatterDraw::lods`]): the
    /// cook's thinned leaves and simplified wood.
    pub(super) levels: Vec<Levels>,
    pub(super) level_materials: Vec<[Option<MaterialHandle>; 2]>,
    pub(super) impostor: Option<Impostor>,
}

pub(super) type Levels = [Option<(MeshHandle, f32)>; 2];

/// The cooked plant `name` added to `scene` as og-runtime adds a model.
pub(super) fn plant(scene: &mut RenderScene, bundle: &Bundle, name: &str) -> Result<Plant, String> {
    let id = format!("base/plants/{name}");
    let model = bundle.load_model(&id).map_err(|e| format!("{id}: {e}"))?;
    let texture = |t: &str| {
        bundle
            .load_texture(t)
            .and_then(|t| t.to_texture_data())
            .map_err(|e| format!("{t}: {e}"))
    };
    let textures: Vec<_> = model
        .textures
        .iter()
        .map(|t| texture(&t.id))
        .collect::<Result<_, _>>()?;
    let sources: Vec<_> = textures.into_iter().map(TextureSource::Rgba).collect();
    let (added, meshes) = model.add_to_shared(scene, &sources, None);
    let parts = added.parts;
    let level_materials = parts
        .iter()
        .map(|&(mesh, ..)| {
            let mut materials = [None; 2];
            if let Some(p) = meshes.iter().position(|&m| m == mesh) {
                for (to, level) in materials
                    .iter_mut()
                    .zip(model.primitives[p].lods.iter().skip(1))
                {
                    *to = level.material.map(|m| added.materials[m]);
                }
            }
            materials
        })
        .collect();
    // Each part's own levels, as og-runtime gives a scattered model whose
    // parts stand as made (terrain.rs `extract`).
    let coarser = model.add_lod_levels(scene);
    let levels = parts
        .iter()
        .map(|&(mesh, ..)| {
            let mut levels = [None; 2];
            let own = meshes.iter().position(|&m| m == mesh);
            for (to, &level) in levels.iter_mut().zip(own.iter().flat_map(|&p| &coarser[p])) {
                *to = Some(level);
            }
            levels
        })
        .collect();
    // The card, as og-runtime makes it (assets.rs `insert_model`).
    let impostor = match &model.impostor {
        Some(i) => {
            let albedo = scene.add_texture(texture(&i.albedo)?);
            let normal = scene.add_texture(texture(&i.normal)?);
            let atlas = match &i.material {
                Some(m) => Some(scene.add_texture(texture(m)?)),
                None => None,
            };
            let material = scene.add_standard_material(StandardMaterial {
                map: albedo.slot(),
                normalMap: normal.slot(),
                roughnessMap: atlas.map_or(0, |a| a.slot()),
                alphaTest: 0.5,
                side: 2,
                roughness: 0.85,
                ..Default::default()
            });
            Some(Impostor {
                material,
                grid: i.grid.clamp(2, og_render::MAX_IMPOSTOR_GRID),
                center: i.center,
                radius: i.radius,
                material_atlas: atlas.is_some(),
                below: i.below,
                trim: i.trim,
                error: i.error,
            })
        }
        None => None,
    };
    Ok(Plant {
        parts,
        levels,
        level_materials,
        impostor,
    })
}

/// Where a card's texel covers one pixel of the capture (720 rows, 50
/// degrees of them, the cook's 128 texel frame across the sphere): the
/// nearest a card is as sharp as its mesh, 12 radii here.
pub(super) fn card_distance(impostor: Impostor) -> f32 {
    const ROWS: f32 = 720.0;
    const FRAME: f32 = 128.0;
    impostor.radius * ROWS / (FRAME * 25f32.to_radians().tan())
}

/// A glade's ground: a terrain 384 m square of the kit's grass, level
/// within 60 m of the middle and easing down 2.5 m by its edge to meet the
/// kit's hills, short og.Grass on it, under the fair afternoon's physical
/// sky with its sun from the front right (31° up), its shadows reaching
/// `max_shadow_distance`. With `path` its
/// control map lays a path of setts 2.8 m wide along z from z = -16 to the
/// camera, where no grass grows.
pub(super) fn glade(scene: &mut RenderScene, max_shadow_distance: f32, path: bool) {
    use crate::stage::kit;
    let (n, size) = (193u32, 384.0f32);
    let cell = size / (n - 1) as f32;
    let height = |x: f32, z: f32| {
        let d = (x * x + z * z).sqrt();
        let t = ((d - 60.0) / 130.0).clamp(0.0, 1.0);
        -2.5 * t * t * (3.0 - 2.0 * t) + 0.25 * (x * 0.07).sin() * (z * 0.05).cos() * t
    };
    let heights: Vec<f32> = (0..n * n)
        .map(|i| {
            let (c, r) = ((i % n) as f32, (i / n) as f32);
            height(c * cell - size * 0.5, r * cell - size * 0.5)
        })
        .collect();
    // The path's control map (0.375 m a texel), its edges ragged.
    let control = path.then(|| {
        let m = 1024u32;
        let mut rgba = Vec::with_capacity((m * m * 4) as usize);
        for y in 0..m {
            for x in 0..m {
                let at = (Vec2::new(x as f32, y as f32) + 0.5) / m as f32 * size - size * 0.5;
                let ragged = 0.35 * (at.y * 1.7).sin() * (at.y * 0.63 + 1.0).cos();
                let across = ((1.6 - at.x.abs() + ragged) / 0.5).clamp(0.0, 1.0);
                let along = ((at.y + 16.0) / 0.8).clamp(0.0, 1.0);
                let paved = (across * along * 255.0) as u8;
                rgba.extend_from_slice(&[255 - paved, paved, 0, 0]);
            }
        }
        TerrainControl {
            width: m,
            height: m,
            rgba: Arc::from(rgba),
        }
    });
    let h = scene.add_terrain(TerrainData {
        heights: Arc::from(heights),
        control,
        ..TerrainData::flat(Vec2::splat(size), n, n)
    });
    let (grass, grass_normal) = kit::layer_maps(scene, "grass");
    let mut layers = vec![TerrainLayer {
        albedo: Some(grass),
        normal: Some(grass_normal),
        roughness: 0.95,
        tile: 3.5,
        anti_tiling: 0.5,
        macro_tint: 0.5,
        macro_relief: 0.5,
        ..Default::default()
    }];
    if path {
        let (setts, setts_normal) = kit::layer_maps(scene, "cobbles");
        layers.push(TerrainLayer {
            albedo: Some(setts),
            normal: Some(setts_normal),
            roughness: 0.85,
            tile: 2.5,
            ..Default::default()
        });
    }
    scene.world.terrains.push(Terrain {
        layers,
        height_blend: if path { 0.5 } else { 0.0 },
        fade_in: false,
        ..Terrain::new(h)
    });
    scene.world.grass.push(GrassDraw {
        terrain: 0,
        grass: Grass {
            height: 0.28,
            cast_shadows: true,
            ..Default::default()
        },
    });
    kit::hills(scene, None);
    crate::terrain_scenes::afternoon(scene);
    scene.lighting.light.direction_to_light = Vec3::new(0.5, 0.7, 0.45).normalize();
    scene.lighting.light.max_shadow_distance = max_shadow_distance;
    crate::terrain_scenes::fair_sky(scene, 8.6);
}

/// A number in 0..1 for `k` and `i`, the same on every run.
pub(super) fn hash(k: u32, i: u32) -> f32 {
    let mut h = k.wrapping_mul(0x8da6_b343) ^ i.wrapping_mul(0xd816_3841) ^ 0x51ed;
    h = (h ^ (h >> 13)).wrapping_mul(0x85eb_ca6b);
    h ^= h >> 16;
    (h & 0xff_ffff) as f32 / 16_777_216.0
}

/// `vegetation-plants`: every plant kind the cook grows (og-shape's
/// `plant` through a `file.model` item), drawn as its cooked parts (the
/// wood, then the leaves and petals with the leaf's material), in the
/// garden of a ruin under the fair afternoon's sky (a path of setts on the
/// glade's second control-map layer to its arch, a low wall, columns): an
/// oak, a pine and a shrub at the back and the sides, a palm, a birch, a
/// willow, three bamboo canes and a cactus in a row with an autumn birch
/// (`kind birch` with its leaves' colours) behind, and near the camera a
/// patch of daisies, two ferns, two reeds and a bed of red and yellow
/// tulips; the cooked oaks and pines in a wood beyond the wall.
pub fn plants(g: &mut GfxScene) -> Result<(), String> {
    let bundle = bundle()?;
    use crate::stage::kit;
    let mut scene = RenderScene::new();
    // The garden of a ruin: a path of setts through its beds to the arch,
    // a low wall of stone behind, columns either side.
    glade(&mut scene, 60.0, true);
    let stone = kit::surface_tinted(&mut scene, "cobbles", [1.0, 0.93, 0.8]);
    for (x0, x1) in [(-26.0f32, -3.0f32), (3.0, 24.0)] {
        let wall = scene.add_mesh(kit::block(
            Vec3::new(x0, -0.3, -15.0),
            Vec3::new(x1, 1.4, -14.2),
            2.5,
        ));
        scene.add_instance(wall, stone, Mat4::IDENTITY);
    }
    kit::prop(&mut scene, "arch").place(&mut scene, Vec3::new(0.0, -0.1, -14.6), 0.0, 7.0);
    let column = kit::prop(&mut scene, "column");
    let broken = kit::prop(&mut scene, "column_broken");
    column.place(&mut scene, Vec3::new(-15.5, -0.1, -4.0), 0.4, 6.0);
    broken.place(&mut scene, Vec3::new(14.5, -0.1, -3.0), 2.0, 2.3);
    column.place(&mut scene, Vec3::new(16.0, -0.1, 9.0), 1.1, 6.0);
    let boulder = kit::prop(&mut scene, "boulder");
    for (at, yaw, size) in [
        (Vec3::new(-6.5, -0.2, 13.5), 0.7, 0.9),
        (Vec3::new(9.5, -0.3, 11.0), 2.5, 1.4),
    ] {
        boulder.place(&mut scene, at, yaw, size);
    }
    // The wood beyond the wall.
    let wood = [
        plant(&mut scene, &bundle, "oak")?,
        plant(&mut scene, &bundle, "pine")?,
    ];
    for k in 0..120 {
        let a = -3.0 + 2.8 * hash(k, 11);
        let d = 36.0 + 50.0 * hash(k, 12) * hash(k, 12);
        let at = Mat4::from_translation(Vec3::new(d * a.cos(), -0.1, d * a.sin()))
            * Mat4::from_rotation_y(6.3 * hash(k, 13))
            * Mat4::from_scale(Vec3::splat(0.8 + 0.5 * hash(k, 14)));
        for &(mesh, material, local) in &wood[(hash(k, 15) < 0.5) as usize].parts {
            scene.add_instance(mesh, material, at * local);
        }
    }
    let stand: [(&str, Vec3); 18] = [
        ("oak", Vec3::new(-17.0, 0.0, -6.0)),
        ("pine", Vec3::new(15.5, 0.0, -7.0)),
        ("bush", Vec3::new(-9.5, 0.0, 8.0)),
        ("palm", Vec3::new(-11.0, 0.0, 0.0)),
        ("birch", Vec3::new(-5.5, 0.0, -1.0)),
        ("willow", Vec3::new(1.5, 0.0, -1.0)),
        ("bamboo", Vec3::new(7.0, 0.0, 2.0)),
        ("bamboo", Vec3::new(7.8, 0.0, 1.2)),
        ("bamboo", Vec3::new(8.4, 0.0, 2.4)),
        ("cactus", Vec3::new(11.5, 0.0, 6.0)),
        ("fern", Vec3::new(-3.7, 0.0, 16.2)),
        ("fern", Vec3::new(-3.0, 0.0, 15.0)),
        ("reed", Vec3::new(-6.2, 0.0, 15.2)),
        ("reed", Vec3::new(-5.2, 0.0, 14.2)),
        ("tulip", Vec3::new(2.2, 0.0, 16.4)),
        ("tulip-yellow", Vec3::new(3.9, 0.0, 16.2)),
        ("tulip-yellow", Vec3::new(4.3, 0.0, 15.7)),
        ("birch-autumn", Vec3::new(5.0, 0.0, -9.0)),
    ];
    for (k, (name, at)) in stand.into_iter().enumerate() {
        let p = plant(&mut scene, &bundle, name)?;
        let at = Mat4::from_translation(at) * Mat4::from_rotation_y(1.3 * k as f32);
        for (mesh, material, local) in p.parts {
            scene.add_instance(mesh, material, at * local);
        }
    }
    // A patch of daisies left of the path, a bed of red and yellow tulips
    // right of it.
    let daisy = plant(&mut scene, &bundle, "daisy")?;
    for k in 0..46 {
        let (d, a) = (2.2 * hash(k, 1).sqrt(), 6.3 * hash(k, 2));
        let at = Mat4::from_translation(Vec3::new(-9.0 + d * a.cos(), 0.0, 12.5 + d * a.sin()))
            * Mat4::from_rotation_y(6.3 * hash(k, 3))
            * Mat4::from_scale(Vec3::splat(1.2 + 0.5 * hash(k, 4)));
        for &(mesh, material, local) in &daisy.parts {
            scene.add_instance(mesh, material, at * local);
        }
    }
    let tulips = [
        plant(&mut scene, &bundle, "tulip")?,
        plant(&mut scene, &bundle, "tulip-yellow")?,
    ];
    for k in 0..60 {
        let at = Mat4::from_translation(Vec3::new(
            2.4 + 3.2 * hash(k, 21),
            0.0,
            12.5 + 4.5 * hash(k, 22),
        )) * Mat4::from_rotation_y(6.3 * hash(k, 23));
        for &(mesh, material, local) in &tulips[(hash(k, 24) < 0.4) as usize].parts {
            scene.add_instance(mesh, material, at * local);
        }
    }
    scene.frame.camera = Camera {
        position: Vec3::new(0.0, 2.2, 21.0),
        target: Vec3::new(0.0, 3.6, 0.0),
        far: 4000.0,
        projection: Projection::Perspective {
            fov_y_degrees: 58.0,
        },
        ..Default::default()
    };
    g.scene = scene;
    Ok(())
}
