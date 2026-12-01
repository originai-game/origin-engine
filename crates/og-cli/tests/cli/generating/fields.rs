use super::*;

/// Public lattice cook/load and emitter consumption retain channel order,
/// float precision and tracked generator dependencies.
#[test]
fn generated_fields_load_losslessly_and_feed_particles() {
    let root = TempDir::new("og-generated-fields");
    let assets = root.join("assets");
    std::fs::create_dir_all(&assets).unwrap();
    std::fs::create_dir_all(root.join("src")).unwrap();
    std::fs::create_dir_all(root.join("content")).unwrap();
    std::fs::create_dir_all(root.join("lib")).unwrap();
    std::fs::write(root.join("src/main.ts"), "export default {};\n").unwrap();
    std::fs::write(root.join("og-project.json"), r#"{"engine":"0.9.0"}"#).unwrap();
    std::fs::write(root.join("project.ts"), "import {defineProject} from '@origingame/engine/author'; export default defineProject({name:'field',id:'field',entry:'src/main.ts'});").unwrap();
    std::fs::write(root.join("content/source.ts"), "import {file,input} from '@origingame/engine/author'; import {samples} from '../lib/field.ts'; export default file.field({dimensions: [2, 2, 2], channels: 3, origin: [-3, 2, 7], spacing: [0.5, 2, 3], values: samples(input.bytes('assets/input.bin')[0])});").unwrap();
    std::fs::write(assets.join("input.bin"), [7]).unwrap();
    std::fs::write(
        root.join("content/particles.ts"),
        "import {file,ref} from '@origingame/engine/author';export default file.particles({field:{kind:'asset',asset:ref('base/source'),strength:0.25,size:9}});",
    )
    .unwrap();
    let cook = || {
        og().args(["cook", ".", "--json"])
            .current_dir(&root)
            .output()
            .unwrap()
    };
    for (amplitude, divisor) in [(7, 32), (11, 32), (11, 16)] {
        std::fs::write(assets.join("input.bin"), [amplitude]).unwrap();
        std::fs::write(root.join("lib/field.ts"), format!("export const samples = (amplitude: number) => Float32Array.from({{length: 24}}, (_, i) => amplitude + i / {divisor});")).unwrap();
        let out = cook();
        assert!(out.status.success(), "{}", text(&out));
        let bundle = og_cook::runtime::Bundle::open(&root.join("cooked")).unwrap();
        let field = bundle.load_field("base/source").unwrap();
        assert_eq!(field.dimensions, [2, 2, 2]);
        assert_eq!(field.channels, 3);
        assert_eq!(field.origin, [-3.0, 2.0, 7.0]);
        assert_eq!(field.spacing, [0.5, 2.0, 3.0]);
        let expected: Vec<f32> = (0..24)
            .map(|i| f32::from(amplitude) + i as f32 / divisor as f32)
            .collect();
        assert_eq!(field.values, expected);
        let bytes = bundle.read("base/particles").unwrap();
        let emitter = bundle.emitter("base/particles", &bytes).unwrap().data;
        let og_render_data::VectorField::Grid {
            strength,
            size,
            cells,
            vectors,
        } = emitter.field.unwrap()
        else {
            panic!("not a grid")
        };
        assert_eq!((strength, size, cells), (0.25, 9.0, 2));
        assert_eq!(
            vectors
                .into_iter()
                .flat_map(|v| v.to_array())
                .collect::<Vec<_>>(),
            expected
        );
        let cold_field = bundle.read("base/source").unwrap().to_vec();
        let cold_emitter = bytes.to_vec();
        let out = cook();
        assert!(out.status.success(), "{}", text(&out));
        let warm = og_cook::runtime::Bundle::open(&root.join("cooked")).unwrap();
        assert_eq!(&*warm.read("base/source").unwrap(), cold_field);
        assert_eq!(&*warm.read("base/particles").unwrap(), cold_emitter);
        std::fs::remove_dir_all(root.join("cooked")).unwrap();
        let out = cook();
        assert!(out.status.success(), "{}", text(&out));
        let restored = og_cook::runtime::Bundle::open(&root.join("cooked")).unwrap();
        assert_eq!(&*restored.read("base/source").unwrap(), cold_field);
        assert_eq!(&*restored.read("base/particles").unwrap(), cold_emitter);
    }
    // A rectangular scalar lattice is valid by itself, not a particle grid.
    std::fs::write(root.join("content/source.ts"), "import {file} from '@origingame/engine/author';export default file.field({dimensions: [3, 2, 1], channels: 1, values: [117, -2, 0.125, 4, 9, 0]});").unwrap();
    let out = cook();
    assert!(!out.status.success(), "scalar particle grid accepted");
    assert!(
        text(&out).contains("cubic 3-channel lattice"),
        "{}",
        text(&out)
    );
    std::fs::remove_file(root.join("content/particles.ts")).unwrap();
    let out = cook();
    assert!(out.status.success(), "{}", text(&out));
    let bundle = og_cook::runtime::Bundle::open(&root.join("cooked")).unwrap();
    assert_eq!(
        bundle.load_field("base/source").unwrap().values,
        [117.0, -2.0, 0.125, 4.0, 9.0, 0.0]
    );
    // The same snapshot reaches terrain writing, navigation and projected
    // scatter. A changed mask must not leave any of those on a cached surface.
    std::fs::write(
        root.join("lib/heights.ts"),
        "export const field = {columns:5,rows:3,heights:Float32Array.from({length:15},(_,i)=>100+i)};",
    )
    .unwrap();
    std::fs::write(root.join("content/surface.ts"), "import {file,ref} from '@origingame/engine/author'; import {field} from '../lib/heights.ts'; export default file.terrain({source:{kind:'heightfield',field},generate:{size:{x:8,y:4},columns:5,rows:3,stages:[{kind:'channels',lines:[{points:[{x:-4,y:80,z:0},{x:4,y:72,z:0}],width:4,depth:2,river:true}]},{kind:'preserve'}]},preserve:ref('base/protect'),tile:16});").unwrap();
    std::fs::write(
        root.join("content/marker.ts"),
        "import {file} from '@origingame/engine/author';export default file.prefab({entity:{name:'marker'}});",
    )
    .unwrap();
    std::fs::write(root.join("content/placed.ts"), "import {file,ref} from '@origingame/engine/author';export default file.scatter({kinds:[{target:{kind:'prefab',asset:ref('base/marker')},role:'entity'}],project:ref('base/surface'),points:[{kind:0,positions:[0,3,0]}]});").unwrap();
    std::fs::write(root.join("content/nav.ts"), "import {file,ref} from '@origingame/engine/author'; export default file.navmesh({terrains:[{terrain:ref('base/surface')}],cellSize:1,cellHeight:0.25,agents:[{radius:0,height:1,climb:2,slope:89}]});").unwrap();
    let mut previous_nav = None;
    for (mask, height) in [(0, 74.0), (1, 107.0)] {
        std::fs::write(root.join("content/protect.ts"), format!("import {{file}} from '@origingame/engine/author';export default file.field({{dimensions:[5,3,1],channels:1,values:Array(15).fill({mask})}});")).unwrap();
        std::fs::write(root.join("content/expected.ts"), format!("import {{file,ref}} from '@origingame/engine/author';export default file.scene({{entities:[{{name:'point-0',prefab:ref('base/marker'),components:{{'og.Transform':{{position:[0,{},0],quaternion:[0,0,0,1],scale:[1,1,1]}}}}}}]}});",height+3.0)).unwrap();
        for _ in 0..2 {
            let out = cook();
            assert!(out.status.success(), "{}", text(&out));
            let bundle = og_cook::runtime::Bundle::open(&root.join("cooked")).unwrap();
            let field = bundle
                .load_terrain("base/surface")
                .unwrap()
                .field()
                .unwrap();
            assert!((field.heights[7] - height).abs() < 0.001);
            assert_eq!(
                bundle.load_scene("base/placed").unwrap().components,
                bundle.load_scene("base/expected").unwrap().components
            );
        }
        let bundle = og_cook::runtime::Bundle::open(&root.join("cooked")).unwrap();
        let nav = bundle.read("base/nav").unwrap().to_vec();
        if let Some(previous) = previous_nav.replace(nav.clone()) {
            assert_ne!(previous, nav, "navigation reused a stale preserve field");
        }
    }
    for invalid in [
        "({dimensions: [3, 2, 1], channels: 1, values: [1, 2]})",
        "({dimensions: [0, 2, 1], channels: 1, values: []})",
        "({dimensions: [1, 1, 1], channels: 1, spacing: [1, 0, 1], values: [1]})",
        "({dimensions: [1, 1, 1], channels: 5, values: [1, 2, 3, 4, 5]})",
    ] {
        std::fs::write(
            root.join("content/source.ts"),
            format!("import {{file}} from '@origingame/engine/author';export default file.field{invalid};"),
        )
        .unwrap();
        let out = cook();
        assert!(!out.status.success(), "accepted {invalid}: {}", text(&out));
    }
    std::fs::remove_file(root.join("content/source.ts")).unwrap();
    std::fs::write(
        assets.join("old.ogt"),
        "type field\n---\ndimensions 1 1 1\nchannels 1\nvalues 3\n",
    )
    .unwrap();
    let out = cook();
    assert!(!out.status.success(), "removed author field accepted");
    assert!(
        text(&out).contains("OGT authoring is removed"),
        "{}",
        text(&out)
    );
}
