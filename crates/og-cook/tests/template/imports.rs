use super::*;

#[test]
fn fractured_wall_relief_stays_in_budget_and_preserves_physics() {
    let root = crate::temp::TempDir::new("fracture-relief");
    crate::init_project(&root);
    std::fs::create_dir_all(root.join("content")).unwrap();
    let mut flat = None;
    for option in [",relief:0", ""] {
        let source = r#"import {file} from '@origingame/engine/author';
            export default file.model({kind:'geometry',desc:{items:[
              {name:'stone',input:{kind:'material',desc:{}}},
              {name:'wall',input:{kind:'part',desc:{material:'stone',geometry:{kind:'boxGeometry',desc:{width:4,height:2.4,depth:0.42}}}}}
            ],fracture:{pattern:'volume',chunks:30,seed:11OPTION}}});"#;
        std::fs::write(
            root.join("content/wall.ts"),
            source.replace("OPTION", option),
        )
        .unwrap();
        let report = cook_project(&root, &CookOptions::default()).unwrap();
        assert!(report.ok(), "{:?}", report.errors());
        let cooked = root.join("cooked");
        let stats = og_cook::cook::stats::cook_report_json(&report, &cooked, &Default::default());
        let count = stats["assets"][0]["model"]["triangles"].as_u64().unwrap();
        let bundle = Bundle::open(&cooked).unwrap();
        let blob = bundle.read("base/wall#fracture").unwrap();
        let bytes = bundle
            .fracture("base/wall#fracture", &blob)
            .unwrap()
            .to_vec();
        if let Some((original, physics)) = &flat {
            assert_eq!(&bytes, physics);
            assert!(count > *original && count <= 6000, "{count} triangles");
        } else {
            flat = Some((count, bytes));
        }
    }
}

#[test]
fn a_pinched_scan_keeps_its_mesh_and_bakes_a_distant_card_unless_disabled() {
    let root = crate::temp::TempDir::new("pinched-scan");
    crate::init_project(&root);
    std::fs::create_dir_all(root.join("assets")).unwrap();
    std::fs::create_dir_all(root.join("content")).unwrap();
    // Each triangle meets its neighbours at points alone.
    let mut positions = Vec::new();
    for y in 0..32 {
        for x in 0..32 {
            let (x, y) = (x as f32, y as f32);
            positions.extend([[x, y, 0.], [x + 1., y, 0.], [x, y + 1., 0.]]);
        }
    }
    let bytes = bytemuck::cast_slice(&positions);
    std::fs::write(root.join("assets/scan.bin"), bytes).unwrap();
    let mut scan = serde_json::json!({
        "asset":{"version":"2.0"},"scene":0,"scenes":[{"nodes":[0]}],"nodes":[{"mesh":0}],
        "meshes":[{"primitives":[{"attributes":{"POSITION":0},"material":0}]}],
        "buffers":[{"uri":"scan.bin","byteLength":bytes.len()}],
        "bufferViews":[{"buffer":0,"byteLength":bytes.len()}],
        "accessors":[{"bufferView":0,"componentType":5126,"count":positions.len(),"type":"VEC3","min":[0,0,0],"max":[32,32,0]}]
    });
    let plain = serde_json::json!({});
    let lamp = serde_json::json!({"emissiveFactor":[0.9,0.3,0.0]});
    let glass =
        serde_json::json!({"extensions":{"KHR_materials_transmission":{"transmissionFactor":0.8}}});
    for (option, material, connected, expect_card) in [
        ("", &plain, false, true),
        ("", &plain, false, true),
        (",impostor:false", &plain, false, false),
        ("", &lamp, false, false),
        ("", &glass, false, false),
        ("", &plain, true, false),
    ] {
        scan["materials"] = serde_json::json!([material]);
        std::fs::write(root.join("assets/scan.gltf"), scan.to_string()).unwrap();
        if connected {
            // The same triangle budget, now sharing edges across a flat grid.
            for (i, cell) in positions.as_chunks_mut::<6>().0.iter_mut().enumerate() {
                let (x, y) = ((i % 32) as f32, (i / 32) as f32 * 2.);
                let a = [x, y, 0.];
                let b = [x + 1., y, 0.];
                let c = [x, y + 2., 0.];
                let d = [x + 1., y + 2., 0.];
                *cell = [a, b, c, c, b, d];
            }
            std::fs::write(
                root.join("assets/scan.bin"),
                bytemuck::cast_slice(&positions),
            )
            .unwrap();
        }
        std::fs::write(root.join("content/scan.ts"),format!("import {{file}} from '@origingame/engine/author';export default file.import({{kind:'model',source:'assets/scan.gltf'{option}}});")).unwrap();
        let report = cook_project(&root, &CookOptions::default()).unwrap();
        assert!(report.ok(), "{:?}", report.errors());
        assert_eq!(
            report
                .warnings
                .iter()
                .any(|w| w.contains("LOD reduction stopped at")),
            !connected
        );
        let bundle = Bundle::open(&root.join("cooked")).unwrap();
        let model = bundle.load_model("base/scan").unwrap();
        assert_eq!(model.primitives[0].lods[0].count, 3072);
        assert_eq!(model.impostor.is_some(), expect_card, "{material}");
        if let Some(card) = model.impostor {
            for id in [card.albedo, card.normal, card.material.unwrap()] {
                bundle.load_texture(&id).unwrap();
            }
        }
    }
}

#[test]
fn smoothing_a_uv_seam_recooks_shading_without_welding_the_charts() {
    let root = crate::temp::TempDir::new("smooth-seam");
    crate::init_project(&root);
    std::fs::create_dir_all(root.join("assets")).unwrap();
    std::fs::create_dir_all(root.join("content")).unwrap();
    // A fold at a UV cut, with twice the area facing +Y as +X.
    let positions = [
        [0f32, 0., 0.],
        [0., 0., 1.],
        [2., 0., 0.],
        [0., 0., 0.],
        [0., 1., 0.],
        [0., 0., 1.],
    ];
    let uv = [
        [0f32, 0.],
        [0., 0.5],
        [0.5, 0.],
        [0.5, 0.5],
        [0.5, 1.],
        [1., 0.5],
    ];
    let mut bytes = bytemuck::cast_slice::<_, u8>(&positions).to_vec();
    bytes.extend_from_slice(bytemuck::cast_slice(&uv));
    std::fs::write(root.join("assets/fold.bin"), bytes).unwrap();
    std::fs::write(root.join("assets/fold.gltf"), serde_json::json!({
        "asset":{"version":"2.0"},"scene":0,"scenes":[{"nodes":[0]}],"nodes":[{"mesh":0}],
        "meshes":[{"primitives":[{"attributes":{"POSITION":0,"TEXCOORD_0":1}}]}],
        "buffers":[{"uri":"fold.bin","byteLength":120}],
        "bufferViews":[{"buffer":0,"byteLength":72},{"buffer":0,"byteOffset":72,"byteLength":48}],
        "accessors":[{"bufferView":0,"componentType":5126,"count":6,"type":"VEC3","min":[0,0,0],"max":[2,1,1]},
                     {"bufferView":1,"componentType":5126,"count":6,"type":"VEC2"}]
    }).to_string()).unwrap();
    for smooth in [false, true, false] {
        std::fs::write(root.join("content/fold.ts"), format!("import {{file}} from '@origingame/engine/author';export default file.import({{kind:'model',source:'assets/fold.gltf',smoothNormals:{smooth},lods:[1]}});")).unwrap();
        let report = cook_project(&root, &CookOptions::default()).unwrap();
        assert!(report.ok(), "{:?}", report.errors());
        let cooked = root.join("cooked");
        let stats = og_cook::cook::stats::cook_report_json(&report, &cooked, &Default::default());
        let model = &stats["assets"][0]["model"];
        assert_eq!(model["triangles"], 2);
        assert_eq!(model["lod0Shading"]["uvSplits"], 2);
        assert_eq!(
            model["lod0Shading"]["normalSplitsAtUvSeams"],
            if smooth { 0 } else { 2 }
        );
        if smooth {
            let mesh = Bundle::open(&cooked)
                .unwrap()
                .load_model("base/fold")
                .unwrap();
            for v in &mesh.primitives[0].vertices {
                if v.position == [0.; 3] {
                    assert!((v.normal[1] - 2. / 5f32.sqrt()).abs() < 0.001);
                }
            }
        }
    }
}

#[test]
fn thin_faces_survive_position_quantization_and_welding() {
    let root = crate::temp::TempDir::new("thin-faces");
    crate::init_project(&root);
    std::fs::create_dir_all(root.join("assets")).unwrap();
    std::fs::create_dir_all(root.join("content")).unwrap();
    // One unit per grid step. The second triangle snaps to a line, the
    // third snaps to (0,0), (2,2), (4,2) and changes winding.
    let positions = [
        [0f32, 0., 0.],
        [65535., 0., 0.],
        [0., 65535., 0.],
        [0., 0., 0.],
        [1., 0., 0.],
        [0., 0.1, 0.],
        [0., 0., 0.],
        [2.4, 1.51, 0.],
        [3.6, 2.49, 0.],
    ];
    std::fs::write(
        root.join("assets/mesh.bin"),
        bytemuck::cast_slice(&positions),
    )
    .unwrap();
    std::fs::write(root.join("assets/mesh.gltf"), r#"{"asset":{"version":"2.0"},"scene":0,"scenes":[{"nodes":[0]}],"nodes":[{"mesh":0}],"meshes":[{"primitives":[{"attributes":{"POSITION":0}}]}],"buffers":[{"uri":"mesh.bin","byteLength":108}],"bufferViews":[{"buffer":0,"byteLength":108}],"accessors":[{"bufferView":0,"componentType":5126,"count":9,"type":"VEC3","min":[0,0,0],"max":[65535,65535,0]}]}"#).unwrap();
    std::fs::write(root.join("content/mesh.ts"), "import {file} from '@origingame/engine/author';export default file.import({kind:'model',source:'assets/mesh.gltf',conform:'off'});").unwrap();
    let report = cook_project(&root, &CookOptions::default()).unwrap();
    assert!(report.ok(), "{:?}", report.errors());
    assert!(
        report
            .assets
            .iter()
            .flat_map(|a| &a.notes)
            .any(|n| n.contains("1 faces collapsed, 1 reversed on grid"))
    );
    let bundle = Bundle::open(&root.join("cooked")).unwrap();
    let model = bundle.load_model("base/mesh").unwrap();
    let mesh = &model.primitives[0];
    assert_eq!(mesh.lods[0].count, 9);
    for p in positions {
        assert!(mesh.vertices.iter().any(|v| v.position == p));
    }
    for tri in mesh.indices[..9].as_chunks::<3>().0 {
        let [a, b, c] = tri.map(|i| mesh.vertices[i as usize].position);
        assert!((b[0] - a[0]) * (c[1] - a[1]) > (b[1] - a[1]) * (c[0] - a[0]));
    }
}

/// Explicit imports own identity and controls; external model inputs invalidate
/// the same native asset without depending on filename aliases or sidecars.
#[test]
fn typed_imports_capture_external_inputs_and_keep_canonical_identity() {
    let root = crate::temp::TempDir::new("typed-imports");
    crate::init_project(&root);
    let write = |file: &str, text: &str| {
        let path = root.join(file);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    };
    write(
        "content/props/gate.ts",
        "import {file} from '@origingame/engine/author';import {lods} from '../../lib/options.ts';export default file.import({kind:'model',source:'sources/raw/mesh.gltf',lods,conform:'off'});",
    );
    write("lib/options.ts", "export const lods=[1];");
    write(
        "sources/raw/mesh.gltf",
        r#"{"asset":{"version":"2.0"},"scene":0,"scenes":[{"nodes":[0]}],"nodes":[{"mesh":0}],"meshes":[{"primitives":[{"attributes":{"POSITION":0}}]}],"buffers":[{"uri":"mesh.bin","byteLength":36}],"bufferViews":[{"buffer":0,"byteLength":36}],"accessors":[{"bufferView":0,"componentType":5126,"count":3,"type":"VEC3","min":[-2,0,0],"max":[3,4,0]}]}"#,
    );
    let mut prior = None;
    for (threads, top) in [(1, 4.0_f32), (3, 4.0), (2, 7.0)] {
        let positions = [[-2.0_f32, 0.0, 0.0], [3.0, 0.0, 0.0], [1.0, top, 0.0]];
        std::fs::write(
            root.join("sources/raw/mesh.bin"),
            bytemuck::cast_slice(&positions),
        )
        .unwrap();
        let options = CookOptions {
            threads,
            ..Default::default()
        };
        let report = cook_project(&root, &options).unwrap();
        assert!(report.ok(), "{:?}", report.errors());
        let b = Bundle::open(&root.join("cooked")).unwrap();
        let model = b.load_model("base/props/gate").unwrap();
        assert_eq!(model.primitives[0].max.y, top);
        assert!(b.load_model("raw/mesh.gltf").is_err());
        let bytes = b.read("base/props/gate").unwrap().to_vec();
        if let Some(previous) = &prior {
            if top == 4.0 {
                assert_eq!(&bytes, previous);
            } else {
                assert_ne!(&bytes, previous);
            }
        }
        prior = Some(bytes);
    }
    // Even a plain imported mesh can acquire og.Model.sway at runtime.
    // Preview must preserve its clustered draw path and an explicit opt-out.
    for clusters in [false, true] {
        let mut options = CookOptions::default();
        options.mesh.clusters = clusters;
        let report = cook_project(&root, &options).unwrap();
        assert!(report.ok(), "{:?}", report.errors());
        let b = Bundle::open(&root.join("cooked")).unwrap();
        let model = b.load_model("base/props/gate").unwrap();
        assert_eq!(model.primitives[0].mesh_clusters().is_some(), clusters);
    }
    write("lib/options.ts", "export const lods=[0.5,1];");
    let report = cook_project(&root, &CookOptions::default()).unwrap();
    assert!(!report.ok(), "changed imported settings were not checked");
    write("lib/options.ts", "export const lods=[1];");
    write(
        "assets/import.ogt",
        "type import\n---\nmatch \"*.png\" {texture {kind pixel}}\n",
    );
    let report = cook_project(&root, &CookOptions::default()).unwrap();
    assert!(!report.ok(), "removed directory defaults were accepted");
    std::fs::remove_file(root.join("assets/import.ogt")).unwrap();
    write(
        "sources/raw/mesh.gltf",
        r#"{"asset":{"version":"2.0"},"buffers":[{"uri":"../../../outside.bin","byteLength":36}]}"#,
    );
    let report = cook_project(&root, &CookOptions::default()).unwrap();
    assert!(!report.ok(), "external buffer escaped its owning module");
}

/// A generated prop replaced by a file and back: the licence and origin come
/// and go with the file, on what the cook derives from it too.
#[test]
fn a_replaced_source_carries_its_licence_and_origin() {
    let root = crate::temp::TempDir::new("provenance");
    crate::init_project(&root);
    std::fs::create_dir_all(root.join("content")).unwrap();
    std::fs::create_dir_all(root.join("assets")).unwrap();
    let positions = [[0f32, 0., 0.], [1., 0., 0.], [0., 1., 0.]];
    std::fs::write(
        root.join("assets/rock.bin"),
        bytemuck::cast_slice(&positions),
    )
    .unwrap();
    std::fs::write(
        root.join("assets/rock.gltf"),
        r#"{"asset":{"version":"2.0"},"scene":0,"scenes":[{"nodes":[0]}],"nodes":[{"mesh":0}],"meshes":[{"primitives":[{"attributes":{"POSITION":0}}]}],"buffers":[{"uri":"rock.bin","byteLength":36}],"bufferViews":[{"buffer":0,"byteLength":36}],"accessors":[{"bufferView":0,"componentType":5126,"count":3,"type":"VEC3","min":[0,0,0],"max":[1,1,0]}]}"#,
    )
    .unwrap();
    let made = "file.model({kind:'geometry',desc:{items:[{name:'m',input:{kind:'material',desc:{}}},{name:'rock',input:{kind:'part',desc:{material:'m',geometry:{kind:'boxGeometry',desc:{}}}}}],options:{impostor:true}}})";
    let taken = |licence: &str| {
        format!(
            "file.import({{kind:'model',source:'assets/rock.gltf',impostor:true,provenance:{{licence:'{licence}',source:'https://example.com/rock'}}}})"
        )
    };
    for (declared, licence) in [
        (made.to_string(), None),
        (taken("CC0-1.0"), Some("CC0-1.0")),
        (taken("CC-BY-4.0"), Some("CC-BY-4.0")),
        (made.to_string(), None),
    ] {
        std::fs::write(
            root.join("content/rock.ts"),
            format!("import {{file}} from '@origingame/engine/author';export default {declared};"),
        )
        .unwrap();
        let report = cook_project(&root, &CookOptions::default()).unwrap();
        assert!(report.ok(), "{:?}", report.errors());
        let index = og_cook::cook::assets::Index::read(&root).unwrap();
        let rock: Vec<_> = index
            .assets
            .iter()
            .filter(|a| a.id == "base/rock" || a.id.starts_with("base/rock#"))
            .collect();
        assert!(rock.iter().any(|a| a.id == "base/rock#impostor"));
        for a in rock {
            let p = a.provenance.as_ref();
            assert_eq!(p.map(|p| p.licence.as_str()), licence, "{}", a.id);
            assert_eq!(
                p.map(|p| p.source.as_str()),
                licence.map(|_| "https://example.com/rock")
            );
        }
    }
}

/// A course of bricks laid through the gap between two merlons breaks at the
/// gap: no chunk holds stone on both sides of the air.
#[test]
fn a_brick_across_a_gap_is_a_chunk_on_each_side() {
    let root = crate::temp::TempDir::new("fracture-gap");
    crate::init_project(&root);
    std::fs::create_dir_all(root.join("content")).unwrap();
    std::fs::write(
        root.join("content/merlons.ts"),
        "import {file} from '@origingame/engine/author';const merlon=(name,x)=>({name,input:{kind:'part',desc:{material:'stone',placements:[{transform:{position:[x,0.4,0]}}],geometry:{kind:'boxGeometry',desc:{width:0.9,height:0.8,depth:0.5}}}}});export default file.model({kind:'geometry',desc:{items:[{name:'stone',input:{kind:'material',desc:{color:[0.6,0.6,0.6]}}},merlon('west',-0.65),merlon('east',0.65)],fracture:{style:'brick',brick:[1.2,0.4],chunks:8,seed:5}}});",
    )
    .unwrap();
    let report = cook_project(&root, &CookOptions::default()).unwrap();
    assert!(report.ok(), "{:?}", report.errors());
    let bundle = Bundle::open(&root.join("cooked")).unwrap();
    let blob = bundle.read("base/merlons#fracture").unwrap();
    let bytes = bundle.fracture("base/merlons#fracture", &blob).unwrap();
    let asset = og_physics_data::fracture::FractureAsset::from_bytes(&bytes).unwrap();
    let mut sides = [0, 0];
    for c in &asset.chunks {
        let west = c.hull.iter().all(|h| (c.centroid + *h).x < 0.0);
        let east = c.hull.iter().all(|h| (c.centroid + *h).x > 0.0);
        assert!(west || east, "a chunk spans the gap about {}", c.centroid);
        sides[usize::from(east)] += 1;
    }
    assert!(sides[0] > 0 && sides[1] > 0, "{sides:?}");
}

/// A fractured model streams: its meshes go in the group's pack, while its
/// `#fracture` (the chunks' hulls and bonds) stays in the boot bundle, so an
/// og.Destructible placed before the group is resident collides as its
/// chunks from its first tick.
#[test]
fn fractured_model_streams_with_its_chunks_in_boot() {
    let root = crate::temp::TempDir::new("fracture-stream");
    crate::init_project(&root);
    std::fs::create_dir_all(root.join("content")).unwrap();
    std::fs::write(
        root.join("content/pillar.ts"),
        "import {file} from '@origingame/engine/author';export default file.model({kind:'geometry',desc:{items:[{name:'stone',input:{kind:'material',desc:{color:[0.6,0.6,0.6]}}},{name:'shaft',input:{kind:'part',desc:{material:'stone',geometry:{kind:'cylinderGeometry',desc:{radiusTop:0.25,radiusBottom:0.25,height:3,radialSegments:12}}}}}],fracture:{style:'concrete',chunks:8,seed:5}}});",
    )
    .unwrap();
    std::fs::write(
        root.join("content/scene.ts"),
        "import {file,ref} from '@origingame/engine/author';export default file.scene({streams:{yard:{assets:[ref('base/pillar')]}}});",
    )
    .unwrap();
    let report = cook_project(&root, &CookOptions::default()).unwrap();
    assert!(report.ok(), "{:?}", report.errors());
    let bundle = Bundle::open(&root.join("cooked")).unwrap();
    assert_eq!(
        bundle.output("base/pillar").unwrap().group.as_deref(),
        Some("yard")
    );
    assert!(
        bundle
            .output("base/pillar#fracture")
            .unwrap()
            .group
            .is_none(),
        "base/pillar#fracture is in boot"
    );
}

/// Ways this could fail: the sheet's thin stems fade out of its small levels,
/// as a plain picture's do, or a change of usage alone keeps the old cook.
#[test]
fn a_cutout_sheets_thin_stems_stand_on_its_small_levels() {
    let root = crate::temp::TempDir::new("cutout-sheet");
    crate::init_project(&root);
    for dir in ["assets", "content"] {
        std::fs::create_dir_all(root.join(dir)).unwrap();
    }
    // Stems two texels wide and seven apart.
    image::RgbaImage::from_fn(128, 128, |x, y| {
        let stem = (8..120).contains(&x) && x % 7 < 2 && y >= 16;
        image::Rgba([150, 160, 60, if stem { 255 } else { 0 }])
    })
    .save(root.join("assets/sheet.png"))
    .unwrap();
    let shown = |usage: &str| {
        std::fs::write(root.join("content/sheet.ts"), format!("import {{file}} from '@origingame/engine/author';export default file.import({{kind:'texture',source:'assets/sheet.png',conform:{{kind:'off'}},usage:'{usage}'}});")).unwrap();
        let report = cook_project(&root, &CookOptions::default()).unwrap();
        assert!(report.ok(), "{:?}", report.errors());
        let bundle = Bundle::open(&root.join("cooked")).unwrap();
        let sheet = bundle.load_texture("base/sheet").unwrap();
        let source = sheet.to_texture_source(None).unwrap();
        let og_render_data::TextureSource::Encoded(chain) = source else {
            panic!("a sheet has levels");
        };
        let kept = |level: usize| {
            let bytes = chain.levels[level].bytes();
            let texels = bytes.as_chunks::<4>().0;
            texels.iter().filter(|t| t[3] >= 128).count() as f32 / texels.len() as f32
        };
        // 16 texels a side: a card a metre tall seen across a field.
        kept(3) / kept(0)
    };
    let plain = shown("color");
    assert!(plain < 0.1, "{plain}: the stems are thin");
    let cut = shown("cutout");
    assert!(cut > 0.7, "{cut}");
}

/// The cooked animation of `assets/<file>` holding `source`.
fn imported(root: &std::path::Path, file: &str, source: &str) -> og_anim::cooked::CookedAnimation {
    use og_anim::cooked::BundleAnim;
    std::fs::create_dir_all(root.join("assets")).unwrap();
    std::fs::create_dir_all(root.join("content")).unwrap();
    std::fs::write(root.join("assets").join(file), source).unwrap();
    let declared = format!(
        "import {{file}} from '@origingame/engine/author';\nexport default file.import({{kind:'model',source:'assets/{file}'}});"
    );
    std::fs::write(root.join("content/motion.ts"), declared).unwrap();
    let report = cook_project(root, &CookOptions::default()).unwrap();
    assert!(report.ok(), "{:?}", report.errors());
    let bundle = Bundle::open(&root.join("cooked")).unwrap();
    bundle.load_animation("base/motion").unwrap()
}

#[test]
fn a_bvh_turns_by_its_channel_order_in_metres_and_y_up() {
    let root = crate::temp::TempDir::new("bvh");
    crate::init_project(&root);
    // 170 units of bone: centimetres. The second frame is a quarter turn about
    // Z and then, about the axis that left, one about X.
    let channels = "Xposition Yposition Zposition Zrotation Xrotation Yrotation";
    for (offset, hips, tip, turned) in [
        ("0 90 0", "10 95 20", "0 80 0", [0.1, 0.95, 1.0]),
        // As Blender writes it, +Z up: the turns take the bone to +X.
        ("0 0 90", "10 20 95", "0 0 80", [0.9, 0.95, -0.2]),
    ] {
        let source = format!(
            "HIERARCHY\nROOT Hips\n{{\n OFFSET {offset}\n CHANNELS 6 {channels}\n JOINT Spine\n {{\n  OFFSET {tip}\n  CHANNELS 3 Zrotation Xrotation Yrotation\n  End Site\n  {{\n   OFFSET 0 0 0\n  }}\n }}\n JOINT Foot\n {{\n  OFFSET {}\n  CHANNELS 3 Zrotation Xrotation Yrotation\n }}\n}}\nMOTION\nFrames: 2\nFrame Time: 0.016667\n{offset} 0 0 0 0 0 0 0 0 0\n{hips} 90 90 0 0 0 0 0 0 0\n",
            offset.replace("90", "-90"),
        );
        let motion = imported(&root, "motion.bvh", &source);
        let clip = motion.clip("motion").unwrap();
        assert!((clip.duration - 1.0 / 60.0).abs() < 1e-6);
        let skeleton = &motion.skeleton;
        let node = |name| skeleton.nodes.iter().position(|n| n.name == name).unwrap();
        let rest = skeleton.model_space(&skeleton.rest_pose());
        let near = |at: glam::Vec3, want: [f32; 3]| {
            assert!(at.distance(want.into()) < 1e-3, "{at} is not {want:?}");
        };
        near(rest[node("Hips")].translation, [0.0, 0.9, 0.0]);
        near(rest[node("Spine")].translation, [0.0, 1.7, 0.0]);
        let mut pose = og_anim::Pose::rest(skeleton);
        let binding = og_anim::bind(skeleton, clip);
        og_anim::sample(skeleton, clip, &binding, clip.duration, u32::MAX, &mut pose);
        near(
            skeleton.model_space(&pose.nodes)[node("Spine")].translation,
            turned,
        );
    }
}

#[test]
fn a_bvh_of_bones_along_x_rests_in_the_frame_its_arms_are_out_in() {
    let root = crate::temp::TempDir::new("bvh-x");
    crate::init_project(&root);
    let joint = |name: &str, offset: &str, inner: &str| {
        format!(
            "JOINT {name}\n{{\nOFFSET {offset}\nCHANNELS 3 Zrotation Xrotation Yrotation\n{inner}}}\n"
        )
    };
    let limb = |names: [&str; 3], at: &str, upper: &str, lower: &str| {
        let end = joint(names[2], lower, "");
        joint(names[0], at, &joint(names[1], upper, &end))
    };
    let arm = |side: &str, at: &str| {
        let names = ["Arm", "ForeArm", "Hand"].map(|n| format!("{side}{n}"));
        limb(names.each_ref().map(|n| n.as_str()), at, "30 0 0", "25 0 0")
    };
    let leg = |side: &str, at: &str| {
        let names = ["UpLeg", "Leg", "Foot"].map(|n| format!("{side}{n}"));
        limb(names.each_ref().map(|n| n.as_str()), at, "40 0 0", "40 0 0")
    };
    let trunk = [
        joint("Head", "30 0 0", ""),
        arm("Left", "0 -15 0"),
        arm("Right", "0 15 0"),
    ];
    let body = joint("Spine", "50 0 0", &trunk.concat())
        + &leg("Left", "0 -10 0")
        + &leg("Right", "0 10 0");
    // The turns of the hips, then of the spine, the head, each arm and each leg.
    let frame = |yaw: f32, left: f32, right: f32| {
        let arm = |z: f32| format!("{z} 0 0 0 0 0 0 0 0");
        let leg = "180 0 0 0 0 0 0 0 0";
        format!(
            "300 80 50 {yaw} 90 0 0 0 0 0 0 0 {} {} {leg} {leg}\n",
            arm(left),
            arm(right)
        )
    };
    // Arms hanging, then out to the sides with the actor's back to +Z.
    let source = format!(
        "HIERARCHY\nROOT Hips\n{{\nOFFSET 0 0 0\nCHANNELS 6 Xposition Yposition Zposition Yrotation Zrotation Xrotation\n{body}}}\nMOTION\nFrames: 2\nFrame Time: 0.016667\n{}{}",
        frame(0.0, 180.0, 180.0),
        frame(180.0, -90.0, 90.0),
    );
    let motion = imported(&root, "motion.bvh", &source);
    let skeleton = &motion.skeleton;
    let map = og_anim::HumanoidMap::detect(skeleton);
    let rest = skeleton.model_space(&skeleton.rest_pose());
    for (bone, want) in [
        ("head", [0.0, 1.6, 0.0]),
        ("leftHand", [0.7, 1.3, 0.0]),
        ("rightHand", [-0.7, 1.3, 0.0]),
        ("leftFoot", [0.1, 0.0, 0.0]),
    ] {
        let at = rest[map.node(bone).unwrap() as usize].translation;
        assert!(
            at.distance(want.into()) < 1e-3,
            "{bone}: {at} is not {want:?}"
        );
    }
}

#[test]
fn an_fbx_bone_rests_where_its_skin_binds_it_not_as_it_was_exported() {
    let root = crate::temp::TempDir::new("fbx");
    crate::init_project(&root);
    let source = r#"; FBX 7.4.0 project file
FBXHeaderExtension:  {
	FBXVersion: 7400
}
GlobalSettings:  {
	Properties70:  {
		P: "UpAxis", "int", "Integer", "",1
		P: "UpAxisSign", "int", "Integer", "",1
		P: "FrontAxis", "int", "Integer", "",2
		P: "FrontAxisSign", "int", "Integer", "",1
		P: "CoordAxis", "int", "Integer", "",0
		P: "CoordAxisSign", "int", "Integer", "",1
		P: "UnitScaleFactor", "double", "Number", "",1
	}
}
Objects:  {
	Geometry: 1, "Geometry::skin", "Mesh" {
		Vertices: *9 { a: 0,100,0,10,100,0,0,150,0 }
		PolygonVertexIndex: *3 { a: 0,1,-3 }
	}
	Model: 2, "Model::skin", "Mesh" {
	}
	Model: 3, "Model::bone", "LimbNode" {
		Properties70:  {
			P: "Lcl Translation", "Lcl Translation", "", "A",0,100,0
			P: "Lcl Rotation", "Lcl Rotation", "", "A",0,0,90
		}
	}
	Deformer: 4, "Deformer::skin", "Skin" {
	}
	Deformer: 5, "SubDeformer::bone", "Cluster" {
		Indexes: *3 { a: 0,1,2 }
		Weights: *3 { a: 1,1,1 }
		Transform: *16 { a: 1,0,0,0,0,1,0,0,0,0,1,0,0,-100,0,1 }
		TransformLink: *16 { a: 1,0,0,0,0,1,0,0,0,0,1,0,0,100,0,1 }
	}
	AnimationStack: 6, "AnimStack::mixamo.com", "" {
		Properties70:  {
			P: "LocalStop", "KTime", "Time", "",46186158000
			P: "ReferenceStop", "KTime", "Time", "",46186158000
		}
	}
	AnimationLayer: 7, "AnimLayer::Base", "" {
	}
}
Connections:  {
	C: "OO",2,0
	C: "OO",3,0
	C: "OO",1,2
	C: "OO",4,1
	C: "OO",5,4
	C: "OO",3,5
	C: "OO",7,6
}
"#;
    let motion = imported(&root, "wave.fbx", source);
    let bone = (motion.skeleton.nodes.iter())
        .position(|n| n.name == "bone")
        .unwrap();
    let rest = motion.skeleton.nodes[bone].rest;
    assert!(rest.translation.distance(glam::Vec3::Y) < 1e-4, "{rest:?}");
    assert!(
        rest.rotation.angle_between(glam::Quat::IDENTITY) < 1e-3,
        "{rest:?}"
    );
    // The clip, under its exporter's own name for every clip, takes the
    // file's; a bone it does not key holds the pose of the export.
    let clip = motion.clip("wave").unwrap();
    let mut pose = og_anim::Pose::rest(&motion.skeleton);
    let binding = og_anim::bind(&motion.skeleton, clip);
    og_anim::sample(&motion.skeleton, clip, &binding, 0.5, u32::MAX, &mut pose);
    let quarter = glam::Quat::from_rotation_z(std::f32::consts::FRAC_PI_2);
    assert!(pose.nodes[bone].rotation.angle_between(quarter) < 1e-3);
}
