use super::*;

/// Typed terrain sources preserve raw-image ownership, ordered edit
/// stages, material bundle references and per-input cache invalidation.
#[test]
fn typed_terrains_load_module_images_noise_and_ordered_edit_stages() {
    let root = TempDir::new("og-typed-terrain");
    let write = |file: &str, text: &str| {
        let path = root.join(file);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    };
    for prefix in ["", "materials/"] {
        write(&format!("{prefix}og-project.json"), r#"{"engine":"0.9.0"}"#);
        write(&format!("{prefix}src/main.ts"), "export default {};");
    }
    write(
        "project.ts",
        "import {defineProject} from '@origingame/engine/author'; export default defineProject({name:'terrain',id:'terrain',entry:'src/main.ts',cook:{uses:['materials/cooked']},modules:[{id:'north',root:'modules/north',dependsOn:['base']}]});",
    );
    write(
        "materials/project.ts",
        "import {defineProject} from '@origingame/engine/author'; export default defineProject({name:'materials',id:'materials',entry:'src/main.ts'});",
    );
    write(
        "materials/content/materials.ts",
        "import {file} from '@origingame/engine/author'; export default file.import({kind:'texture',source:'assets/layer.png'});",
    );
    // An external texture array, which a layer's albedo refuses.
    write(
        "materials/content/mask.ts",
        "import {file} from '@origingame/engine/author'; export default file['texture-array']({kind:'color',layers:['assets/layer.png']});",
    );
    std::fs::create_dir_all(root.join("materials/assets")).unwrap();
    image::RgbaImage::from_pixel(2, 2, image::Rgba([73, 109, 193, 251]))
        .save(root.join("materials/assets/layer.png"))
        .unwrap();
    let cook = |dir: &Path| {
        og().args(["cook", ".", "--json"])
            .env("OG_COOK_CACHE", root.join("cache"))
            .current_dir(dir)
            .output()
            .unwrap()
    };
    let out = cook(&root.join("materials"));
    assert!(out.status.success(), "{}", text(&out));
    let declaration = "import {file,ref} from '@origingame/engine/author'; export default file.terrain({source:{kind:'image',source:'assets/height.png',height:[-5,15]},size:[8,4],tile:16,control:['assets/control.png'],holes:'assets/holes.png',layers:[{albedo:ref('base/materials'),normalStrength:0.75}],castShadows:false,collision:false,lod:{spacing:2,ring:32}});";
    write("modules/north/content/surface.ts", declaration);
    std::fs::create_dir_all(root.join("modules/north/assets")).unwrap();
    image::RgbaImage::from_pixel(1, 1, image::Rgba([73, 109, 193, 251]))
        .save(root.join("modules/north/assets/control.png"))
        .unwrap();
    image::GrayImage::from_raw(2, 1, vec![0, 255])
        .unwrap()
        .save(root.join("modules/north/assets/holes.png"))
        .unwrap();
    let mut previous_noise = None;
    let mut previous_image = None;
    for run in 0..3 {
        if run == 1 {
            std::fs::remove_dir_all(root.join("cooked")).unwrap();
        }
        let changed = run == 2;
        let pixels: Vec<u16> = if changed {
            vec![65535, 52428, 39321, 26214, 13107, 0]
        } else {
            vec![0, 13107, 26214, 39321, 52428, 65535]
        };
        image::ImageBuffer::<image::Luma<u16>, _>::from_raw(3, 2, pixels)
            .unwrap()
            .save(root.join("modules/north/assets/height.png"))
            .unwrap();
        // Ordered edits: the centre flattened, then raised over it.
        write(
            "content/edited.ts",
            &format!(
                "import {{file}} from '@origingame/engine/author';export default file.terrain({{source:{{kind:'heightfield',field:{{columns:5,rows:3,heights:Float32Array.from({{length:15}},()=>20)}}}},generate:{{size:{{x:8,y:4}},columns:5,rows:3,stages:[{{kind:'edit',edits:[{{kind:'raise',area:{{kind:'circle',centre:{{x:-2,y:0}},radius:0.5}},amount:3}},{{kind:'flatten',area:{{kind:'circle',centre:{{x:0,y:0}},radius:0.5}},height:{}}},{{kind:'raise',area:{{kind:'circle',centre:{{x:0,y:0}},radius:0.5}},amount:2}}]}}]}},tile:16}});",
                if changed { 6 } else { 7 }
            ),
        );
        write(
            "content/noise.ts",
            &format!(
                "import {{file}} from '@origingame/engine/author'; export default file.terrain({{generate:{{columns:5,rows:3,seed:{},noise:{{minHeight:2,maxHeight:6,octaves:2,frequency:1.7}}}},tile:16}});",
                if changed { 11 } else { 7 }
            ),
        );
        let out = cook(&root);
        assert!(out.status.success(), "{}", text(&out));
        let b = og_cook::runtime::Bundle::open(&root.join("cooked")).unwrap();
        let terrain = b.load_terrain("north/surface").unwrap();
        assert_eq!(terrain.layers[0].albedo.as_deref(), Some("base/materials"));
        assert_eq!(terrain.layers[0].layer.normal_strength, 0.75);
        assert!(!terrain.collision && !terrain.cast_shadows);
        let field = terrain.field().unwrap();
        assert_eq!(
            (field.columns, field.rows, field.size.to_array()),
            (3, 2, [8.0, 4.0])
        );
        let expected = if changed {
            [15.0, 11.0, 7.0, 3.0, -1.0, -5.0]
        } else {
            [-5.0, -1.0, 3.0, 7.0, 11.0, 15.0]
        };
        for (actual, expected) in field.heights.iter().zip(expected) {
            assert!((actual - expected).abs() < 0.001, "{actual} != {expected}");
        }
        assert_eq!(
            field
                .holes
                .unwrap()
                .iter()
                .map(|&v| v != 0)
                .collect::<Vec<_>>(),
            [true, false]
        );
        assert!(
            field
                .control
                .unwrap()
                .rgba
                .as_chunks::<4>()
                .0
                .iter()
                .all(|p| *p == [73, 109, 193, 251])
        );
        assert!(
            b.read("base/materials").is_err(),
            "used material bundle was repacked"
        );
        let edited = b.load_terrain("base/edited").unwrap().field().unwrap();
        assert!((edited.heights[6] - 23.0).abs() < 0.001);
        assert!((edited.heights[7] - if changed { 8.0 } else { 9.0 }).abs() < 0.001);
        assert!((edited.heights[0] - 20.0).abs() < 0.001);
        let noise = b.load_terrain("base/noise").unwrap().field().unwrap();
        assert_eq!((noise.columns, noise.rows), (5, 3));
        assert!(noise.heights.iter().all(|&v| (2.0..=6.0).contains(&v)));
        assert!(
            noise
                .heights
                .iter()
                .any(|&v| (v - noise.heights[0]).abs() > 0.01)
        );
        let bytes = b.read("north/surface").unwrap().to_vec();
        if let Some(previous) = previous_image.replace(bytes.clone()) {
            assert_eq!(previous == bytes, !changed);
        }
        if let Some(previous) = previous_noise.replace(noise.heights.clone()) {
            assert_eq!(previous == noise.heights, !changed);
        }
    }
    write(
        "modules/north/content/surface.ts",
        &declaration.replace("ref('base/materials')", "ref('base/mask')"),
    );
    let out = cook(&root);
    assert!(
        !out.status.success(),
        "wrong external material kind accepted"
    );
    assert!(
        text(&out).contains("has kind texture-array"),
        "{}",
        text(&out)
    );
    assert!(
        text(&out).contains("modules/north/content/surface.ts:"),
        "{}",
        text(&out)
    );
    write("modules/north/content/surface.ts", declaration);
    write(
        "assets/removed.ogt",
        "type terrain\n---\nheightmap \"height.png\"\n",
    );
    let out = cook(&root);
    assert!(!out.status.success(), "terrain OGT authoring accepted");
    assert!(
        text(&out).contains("terrain OGT authoring is removed"),
        "{}",
        text(&out)
    );
}

/// A preview that fails leaves no earlier one behind to be read as its result.
#[test]
fn a_terrain_preview_that_fails_removes_the_one_before() {
    let root = TempDir::new("og-terrain-preview");
    let source = |seed: &str| {
        format!(
            "import {{file}} from '@origingame/engine/author'; export default file.terrain({{generate:{{columns:33,rows:33,seed:{seed},noise:{{minHeight:0,maxHeight:6}}}},tile:16}});"
        )
    };
    for (file, text) in [
        ("og-project.json", r#"{"engine":"0.9.0"}"#.to_owned()),
        ("src/main.ts", "export default {};".to_owned()),
        ("project.ts", "import {defineProject} from '@origingame/engine/author'; export default defineProject({name:'t',id:'t',entry:'src/main.ts'});".to_owned()),
        ("content/hill.ts", source("7")),
        ("content/dale.ts", source("8")),
    ] {
        let path = root.join(file);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    }
    let preview = |args: &[&str]| {
        og().args(["preview", "terrain"])
            .args(args)
            .current_dir(&root)
            .output()
            .unwrap()
    };
    let report = |id: &str| root.join(format!("og-out/gen-preview/base_{id}/preview.json"));
    for id in ["base/hill", "base/dale"] {
        let out = preview(&[id]);
        assert!(out.status.success(), "{}", text(&out));
    }
    // By its file, with the content no longer readable; and with a stage it lacks.
    std::fs::write(root.join("content/hill.ts"), "export default 3;").unwrap();
    assert!(!preview(&["content/hill.ts"]).status.success());
    assert!(!report("hill").exists());
    assert!(!report("hill").with_file_name("sheet.png").exists());
    assert!(report("dale").exists());
    std::fs::write(root.join("content/hill.ts"), source("7")).unwrap();
    assert!(
        !preview(&["base/dale", "--stage", "nosuch"])
            .status
            .success()
    );
    assert!(!report("dale").exists());
}

/// A ledge across two valleys, the ground draining to one enough for a river
/// and to the other not: the preview says where water falls, and what the
/// other lacks. Its river starts below the ledge, which stays dry.
#[test]
fn a_terrain_preview_says_where_water_falls_and_where_it_does_not() {
    let root = TempDir::new("og-terrain-waters");
    let source = "import {file} from '@origingame/engine/author';
const heights = Array.from({length: 65 * 129}, (_, i) => {
  const x = (i % 65) * 2 - 64, z = Math.floor(i / 65) * 2 - 128;
  return (z < 0 ? 30 : 10) - 0.05 * z + 0.3 * Math.min(Math.abs(x + 20), Math.abs(x - 40));
});
export default file.terrain({source:{kind:'heightfield',field:{columns:65,rows:129,heights}},
  generate:{columns:65,rows:129,size:{x:128,y:256},stages:[{kind:'water',source:8000}]}});";
    for (file, text) in [
        ("og-project.json", r#"{"engine":"0.9.0"}"#),
        ("src/main.ts", "export default {};"),
        (
            "project.ts",
            "import {defineProject} from '@origingame/engine/author'; export default defineProject({name:'t',id:'t',entry:'src/main.ts'});",
        ),
        ("content/dale.ts", source),
    ] {
        let path = root.join(file);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    }
    let out = og()
        .args(["preview", "terrain", "base/dale"])
        .current_dir(&root)
        .output()
        .unwrap();
    assert!(out.status.success(), "{}", text(&out));
    let printed = text(&out);
    assert!(printed.contains("fall at x"), "{printed}");
    assert!(printed.contains("no water falls at x 40"), "{printed}");
    let report = root.join("og-out/gen-preview/base_dale/preview.json");
    let report: serde_json::Value =
        serde_json::from_slice(&std::fs::read(report).unwrap()).unwrap();
    let number = |v: &serde_json::Value| v.as_f64().unwrap();
    let falls: Vec<_> = (report["rivers"].as_array().unwrap().iter())
        .flat_map(|r| r["falls"].as_array().unwrap())
        .filter(|f| number(&f["drop"]) > 10.0)
        .collect();
    let [fall] = falls[..] else {
        panic!("one high fall: {}", report["rivers"]);
    };
    assert!((number(&fall["at"][0]) + 20.0).abs() < 4.0, "{fall}");
    assert!(number(&fall["at"][1]).abs() < 6.0, "{fall}");
    assert!(number(&fall["width"]) >= 2.5, "{fall}");
    // The valley's 54 m by the 126 above the ledge, less what runs over the
    // ledge beside its floor.
    let [dry] = &report["dryLedges"].as_array().unwrap()[..] else {
        panic!("one dry ledge: {}", report["dryLedges"]);
    };
    assert_eq!(number(&dry["at"][0]), 40.0, "{dry}");
    assert!(number(&dry["at"][1]).abs() < 3.0, "{dry}");
    assert!((number(&dry["drop"]) - 20.0).abs() < 0.5, "{dry}");
    assert!((6300.0..6900.0).contains(&number(&dry["drains"])), "{dry}");
    assert_eq!(number(&dry["source"]), 8000.0);

    // Asked for a fall 5 m wide, twice the width of a river at its source, the
    // dry ledge has the water of four sources, less what drains to it.
    let asked = source.replace(
        "source:8000}",
        "source:8000,falls:[{at:{x:40,y:0},width:5}]}",
    );
    std::fs::write(root.join("content/dale.ts"), asked).unwrap();
    let out = og()
        .args(["preview", "terrain", "base/dale"])
        .current_dir(&root)
        .output()
        .unwrap();
    assert!(out.status.success(), "{}", text(&out));
    let printed = text(&out);
    assert!(printed.contains("fall asked for at x 40"), "{printed}");
    assert!(!printed.contains("no water falls"), "{printed}");
    let report = root.join("og-out/gen-preview/base_dale/preview.json");
    let report: serde_json::Value =
        serde_json::from_slice(&std::fs::read(report).unwrap()).unwrap();
    let source = 2.0 / 3.0 * 2.5 * 0.5;
    let drained = number(&dry["drains"]) / 8000.0;
    let added = number(&report["fedFalls"][0]["added"]);
    assert!((added / source - (4.0 - drained)).abs() < 0.05, "{added}");
}

/// What the light traces a cooked terrain as: a coarse level alone, with the
/// ground where the whole field has it and the larger holes open.
#[test]
fn a_cooked_terrains_coarse_field_is_its_ground_and_keeps_its_holes() {
    let root = TempDir::new("terrain-coarse");
    for dir in ["content", "assets", "src"] {
        std::fs::create_dir_all(root.join(dir)).unwrap();
    }
    let write = |path: &str, text: &str| std::fs::write(root.join(path), text).unwrap();
    write("og-project.json", r#"{"engine":"0.9.0"}"#);
    write("src/main.ts", "export default {};");
    write(
        "project.ts",
        "import {defineProject} from '@origingame/engine/author'; export default defineProject({name:'coarse',id:'coarse',entry:'src/main.ts'});",
    );
    write(
        "content/land.ts",
        "import {file} from '@origingame/engine/author'; export default file.terrain({source:{kind:'image',source:'assets/height.png',height:[0,40]},size:[512,256],tile:64,control:['assets/control.png'],holes:'assets/holes.png',layers:[{},{}]});",
    );
    image::ImageBuffer::<image::Luma<u16>, _>::from_fn(513, 257, |x, z| {
        image::Luma([(30000.0 + 20000.0 * (x as f32 * 0.03).sin() + 30.0 * z as f32) as u16])
    })
    .save(root.join("assets/height.png"))
    .unwrap();
    // The second layer covers the right quarter.
    image::RgbaImage::from_fn(513, 257, |x, _| {
        let second = 255 * u8::from(x >= 384);
        image::Rgba([255 - second, second, 0, 0])
    })
    .save(root.join("assets/control.png"))
    .unwrap();
    // A cave's mouth off the middle, and one cell alone.
    let hole =
        |x: u32, z: u32| (100..120).contains(&x) && (40..52).contains(&z) || (x, z) == (301, 9);
    image::GrayImage::from_fn(512, 256, |x, z| image::Luma([255 * u8::from(!hole(x, z))]))
        .save(root.join("assets/holes.png"))
        .unwrap();
    let out = og()
        .args(["cook", ".", "--json"])
        .current_dir(&root)
        .output()
        .unwrap();
    assert!(out.status.success(), "{}", text(&out));
    let land = og_cook::runtime::Bundle::open(&root.join("cooked"))
        .unwrap()
        .load_terrain("base/land")
        .unwrap();
    let whole = land.height_field().unwrap();
    let coarse = land.coarse_field(128).unwrap();
    assert_eq!(
        (coarse.columns, coarse.rows, coarse.size),
        (129, 65, whole.size)
    );
    for (r, c) in (0..65).flat_map(|r| (0..129).map(move |c| (r, c))) {
        let (a, b) = (
            coarse.heights[r * 129 + c],
            whole.heights[4 * r * 513 + 4 * c],
        );
        // A coarser sample is a mean about its place; one sample off is 1.5 m.
        assert!((a - b).abs() < 0.5, "{a} for {b} at {c}, {r}");
    }
    let open: Vec<(usize, usize)> = (0..64 * 128)
        .filter(|i| coarse.holes.as_ref().unwrap()[*i] != 0)
        .map(|i| (i % 128, i / 128))
        .collect();
    let mouth: Vec<_> = (10..13)
        .flat_map(|z| (25..30).map(move |x| (x, z)))
        .collect();
    assert!(open == mouth, "{:?} of {} open", open.first(), open.len());
    let paint = coarse.control.as_ref().unwrap();
    let second = (paint.rgba.as_chunks::<4>().0.iter())
        .map(|t| f64::from(t[1]) / 255.0)
        .sum::<f64>()
        / f64::from(paint.width * paint.height);
    assert!((second - 0.25).abs() < 0.01, "{second}");
    // One no coarser level fits exactly is read whole.
    assert_eq!(land.coarse_field(4096).unwrap().columns, 513);
}
