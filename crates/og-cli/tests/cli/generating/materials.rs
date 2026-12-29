use super::*;

/// Material libraries use one checked declaration for cook and the author tools,
/// including module-owned images, actual derived IDs and warm invalidation.
#[test]
fn typed_material_libraries_generate_maps_and_drive_author_tools() {
    let root = TempDir::new("og-ts-materials");
    let write = |file: &str, text: &str| {
        let path = root.join(file);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    };
    write("og-project.json", r#"{"engine":"0.9.0"}"#);
    write(
        "project.ts",
        "import {defineProject} from '@origingame/engine/author';export default defineProject({name:'materials',id:'materials',entry:'src/main.ts',modules:[{id:'north',root:'modules/north',dependsOn:['base']}]});",
    );
    write("src/main.ts", "");
    write(
        "modules/north/lib/tile.ts",
        "export const tile=[2,1] as const;",
    );
    let library = "import {file} from '@origingame/engine/author';import {tile} from '../lib/tile.ts';export default file.materials({materials:[{name:'stone',labels:['wall'],tile,brief:'stone',generate:{source:'source.svg'},relief:0.02,roughnessRange:[0.8,0.3],occlusion:{strength:0.5,radius:3},surface:{map:'stone.png',normalMap:'stone-n.png',metalnessMap:'stone-mr.png',aoMap:'stone-ao.png'}}]});";
    write("modules/north/content/library.ts", library);
    write(
        "modules/north/content/panel.ts",
        "import {file} from '@origingame/engine/author';export default file.model({kind:'geometry',desc:{conform:'off',items:[{name:'stone',input:{kind:'material',desc:{map:'assets/stone.png'}}},{name:'panel',input:{kind:'part',desc:{geometry:{kind:'planeGeometry',desc:{width:2,height:1}},material:'stone'}}}]}});",
    );
    write(
        "modules/north/content/tiles.ts",
        "import {file,ref} from '@origingame/engine/author';export default file.tileset({texture:ref('north/library#map-0'),tileWidth:4,tileHeight:4,columns:4,rows:2});",
    );
    // A same-named base image must not be read for the north module.
    let image = r##"<svg xmlns="http://www.w3.org/2000/svg" width="19" height="11"><rect width="19" height="11" fill="#c84020"/></svg>"##;
    write("assets/source.svg", &image.replace("#c84020", "#2040c8"));
    write("modules/north/assets/source.svg", image);
    let cook = || {
        og().args(["cook", ".", "--json"])
            .current_dir(&root)
            .output()
            .unwrap()
    };
    let mut previous = None;
    for (source, channel) in [
        (image.to_string(), 0),
        (image.replace("#c84020", "#20c840"), 1),
    ] {
        write("modules/north/assets/source.svg", &source);
        let mut cold = None;
        for _ in 0..2 {
            let out = cook();
            assert!(out.status.success(), "{}", text(&out));
            let bundle = og_cook::runtime::Bundle::open(&root.join("cooked")).unwrap();
            let map = bundle
                .load_texture("north/library#map-0")
                .unwrap()
                .to_texture_data()
                .unwrap();
            assert_eq!((map.width, map.height), (16, 8));
            assert!(
                map.rgba[channel] > 180 && map.rgba[2] < 80,
                "wrong module image: {:?}",
                &map.rgba[..4]
            );
            if let Some(bytes) = &cold {
                assert_eq!(bytes, &map.rgba);
            }
            cold = Some(map.rgba.clone());
            for i in 1..4 {
                assert!(
                    bundle
                        .load_texture(&format!("north/library#map-{i}"))
                        .is_ok()
                );
            }
            let model = bundle.load_model("north/panel").unwrap();
            let index = model
                .materials
                .iter()
                .find_map(|m| m.base_color_texture)
                .unwrap();
            let embedded = bundle
                .load_texture(&model.textures[index].id)
                .unwrap()
                .to_texture_data()
                .unwrap();
            assert_eq!(
                embedded.rgba, map.rgba,
                "model did not capture the generated map"
            );
            assert!(!root.join("modules/north/assets/stone.png").exists());
        }
        if let Some(bytes) = previous {
            assert_ne!(
                bytes,
                cold.as_ref().unwrap().clone(),
                "source change reused stale maps"
            );
        }
        previous = cold;
    }
    write(
        "modules/north/lib/tile.ts",
        "export const tile=[4,1] as const;",
    );
    // Briefs consume the last successful checked look report. Cook it before
    // make writes author images that deliberately collide with derived maps.
    write(
        "project.ts",
        &std::fs::read_to_string(root.join("project.ts"))
            .unwrap()
            .replace("name:'materials'", "name:'Materials',look:'cinematic'"),
    );
    let out = cook();
    assert!(out.status.success(), "{}", text(&out));
    #[cfg(feature = "offline-art")]
    let run = |path: &str| {
        Command::new(env!("CARGO_BIN_EXE_og-materials"))
            .args([path, "--json"])
            .current_dir(&root)
            .output()
            .unwrap()
    };
    #[cfg(feature = "offline-art")]
    {
        let out = run("modules/north/content/library.ts");
        assert!(out.status.success(), "{}", text(&out));
        let report = terminal_json(&out);
        assert_eq!(report["made"][0]["density"], serde_json::json!([4.0, 8.0]));
        assert_eq!(report["made"][0]["written"].as_array().unwrap().len(), 4);
        assert!(root.join("modules/north/assets/stone.png").exists());
        assert!(!root.join("assets/stone.png").exists());
        let out = run("modules/north/content/library.ts");
        assert!(out.status.success(), "{}", text(&out));
        assert_eq!(terminal_json(&out)["made"][0]["cached"], true);
    }
    #[cfg(not(feature = "offline-art"))]
    write("modules/north/assets/stone.png", "author-owned");
    let out = og()
        .args([
            "brief",
            "materials",
            "modules/north/content/library.ts",
            "--json",
        ])
        .env("OG_ENGINE_PACKAGE", repo().join("packages/engine"))
        .env("OG_BIN", env!("CARGO_BIN_EXE_og"))
        .current_dir(&root)
        .output()
        .unwrap();
    assert!(out.status.success(), "{}", text(&out));
    let report = terminal_json(&out);
    assert_eq!(report["requests"][0]["source"], "source.svg");
    assert_eq!(report["requests"][0]["tile"], serde_json::json!([4.0, 1.0]));
    assert!(
        report["requests"][0]["brief"]["prompt"]
            .as_str()
            .unwrap()
            .contains("stone")
    );
    #[cfg(unix)]
    {
        let assets = root.join("modules/north/assets");
        let saved = root.join("modules/north/saved-assets");
        std::fs::rename(&assets, &saved).unwrap();
        std::os::unix::fs::symlink(root.join("assets"), &assets).unwrap();
        #[cfg(feature = "offline-art")]
        {
            let out = run("modules/north/content/library.ts");
            assert_eq!(
                out.status.code(),
                Some(1),
                "asset-root symlink followed: {}",
                text(&out)
            );
            assert!(text(&out).contains("symlink"), "{}", text(&out));
        }
        let out = cook();
        assert!(!out.status.success(), "cook followed an asset-root symlink");
        assert!(text(&out).contains("symlink"), "{}", text(&out));
        std::fs::remove_file(&assets).unwrap();
        std::fs::rename(saved, assets).unwrap();
    }
    let out = cook();
    assert!(
        !out.status.success(),
        "generated map overwrote an author output"
    );
    assert!(text(&out).contains("collides"), "{}", text(&out));
    std::fs::remove_file(root.join("modules/north/assets/stone.png")).unwrap();
    #[cfg(feature = "offline-art")]
    for name in ["stone-n.png", "stone-mr.png", "stone-ao.png"] {
        std::fs::remove_file(root.join("modules/north/assets").join(name)).unwrap();
    }
    write(
        "modules/north/content/library.ts",
        &library.replace("tile,brief", "tile,unknown:1,brief"),
    );
    #[cfg(feature = "offline-art")]
    let out = run("modules/north/content/library.ts");
    #[cfg(not(feature = "offline-art"))]
    let out = cook();
    assert!(!out.status.success());
    assert!(text(&out).contains("unknown"), "{}", text(&out));
    write("modules/north/content/library.ts", library);
    write("assets/old.ogt", "type materials\n---\n");
    let out = cook();
    assert!(
        !out.status.success(),
        "OGT material libraries were accepted"
    );
    #[cfg(feature = "offline-art")]
    assert_eq!(run("assets/old.ogt").status.code(), Some(1));
}

/// `og brief` reads the project's look as its source has it now, cooked or not.
#[test]
fn a_brief_needs_no_cook_and_follows_the_look() {
    let root = TempDir::new("og-brief-look");
    let look = |mood: &str| {
        format!(
            "import {{file}} from '@origingame/engine/author'; export default file.look({{extends:['cinematic'],mood:'{mood}'}});"
        )
    };
    for (file, text) in [
        ("og-project.json", r#"{"engine":"0.9.0"}"#.to_owned()),
        ("src/main.ts", "export default {};".to_owned()),
        ("project.ts", "import {defineProject,ref} from '@origingame/engine/author'; export default defineProject({name:'b',id:'b',entry:'src/main.ts',look:ref('base/style')});".to_owned()),
        ("content/style.ts", look("dark")),
    ] {
        let path = root.join(file);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    }
    let brief = || {
        let out = og()
            .args(["brief", "sprite", "a lantern"])
            .current_dir(&root)
            .output()
            .unwrap();
        assert!(out.status.success(), "{}", text(&out));
        text(&out)
    };
    let dark = brief();
    std::fs::write(root.join("content/style.ts"), look("bright")).unwrap();
    assert_ne!(brief(), dark);
}
