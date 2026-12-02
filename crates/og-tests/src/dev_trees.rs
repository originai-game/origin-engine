//! TEMPORARY (tree work): `trees-dev`, the cooked oak, pine, birch and
//! willow (each a `kind` and nothing else) on a grass ground under the
//! fair afternoon sky; `OG_TREES_DEV` = "view=near|mid|wood|far". Deleted
//! before hand-off.

use crate::registry::{GfxScene, SceneDef};
use glam::{Mat4, Vec2, Vec3};
use og_cook::runtime::Bundle;
use og_render::{
    Camera, Projection, RenderScene, Terrain, TerrainData, TerrainLayer, TextureSource,
};
use std::path::PathBuf;
use std::sync::OnceLock;

pub const SCENES: &[SceneDef] = &[SceneDef {
    reference: false,
    ..SceneDef::new("trees-dev", build)
}];

const KINDS: [&str; 4] = ["oak", "pine", "birch", "willow"];

fn cooked() -> Result<&'static PathBuf, String> {
    static ROOT: OnceLock<Result<PathBuf, String>> = OnceLock::new();
    ROOT.get_or_init(|| {
        let root = std::env::temp_dir().join(format!("og-tests-trees-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let dir = root.join("content/plants");
        std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
        std::fs::create_dir_all(root.join("src")).map_err(|e| e.to_string())?;
        for (file, text) in [
            ("og-project.json", r#"{"engine":"0.9.0"}"#),
            ("project.ts", "import {defineProject} from '@origingame/engine/author';export default defineProject({name:'trees',id:'trees',entry:'src/main.ts'});"),
            ("src/main.ts", ""),
        ] {
            std::fs::write(root.join(file), text).map_err(|e| e.to_string())?;
        }
        for k in KINDS {
            std::fs::write(
                dir.join(format!("{k}.ts")),
                format!("import {{file}} from '@origingame/engine/author';export default file.model({{kind:'geometry',desc:{{options:{{impostor:true}},items:[{{name:'{k}',input:{{kind:'plant',desc:{{kind:'{k}'}}}}}}]}}}});"),
            )
            .map_err(|e| e.to_string())?;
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

type Parts = Vec<(og_render::MeshHandle, og_render::MaterialHandle, Mat4)>;

fn tree(scene: &mut RenderScene, bundle: &Bundle, name: &str) -> Result<Parts, String> {
    let id = format!("base/plants/{name}");
    let model = bundle.load_model(&id).map_err(|e| format!("{id}: {e}"))?;
    let sources: Vec<_> = model
        .textures
        .iter()
        .map(|t| {
            bundle
                .load_texture(&t.id)
                .and_then(|t| t.to_texture_data())
                .map(TextureSource::Rgba)
                .map_err(|e| format!("{}: {e}", t.id))
        })
        .collect::<Result<_, _>>()?;
    let (added, _) = model.add_to_shared(scene, &sources, None);
    Ok(added.parts)
}

fn hash(k: u32, i: u32) -> f32 {
    let mut h = k.wrapping_mul(0x8da6_b343) ^ i.wrapping_mul(0xd816_3841) ^ 0x51ed;
    h = (h ^ (h >> 13)).wrapping_mul(0x85eb_ca6b);
    h ^= h >> 16;
    (h & 0xff_ffff) as f32 / 16_777_216.0
}

fn build(g: &mut GfxScene) -> Result<(), String> {
    let spec = std::env::var("OG_TREES_DEV").unwrap_or_default();
    let view = spec
        .split_whitespace()
        .find_map(|p| p.strip_prefix("view="))
        .unwrap_or("near")
        .to_string();
    let bundle = Bundle::open(&cooked()?.join("cooked")).map_err(|e| e.to_string())?;
    let mut scene = RenderScene::new();
    let (n, size) = (129u32, 1024.0f32);
    let h = scene.add_terrain(TerrainData::flat(Vec2::splat(size), n, n));
    let (grass, grass_normal) = crate::stage::kit::layer_maps(&mut scene, "grass");
    scene.world.terrains.push(Terrain {
        layers: vec![TerrainLayer {
            albedo: Some(grass),
            normal: Some(grass_normal),
            roughness: 0.95,
            tile: 3.5,
            ..Default::default()
        }],
        fade_in: false,
        ..Terrain::new(h)
    });
    crate::terrain_scenes::afternoon(&mut scene);
    crate::terrain_scenes::fair_sky(&mut scene, 15.0);
    let trees: Vec<Parts> = KINDS
        .iter()
        .map(|k| tree(&mut scene, &bundle, k))
        .collect::<Result<_, _>>()?;
    let put = |scene: &mut RenderScene, kind: usize, at: Vec3, yaw: f32, s: f32| {
        let m = Mat4::from_translation(at)
            * Mat4::from_rotation_y(yaw)
            * Mat4::from_scale(Vec3::splat(s));
        for &(mesh, material, local) in &trees[kind] {
            scene.add_instance(mesh, material, m * local);
        }
    };
    let (eye, target) = match view.as_str() {
        "near" => {
            put(&mut scene, 0, Vec3::new(-7.0, 0.0, 0.0), 0.3, 1.0);
            put(&mut scene, 1, Vec3::new(7.0, 0.0, -2.0), 1.1, 1.0);
            (Vec3::new(0.0, 1.7, 24.0), Vec3::new(0.0, 6.5, 0.0))
        }
        "pair" => {
            put(&mut scene, 2, Vec3::new(-6.0, 0.0, 0.0), 0.3, 1.0);
            put(&mut scene, 3, Vec3::new(6.0, 0.0, -1.0), 1.1, 1.0);
            (Vec3::new(0.0, 1.7, 20.0), Vec3::new(0.0, 4.5, 0.0))
        }
        _ => {
            // A wood of oaks and pines from 20 m out to 600 m.
            for k in 0..900u32 {
                let a = -2.2 + 1.3 * hash(k, 1);
                let d = 20.0 + 580.0 * hash(k, 2) * hash(k, 2);
                let at = Vec3::new(d * a.cos(), 0.0, d * a.sin());
                put(
                    &mut scene,
                    (hash(k, 3) < 0.5) as usize,
                    at,
                    6.3 * hash(k, 4),
                    0.8 + 0.4 * hash(k, 5),
                );
            }
            if view == "far" {
                (Vec3::new(0.0, 60.0, 60.0), Vec3::new(0.0, 0.0, -250.0))
            } else {
                (Vec3::new(0.0, 1.7, 0.0), Vec3::new(0.0, 6.0, -60.0))
            }
        }
    };
    scene.frame.camera = Camera {
        position: eye,
        target,
        far: 4000.0,
        projection: Projection::Perspective {
            fov_y_degrees: 55.0,
        },
        ..Default::default()
    };
    g.scene = scene;
    Ok(())
}
