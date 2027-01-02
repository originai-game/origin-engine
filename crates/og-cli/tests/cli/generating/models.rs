use super::*;

#[test]
fn roughness_texture_is_only_required_on_request() {
    let input = repo().join("tests/fixtures/scene-handoff/assets/models/street.glb");
    let inspect = |args: &[&str]| {
        let out = og()
            .args(["inspect", "model"])
            .arg(&input)
            .args(args)
            .arg("--json")
            .output()
            .unwrap();
        assert!(out.status.success(), "{}", text(&out));
        terminal_json(&out)
    };
    let normal = inspect(&[]);
    let checked = inspect(&["--require-map", "metalness_map"]);
    let issues = |v: &serde_json::Value| {
        v["issues"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|i| i["issue"] == "missingMap")
            .count()
    };
    assert_eq!(issues(&normal), 0);
    assert!(issues(&checked) > 0);
    assert_eq!(checked["import"], normal["import"]);
}

#[test]
fn inspect_model_counts_contacts_introduced_by_a_clip() {
    use og_interop::gltf::write::glb;
    use og_shape::math::DVec3;
    use og_shape::mesh::{
        SkinClip, Solid,
        morph::{Morph, Morphs},
    };
    use og_shape_tools::{Part, Scene};

    let root = TempDir::new("og-clip-contacts");
    let mut mesh = Solid {
        positions: vec![
            DVec3::ZERO,
            DVec3::X * 1000.,
            DVec3::Y * 1000.,
            DVec3::new(100., 100., 100.),
            DVec3::new(300., 100., 100.),
            DVec3::new(100., 300., 100.),
        ],
        ..Default::default()
    };
    mesh.push_triangle([0, 1, 2], 0, &[]);
    mesh.push_triangle([3, 4, 5], 0, &[]);
    let mut deltas = vec![DVec3::ZERO; 6];
    deltas[3] = -DVec3::Z * 800.;
    mesh.morphs = Some(Morphs {
        targets: vec![Morph {
            name: "fold".into(),
            weight: 0.,
            deltas,
        }],
    });
    let clips = [SkinClip {
        name: "Fold".into(),
        times: vec![0., 0.75],
        poses: vec![vec![]; 2],
        morphs: vec![vec![0.], vec![1.]],
    }];
    let mut part = Part::new("cloth", &mesh);
    part.clips = &clips;
    let bytes = glb(&Scene {
        name: "sample".into(),
        parts: vec![part],
    })
    .unwrap();
    std::fs::write(root.join("fold.glb"), bytes).unwrap();
    let out = og()
        .current_dir(&root)
        .args([
            "inspect",
            "model",
            "fold.glb",
            "--intersections",
            "--clip",
            "Fold",
            "--json",
        ])
        .output()
        .unwrap();
    assert!(out.status.success(), "{}", text(&out));
    let report = terminal_json(&out);
    let frames = report["clipIntersections"]["frames"].as_array().unwrap();
    assert_eq!(frames[0]["parts"][0]["self_intersections"], 0);
    let last = frames.last().unwrap();
    assert_eq!(last["time"], 0.75);
    assert_eq!(last["parts"][0]["self_intersections"], 1);
    let out = og()
        .current_dir(&root)
        .args(["inspect", "model", "fold.glb", "--clip", "Fold", "--json"])
        .output()
        .unwrap();
    assert!(out.status.success(), "{}", text(&out));
    let report = terminal_json(&out);
    let part = &report["clipDeformation"]["frames"][0]["parts"][0];
    assert_eq!(part["maxStretch"], 1.0);
    assert!(part.get("self_intersections").is_none());
    let last = report["clipDeformation"]["frames"]
        .as_array()
        .unwrap()
        .last()
        .unwrap();
    assert_eq!(last["parts"][0]["stretchedTriangles"], 1);
    assert_eq!(
        last["parts"][0]["stretchedTriangleIds"],
        serde_json::json!([1])
    );
    assert_eq!(last["parts"][0]["triangle"], 1);
}

#[test]
fn inspect_model_round_trip_measures_the_supplied_glb() {
    use og_interop::gltf::write::glb;
    use og_shape::math::{DVec2, DVec3};
    use og_shape::mesh::Solid;
    use og_shape_tools::{Part, Scene};
    use serde_json::json;

    let root = TempDir::new("og-model-round-trip");
    let mut face = Solid {
        positions: vec![
            DVec3::new(0., 0., 0.),
            DVec3::new(1000., 0., 0.),
            DVec3::new(0., 500., 250.),
        ],
        ..Solid::default()
    };
    face.push_triangle([0, 1, 2], 0, &[]);
    face.uvs = Some(vec![[
        DVec2::new(0., 0.),
        DVec2::new(1., 0.),
        DVec2::new(0., 1.),
    ]]);
    let source = glb(&Scene {
        name: "sample".into(),
        parts: vec![Part::new("body", &face), Part::new("lid", &face)],
    })
    .unwrap();
    std::fs::write(root.join("source.glb"), &source).unwrap();
    let export = |bytes: &[u8]| {
        std::fs::write(root.join("export.glb"), bytes).unwrap();
        format!("fnv1a64:{:016x}", og_core::hash::hash_bytes(bytes))
    };
    let inspect = |args: &[&str]| {
        og().current_dir(&root)
            .args(["inspect", "model", "source.glb", "--json"])
            .args(args)
            .output()
            .unwrap()
    };
    let plain = inspect(&[]);
    assert!(plain.status.success(), "{}", text(&plain));
    let report = terminal_json(&plain);
    assert!(report.get("roundTrip").is_none());
    let evidence = &report["evidence"];
    assert_eq!(
        evidence["modelSha256"],
        og_cook::cook::materials::hash(&source)
    );
    assert_eq!(evidence["dependencies"], json!([]));
    assert!(evidence["engineVersion"].is_string());
    assert_eq!(evidence["hostBuild"], og_build_id::ENGINE);
    let uv = og()
        .current_dir(&root)
        .args([
            "preview",
            "model",
            "source.glb",
            "--uv",
            "--out",
            "uv.png",
            "--json",
        ])
        .output()
        .unwrap();
    assert!(uv.status.success(), "{}", text(&uv));
    let uv = terminal_json(&uv);
    assert_eq!(&uv["evidence"], evidence);
    assert_eq!(uv["lighting"], "uv");
    let images = uv["images"].as_array().unwrap();
    assert!(!images.is_empty());
    for image in images {
        let file = root.join(image["output"]["path"].as_str().unwrap());
        assert_eq!(
            image["sha256"],
            og_cook::cook::materials::hash(&std::fs::read(file).unwrap())
        );
    }
    // UV layouts read and bake --env without opening a GPU adapter.
    let env = root.join("sky.png");
    std::fs::copy(
        root.join(images[0]["output"]["path"].as_str().unwrap()),
        &env,
    )
    .unwrap();
    let lit = og()
        .current_dir(&root)
        .args([
            "preview",
            "model",
            "source.glb",
            "--uv",
            "--env",
            "sky.png",
            "--out",
            "layout.png",
            "--json",
        ])
        .output()
        .unwrap();
    assert!(lit.status.success(), "{}", text(&lit));
    let lit = terminal_json(&lit);
    assert_eq!(
        lit["evidence"]["dependencies"],
        json!([{"uri":"sky.png", "sha256":images[0]["sha256"]}])
    );
    assert!(lit.get("device").is_none() && lit.get("exposureEv").is_none());

    let compare = || {
        let out = inspect(&["--round-trip", "export.glb"]);
        assert!(out.status.success(), "{}", text(&out));
        terminal_json(&out)["roundTrip"].take()
    };
    let id = export(&source);
    let first = compare();
    assert_eq!(first["source"]["digest"], id);
    assert_eq!(first["output"]["digest"], id);
    assert_eq!(first["missingPartNames"], json!([]));
    assert_eq!(first["output"]["triangles"], first["source"]["triangles"]);
    assert_eq!(first["output"]["partsWithUvs"], 2);
    assert!(first["output"]["parts"]["body"]["material"].is_string());
    let bounds = &first["output"]["boundsMetres"];
    for (i, size) in [1.0, 0.25, 0.5].into_iter().enumerate() {
        let span = bounds["max"][i].as_f64().unwrap() - bounds["min"][i].as_f64().unwrap();
        assert!((span - size).abs() < 1e-6, "{bounds}");
    }

    // Replace the same path, with no UVs and one part missing.
    face.uvs = None;
    let replacement = export(
        &glb(&Scene {
            name: "other".into(),
            parts: vec![Part::new("body", &face)],
        })
        .unwrap(),
    );
    let second = compare();
    assert_eq!(second["source"], first["source"]);
    assert_eq!(second["output"]["digest"], replacement);
    assert_ne!(second["output"]["digest"], first["output"]["digest"]);
    assert_eq!(second["output"]["triangles"], 1);
    assert_eq!(second["output"]["partsWithUvs"], 0);
    assert_eq!(second["missingPartNames"], json!(["lid"]));
    assert_eq!(second["changedPartSummaries"], json!(["body"]));

    std::fs::write(root.join("export.glb"), b"{}").unwrap();
    let invalid = inspect(&["--round-trip", "export.glb"]);
    assert!(!invalid.status.success());
    assert!(
        text(&invalid).contains("expected a binary GLB"),
        "{}",
        text(&invalid)
    );
}

/// Typed source attributes cross the public cook/load boundary, including
/// a mirrored merge's tangent handedness and vertex colours without a map.
#[test]
fn generated_mesh_cooks_with_attributes_and_placed_frames() {
    let root = TempDir::new("og-generated-mesh");
    let assets = root.join("assets");
    std::fs::create_dir_all(&assets).unwrap();
    std::fs::create_dir_all(root.join("src")).unwrap();
    std::fs::create_dir_all(root.join("content")).unwrap();
    std::fs::create_dir_all(root.join("lib")).unwrap();
    std::fs::write(root.join("src/main.ts"), "export default {};\n").unwrap();
    std::fs::write(root.join("og-project.json"), r#"{"engine":"0.9.0"}"#).unwrap();
    std::fs::write(root.join("project.ts"), "import {defineProject} from '@origingame/engine/author'; export default defineProject({name:'mesh',id:'mesh',entry:'src/main.ts'});").unwrap();
    std::fs::write(
        root.join("content/mesh.ts"),
        r#"import {file} from '@origingame/engine/author';
import mesh from '../lib/mesh.ts';
export default file.model({kind:'geometry',desc:{conform:'off',items:[
 {name:'source',input:{kind:'part',desc:{geometry:{kind:'bufferGeometry',desc:mesh()}}}},
 {name:'placed',input:{kind:'part',desc:{geometry:{kind:'mergeGeometries',desc:{parts:[
   {geometry:{kind:'bufferGeometry',desc:mesh()},transform:{scale:[2,1,3]},mirror:'x'}
 ]}}}}},
 {name:'mixed',input:{kind:'part',desc:{geometry:{kind:'mergeGeometries',desc:{parts:[
   {geometry:{kind:'bufferGeometry',desc:mesh()}},
   {geometry:{kind:'bufferGeometry',desc:{positions:[10,0,0,12,0,0,10,1,0],uvs:[0,1,1,1,0,0]}}}
 ]}}}}}
]}});"#,
    )
    .unwrap();
    let source = "({positions: [-2, 0, 0, 3, 0, 0, 1, 4, 0], colors: [1,0,0, 0,1,0, 0,0,1], uvs: [0,1, 1,1, 0.6,0], tangents: [1,0,0,-1, 1,0,0,-1, 1,0,0,-1], indices: [0,1,2]})";
    std::fs::write(
        root.join("lib/mesh.ts"),
        format!("export default () => {source};"),
    )
    .unwrap();
    let cook = || {
        og().args(["cook", ".", "--json"])
            .current_dir(&root)
            .output()
            .unwrap()
    };
    let out = cook();
    assert!(out.status.success(), "{}", text(&out));
    let bundle = og_cook::runtime::Bundle::open(&root.join("cooked")).unwrap();
    let model = bundle.load_model("base/mesh").unwrap();
    assert_eq!(model.primitives.len(), 3);
    for (i, p) in model.primitives.iter().take(2).enumerate() {
        assert_eq!(p.lods[0].count, 3);
        assert_eq!(p.vertices.len(), 3);
        let (x, w) = if i == 0 { (1.0, -1.0) } else { (-1.0, 1.0) };
        for (v, t) in p.vertices.iter().map(|v| (v, v.tangent)) {
            assert!((v.normal[2] - 1.0).abs() < 0.001);
            assert!((t[0] - x).abs() < 0.001 && t[1].abs() < 0.001 && t[2].abs() < 0.001);
            assert_eq!(t[3], w);
            let c = if v.position[1] > 3.0 {
                assert!(v.uv[1].abs() < 0.001);
                [0.0, 0.0, 1.0, 1.0]
            } else if v.position[0] * x < 0.0 {
                [1.0, 0.0, 0.0, 1.0]
            } else {
                [0.0, 1.0, 0.0, 1.0]
            };
            assert_eq!(v.color, c);
        }
        assert_eq!(p.min.x, if i == 0 { -2.0 } else { -6.0 });
        assert_eq!(p.max.x, if i == 0 { 3.0 } else { 4.0 });
    }
    let mixed = &model.primitives[2];
    assert_eq!(mixed.lods[0].count, 6);
    assert_eq!(mixed.vertices.len(), 6);
    for (v, t) in mixed.vertices.iter().map(|v| (v, v.tangent)) {
        assert!((t[0] - 1.0).abs() < 0.001 && t[1].abs() < 0.001 && t[2].abs() < 0.001);
        // The supplied frame stays -1; the other triangle's decreasing V
        // gives an image-up bitangent along +Y, hence +1 for N=Z, T=X.
        assert_eq!(t[3], if v.position[0] > 9.0 { 1.0 } else { -1.0 });
    }
    // An explicit image/camera recipe must retain its asymmetric source
    // placement, and changing only the image must invalidate the cooked map.
    std::fs::write(root.join("content/projection.ts"), "import {file} from '@origingame/engine/author';export default file.model({kind:'geometry',desc:{conform:'off',items:[{name:'panel',input:{kind:'part',desc:{geometry:{kind:'planeGeometry',desc:{width:2,height:2}}}}}],process:{project:{size:32,padding:2,views:[{image:'assets/view.svg',position:[0,0,4],target:[0,0,0],projection:{kind:'orthographic',ortho:1}}]}}}});").unwrap();
    let image = r##"<svg xmlns="http://www.w3.org/2000/svg" width="32" height="32"><rect width="32" height="32" fill="#e34a2c"/><rect x="24" width="8" height="32" fill="#2c69df"/></svg>"##;
    std::fs::write(assets.join("view.svg"), image).unwrap();
    // The wider variant sorts before its processed base. Transfer retains
    // metric distances rather than stretching the base image over the variant.
    std::fs::write(root.join("content/a-variant.ts"), "import {file,ref} from '@origingame/engine/author';export default file.model({kind:'geometry',desc:{conform:'off',items:[{name:'panel',input:{kind:'part',desc:{geometry:{kind:'planeGeometry',desc:{width:3,height:2}}}}}],process:{transfer:{source:ref('base/projection'),size:32,padding:2}}}});").unwrap();
    let cooked_map = |id: &str| {
        let out = cook();
        assert!(out.status.success(), "{}", text(&out));
        let bundle = og_cook::runtime::Bundle::open(&root.join("cooked")).unwrap();
        let model = bundle.load_model(id).unwrap();
        let index = model
            .materials
            .iter()
            .find_map(|m| m.base_color_texture)
            .unwrap();
        bundle
            .load_texture(&model.textures[index].id)
            .unwrap()
            .to_texture_data()
            .unwrap()
    };
    let first = cooked_map("base/projection");
    assert_eq!((first.width, first.height), (32, 32));
    let pixel = |rgba: &[u8], x: usize| rgba[(16 * 32 + x) * 4..(16 * 32 + x) * 4 + 3].to_vec();
    let left = pixel(&first.rgba, 8);
    let right = pixel(&first.rgba, 28);
    assert!(left[0] > 180 && left[2] < 90, "{left:?}");
    assert!(right[2] > 180 && right[0] < 90, "{right:?}");
    assert_eq!(cooked_map("base/projection").rgba, first.rgba);
    let variant = cooked_map("base/a-variant");
    let middle = pixel(&variant.rgba, 20);
    assert!(
        middle[2] > 180 && middle[0] < 90,
        "metric transfer must not stretch the red region: {middle:?}"
    );
    assert_eq!(pixel(&variant.rgba, 8), pixel(&first.rgba, 8));
    assert_eq!(cooked_map("base/a-variant").rgba, variant.rgba);
    std::fs::write(assets.join("view.svg"), image.replace("#e34a2c", "#2ce34a")).unwrap();
    let changed = cooked_map("base/projection");
    let left = pixel(&changed.rgba, 8);
    assert!(left[1] > 180 && left[0] < 90, "{left:?}");
    assert_eq!(pixel(&changed.rgba, 28), right);
    let variant = cooked_map("base/a-variant");
    assert_eq!(pixel(&variant.rgba, 8), left);
    let middle = pixel(&variant.rgba, 20);
    assert!(middle[2] > 180 && middle[0] < 90, "{middle:?}");
    // The consumer sorts before its source. Import order is a dependency,
    // not filename order, and a selected node keeps its rest placement.
    let operand = "import {file,ref} from '@origingame/engine/author';export default file.model({kind:'geometry',desc:{conform:'off',items:[{name:'copy',input:{kind:'part',desc:{geometry:{kind:'mergeGeometries',desc:{parts:[{geometry:{kind:'modelGeometry',desc:{source:ref('base/mesh'),node:'placed'}},transform:{position:[0,2,0]}}]}}}}}]}});";
    std::fs::write(root.join("content/a-copy.ts"), operand).unwrap();
    let out = cook();
    assert!(out.status.success(), "{}", text(&out));
    let bundle = og_cook::runtime::Bundle::open(&root.join("cooked")).unwrap();
    let copy = bundle.load_model("base/a-copy").unwrap();
    let p = &copy.primitives[0];
    assert_eq!((p.min.x, p.max.x, p.min.y, p.max.y), (-6.0, 4.0, 2.0, 6.0));
    for (v, t) in p.vertices.iter().map(|v| (v, v.tangent)) {
        assert!((t[0] + 1.0).abs() < 0.001);
        assert_eq!(t[3], 1.0);
        assert_eq!(v.color.iter().sum::<f32>(), 2.0);
    }
    std::fs::write(
        root.join("lib/mesh.ts"),
        format!(
            "export default () => {};",
            source.replace("-2, 0, 0", "-4, 0, 0")
        ),
    )
    .unwrap();
    let out = cook();
    assert!(out.status.success(), "{}", text(&out));
    let bundle = og_cook::runtime::Bundle::open(&root.join("cooked")).unwrap();
    assert_eq!(
        bundle.load_model("base/a-copy").unwrap().primitives[0]
            .max
            .x,
        8.0
    );
    std::fs::write(
        root.join("content/mesh.ts"),
        operand
            .replace("base/mesh", "base/a-copy")
            .replace(",node:'placed'", ""),
    )
    .unwrap();
    let out = cook();
    assert!(!out.status.success());
    assert!(text(&out).contains("dependency cycle"), "{}", text(&out));
    std::fs::remove_file(root.join("content/a-copy.ts")).unwrap();
    std::fs::write(root.join("content/mesh.ts"), "import {file} from '@origingame/engine/author';import mesh from '../lib/mesh.ts';export default file.model({kind:'geometry',desc:{conform:'off',items:[{name:'source',input:{kind:'part',desc:{geometry:{kind:'bufferGeometry',desc:mesh()}}}}]}});").unwrap();
    for invalid in [
        "({positions: [0,0,0, 1,0,0, 0,1,0], indices: [0,1,3]})",
        "({positions: [0,0,0, 1,0,0, 0,1,0], colors: [1,0,0]})",
        "({positions: [0,0,0, 1,0,0, 0,1,0], tangents: [1,0,0,-1]})",
        "({positions: [0,0,0, 1,0,0, 0,1,0], indices: [0,1,1.5]})",
    ] {
        std::fs::write(
            root.join("lib/mesh.ts"),
            format!("export default () => {invalid};"),
        )
        .unwrap();
        let out = cook();
        assert!(!out.status.success(), "accepted {invalid}: {}", text(&out));
    }
}

/// A project whose models are each one human.
fn human_project(prefix: &str) -> TempDir {
    let root = TempDir::new(prefix);
    std::fs::create_dir_all(root.join("src")).unwrap();
    std::fs::create_dir_all(root.join("content")).unwrap();
    std::fs::write(root.join("src/main.ts"), "export default {};\n").unwrap();
    std::fs::write(root.join("og-project.json"), r#"{"engine":"0.9.0"}"#).unwrap();
    std::fs::write(root.join("project.ts"), "import {defineProject} from '@origingame/engine/author'; export default defineProject({name:'human',id:'human',entry:'src/main.ts'});").unwrap();
    root
}

fn write_human(root: &TempDir, name: &str, desc: &str) {
    let text = format!(
        "import {{file}} from '@origingame/engine/author'; export default file.model({{kind:'geometry',desc:{{conform:'off',items:[...['flesh','cloth','enamel','tongue'].map(name=>({{name,input:{{kind:'material',desc:{{subsurface:0.6}}}}}})),{{name:'person',input:{{kind:'human',desc:{desc}}}}}]}}}});"
    );
    std::fs::write(root.join(format!("content/{name}.ts")), text).unwrap();
}

#[test]
fn a_human_cooks_to_measure_and_says_so_without_its_model() {
    use glam::{Mat3, Mat4, Quat, Vec3};
    use og_anim::cooked::BundleAnim;

    let root = human_project("og-human");
    let write = |name: &str, desc: &str| write_human(&root, name, desc);
    let cook = || {
        let mut command = og();
        command.args(["cook", ".", "--json"]).current_dir(&root);
        command
    };
    write(
        "tall",
        "{height:1.95,sex:-1,weight:1,features:{seed:5},skin:{tone:0.9,texels:256},materials:{skin:'flesh',eyes:'enamel'}}",
    );
    // Nothing is cooked in the person's place where the model cannot be had.
    let out = cook()
        .env("ORIGIN_ENGINE_CACHE", root.join("empty"))
        .env("OG_ASSETS_MODE", "offline")
        .env_remove("OG_ASSETS_MIRROR")
        .output()
        .unwrap();
    assert!(!out.status.success(), "{}", text(&out));
    assert!(text(&out).contains("human model"), "{}", text(&out));

    write(
        "short",
        "{height:1.5,sex:1,weight:-1,face:'mei',skin:{tone:0.1,texels:256},suit:{sleeves:0.3,legs:0.4},materials:{skin:'flesh'}}",
    );
    let out = cook().output().unwrap();
    assert!(out.status.success(), "{}", text(&out));
    let bundle = og_cook::runtime::Bundle::open(&root.join("cooked")).unwrap();
    let mut hands = Vec::new();
    let mut shoulders = Vec::new();
    for (id, height) in [("base/tall", 1.95), ("base/short", 1.5)] {
        let model = bundle.load_model(id).unwrap();
        // The head and the hands each take painted maps.
        let named = |name: &str| model.materials.iter().find(|m| m.name == name).unwrap();
        let painted = |name: &str| {
            let m = named(name);
            assert!(m.normal_texture.is_some() && m.metallic_roughness_texture.is_some());
            let map = &model.textures[m.base_color_texture.expect(name)].id;
            bundle.load_texture(map).unwrap().to_texture_data().unwrap()
        };
        painted("person-skin");
        let rgba = painted("person-hands").rgba;
        let texels = rgba.as_chunks::<4>().0;
        let sum = |c: usize| texels.iter().map(|t| u64::from(t[c])).sum::<u64>();
        hands.push([0, 1, 2].map(|c| sum(c) / texels.len() as u64));
        // Past a suit cut short lies skin, down to the feet.
        let low = |name: &str| {
            let of =
                |p: &&og_cook::runtime::CookedPrimitive| model.materials[p.material].name == name;
            let p = model.primitives.iter().find(of).expect(name);
            p.vertices
                .iter()
                .map(|v| v.position[1])
                .fold(f32::MAX, f32::min)
        };
        let feet_bare = id == "base/short";
        assert_eq!(low("person-hands") < 0.01, feet_bare, "{id}");
        // Eyes have an iris, but for a material of the game's own.
        let eyes = model.materials.iter().find(|m| m.name == "person-eyes");
        assert_eq!(
            eyes.is_some_and(|m| m.surface.iris_radius > 0.0 && m.base_color_texture.is_some()),
            id == "base/short",
            "{id}"
        );
        // The brows are hairs of the skin's hair colour.
        assert!(named("person-brows").base_color[0] < 0.05);
        assert!(model.min.y.abs() < 0.002, "{id} stands at {}", model.min.y);
        assert!(
            (model.max.y - height).abs() < 0.01,
            "{id} is {} tall",
            model.max.y
        );
        let body = bundle.load_animation(id).unwrap();
        let bones = og_anim::HumanoidMap::detect(&body.skeleton);
        for (bone, node) in og_anim::HUMAN_BONES.iter().zip(bones.nodes) {
            let optional = matches!(*bone, "jaw");
            assert!(optional || node != u32::MAX, "{id} has no {bone}");
        }
        // Each surface of the head takes every expression.
        let first = body.morphs[0].mesh;
        let (head, rest): (Vec<_>, Vec<_>) = body.morphs.iter().partition(|m| m.mesh == first);
        assert!(head.len() >= 6);
        for m in &head {
            assert_eq!(m.names, body.morphs[0].names);
        }
        // The suit takes a shape for each sample of its joints' poses, and so
        // does the skin beside a short one.
        assert_eq!(rest.len(), if feet_bare { 2 } else { 1 }, "{id}");
        let rig = &body.skeleton;
        for bent in &rest {
            let shapes = rig.joint_shapes.iter();
            let own = shapes.filter(|j| j.mesh as usize == bent.mesh);
            let last = own.map(|j| j.target_first + j.sample_count).max();
            assert_eq!(last, Some(bent.positions.len() as u32), "{id}");
            // Where two edges meet at rest, a cloth and its hem, every shape
            // keeps them together.
            let mut met = std::collections::BTreeMap::new();
            let mut hems = Vec::new();
            for (i, v) in model.primitives[bent.primitive].vertices.iter().enumerate() {
                let first = *met.entry(v.position.map(f32::to_bits)).or_insert(i);
                if first != i && bent.mesh == rest[0].mesh {
                    hems.push(i);
                }
                for shape in &bent.positions {
                    let apart = shape[i].distance(shape[first]);
                    assert!(apart < 1e-4, "{id}: an edge opens by {apart}");
                }
            }
            // The hems of a short suit bend with the skin under them.
            let Some(skin) = rest.get(1).filter(|_| bent.mesh == rest[0].mesh) else {
                continue;
            };
            let under = &model.primitives[skin.primitive].vertices;
            for i in hems {
                let at = Vec3::from(model.primitives[bent.primitive].vertices[i].position);
                let near = (0..under.len())
                    .map(|k| (Vec3::from(under[k].position).distance(at), k))
                    .min_by(|a, b| a.0.total_cmp(&b.0))
                    .unwrap();
                // The neck's hem has no bare skin below the head's under it.
                if near.0 > 0.01 {
                    continue;
                }
                for (own, skin) in bent.positions.iter().zip(&skin.positions) {
                    let apart = own[i].distance(skin[near.1]);
                    assert!(apart < 0.008, "{id}: a hem stands {apart} off the skin");
                }
            }
        }
        let lifted = rig
            .follows
            .iter()
            .map(|f| &*rig.nodes[f.source as usize].name);
        assert_eq!(
            lifted.collect::<Vec<_>>(),
            ["leftUpperArm", "rightUpperArm"]
        );
        let arm = rig
            .nodes
            .iter()
            .position(|n| n.name == "leftUpperArm")
            .unwrap();
        let joint = rig.model_matrices(&rig.rest_pose())[arm].w_axis;
        shoulders.push(2.0 * joint.x / height);
        // A forearm bends by a shape, and rest takes none.
        let weighed = |pose: &[og_anim::Trs]| {
            let mut sum = 0.0;
            rig.pose_shapes(pose, |_, _, w| sum += w);
            sum
        };
        let mut pose = rig.rest_pose();
        assert_eq!(weighed(&pose), 0.0);
        let fore = rig
            .nodes
            .iter()
            .position(|n| n.name == "leftLowerArm")
            .unwrap();
        pose[fore].rotation = Quat::from_xyzw(0.0, -0.6, 0.0, 0.8);
        assert!(weighed(&pose) > 0.5);
        // A bent hinge is lit as the surface it shows, not inside out; a suit
        // cut above it leaves it to the skin.
        let mut bending = 0;
        for bent in &rest {
            let skin = body
                .skin_streams
                .iter()
                .find(|s| s.mesh == bent.mesh)
                .unwrap();
            let turned = bent.normals.as_ref().unwrap();
            let part = &model.primitives[bent.primitive];
            let faces = &part.indices[part.lods[0].first..][..part.lods[0].count];
            let hinges = rig
                .joint_shapes
                .iter()
                .filter(|j| j.mesh as usize == bent.mesh)
                .filter(|j| {
                    ["leftLowerArm", "leftLowerLeg"].contains(&&*rig.nodes[j.node as usize].name)
                });
            for hinge in hinges {
                for k in 0..hinge.sample_count as usize {
                    let angle = rig.shape_samples[hinge.sample_first as usize + k][0];
                    let axis = Vec3::new(hinge.x, hinge.y, hinge.z);
                    let target = hinge.target_first as usize + k;
                    let mut pose = rig.rest_pose();
                    let own = &mut pose[hinge.node as usize].rotation;
                    *own = Quat::from_axis_angle(axis, angle) * *own;
                    let mut palette = Vec::new();
                    rig.palette(0, &pose, &mut palette);
                    let (at, lit): (Vec<Vec3>, Vec<Vec3>) = (0..part.vertices.len())
                        .map(|i| {
                            let m = (0..4).fold(Mat4::ZERO, |m, c| {
                                m + palette[skin.joints[i][c] as usize] * skin.weights[i][c]
                            });
                            let v = &part.vertices[i];
                            let normal = Vec3::from(v.normal) + turned[target][i];
                            (
                                m.transform_point3(
                                    Vec3::from(v.position) + bent.positions[target][i],
                                ),
                                (Mat3::from_mat4(m).inverse().transpose() * normal).normalize(),
                            )
                        })
                        .unzip();
                    let mut shown = vec![Vec3::ZERO; at.len()];
                    for t in faces.as_chunks::<3>().0 {
                        let [a, b, c] = t.map(|i| at[i as usize]);
                        for i in t {
                            shown[*i as usize] += (b - a).cross(c - a);
                        }
                    }
                    // A vertex that no face kept is not drawn.
                    let moved = (0..at.len()).filter(|&i| {
                        shown[i] != Vec3::ZERO && bent.positions[target][i] != Vec3::ZERO
                    });
                    let off = |&i: &usize| shown[i].normalize_or_zero().dot(lit[i]) < 0.8;
                    let (wrong, all) = (moved.clone().filter(off).count(), moved.count());
                    assert!(
                        wrong * 50 <= all,
                        "{id}: {wrong} of {all} normals at {angle}"
                    );
                    bending += all;
                }
            }
        }
        assert!(bending > 0, "{id} bends no hinge");
        let names = &head[0].names;
        assert_eq!(
            &names[..8],
            [
                "eyes_closed_l",
                "eyes_closed_r",
                "lip_corner_puller_l",
                "lip_corner_puller_r",
                "cheek_raiser_l",
                "cheek_raiser_r",
                "jaw_drop",
                "lips_part"
            ]
        );
        assert_eq!(names.len(), 69);
        for (i, name) in names.iter().enumerate() {
            assert!(!name.is_empty() && !names[..i].contains(name));
            assert_eq!(rig.morph_index(name), Some(i as u32));
            assert!(
                head.iter()
                    .any(|m| m.positions[i].iter().any(|d| d.length() > 0.0005)),
                "{id}: inert {name}"
            );
        }
    }

    // A heavy man's shoulders are wider for his height than a thin woman's.
    assert!(shoulders[0] > shoulders[1] + 0.012, "{shoulders:?}");
    let (deep, pale) = (hands[0], hands[1]);
    assert!((0..3).all(|i| 3 * deep[i] < 2 * pale[i]), "{hands:?}");

    write("short", "{height:1.5,face:'nobody'}");
    let out = cook().output().unwrap();
    assert!(!out.status.success());
    assert!(
        text(&out).contains("'nobody'; there are mei"),
        "{}",
        text(&out)
    );
}

#[test]
fn a_humans_frame_muscles_and_posture_change_independently() {
    use og_anim::cooked::BundleAnim;
    let root = human_project("og-human-build");
    for (name, controls) in [
        ("narrow", "shoulders:-1"),
        ("broad", "shoulders:1"),
        ("trained", "shoulders:1,muscle:1"),
        ("older", "shoulders:1,age:1"),
    ] {
        write_human(
            &root,
            name,
            &format!("{{height:1.78,sex:-1,{controls},materials:{{suit:'cloth'}}}}"),
        );
    }
    let out = og()
        .args(["cook", ".", "--json"])
        .current_dir(&root)
        .output()
        .unwrap();
    assert!(out.status.success(), "{}", text(&out));
    let bundle = og_cook::runtime::Bundle::open(&root.join("cooked")).unwrap();
    let measure = |name: &str| {
        let id = format!("base/{name}");
        let rig = bundle.load_animation(&id).unwrap().skeleton;
        let pose = rig.model_matrices(&rig.rest_pose());
        let at = |bone: &str| pose[rig.nodes.iter().position(|n| n.name == bone).unwrap()].w_axis;
        let model = bundle.load_model(&id).unwrap();
        let suit = model
            .primitives
            .iter()
            .find(|p| model.materials[p.material].name == "cloth")
            .unwrap();
        let calf = suit
            .vertices
            .iter()
            .map(|v| v.position)
            .filter(|p| (0.28..0.43).contains(&p[1]))
            .map(|p| p[2])
            .fold(f32::INFINITY, f32::min);
        (
            at("leftUpperArm").x - at("rightUpperArm").x,
            calf,
            at("head").z,
        )
    };
    let (narrow, broad, trained, older) = (
        measure("narrow"),
        measure("broad"),
        measure("trained"),
        measure("older"),
    );
    assert!(broad.0 - narrow.0 > 0.045);
    assert!((trained.0 - broad.0).abs() < 0.001);
    assert!(trained.1 < broad.1 - 0.006);
    assert!(older.2 > broad.2 + 0.04);
}

#[test]
fn clothes_fit_any_build_and_stay_over_the_body_as_it_bends() {
    use glam::{Mat3, Mat4, Quat, Vec3};
    use og_anim::cooked::{BundleAnim, CookedAnimation};
    use og_cook::runtime::CookedModel;

    let root = human_project("og-human-wear");
    let tights = "{name:'tights',input:{kind:'bottom',desc:{hip:0,thigh:0,knee:0,hem:0.05,hang:0,waistBand:0}},materials:{cloth:'cloth'}}";
    let shirt = "{name:'shirt',input:{kind:'top',desc:{}}}";
    let shoes = "{name:'shoes',input:{kind:'shoes',desc:{sole:0.04}}}";
    let builds = [
        ("slight", "height:1.5,sex:1,weight:-1"),
        ("stout", "height:1.9,sex:-1,weight:1"),
        ("broad", "height:1.62,sex:1,weight:1"),
    ];
    for (name, who) in builds {
        write_human(&root, name, &format!("{{{who}}}"));
        let dressed = format!("{{{who},wear:[{tights},{shirt}]}}");
        write_human(&root, &format!("{name}-dressed"), &dressed);
    }
    let shod = format!("{{height:1.7,wear:[{shoes}]}}");
    write_human(&root, "shod", &shod);
    let short = format!("{{height:1.7,suit:{{sleeves:0.3,legs:0.4}},wear:[{tights},{shirt}]}}");
    write_human(&root, "short", &short);
    let cook = || {
        og().args(["cook", ".", "--json"])
            .current_dir(&root)
            .output()
            .unwrap()
    };
    let out = cook();
    assert!(out.status.success(), "{}", text(&out));
    let bundle = og_cook::runtime::Bundle::open(&root.join("cooked")).unwrap();
    // A mesh's vertices and normals in a pose, bent by the shapes it weighs,
    // and its faces.
    let posed =
        |model: &CookedModel, body: &CookedAnimation, mesh: usize, turns: &[(&str, Quat)]| {
            let rig = &body.skeleton;
            let mut pose = rig.rest_pose();
            for (bone, turn) in turns {
                let node = rig.node(bone).unwrap() as usize;
                pose[node].rotation = *turn * pose[node].rotation;
            }
            let mut palette = Vec::new();
            rig.palette(0, &pose, &mut palette);
            let mut weights = Vec::new();
            rig.pose_shapes(&pose, |m, target, w| {
                if m as usize == mesh && w > 0.0 {
                    weights.push((target as usize, w));
                }
            });
            let (mut points, mut faces) = (Vec::new(), Vec::new());
            for (p, part) in model.primitives.iter().enumerate() {
                let skin = |s: &&og_anim::cooked::SkinStream| s.mesh == mesh && s.primitive == p;
                let Some(skin) = body.skin_streams.iter().find(skin) else {
                    continue;
                };
                let first = points.len();
                let own = &part.indices[..part.lods[0].count];
                let corners = own.as_chunks::<3>().0.iter();
                faces.extend(corners.map(|t| t.map(|i| first + i as usize)));
                let shapes = body.morphs.iter().find(|m| m.primitive == p);
                for (i, v) in part.vertices.iter().enumerate() {
                    let (mut at, mut normal) = (Vec3::from(v.position), Vec3::from(v.normal));
                    for (own, &(k, w)) in shapes
                        .iter()
                        .flat_map(|s| weights.iter().map(move |w| (s, w)))
                    {
                        at += own.positions[k][i] * w;
                        normal += own.normals.as_ref().unwrap()[k][i] * w;
                    }
                    let m = (0..4).fold(Mat4::ZERO, |m, c| {
                        m + palette[skin.joints[i][c] as usize] * skin.weights[i][c]
                    });
                    let turned = (Mat3::from_mat4(m).inverse().transpose() * normal).normalize();
                    points.push((Vec3::from(v.position), m.transform_point3(at), turned));
                }
            }
            (points, faces)
        };
    // Whether faces enclose a point: to both sides more lead out than in.
    let holds = |points: &[(Vec3, Vec3, Vec3)], faces: &[[usize; 3]], p: Vec3| {
        let mut out = [0, 0];
        for t in faces {
            let [a, b, c] = t.map(|i| points[i].1);
            let n = (b - a).cross(c - a);
            let edge = |a: Vec3, b: Vec3| (b - a).cross(p - a).x * n.x >= 0.0;
            if n.x != 0.0 && edge(a, b) && edge(b, c) && edge(c, a) {
                let ahead = (a - p).dot(n) * n.x >= 0.0;
                out[usize::from(ahead)] += if (n.x > 0.0) == ahead { 1 } else { -1 };
            }
        }
        out[0] > 0 && out[1] > 0
    };
    for (name, _) in builds {
        let load = |id: &str| {
            let id = format!("base/{id}");
            (
                bundle.load_model(&id).unwrap(),
                bundle.load_animation(&id).unwrap(),
            )
        };
        let ((bare, bare_rig), (worn, worn_rig)) = (load(name), load(&format!("{name}-dressed")));
        // The first garment is mesh 3, and each weighs shapes of its own.
        let weighed = |mesh: u32| {
            worn_rig
                .skeleton
                .joint_shapes
                .iter()
                .any(|j| j.mesh == mesh)
        };
        assert!(weighed(1) && weighed(3) && weighed(4) && !weighed(5));
        assert_eq!(worn_rig.skeleton.follows.len(), 2);
        let drawn = |m: &CookedModel, rig: &CookedAnimation| -> usize {
            let body = |s: &&og_anim::cooked::SkinStream| s.mesh == 1;
            let of = rig.skin_streams.iter().filter(body);
            of.map(|s| m.primitives[s.primitive].lods[0].count).sum()
        };
        // What it covers is not drawn.
        assert!(drawn(&worn, &worn_rig) * 4 < drawn(&bare, &bare_rig) * 3);
        let x = |degrees: f32| Quat::from_rotation_x(degrees.to_radians());
        for turns in [
            vec![],
            vec![("leftUpperLeg", x(-40.0)), ("leftLowerLeg", x(60.0))],
            vec![("leftUpperLeg", x(-100.0)), ("leftLowerLeg", x(115.0))],
        ] {
            let (skin, _) = posed(&bare, &bare_rig, 1, &turns);
            let (cloth, _) = posed(&worn, &worn_rig, 3, &turns);
            let rig = &worn_rig.skeleton;
            let knee = rig.node("leftLowerLeg").unwrap() as usize;
            let knee = rig.model_matrices(&rig.rest_pose())[knee].w_axis.truncate();
            let near: Vec<_> = skin.iter().filter(|p| p.0.distance(knee) < 0.16).collect();
            assert!(near.len() > 100);
            // Each point against the cloth that covers it at rest: folded, a calf
            // meets the thigh's, which is none of its own.
            let mut deepest = 0.0f32;
            for (rest, at, _) in &near {
                let over = |p: &&(Vec3, Vec3, Vec3)| p.1.distance_squared(*at);
                let c = cloth
                    .iter()
                    .filter(|p| p.0.distance(*rest) < 0.04)
                    .min_by(|a, b| over(a).total_cmp(&over(b)))
                    .unwrap();
                deepest = deepest.max((*at - c.1).dot(c.2));
            }
            assert!(deepest < 0.007, "{name} {turns:?}: {deepest} out");
        }
        // At a run's highest a shirt still lies over the thigh's trousers, and
        // where the thigh comes inward under a bowed back or, as in a crouch,
        // swings out.
        let rig = &worn_rig.skeleton;
        let hip = rig.node("leftUpperLeg").unwrap() as usize;
        let hip = rig.model_matrices(&rig.rest_pose())[hip].w_axis.truncate();
        let inward = Quat::from_rotation_y(-7f32.to_radians());
        let outward = Quat::from_rotation_y(20f32.to_radians());
        for (turns, most) in [
            (vec![("leftUpperLeg", x(-68.0))], 5),
            (
                vec![("leftUpperLeg", inward * x(-90.0)), ("spine", x(16.0))],
                5,
            ),
            (vec![("leftUpperLeg", outward * x(-75.0))], 20),
        ] {
            let (under, faces) = posed(&worn, &worn_rig, 3, &turns);
            let (shirt, _) = posed(&worn, &worn_rig, 4, &turns);
            let near: Vec<_> = shirt.iter().filter(|p| p.0.distance(hip) < 0.2).collect();
            let lost = near.iter().filter(|p| holds(&under, &faces, p.1)).count();
            assert!(
                near.len() > 500 && lost < most,
                "{name} {turns:?}: {lost} of {} in",
                near.len()
            );
        }
        // Folded against the belly a thigh leaves the hem no room but above it:
        // it rides up there and is not torn.
        let (shirt, faces) = posed(&worn, &worn_rig, 4, &[("leftUpperLeg", x(-122.0))]);
        let near = |t: &&[usize; 3]| shirt[t[0]].0.distance(hip) < 0.2;
        let near: Vec<_> = faces.iter().filter(near).collect();
        let torn = |t: &&&[usize; 3]| {
            (0..3).any(|k| {
                let (a, b) = (shirt[t[k]], shirt[t[(k + 1) % 3]]);
                a.1.distance(b.1) > 2.5 * a.0.distance(b.0).max(0.003)
            })
        };
        let (torn, whole) = (near.iter().filter(torn).count(), near.len());
        assert!(torn * 40 < whole, "{name} folded: {torn} of {whole} torn");
        // Its hem goes out with the thigh, not up into the fold.
        let (still, _) = posed(&worn, &worn_rig, 4, &[]);
        let (shirt, _) = posed(&worn, &worn_rig, 4, &[("leftUpperLeg", x(-68.0))]);
        let ahead = |of: &[(Vec3, Vec3, Vec3)]| {
            let left = of.iter().filter(|p| p.0.x > 0.03 && p.0.y < hip.y);
            left.map(|p| p.1.z).fold(f32::MIN, f32::max)
        };
        let out = ahead(&shirt) - ahead(&still);
        assert!(out > 0.05, "{name}: the hem goes {out} ahead");
    }
    // Skin past a short suit is drawn where no garment covers it, and bends.
    let (short, rig) = (
        bundle.load_model("base/short").unwrap(),
        bundle.load_animation("base/short").unwrap(),
    );
    let (skin, _) = posed(&short, &rig, 2, &[]);
    let near = |bone: &str| {
        let rig = &rig.skeleton;
        let node = rig.node(bone).unwrap() as usize;
        let at = rig.model_matrices(&rig.rest_pose())[node].w_axis.truncate();
        skin.iter().filter(|p| p.0.distance(at) < 0.09).count()
    };
    assert!(near("leftLowerArm") > 20 && near("leftFoot") > 20);
    assert_eq!(near("leftLowerLeg") + near("leftUpperArm"), 0);
    let mut weighed: Vec<_> = rig.skeleton.joint_shapes.iter().map(|j| j.mesh).collect();
    weighed.sort_unstable();
    weighed.dedup();
    assert_eq!(weighed, [1, 2, 3, 4]);

    // Soles lift the person and stand on the ground.
    let shod = bundle.load_model("base/shod").unwrap();
    assert!(shod.min.y.abs() < 0.003, "soles at {}", shod.min.y);
    assert!((shod.max.y - 1.74).abs() < 0.01, "{} tall", shod.max.y);

    let wrong =
        "{height:1.7,wear:[{name:'shoes',input:{kind:'shoes',desc:{}},materials:{heel:'cloth'}}]}";
    write_human(&root, "shod", wrong);
    let out = cook();
    assert!(!out.status.success());
    assert!(
        text(&out).contains("no part 'heel'; it has upper"),
        "{}",
        text(&out)
    );
}

#[test]
fn a_seed_changes_a_humans_face_alone_and_its_lips_shut_and_part() {
    use glam::Vec3;
    use og_anim::cooked::BundleAnim;

    let root = human_project("og-human-faces");
    let who = "height:1.68,sex:1,weight:0.5,skin:{texels:256},materials:{skin:'flesh',suit:'cloth',teeth:'enamel',tongue:'tongue'}";
    for (name, own) in [
        ("plain", String::new()),
        ("other", ",features:{seed:5}".into()),
        ("first", ",face:'mei',features:{seed:108}".into()),
        ("second", ",face:'mei',features:{seed:109}".into()),
    ] {
        write_human(&root, name, &format!("{{{who}{own}}}"));
    }
    let out = og()
        .args(["cook", ".", "--json"])
        .current_dir(&root)
        .output()
        .unwrap();
    assert!(out.status.success(), "{}", text(&out));
    let bundle = og_cook::runtime::Bundle::open(&root.join("cooked")).unwrap();
    let surface = |id: &str, material: &str| {
        let model = bundle.load_model(&format!("base/{id}")).unwrap();
        let of =
            |p: &&og_cook::runtime::CookedPrimitive| model.materials[p.material].name == material;
        let p = model.primitives.iter().find(of).expect(material);
        let at: Vec<Vec3> = p.vertices.iter().map(|v| v.position.into()).collect();
        let lod = &p.lods[0];
        let faces = p.indices[lod.first..][..lod.count].to_vec();
        (at, faces)
    };
    // The farthest a vertex of `a`, of every seventh, is from all of `b`.
    let apart = |a: &[Vec3], b: &[Vec3]| {
        a.iter()
            .step_by(7)
            .map(|p| b.iter().map(|q| p.distance(*q)).fold(f32::MAX, f32::min))
            .fold(0.0, f32::max)
    };
    let eyes = |id: &str| {
        let model = bundle.load_model(&format!("base/{id}")).unwrap();
        let own = model.materials.iter().find(|m| m.name == "person-eyes");
        let map = own.unwrap().base_color_texture.unwrap();
        let map = bundle.load_texture(&model.textures[map].id).unwrap();
        map.to_texture_data().unwrap().rgba
    };
    for (a, b) in [("plain", "other"), ("first", "second")] {
        let part = |id, material| surface(id, material).0;
        // The neckline is cut anew over each neck; the body is what it leaves.
        let body = |id| -> Vec<Vec3> {
            let mut at = part(id, "cloth");
            at.retain(|p| p.y < 1.3);
            at.extend(part(id, "person-hands"));
            at
        };
        let off = apart(&body(a), &body(b));
        assert!(off < 0.0005, "{b}'s body is {off} off {a}'s");
        let off = apart(&part(a, "person-skin"), &part(b, "person-skin"));
        assert!(off > 0.002, "{b}'s face is {a}'s");
        assert_ne!(eyes(a), eyes(b), "{b}'s eyes are {a}'s");
    }
    let shapes = bundle.load_animation("base/first").unwrap().morphs;
    let model = bundle.load_model("base/first").unwrap();
    let posed = |material: &str, by: &[(&str, f32)]| {
        let (mut at, faces) = surface("first", material);
        let of = |m: &&og_anim::cooked::MorphTargets| {
            model.materials[model.primitives[m.primitive].material].name == material
        };
        let m = shapes.iter().find(of).expect(material);
        for (name, weight) in by {
            let k = m.names.iter().position(|n| n == name).expect(name);
            for (p, d) in at.iter_mut().zip(&m.positions[k]) {
                *p += *d * *weight;
            }
        }
        (at, faces)
    };
    // How many points of the front teeth no skin covers, seen from in front.
    let bare = |by: &[(&str, f32)]| {
        let (skin, faces) = posed("person-skin", by);
        let teeth = posed("enamel", by).0;
        let front = teeth.iter().map(|p| p.z).fold(f32::MIN, f32::max);
        let covered = |p: Vec3| {
            faces.as_chunks::<3>().0.iter().any(|t| {
                let [a, b, c] = t.map(|i| skin[i as usize]);
                let side = |a: Vec3, b: Vec3| (a - p).truncate().perp_dot((b - p).truncate());
                let (u, v, w) = (side(b, c), side(c, a), side(a, b));
                let all = u + v + w;
                all.abs() > 1e-12
                    && [u, v, w].iter().all(|s| s / all >= -1e-3)
                    && (u * a.z + v * b.z + w * c.z) / all > p.z
            })
        };
        teeth
            .iter()
            .filter(|p| p.z > front - 0.012 && !covered(**p))
            .count()
    };
    let smile = [("lip_corner_puller_l", 1.0), ("lip_corner_puller_r", 1.0)];
    assert_eq!(bare(&[]), 0, "teeth show between closed lips");
    assert_eq!(bare(&smile), 0, "teeth show in a smile of closed lips");
    let grin = [&smile[..], &[("lips_part", 1.0)]].concat();
    assert!(bare(&grin) > 50, "a grin bares {} points", bare(&grin));
    // The lips alone part: the jaw and its teeth stay.
    assert_eq!(
        posed("enamel", &[("lips_part", 1.0)]).0,
        posed("enamel", &[]).0
    );
    // A dropped jaw clears the whole tongue from the opening, not just its tip.
    let top = |by: &[(&str, f32)]| {
        posed("tongue", by)
            .0
            .iter()
            .map(|p| p.y)
            .fold(f32::MIN, f32::max)
    };
    assert!(top(&[("jaw_drop", 1.0)]) < top(&[]) - 0.01);
}

#[test]
fn cloth_lies_in_folds_of_its_own_under_the_weave_its_material_says() {
    use glam::Vec3;
    use og_cook::runtime::CookedModel;

    let root = human_project("og-human-folds");
    std::fs::create_dir_all(root.join("assets")).unwrap();
    let weave = image::RgbaImage::from_pixel(8, 8, image::Rgba([140, 120, 250, 255]));
    weave.save(root.join("assets/weave.png")).unwrap();
    let write = |name: &str, own: &str| {
        let text = format!(
            "import {{file}} from '@origingame/engine/author'; export default file.model({{kind:'geometry',desc:{{conform:'off',items:[{{name:'cloth',input:{{kind:'material',desc:{{normalMap:'assets/weave.png',normalScale:0.7}}}}}},{{name:'person',input:{{kind:'human',desc:{{height:1.75,wear:[{{name:'coat',input:{{kind:'top',desc:{{length:0.95,chest:0.2,hem:0.25}}}},materials:{{cloth:'cloth'}}{own}}}]}}}}}}]}}}});"
        );
        std::fs::write(root.join(format!("content/{name}.ts")), text).unwrap();
    };
    write("one", ",seed:1");
    write("other", ",seed:2");
    write("smooth", ",stiffness:1");
    let out = og()
        .args(["cook", ".", "--json"])
        .current_dir(&root)
        .output()
        .unwrap();
    assert!(out.status.success(), "{}", text(&out));
    let bundle = og_cook::runtime::Bundle::open(&root.join("cooked")).unwrap();
    let load = |name: &str| bundle.load_model(&format!("base/{name}")).unwrap();
    let (one, other, smooth) = (load("one"), load("other"), load("smooth"));
    let cloth = |m: &CookedModel| -> (Vec<Vec3>, usize) {
        let own = m.primitives.iter().find(|p| {
            let name = &m.materials[p.material].name;
            name == "person-coat-cloth"
        });
        let own = own.expect("the coat's cloth");
        let used = own.indices[..own.lods[0].count].iter();
        let used: std::collections::BTreeSet<u32> = used.copied().collect();
        let at = used
            .iter()
            .map(|&i| own.vertices[i as usize].position.into());
        (at.collect(), own.material)
    };
    let ((a, dress), (b, _), (flat, bare)) = (cloth(&one), cloth(&other), cloth(&smooth));

    // The folds are the wearer's own, and what og.Garment swings, the lowest
    // 0.24 m, starts smooth: the lengths it keeps are the mesh's.
    let apart = |from: &[Vec3], to: &[Vec3], within: &dyn Fn(f32) -> bool| {
        let own = from.iter().filter(|p| within(p.y));
        let near = |p: &Vec3| {
            to.iter()
                .map(|q| p.distance_squared(*q))
                .fold(f32::MAX, f32::min)
        };
        own.map(near).fold(0.0, f32::max).sqrt()
    };
    let low = a.iter().map(|p| p.y).fold(f32::MAX, f32::min);
    let (swings, above) = (|y: f32| y < low + 0.23, |y: f32| y > low + 0.36);
    assert!(apart(&a, &b, &above) > 0.006, "{}", apart(&a, &b, &above));
    assert!(apart(&a, &flat, &above) > 0.006);
    assert!(
        apart(&a, &flat, &swings) < 0.001,
        "{}",
        apart(&a, &flat, &swings)
    );

    // The material's own normal map lies over the creases', as often as ever.
    let id = |m: &CookedModel, t: Option<usize>| m.textures[t.unwrap()].id.clone();
    let (m, plain) = (&one.materials[dress], &smooth.materials[bare]);
    let weave = m.detail_normal.expect("the weave");
    assert_eq!(
        id(&one, Some(weave.texture)),
        id(&smooth, plain.normal_texture)
    );
    assert!(weave.scale == 0.7 && weave.repeat > 5.0, "{weave:?}");
    assert_ne!(id(&one, m.normal_texture), id(&one, Some(weave.texture)));
    assert!(plain.detail_normal.is_none());
}
