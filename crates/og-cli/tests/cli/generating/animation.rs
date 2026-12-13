use super::*;

#[test]
fn model_commands_keep_walk_motion_in_mesh_space() {
    let root = TempDir::new("og-model-motion");
    let input = repo().join("tests/fixtures/anim-markers/assets/models/walker.glb");
    for (command, options, expected) in [
        (["export", "model"], &[][..], [0., 0., 1.2]),
        (["process", "unwrap"], &[][..], [0., 0., 1.2]),
        (
            ["process", "place"],
            &["--turn", "90", "--scale", "2"][..],
            [2.4, 0., 0.],
        ),
    ] {
        let path = root.join(format!("{}.glb", command[1]));
        let out = og()
            .args(command)
            .arg(&input)
            .args(options)
            .arg("--out")
            .arg(&path)
            .output()
            .unwrap();
        assert!(out.status.success(), "{}", text(&out));
        let file = gltf::Gltf::open(path).unwrap();
        let walk = file
            .animations()
            .find(|a| a.name() == Some("walk"))
            .expect("walk clip");
        let hips = walk
            .channels()
            .find(|c| {
                c.target().node().name() == Some("hips")
                    && c.target().property() == gltf::animation::Property::Translation
            })
            .unwrap();
        let reader = hips.reader(|_| file.blob.as_deref());
        let gltf::animation::util::ReadOutputs::Translations(mut keys) =
            reader.read_outputs().unwrap()
        else {
            panic!("expected translations")
        };
        let start = keys.next().unwrap();
        let end = keys.last().unwrap();
        for i in 0..3 {
            assert!(
                (end[i] - start[i] - expected[i]).abs() < 1e-5,
                "{command:?}: {start:?} to {end:?}"
            );
        }
    }
}

/// A graph asset resolves clip names at cook, keeps bindings in its
/// typed blob, and revalidates them when the source changes.
#[test]
fn animation_graph_cooks_with_tracked_clip_bindings() {
    use og_anim::cooked::BundleAnim;
    use og_cook::runtime::Bundle;
    let root = TempDir::new("og-generated-graph");
    let assets = root.join("assets");
    std::fs::create_dir_all(&assets).unwrap();
    std::fs::create_dir_all(root.join("src")).unwrap();
    std::fs::write(root.join("src/main.ts"), "export default {};\n").unwrap();
    std::fs::write(root.join("og-project.json"), r#"{"engine":"0.9.0"}"#).unwrap();
    std::fs::write(root.join("project.ts"), "import {defineProject} from '@origingame/engine/author'; export default defineProject({name:'graph',id:'graph',entry:'src/main.ts'});").unwrap();
    let model =
        std::fs::read(repo().join("tests/fixtures/anim-markers/assets/models/walker.glb")).unwrap();
    std::fs::write(assets.join("walker.glb"), &model).unwrap();
    std::fs::create_dir_all(root.join("content")).unwrap();
    std::fs::write(
        root.join("content/walker.ts"),
        "import {file} from '@origingame/engine/author';export default file.import({kind:'model',source:'assets/walker.glb',conform:'off'});",
    )
    .unwrap();
    std::fs::create_dir_all(root.join("content")).unwrap();
    std::fs::create_dir_all(root.join("lib")).unwrap();
    std::fs::write(root.join("lib/rate.ts"), "export const rate=0.75;").unwrap();
    let graph = "import {file,ref} from '@origingame/engine/author';\nimport {rate} from '../lib/rate.ts';\nexport default file.animgraph({bindings:[{name:'stride',source:ref('base/walker'),clip:'walk'}],params:['x','y'],motions:{moving:{kind:'clip',clip:'stride',speed:rate,mirror:true,looping:false},blend:{kind:'blend1d',param:'x',children:[{motion:'moving',threshold:3},{motion:'plane',threshold:-2}]},plane:{kind:'blend2d',x:'x',y:'y',children:[{motion:'moving',point:[-3,2]}]}},layers:[{name:'base',states:[{name:'active',motion:'moving',speed:0.5,sync:'gait'},{name:'other',motion:'blend'}],entry:'active',mask:{hips:0.25,spine:0.75},transitions:[{to:'other',exit:1.25,fade:0.4,interrupt:'source',conditions:[{param:'y',op:'lt',value:-0.125}]}]}]});";
    std::fs::write(root.join("content/graph.ts"), graph).unwrap();
    let cook = || {
        og().args(["cook", ".", "--json"])
            .current_dir(&root)
            .output()
            .unwrap()
    };
    let out = cook();
    assert!(out.status.success(), "{}", text(&out));
    let bundle = og_cook::runtime::Bundle::open(&root.join("cooked")).unwrap();
    let source = bundle
        .animgraph("base/graph", &bundle.read("base/graph").unwrap())
        .unwrap();
    assert!(!source.sprite);
    assert_eq!(
        (
            source.bindings[0].name.as_str(),
            source.bindings[0].clip.as_str()
        ),
        ("stride", "walk")
    );
    assert_eq!(source.bindings[0].source, "base/walker");
    assert_eq!(source.asset.params, ["x", "y"]);
    assert_eq!(source.asset.sync_groups, ["gait"]);
    assert_eq!(source.asset.layers[0].states[0].speed, 0.5);
    assert_eq!(source.asset.layers[0].transitions[0].exit, Some(1.25));
    assert_eq!(source.asset.layers[0].transitions[0].fade, 0.4);
    assert_eq!(
        source.asset.layers[0].transitions[0].conditions[0].value,
        -0.125
    );
    assert_eq!(source.asset.layers[0].mask[0].weight, 0.25);
    assert!(matches!(
        source.asset.nodes[1].motion,
        og_anim::Motion::Clip {
            speed: 0.75,
            mirror: true,
            looping: false,
            ..
        }
    ));
    assert!(
        matches!(&source.asset.nodes[0].motion, og_anim::Motion::Blend1D {param:0,children} if children == &[( -2.0, 2), (3.0, 1)])
    );
    assert!(
        matches!(&source.asset.nodes[2].motion, og_anim::Motion::Blend2D {x:0,y:1,children} if children == &[(og_core::glam::Vec2::new(-3.0, 2.0),1)])
    );
    let native = source.to_bytes();
    for end in 0..native.len() {
        assert!(og_anim::GraphSource::from_bytes(&native[..end]).is_err());
    }
    let mut trailing = native.clone();
    trailing.push(0);
    assert!(og_anim::GraphSource::from_bytes(&trailing).is_err());
    assert_eq!(
        og_anim::GraphSource::from_bytes(&native).unwrap().asset,
        source.asset
    );
    let graph_bytes = bundle.read("base/graph").unwrap().to_vec();
    let out = cook();
    assert!(out.status.success(), "{}", text(&out));
    assert_eq!(
        Bundle::open(&root.join("cooked"))
            .unwrap()
            .read("base/graph")
            .unwrap()
            .as_ref(),
        graph_bytes
    );
    std::fs::write(root.join("lib/rate.ts"), "export const rate=1.125;").unwrap();
    let out = cook();
    assert!(out.status.success(), "{}", text(&out));
    let changed = Bundle::open(&root.join("cooked")).unwrap();
    let changed = changed
        .animgraph("base/graph", &changed.read("base/graph").unwrap())
        .unwrap();
    assert!(matches!(
        changed.asset.nodes[1].motion,
        og_anim::Motion::Clip { speed: 1.125, .. }
    ));
    let authored = r#"import {file} from '@origingame/engine/author';export default file.import({kind:'model',source:'assets/walker.glb',conform:'off',animation:{rate:4,compress:true,clips:[{name:'designed',channels:[{node:"hips",path:'translation',interpolation:'cubicSpline',keys:[{time:0,values:[0,0,0,2,3,5,8,0,0]},{time:1,values:[0,0,0,6,7,9,0,0,0]}]},{node:'body',path:'visibility',interpolation:'step',keys:[{time:0,values:[1]},{time:0.5,values:[0]},{time:1,values:[1]}]}]}],events:[{clip:'designed',marker:'half',time:0.5}]}});"#;
    std::fs::write(root.join("content/walker.ts"), authored).unwrap();
    std::fs::write(
        root.join("content/graph.ts"),
        graph.replace("'walk'", "'designed'"),
    )
    .unwrap();
    let out = cook();
    assert!(out.status.success(), "{}", text(&out));
    let bundle = og_cook::runtime::Bundle::open(&root.join("cooked")).unwrap();
    let animation = bundle.load_animation("base/walker").unwrap();
    let clip = animation.clip("designed").unwrap();
    let position = &clip.channels[0];
    // Hermite at t=0.5: midpoint plus 1/8 of the first out-tangent.
    for (lane, expected) in [5.0, 5.0, 7.0].into_iter().enumerate() {
        assert!((position.lane(2, lane) - expected).abs() < 0.001);
    }
    assert_eq!(clip.channels[1].lane(1, 0), 1.0);
    assert_eq!(clip.channels[1].lane(2, 0), 0.0);
    assert_eq!(
        (clip.events[0].name.as_str(), clip.events[0].time),
        ("half", 0.5)
    );
    let cold = bundle.read("base/walker#anim").unwrap();
    assert!(cook().status.success());
    assert_eq!(
        &*og_cook::runtime::Bundle::open(&root.join("cooked"))
            .unwrap()
            .read("base/walker#anim")
            .unwrap(),
        &*cold
    );
    // Reject unknown nodes, then prove changing only authored keys invalidates output.
    std::fs::write(
        root.join("content/walker.ts"),
        authored.replace("\"hips\"", "\"absent\""),
    )
    .unwrap();
    assert!(!cook().status.success());
    std::fs::write(
        root.join("content/walker.ts"),
        authored.replace("6,7,9", "10,7,9"),
    )
    .unwrap();
    assert!(cook().status.success());
    let changed = og_cook::runtime::Bundle::open(&root.join("cooked"))
        .unwrap()
        .load_animation("base/walker")
        .unwrap();
    assert!((changed.clip("designed").unwrap().channels[0].lane(2, 0) - 7.0).abs() < 0.001);
    std::fs::write(
        root.join("content/walker.ts"),
        "import {file} from '@origingame/engine/author';export default file.import({kind:'model',source:'assets/walker.glb',conform:'off'});",
    )
    .unwrap();
    std::fs::write(root.join("content/graph.ts"), graph).unwrap();
    let mut renamed = model;
    for i in 0..renamed.len() - 3 {
        if &renamed[i..i + 4] == b"walk" {
            renamed[i..i + 4].copy_from_slice(b"hike");
        }
    }
    std::fs::write(assets.join("walker.glb"), renamed).unwrap();
    let out = cook();
    assert!(!out.status.success());
    assert!(text(&out).contains("has no clip 'walk'"), "{}", text(&out));
    std::fs::write(
        root.join("content/graph.ts"),
        graph.replace("'walk'", "'hike'"),
    )
    .unwrap();
    let out = cook();
    assert!(out.status.success(), "{}", text(&out));
    std::fs::write(
        root.join("content/graph.ts"),
        graph.replace(
            "bindings:[{name:'stride',source:ref('base/walker'),clip:'walk'}]",
            "sprite:true",
        ),
    )
    .unwrap();
    let out = cook();
    assert!(out.status.success(), "{}", text(&out));
    std::fs::write(
        root.join("content/graph.ts"),
        graph.replace("motion:'moving'", "motion:'absent'"),
    )
    .unwrap();
    let out = cook();
    assert!(!out.status.success(), "invalid graph accepted");
    for bad in [
        graph.replace("threshold:3", "threshold:'wrong'"),
        graph.replace("motion:'plane'", "motion:'blend'"),
        graph.replace("base/walker", "base/absent"),
        graph.replace("mask:{hips:0.25", "mask:{hips:1.25"),
    ] {
        std::fs::write(root.join("content/graph.ts"), bad).unwrap();
        let out = cook();
        assert!(!out.status.success(), "invalid graph accepted");
        assert!(text(&out).contains("content/graph.ts"), "{}", text(&out));
    }
    std::fs::remove_file(root.join("content/graph.ts")).unwrap();
    std::fs::write(assets.join("old.ogt"), "type animgraph\n---\nsprite true\n").unwrap();
    assert!(!cook().status.success(), "old author graph accepted");
}
