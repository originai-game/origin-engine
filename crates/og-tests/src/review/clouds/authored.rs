//! Clouds over an authored sky: the pinned AI afternoon cooked as a game's
//! og.Environment is (its upper hemisphere, the ground filled from the
//! horizon, the sun taken out into the light).

use crate::registry::GfxScene;
use glam::Vec3;
use og_cook::runtime::Bundle;
use og_render::{Background, Camera, Clouds, EnvironmentMap, EnvironmentMapData, RenderScene};
use std::path::PathBuf;
use std::sync::OnceLock;

/// `clouds-authored`: og.Clouds' defaults from the ground, looking up 15°,
/// over the cooked afternoon drawn as the background (`Background::Sky`,
/// no live capture): the clouds lit by the map's sky light and the sun
/// the cook extracted from it, which also keys them, as the land under
/// them would be.
pub(super) fn authored(g: &mut GfxScene) -> Result<(), String> {
    g.scene = authored_scene()?;
    Ok(())
}

/// The AI afternoon sky's image: among og-tests' assets where a capture
/// host has it (`OG_TEST_ASSETS`), else og-cook's pinned test asset.
fn sky_image() -> Result<Vec<u8>, String> {
    let beside = crate::stage::assets::assets_dir().join("env/ai-afternoon.png");
    let pinned = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../og-cook/tests/assets/environment/ai-afternoon.png");
    let path = if beside.exists() { beside } else { pinned };
    std::fs::read(&path).map_err(|e| format!("{}: {e}", path.display()))
}

/// The cooked environment (once per process).
fn afternoon() -> Result<EnvironmentMapData, String> {
    static MAP: OnceLock<Result<EnvironmentMapData, String>> = OnceLock::new();
    MAP.get_or_init(|| {
        let root = std::env::temp_dir().join(format!("og-tests-cloudscape-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let dir = root.join("assets/env");
        std::fs::create_dir_all(&dir).map_err(|e| format!("{}: {e}", dir.display()))?;
        std::fs::write(dir.join("afternoon.png"), sky_image()?)
            .map_err(|e| format!("afternoon.png: {e}"))?;
        for (file, text) in [
            ("og-project.json", r#"{"engine":"0.9.0"}"#),
            ("project.ts", "import {defineProject} from '@origingame/engine/author'; export default defineProject({name:'cloudscape',id:'cloudscape',entry:'src/main.ts'});"),
            ("src/main.ts", "export default {};"),
            ("content/env/afternoon.ts", "import {file} from '@origingame/engine/author'; export default file.environment({source:{equirect:'assets/env/afternoon.png'},hemisphere:'upper',sun:'extract'});"),
        ] {
            let path = root.join(file);
            std::fs::create_dir_all(path.parent().unwrap()).map_err(|e| e.to_string())?;
            std::fs::write(&path, text).map_err(|e| format!("{file}: {e}"))?;
        }
        let report = og_cook::cook_project(&root, &og_cook::CookOptions::default())
            .map_err(|e| format!("cook: {e}"))?;
        if !report.ok() {
            return Err(format!("cook: {:?}", report.errors()));
        }
        let bundle = Bundle::open(&root.join("cooked")).map_err(|e| e.to_string())?;
        let map = bundle
            .load_environment("base/env/afternoon")
            .map_err(|e| e.to_string())?;
        let _ = std::fs::remove_dir_all(&root);
        Ok(map)
    })
    .clone()
}

/// og.Clouds' defaults over the authored afternoon, the camera 2 m up
/// pitched 15° up.
fn authored_scene() -> Result<RenderScene, String> {
    let map = afternoon()?;
    let sun = map.sun;
    let mut scene = RenderScene::new();
    let map = scene.add_environment_map(map);
    scene.lighting.environment_map = Some(EnvironmentMap::new(map));
    scene.lighting.environment.background = Background::Sky;
    scene.lighting.light.direction_to_light = Vec3::from_array(sun.direction);
    scene.lighting.light.color = Vec3::from_array(sun.color);
    scene.lighting.light.intensity = sun.intensity;
    let clouds = Clouds::default();
    clouds.light_scene(&mut scene);
    scene.atmosphere.clouds = Some(clouds);
    let pitch = 15f32.to_radians();
    scene.frame.camera = Camera {
        position: Vec3::new(0.0, 2.0, 0.0),
        target: Vec3::new(0.0, 2.0 + pitch.sin(), -pitch.cos()),
        far: 100_000.0,
        ..Default::default()
    };
    Ok(scene)
}
