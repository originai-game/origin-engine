use super::*;

#[test]
fn authored_levels_keep_their_own_skin_and_all_weight_sets_participate() {
    use serde_json::json;
    let root = crate::temp::TempDir::new("skin-levels");
    crate::init_project(&root);
    std::fs::create_dir_all(root.join("assets")).unwrap();
    std::fs::create_dir_all(root.join("content")).unwrap();
    let mut bytes = Vec::new();
    let mut views = Vec::new();
    let mut accessors = Vec::new();
    let mut attr = |data: &[u8], component, kind: &str| {
        views.push(json!({"buffer":0,"byteOffset":bytes.len(),"byteLength":data.len()}));
        bytes.extend_from_slice(data);
        accessors.push(
            json!({"bufferView":accessors.len(),"componentType":component,"count":3,"type":kind}),
        );
    };
    attr(
        bytemuck::cast_slice(&[[0f32, 0., 0.], [1., 0., 0.], [0., 1., 0.]]),
        5126,
        "VEC3",
    );
    attr(&[0u8; 12], 5121, "VEC4");
    attr(bytemuck::cast_slice(&[[1f32, 0., 0., 0.]; 3]), 5126, "VEC4");
    attr(&[1u8, 2, 3, 4].repeat(3), 5121, "VEC4");
    attr(
        bytemuck::cast_slice(&[[0.1f32, 0.1, 0.1, 0.1]; 3]),
        5126,
        "VEC4",
    );
    attr(&[5u8, 0, 0, 0].repeat(3), 5121, "VEC4");
    attr(
        bytemuck::cast_slice(&[[0.6f32, 0., 0., 0.]; 3]),
        5126,
        "VEC4",
    );
    attr(bytemuck::cast_slice(&[[0f32, 0., 0.25]; 3]), 5126, "VEC3");
    // Two individually tiny movements can add up. The larger target in
    // slot zero must not determine the precision of the other slots.
    attr(
        bytemuck::cast_slice(&[[0f32, -0.000007, 0.]; 3]),
        5126,
        "VEC3",
    );
    attr(
        bytemuck::cast_slice(&[[0.04f32, 0., -0.012]; 3]),
        5126,
        "VEC3",
    );
    accessors[8]["min"] = json!([0, -0.000007, 0]);
    accessors[8]["max"] = json!([0, -0.000007, 0]);
    accessors[7]["min"] = json!([0, 0, 0.25]);
    accessors[7]["max"] = json!([0, 0, 0.25]);
    accessors[0]["min"] = json!([0, 0, 0]);
    accessors[0]["max"] = json!([1, 1, 0]);
    let source = json!({
        "asset":{"version":"2.0"},"extensionsUsed":["MSFT_lod"],
        "buffers":[{"uri":"mesh.bin","byteLength":bytes.len()}],"bufferViews":views,"accessors":accessors,
        "meshes":[{"primitives":[{"attributes":{"POSITION":0,"JOINTS_0":1,"WEIGHTS_0":2},"targets":[{"POSITION":0},{"POSITION":8},{"POSITION":8},{"NORMAL":9}]}]},
                  {"primitives":[{"attributes":{"POSITION":0,"JOINTS_0":3,"WEIGHTS_0":4,"JOINTS_1":5,"WEIGHTS_1":6},"targets":[{"POSITION":7},{"POSITION":8},{"POSITION":8},{"NORMAL":9}]}]}],
        "nodes":[{"children":[1,2,3,4,5]},{},{},{},{},{},
                 {"mesh":0,"skin":0,"extensions":{"MSFT_lod":{"ids":[7]}}},{"mesh":1,"skin":0},
                 {"name":"unused"},{"name":"rig-root","children":[0]}],
        "skins":[{"joints":[0,1,2,3,4,5]}],"scenes":[{"nodes":[6]}],"scene":0
    });
    std::fs::write(root.join("assets/mesh.bin"), bytes).unwrap();
    std::fs::write(root.join("assets/mesh.gltf"), source.to_string()).unwrap();
    let inspected = og_cook::cook::asset::inspect(source.to_string().as_bytes(), &|uri| {
        std::fs::read(root.join("assets").join(uri)).map_err(|e| e.to_string())
    })
    .unwrap();
    let loss = &inspected["skinIssues"][0];
    assert_eq!(loss["stage"], "fourWeights");
    assert_eq!(loss["lod"], 1);
    assert_eq!(loss["affectedVertices"], 3);
    assert!((loss["discardedFraction"].as_f64().unwrap() - 0.1).abs() < 1e-6);
    std::fs::write(root.join("content/mesh.ts"), "import {file} from '@origingame/engine/author';export default file.import({kind:'model',source:'assets/mesh.gltf'});").unwrap();
    let report = cook_project(&root, &CookOptions::default()).unwrap();
    assert!(report.ok(), "{:?}", report.errors());
    let output = report
        .assets
        .iter()
        .flat_map(|a| &a.outputs)
        .find(|o| o.id == "base/mesh#anim")
        .unwrap();
    let bytes = std::fs::read(root.join("cooked").join(&output.file)).unwrap();
    let animation = og_anim::cooked::CookedAnimation::from_bytes("base/mesh#anim", &bytes).unwrap();
    let stream = &animation.skin_streams[0];
    assert_eq!(stream.joints.len(), 6);
    assert_eq!(stream.joints.iter().filter(|j| j[0] == 0).count(), 3);
    for (j, delta) in stream.joints.iter().zip(&animation.morphs[0].positions[0]) {
        if j[0] == 0 {
            assert_eq!(delta.z, 0.0);
        } else {
            // The full and coarse levels share a one-metre signed range.
            assert!((delta.z - 0.25).abs() <= 0.5 / 32767.);
        }
    }
    let morph = &animation.morphs[0];
    for v in 0..6 {
        let combined = morph.positions[1][v].y + morph.positions[2][v].y;
        assert!((combined + 0.000014).abs() < 1e-9);
        let n = morph.normals.as_ref().unwrap()[3][v];
        assert!((n.x - 0.04).abs() < 1e-6 && (n.z + 0.012).abs() < 0.00025);
    }
    for (j, w) in stream
        .joints
        .iter()
        .zip(&stream.weights)
        .filter(|(j, _)| j[0] != 0)
    {
        assert_eq!(*j, [5, 1, 2, 3]);
        assert!((w[0] - 2. / 3.).abs() < 0.00003);
    }
    assert!(
        report
            .warnings
            .iter()
            .any(|w| w.contains("mesh 1 primitive 0") && w.contains("10.00%"))
    );
    let stats =
        og_cook::cook::stats::cook_report_json(&report, &root.join("cooked"), &Default::default());
    assert!(
        stats["assets"][0]["warnings"]
            .as_array()
            .unwrap()
            .iter()
            .any(|w| w["kind"] == "skinInfluences"
                && w["message"].as_str().unwrap().contains("10.00%"))
    );

    // The coarse skin stream belongs to the full mesh, not another pose node.
    let mut full = source;
    full["nodes"].as_array_mut().unwrap().drain(7..9);
    full["nodes"][6]
        .as_object_mut()
        .unwrap()
        .remove("extensions");
    full["meshes"].as_array_mut().unwrap().pop();
    std::fs::write(root.join("assets/mesh.gltf"), full.to_string()).unwrap();
    let plain = cook_project(&root, &CookOptions::default()).unwrap();
    assert!(plain.ok(), "{:?}", plain.errors());
    let bytes = std::fs::read(root.join("cooked").join(&output.file)).unwrap();
    let plain = og_anim::cooked::CookedAnimation::from_bytes("base/mesh#anim", &bytes).unwrap();
    assert_eq!(plain.skeleton.nodes.len(), 8);
    assert_eq!(plain.skeleton.nodes[1].name, "rig-root");
    assert_eq!(animation.skeleton, plain.skeleton);
    assert_eq!(animation.node_skins, plain.node_skins);
}

#[test]
fn a_torn_cuff_loses_the_other_shin_but_a_healthy_island_keeps_its_blend() {
    use og_cook::cook::asset::{self, Edit};
    use serde_json::json;
    let mut bytes = Vec::new();
    let mut views = Vec::new();
    let mut append = |data: &[u8]| {
        views.push(json!({"buffer":0,"byteOffset":bytes.len(),"byteLength":data.len()}));
        bytes.extend_from_slice(data);
    };
    let points = [
        [0.1f32, 0.2, 0.],
        [0.12, 0.2, 0.],
        [0.1, 0.22, 0.],
        [0.11, 0.2, 0.1],
        [0.13, 0.2, 0.1],
        [0.11, 0.22, 0.1],
    ];
    append(bytemuck::cast_slice(&points));
    append(&[2u8, 5, 0, 0].repeat(6));
    let weights = [0.4f32, 0., 0., 0.1, 0.1, 0.1].map(|r| [1. - r, r, 0., 0.]);
    append(bytemuck::cast_slice(&weights));
    let inverse = [
        (0., 1.),
        (0.1, 1.),
        (0.1, 0.6),
        (0.1, 0.1),
        (-0.1, 1.),
        (-0.1, 0.6),
        (-0.1, 0.1),
        (0.2, 1.4),
        (-0.2, 1.4),
    ]
    .map(|(x, y)| {
        [
            1f32, 0., 0., 0., 0., 1., 0., 0., 0., 0., 1., 0., -x, -y, 0., 1.,
        ]
    });
    append(bytemuck::cast_slice(&inverse));
    let source = json!({
        "asset":{"version":"2.0"},"buffers":[{"uri":"a.bin","byteLength":bytes.len()}],"bufferViews":views,
        "accessors":[{"bufferView":0,"componentType":5126,"count":6,"type":"VEC3","min":[0.1,0.2,0],"max":[0.13,0.22,0.1]},
          {"bufferView":1,"componentType":5121,"count":6,"type":"VEC4"},
          {"bufferView":2,"componentType":5126,"count":6,"type":"VEC4"},
          {"bufferView":3,"componentType":5126,"count":9,"type":"MAT4"}],
        "meshes":[{"primitives":[{"attributes":{"POSITION":0,"JOINTS_0":1,"WEIGHTS_0":2}}]}],
        "nodes":[{"name":"Hips","children":[1,4,7,8]},
          {"name":"LeftUpLeg","children":[2]},{"name":"LeftLeg","children":[3]},{"name":"LeftFoot"},
          {"name":"RightUpLeg","children":[5]},{"name":"RightLeg","children":[6]},{"name":"RightFoot"},
          {"name":"LeftArm"},{"name":"RightArm"},{"mesh":0,"skin":0}],
        "skins":[{"joints":[0,1,2,3,4,5,6,7,8],"inverseBindMatrices":3}],"scenes":[{"nodes":[0,9]}],"scene":0
    }).to_string();
    let read = |_: &str| Ok(bytes.clone());
    let report = asset::inspect(source.as_bytes(), &read).unwrap();
    assert!(
        report["skin"]
            .as_array()
            .unwrap()
            .iter()
            .any(|v| v.as_str().unwrap().contains("4 cross-limb"))
    );
    let (fixed, _) = asset::process(source.as_bytes(), &read, Edit::RelaxSkin).unwrap();
    let file = gltf::Gltf::from_slice(&fixed).unwrap();
    let prim = file.meshes().next().unwrap().primitives().next().unwrap();
    let reader = prim.reader(|_| file.blob.as_deref());
    let result: Vec<_> = reader.read_weights(0).unwrap().into_f32().collect();
    assert_eq!(&result[..3], &[[1., 0., 0., 0.]; 3]);
    assert_eq!(&result[3..], &weights[3..]);
}

/// A discontinuous weight at a seam stretches two coincident triangles;
/// a disconnected, healthy triangle must retain its authored weights.
/// Exercise import through cooked animation data, not the relaxation helper.
#[test]
fn skin_relax_is_explicit_local_and_deterministic() {
    use serde_json::json;
    let root = crate::temp::TempDir::new("skin-relax");
    crate::init_project(&root);
    let assets = root.join("assets");
    std::fs::create_dir_all(&assets).unwrap();
    let positions: [[f32; 3]; 9] = [
        [0.0, 1.0, 0.0],
        [0.03, 1.0, 0.0],
        [0.0, 1.03, 0.0],
        [0.0, 1.0, 0.0],
        [0.03, 1.0, 0.0],
        [0.0, 1.03, 0.0],
        [3.0, 0.02, 0.0],
        [3.001, 0.02, 0.0],
        [3.0, 0.021, 0.0],
    ];
    let joints: [[u16; 4]; 9] = std::array::from_fn(|i| [u16::from(i % 3 == 0), 0, 0, 0]);
    let weights = [[1.0f32, 0.0, 0.0, 0.0]; 9];
    let mut bytes = Vec::new();
    let mut views = Vec::new();
    for data in [
        bytemuck::cast_slice(&positions),
        bytemuck::cast_slice(&joints),
        bytemuck::cast_slice(&weights),
    ] {
        views.push(json!({"buffer":0,"byteOffset":bytes.len(),"byteLength":data.len()}));
        bytes.extend_from_slice(data);
    }
    let mut source = json!({
        "asset":{"version":"2.0"}, "buffers":[{"uri":"mesh.bin","byteLength":bytes.len()}],
        "bufferViews":views,
        "accessors":[
            {"bufferView":0,"componentType":5126,"count":9,"type":"VEC3","min":[0,0.02,0],"max":[3.001,1.03,0]},
            {"bufferView":1,"componentType":5123,"count":9,"type":"VEC4"},
            {"bufferView":2,"componentType":5126,"count":9,"type":"VEC4"}
        ],
        "meshes":[{"primitives":[{"attributes":{"POSITION":0,"JOINTS_0":1,"WEIGHTS_0":2}}]}],
        "nodes":[{"children":[1,4]}, {"children":[2]}, {"children":[3]}, {},
            {"children":[5]}, {"children":[6]}, {}, {"mesh":0,"skin":0}, {"mesh":0,"skin":1}],
        "skins":[{"joints":[0,1,2,3,4,5,6]}, {"joints":[0,1]}],
        "scenes":[{"nodes":[0,7,8]}],"scene":0
    });
    std::fs::write(assets.join("mesh.bin"), &bytes).unwrap();
    std::fs::write(assets.join("mesh.gltf"), source.to_string()).unwrap();
    std::fs::create_dir_all(root.join("content")).unwrap();
    let cook = |setting: &str, threads| {
        std::fs::write(
            root.join("content/mesh.ts"),
            format!("import {{file}} from '@origingame/engine/author';export default file.import({{kind:'model',source:'assets/mesh.gltf',lods:[1],{setting}}});"),
        )
        .unwrap();
        let report = cook_project(
            &root,
            &CookOptions {
                threads,
                ..Default::default()
            },
        )
        .unwrap();
        assert!(report.ok(), "{:?}", report.errors());
        let output = report
            .assets
            .iter()
            .flat_map(|a| &a.outputs)
            .find(|o| o.id == "base/mesh#anim")
            .unwrap();
        let bytes = std::fs::read(root.join("cooked").join(&output.file)).unwrap();
        let animation =
            og_anim::cooked::CookedAnimation::from_bytes("base/mesh#anim", &bytes).unwrap();
        (report, animation.skin_streams, bytes)
    };
    let (off, authored, _) = cook("", 1);
    let report =
        og_cook::cook::asset::inspect(&std::fs::read(assets.join("mesh.gltf")).unwrap(), &|uri| {
            std::fs::read(assets.join(uri)).map_err(|e| e.to_string())
        })
        .unwrap();
    let issue = &report["skinIssues"][0];
    assert_eq!(issue["skin"], 0);
    assert!(issue["triangle"].is_u64());
    assert!(issue["posedEdge"].as_f64().unwrap() > issue["threshold"].as_f64().unwrap());
    let probes = report["skinQuantization"].as_array().unwrap();
    assert!(!probes.is_empty());
    assert!(probes.iter().all(|p| p["maxPositionError"] == 0.0));

    // A 50:50 split lies halfway between two UNORM16 values. Only joint 1
    // rotates in this probe, moving the vertex along a chord of the unit circle.
    let mut split = bytes.clone();
    let start = source["bufferViews"][2]["byteOffset"].as_u64().unwrap() as usize;
    split[start..start + 8].copy_from_slice(bytemuck::cast_slice(&[0.5f32, 0.5]));
    let split_report =
        og_cook::cook::asset::inspect(source.to_string().as_bytes(), &|_| Ok(split.clone()))
            .unwrap();
    let probe = split_report["skinQuantization"]
        .as_array()
        .unwrap()
        .iter()
        .find(|p| p["pose"] == "joint1Forward")
        .unwrap();
    assert_eq!(probe["vertex"], 0);
    assert_eq!(probe["lod"], 0);
    let expected = 35f64.to_radians().sin() / 65535.0;
    assert!((probe["maxPositionError"].as_f64().unwrap() - expected).abs() < 1e-7);
    assert!(
        report["warnings"]
            .as_array()
            .unwrap()
            .iter()
            .any(|w| w.as_str().unwrap().contains("skin stretch"))
    );
    assert!(
        off.warnings
            .iter()
            .any(|w| w.contains("skin stretch") && w.contains("relaxSkin"))
    );
    let (_, explicit_off, _) = cook("relaxSkin:false", 1);
    assert_eq!(authored, explicit_off);
    let (on, repaired, first) = cook("relaxSkin:true", 1);
    assert!(!on.warnings.iter().any(|w| w.contains("skin stretch")));
    assert!(
        on.assets
            .iter()
            .flat_map(|a| &a.notes)
            .any(|n| n.contains("6 of 9 vertices reweighted; 0 remaining"))
    );
    assert_ne!(authored, repaired);
    let stream = &repaired[0];
    // The second binding has no branch probes and only two joints. Even
    // zero-weight slots must remain valid for that binding of the shared mesh.
    assert!(stream.joints.iter().flatten().all(|&j| j < 2));
    assert_eq!(
        stream
            .weights
            .iter()
            .filter(|&&w| w == [1.0, 0.0, 0.0, 0.0])
            .count(),
        3
    );
    for ws in &stream.weights {
        assert!((ws.iter().sum::<f32>() - 1.0).abs() < 1e-5);
    }
    std::fs::remove_dir_all(root.join("cooked")).unwrap();
    let (again, _, second) = cook("relaxSkin:true", 8);
    assert_eq!(first, second, "fresh parallel cook must be byte-identical");
    assert!(!again.warnings.iter().any(|w| w.contains("skin stretch")));
    let (cached, _, _) = cook("relaxSkin:true", 8);
    let stats =
        og_cook::cook::stats::cook_report_json(&cached, &root.join("cooked"), &Default::default());
    assert!(
        stats["assets"][0]["skinDiagnostics"]
            .as_array()
            .unwrap()
            .iter()
            .any(|n| n
                .as_str()
                .unwrap()
                .contains("6 of 9 vertices reweighted; 0 remaining"))
    );
    assert_eq!(std::fs::read(assets.join("mesh.bin")).unwrap(), bytes);

    // A plate sewn to the torn cloth goes whole with one bone; the cloth
    // beside it is what gives.
    let mut sewn = bytes.clone();
    sewn[6 * 12..9 * 12].copy_from_slice(bytemuck::cast_slice(&[
        [0.03f32, 1.0, 0.0],
        [0.06, 1.0, 0.0],
        [0.03, 1.03, 0.0],
    ]));
    std::fs::write(assets.join("mesh.bin"), &sewn).unwrap();
    let plate = "pieces:[{piece:'plate',min:[0.02,0.9,-1],max:[0.07,1.1,1]}]";
    let whole = |s: &[og_anim::cooked::SkinStream]| {
        (s[0].weights.iter())
            .filter(|w| **w == [1.0, 0.0, 0.0, 0.0])
            .count()
    };
    let (_, torn, _) = cook(plate, 1);
    let (on, eased, _) = cook(&format!("relaxSkin:true,{plate}"), 1);
    assert!(!on.warnings.iter().any(|w| w.contains("skin stretch")));
    assert_eq!(whole(&torn), torn[0].weights.len());
    assert_eq!(eased[0].weights.len() - whole(&eased), 2, "{eased:?}");

    // The third island stays close to the rotation axis in every static
    // probe. Its brief excursion between quarter-cycle samples must count.
    let mut animated = source.clone();
    let mut data = bytes.clone();
    animated["bufferViews"].as_array_mut().unwrap().push(json!({
        "buffer":0,"byteOffset":data.len(),"byteLength":64
    }));
    data.extend_from_slice(bytemuck::cast_slice(&[0.0f32, 0.125, 0.25, 1.]));
    data.extend_from_slice(bytemuck::cast_slice(&[
        [0.0f32; 3],
        [0., 0.4, 0.],
        [0.; 3],
        [0.; 3],
    ]));
    animated["buffers"][0]["byteLength"] = json!(data.len());
    animated["accessors"].as_array_mut().unwrap().extend([
        json!({"bufferView":3,"componentType":5126,"count":4,"type":"SCALAR","min":[0],"max":[1]}),
        json!({"bufferView":3,"byteOffset":16,"componentType":5126,"count":4,"type":"VEC3"}),
    ]);
    animated["animations"] = json!([{
        "samplers":[{"input":3,"output":4}],
        "channels":[{"sampler":0,"target":{"node":1,"path":"translation"}}]
    }]);
    std::fs::write(assets.join("mesh.bin"), data).unwrap();
    std::fs::write(assets.join("mesh.gltf"), animated.to_string()).unwrap();
    let (_, animated_off, _) = cook("", 1);
    assert_eq!(authored, animated_off);
    let (_, animated_on, _) = cook("relaxSkin:true", 1);
    assert!(animated_on[0].weights.iter().all(|w| w[0] < 1.));

    // The same excursion counts when the import declares it.
    let mut named = source.clone();
    named["nodes"][1]["name"] = json!("sway");
    std::fs::write(assets.join("mesh.bin"), &bytes).unwrap();
    std::fs::write(assets.join("mesh.gltf"), named.to_string()).unwrap();
    let (declared, declared_on, _) = cook(
        "relaxSkin:true,animation:{clips:[{name:'Sway',channels:[{node:'sway',path:'translation',keys:[{time:0,values:[0,0,0]},{time:0.125,values:[0,0.4,0]},{time:0.25,values:[0,0,0]},{time:1,values:[0,0,0]}]}]}]}",
        1,
    );
    assert!(declared_on[0].weights.iter().all(|w| w[0] < 1.));
    assert!(
        declared
            .assets
            .iter()
            .flat_map(|a| &a.notes)
            .any(|n| n.contains("in its clips") && n.contains("'Sway'"))
    );

    // The same mesh in quantised-accessor units, with dequantisation in its
    // inverse binds as gltfpack writes it. The tiny disconnected triangle is
    // below 8 cm in model space even though its accessor-space edges are huge.
    let scaled = positions.map(|p| p.map(|v| v * 32768.0));
    bytes[..std::mem::size_of_val(&scaled)].copy_from_slice(bytemuck::cast_slice(&scaled));
    let s = 1.0f32 / 32768.0;
    let inverse = [
        s, 0.0, 0.0, 0.0, 0.0, s, 0.0, 0.0, 0.0, 0.0, s, 0.0, 0.0, 0.0, 0.0, 1.0,
    ];
    source["bufferViews"].as_array_mut().unwrap().push(json!({
        "buffer":0,"byteOffset":bytes.len(),"byteLength":7 * 64
    }));
    bytes.extend_from_slice(bytemuck::cast_slice(&[inverse; 7]));
    source["buffers"][0]["byteLength"] = json!(bytes.len());
    source["accessors"][0]["min"] = json!([0.0, 0.02 * 32768.0, 0.0]);
    source["accessors"][0]["max"] = json!([3.001 * 32768.0, 1.03 * 32768.0, 0.0]);
    for (skin, count) in [7, 2].into_iter().enumerate() {
        source["skins"][skin]["inverseBindMatrices"] = json!(3 + skin);
        source["accessors"].as_array_mut().unwrap().push(json!({
            "bufferView":3,"componentType":5126,"count":count,"type":"MAT4"
        }));
    }
    std::fs::write(assets.join("mesh.bin"), &bytes).unwrap();
    std::fs::write(assets.join("mesh.gltf"), source.to_string()).unwrap();
    let (_, scaled_authored, _) = cook("", 1);
    assert_eq!(authored, scaled_authored);
    let (scaled_on, scaled_repaired, _) = cook("relaxSkin:true", 1);
    assert!(
        !scaled_on
            .warnings
            .iter()
            .any(|w| w.contains("skin stretch"))
    );
    assert_eq!(
        repaired, scaled_repaired,
        "skin weights must not depend on accessor units"
    );

    // A skeleton in the file does not mean the exported mesh is bound to it.
    for i in [7, 8] {
        source["nodes"][i].as_object_mut().unwrap().remove("skin");
    }
    std::fs::write(assets.join("mesh.gltf"), source.to_string()).unwrap();
    let report = cook_project(&root, &CookOptions::default()).unwrap();
    assert!(format!("{:?}", report.errors()).contains("relaxSkin needs a skinned mesh"));
}

/// A skinned model streams: its meshes and textures go in the group's pack,
/// while its `#anim` (skeleton, clips, skin streams) and its `#proxy` stay
/// in the boot bundle, so what the skeleton drives never waits on a group.
#[test]
fn skinned_model_streams_with_its_skeleton_in_boot() {
    use serde_json::json;
    let root = crate::temp::TempDir::new("skin-stream");
    crate::init_project(&root);
    let assets = root.join("assets");
    std::fs::create_dir_all(&assets).unwrap();
    let positions: [[f32; 3]; 3] = [[0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0]];
    let joints = [[0u16; 4]; 3];
    let weights = [[1.0f32, 0.0, 0.0, 0.0]; 3];
    let mut bytes = Vec::new();
    let mut views = Vec::new();
    for data in [
        bytemuck::cast_slice(&positions),
        bytemuck::cast_slice(&joints),
        bytemuck::cast_slice(&weights),
    ] {
        views.push(json!({"buffer":0,"byteOffset":bytes.len(),"byteLength":data.len()}));
        bytes.extend_from_slice(data);
    }
    let source = json!({
        "asset":{"version":"2.0"}, "buffers":[{"uri":"body.bin","byteLength":bytes.len()}],
        "bufferViews":views,
        "accessors":[
            {"bufferView":0,"componentType":5126,"count":3,"type":"VEC3","min":[0,0,0],"max":[1,1,0]},
            {"bufferView":1,"componentType":5123,"count":3,"type":"VEC4"},
            {"bufferView":2,"componentType":5126,"count":3,"type":"VEC4"}
        ],
        "meshes":[{"primitives":[{"attributes":{"POSITION":0,"JOINTS_0":1,"WEIGHTS_0":2}}]}],
        "nodes":[{}, {"mesh":0,"skin":0}],
        "skins":[{"joints":[0]}],
        "scenes":[{"nodes":[0,1]}],"scene":0
    });
    std::fs::write(assets.join("body.bin"), &bytes).unwrap();
    std::fs::write(assets.join("body.gltf"), source.to_string()).unwrap();
    std::fs::create_dir_all(root.join("content")).unwrap();
    std::fs::write(
        root.join("content/body.ts"),
        "import {file} from '@origingame/engine/author';export default file.import({kind:'model',source:'assets/body.gltf'});",
    )
    .unwrap();
    std::fs::write(
        root.join("content/scene.ts"),
        "import {file,ref} from '@origingame/engine/author';export default file.scene({streams:{cast:{assets:[ref('base/body')]}}});",
    )
    .unwrap();
    let report = cook_project(&root, &CookOptions::default()).unwrap();
    assert!(report.ok(), "{:?}", report.errors());
    let bundle = Bundle::open(&root.join("cooked")).unwrap();
    assert_eq!(bundle.manifest().streams[0].name, "cast");
    assert_eq!(
        bundle.output("base/body").unwrap().group.as_deref(),
        Some("cast")
    );
    for boot in ["base/body#anim", "base/body#proxy"] {
        assert!(
            bundle.output(boot).unwrap().group.is_none(),
            "{boot} is in boot"
        );
    }
}
