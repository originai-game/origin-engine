use super::*;

#[test]
fn humanoid_roles_survive_node_reordering_and_yield_to_explicit_bones() {
    use og_anim::cooked::BundleAnim;
    let root = crate::temp::TempDir::new("humanoid-roles");
    crate::init_project(&root);
    let path = root.join("assets/avatar.gltf");
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    let scene = r#"{"asset":{"version":"2.0"},"scene":0,"scenes":[{"nodes":[2]}],
        "nodes":[{"name":"hips"},{"name":"joint_X","children":[0]},{"name":"joint_Y","children":[1]}],
        "extensions":{"VRMC_vrm":{"humanoid":{"humanBones":{"hips":{"node":2},"spine":{"node":1}}}}}}"#;
    std::fs::write(&path, scene).unwrap();
    crate::declare_import(&root, "avatar", "model", "assets/avatar.gltf");
    let report = cook_project(&root, &CookOptions::default()).unwrap();
    assert!(report.ok(), "{:?}", report.errors());
    let bundle = Bundle::open(&root.join("cooked")).unwrap();
    let s = bundle.load_animation("base/avatar").unwrap().skeleton;
    let mut rig = og_anim::RigAsset::default();
    assert_eq!(
        rig.map(&s).unwrap().bones(&s),
        [("hips", "joint_Y"), ("spine", "joint_X")]
    );
    rig.bones = vec![(0, Some("hips".into()), 0), (1, None, 0)];
    assert_eq!(rig.map(&s).unwrap().bones(&s), [("hips", "hips")]);
    std::fs::write(&path, scene.replace("\"node\":2", "\"node\":9")).unwrap();
    let report = cook_project(&root, &CookOptions::default()).unwrap();
    assert!(report.errors().join(" ").contains("humanBones.hips"));
}

#[test]
fn node_constraints_follow_remapped_dependencies_without_clips() {
    use og_anim::cooked::BundleAnim;
    use og_core::glam::{Quat, Vec3};
    let root = crate::temp::TempDir::new("node-constraints");
    crate::init_project(&root);
    let path = root.join("assets/test.gltf");
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    let scene = r#"{"asset":{"version":"2.0"},"scene":0,"scenes":[{"nodes":[2,3,4,5]}],"nodes":[
        {"name":"a","extensions":{"VRMC_node_constraint":{"specVersion":"1.0","constraint":{"aim":{"source":1,"aimAxis":"NegativeX"}}}}},
        {"translation":[1,0,0]},
        {"name":"b","children":[1],"rotation":[0,0,0.70710678,0.70710678],"extensions":{"VRMC_node_constraint":{"specVersion":"1.0","constraint":{"rotation":{"source":3,"weight":0.25}}}}},
        {"name":"c","rotation":[0.70710678,0,0,0.70710678]},
        {"name":"d","children":[0],"extensions":{"VRMC_node_constraint":{"specVersion":"1.0","constraint":{"roll":{"source":5,"rollAxis":"X"}}}}},
        {"name":"e"}] }"#;
    std::fs::write(&path, scene).unwrap();
    crate::declare_import(&root, "test", "model", "assets/test.gltf");
    let options = CookOptions::default();
    let report = cook_project(&root, &options).unwrap();
    assert!(report.ok(), "{:?}", report.errors());
    let bundle = Bundle::open(&root.join("cooked")).unwrap();
    let s = bundle.load_animation("base/test").unwrap().skeleton;
    let i = |name| s.node(name).unwrap() as usize;
    let mut pose = s.rest_pose();
    pose[i("c")].rotation *= Quat::from_rotation_y(2.0);
    let twist = Quat::from_rotation_x(0.8);
    pose[i("e")].rotation = Quat::from_rotation_z(1.2) * twist;
    s.apply_node_constraints(&mut pose);
    let expected = Quat::from_rotation_z(std::f32::consts::FRAC_PI_2) * Quat::from_rotation_y(0.5);
    assert!(pose[i("b")].rotation.angle_between(expected) < 0.001);
    assert!(pose[i("d")].rotation.angle_between(twist) < 0.001);
    let aim = twist * pose[i("a")].rotation * -Vec3::X;
    assert!(aim.distance(expected * Vec3::X) < 0.0001, "{aim:?}");

    for (from, to, reason) in [
        ("NegativeX", "X", "aimAxis"),
        ("0.25", "1.2", "weight"),
        ("\"source\":3", "\"source\":6", "source node"),
        ("\"source\":3", "\"source\":0", "circular dependency"),
    ] {
        std::fs::write(&path, scene.replace(from, to)).unwrap();
        let errors = match cook_project(&root, &options) {
            Ok(report) => format!("{:?}", report.errors()),
            Err(e) => e.to_string(),
        };
        assert!(errors.contains(reason), "{errors}");
    }
}

/// Checked maps survive native loading and feed the actual retarget/skin
/// pipeline, including imported helpers and invalidation of its warm outputs.
#[test]
fn typed_rigs_load_native_maps_and_refresh_model_consumers() {
    use og_anim::cooked::BundleAnim;
    let root = crate::temp::TempDir::new("typed-rig");
    crate::init_project(&root);
    let write = |file: &str, text: &str| {
        let path = root.join(file);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    };
    write(
        "project.ts",
        "import {defineProject} from '@origingame/engine/author';export default defineProject({name:'rigs',id:'rigs',entry:'src/main.ts',dependsOn:['cast'],modules:[{id:'cast',root:'modules/cast'}]});",
    );
    let fixture =
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../tests/fixtures/motion/assets");
    std::fs::create_dir_all(root.join("assets/models")).unwrap();
    std::fs::create_dir_all(root.join("assets/anims")).unwrap();
    for path in ["models/strider.glb", "anims/humanoid-clips.glb"] {
        std::fs::copy(fixture.join(path), root.join("assets").join(path)).unwrap();
    }
    crate::declare_import(
        &root,
        "anims/humanoid-clips",
        "model",
        "assets/anims/humanoid-clips.glb",
    );
    write(
        "content/models/strider.ts",
        "import {file,ref} from '@origingame/engine/author';export default file.import({kind:'model',source:'assets/models/strider.glb',relaxSkin:true,animation:{rig:ref('cast/rigs/hero'),libraries:[ref('base/anims/humanoid-clips')]}});",
    );
    write(
        "modules/cast/lib/feet.ts",
        "export const heights = [0.0625,0.1875];",
    );
    let declaration = "import {file} from '@origingame/engine/author';import {heights} from '../../lib/feet.ts';\nexport default file.rig({scheme:'mixamo',footHeight:heights,bones:{hips:'mixamorig:Hips',leftToes:null}});";
    write("modules/cast/content/rigs/hero.ts", declaration);
    write(
        "content/auto.ts",
        "import {file} from '@origingame/engine/author';export default file.rig({});",
    );
    write(
        "content/unicode.ts",
        "import {file} from '@origingame/engine/author';export default file.rig({bones:{hips:'骨盤'}});",
    );
    write(
        "src/main.ts",
        "import {og} from '@origingame/engine'; export const walk = (w, target) => og.anim.libraryClip(w, {id:'base/models/strider#walk', target});",
    );
    let mut options = CookOptions::default();
    options.code.files.push(root.join("src/main.ts"));
    let mut previous = None;
    let mut original_clips = None;
    for _ in 0..2 {
        let report = cook_project(&root, &options).unwrap();
        assert!(report.ok(), "{:?}", report.errors());
        let markdown = report.to_markdown();
        let draft = markdown
            .lines()
            .find(|line| line.contains("rig draft:") && line.contains("strider"))
            .unwrap_or_else(|| panic!("{markdown}"));
        assert!(draft.contains("export default file.rig("));
        assert!(draft.contains(r#""hips":"mixamorig:Hips""#));
        assert!(draft.contains(r#""leftToes":null"#));
        assert!(draft.contains(r#""footHeight":[0.0625,0.1875]"#));
        // The library walk carries its own root displacement. Counting that
        // displacement again as controller speed would slide the planted foot.
        let stats = og_cook::cook::stats::cook_report_json(
            &report,
            &root.join("cooked"),
            &Default::default(),
        );
        let library = stats["assets"]
            .as_array()
            .unwrap()
            .iter()
            .find(|asset| asset["source"] == "base/anims/humanoid-clips")
            .unwrap();
        let walk = library["animation"]["lowToeMotion"]["clips"]
            .as_array()
            .unwrap()
            .iter()
            .find(|c| c["clip"] == "walk")
            .unwrap();
        assert_eq!(walk["seconds"], 1.0);
        assert!(walk["intervals"].as_u64().unwrap() >= 20);
        assert!(
            walk["velocityZMetresPerSecond"][1].as_f64().unwrap().abs() < 0.02,
            "{walk}"
        );
        let bundle = Bundle::open(&root.join("cooked")).unwrap();
        let index = og_cook::cook::assets::Index::read(&root).unwrap();
        let plan = index.publish_plan(bundle.manifest());
        for id in ["base/models/strider#anim", "cast/rigs/hero"] {
            assert!(!plan.omitted.iter().any(|row| row.id == id), "pruned {id}");
        }
        assert!(plan.omitted.iter().any(|row| row.id == "base/auto"));
        let bytes = bundle.read("cast/rigs/hero").unwrap();
        let rig = bundle.rig("cast/rigs/hero", &bytes).unwrap();
        assert_eq!(rig.scheme.as_deref(), Some("mixamo"));
        assert_eq!(rig.foot_height, Some([0.0625, 0.1875]));
        assert_eq!(rig.bones.len(), 2);
        let animation = bundle.load_animation("base/models/strider").unwrap();
        let map = rig.map(&animation.skeleton).unwrap();
        assert_eq!(
            map.nodes[og_anim::human_bone("hips").unwrap()],
            animation.skeleton.node("mixamorig:Hips").unwrap()
        );
        assert_eq!(
            map.nodes[og_anim::human_bone("leftToes").unwrap()],
            og_anim::NONE
        );
        assert!(!animation.clips.is_empty(), "library was not retargeted");
        original_clips = Some(animation.clips);
        let auto = bundle
            .rig("base/auto", &bundle.read("base/auto").unwrap())
            .unwrap();
        assert!(auto.scheme.is_none() && auto.foot_height.is_none() && auto.bones.is_empty());
        let mut anonymous = animation.skeleton;
        let named = og_anim::HumanoidMap::with_scheme(&anonymous, "mixamo").unwrap();
        for (i, node) in anonymous.nodes.iter_mut().enumerate() {
            node.name = format!("joint_{i}");
        }
        assert_eq!(auto.map(&anonymous).unwrap().nodes, named.nodes);
        let unicode = bundle
            .rig("base/unicode", &bundle.read("base/unicode").unwrap())
            .unwrap();
        assert_eq!(unicode.bones[0].1.as_deref(), Some("骨盤"));
        let outputs = [
            bytes.to_vec(),
            bundle.read("base/models/strider").unwrap().to_vec(),
            bundle.read("base/models/strider#anim").unwrap().to_vec(),
        ];
        if let Some(previous) = &previous {
            assert_eq!(previous, &outputs);
        }
        previous = Some(outputs);
    }
    // A library-only change can alter the relaxed mesh before welding, even
    // though the character file and its own import settings have not changed.
    let library = "content/anims/humanoid-clips.ts";
    let original = std::fs::read_to_string(root.join(library)).unwrap();
    write(
        library,
        &original.replace("file.import({", "file.import({animation:{rate:17},"),
    );
    let report = cook_project(&root, &options).unwrap();
    assert!(report.ok(), "{:?}", report.errors());
    let rebuilt = Bundle::open(&root.join("cooked")).unwrap();
    assert_ne!(
        previous.as_ref().unwrap()[1],
        rebuilt.read("base/models/strider").unwrap().to_vec()
    );
    write(library, &original);
    write(
        "modules/cast/lib/feet.ts",
        "export const heights = [0.3125,0.4375];",
    );
    let report = cook_project(&root, &options).unwrap();
    assert!(report.ok(), "{:?}", report.errors());
    let bundle = Bundle::open(&root.join("cooked")).unwrap();
    let changed = bundle
        .rig("cast/rigs/hero", &bundle.read("cast/rigs/hero").unwrap())
        .unwrap();
    assert_eq!(changed.foot_height, Some([0.3125, 0.4375]));
    assert_ne!(
        original_clips.unwrap(),
        bundle.load_animation("base/models/strider").unwrap().clips,
        "retargeting reused the old map"
    );
    assert_ne!(
        previous.unwrap()[1],
        bundle.read("base/models/strider").unwrap().to_vec(),
        "skin preparation did not include its rig dependency"
    );
    let model = "content/models/strider.ts";
    let import = std::fs::read_to_string(root.join(model)).unwrap();
    let before = bundle.load_animation("base/models/strider").unwrap();
    write(
        model,
        &import.replace("libraries:", "footIkByClip:{walk:false},mirrors:[{clip:'walk',name:'walkMirror'},{clip:'run',name:'runMirror'}],libraries:"),
    );
    let report = cook_project(&root, &options).unwrap();
    assert!(report.ok(), "{:?}", report.errors());
    let after = Bundle::open(&root.join("cooked"))
        .unwrap()
        .load_animation("base/models/strider")
        .unwrap();
    assert_ne!(before.clip("walk").unwrap(), after.clip("walk").unwrap());
    assert_eq!(before.clip("run").unwrap(), after.clip("run").unwrap());
    let map = changed.map(&after.skeleton).unwrap();
    for (name, expected) in [
        (
            "walkMirror",
            og_anim::mirror(&after.skeleton, after.clip("walk").unwrap()),
        ),
        (
            "runMirror",
            og_anim::mirror_with_foot_ik(&after.skeleton, after.clip("run").unwrap(), &map),
        ),
    ] {
        let pose = |clip: &og_anim::ClipAsset, time| {
            let s = &after.skeleton;
            let mut p = og_anim::Pose::rest(s);
            og_anim::sample(
                s,
                clip,
                &og_anim::bind(s, clip),
                time,
                og_anim::NONE,
                &mut p,
            );
            s.model_space(&p.nodes)
        };
        let expected = expected.unwrap();
        for frame in 0..expected.frames {
            let t = frame as f32 / expected.rate;
            let actual = pose(after.clip(name).unwrap(), t);
            for (a, b) in actual.iter().zip(pose(&expected, t)) {
                assert!(
                    a.translation.distance(b.translation) < 1e-4,
                    "{name} differs from runtime mirroring at {t}"
                );
            }
        }
    }
    write(
        model,
        &import.replace("libraries:", "footIkByClip:{missing:false},libraries:"),
    );
    let report = cook_project(&root, &options).unwrap();
    assert!(format!("{:?}", report.errors()).contains("footIkByClip: 'missing'"));
    write(model, &import);
    for (from, to, expected) in [
        ("'mixamo'", "'unknown'", "scheme"),
        ("leftToes:null", "tail:null", "tail"),
        ("footHeight:heights", "footHeight:[0,10.125]", "footHeight"),
        ("mixamorig:Hips", "missing-骨盤", "missing-骨盤"),
    ] {
        write(
            "modules/cast/content/rigs/hero.ts",
            &declaration.replace(from, to),
        );
        let error = match cook_project(&root, &options) {
            Err(e) => e.to_string(),
            Ok(report) => format!("{:?}", report.errors()),
        };
        assert!(
            error.contains(expected) && error.contains("content/rigs/hero.ts:2"),
            "{error}"
        );
    }
    write("modules/cast/content/rigs/hero.ts", declaration);
    write("assets/old.ogt", "type rig\n---\nscheme auto\n");
    assert!(
        !cook_project(&root, &options).unwrap().ok(),
        "old rig author entry was accepted"
    );
}

/// MHR's procedural twist joints, pose-driven correctives and character
/// materials travel in glTF extras: `ogTwist`, `ogPoseDrivers`, `ogMaterial`.
#[test]
fn character_extras_cook_twists_pose_drivers_and_material_lobes() {
    use og_anim::cooked::BundleAnim;
    use og_bundle::format::node_constraint::TWIST;
    use og_core::glam::{Quat, Vec3};
    use serde_json::json;
    let root = crate::temp::TempDir::new("character-extras");
    crate::init_project(&root);
    std::fs::create_dir_all(root.join("assets")).unwrap();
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
    attr(bytemuck::cast_slice(&[[0f32, 0., 0.25]; 3]), 5126, "VEC3");
    accessors[0]["min"] = json!([0, 0, 0]);
    accessors[0]["max"] = json!([1, 1, 0]);
    accessors[3]["min"] = json!([0, 0, 0.25]);
    accessors[3]["max"] = json!([0, 0, 0.25]);
    // A quarter turn about Z: the elbow's corrective is fully on there.
    let h = std::f32::consts::FRAC_1_SQRT_2;
    let bent = [0.0, 0.0, h, h];
    let source = json!({
        "asset":{"version":"2.0"},
        "buffers":[{"uri":"arm.bin","byteLength":bytes.len()}],"bufferViews":views,"accessors":accessors,
        "materials":[
            {"name":"skin","extras":{"ogMaterial":{"subsurface":0.6,"subsurfaceRadius":[0.004,0.002,0.001],"thickness":0.01}}},
            {"name":"eye","extras":{"ogMaterial":{"irisRadius":0.2,"irisDepth":0.5}}},
            {"name":"hair","extras":{"ogMaterial":{"hair":1}}}],
        "meshes":[{"primitives":[{"attributes":{"POSITION":0,"JOINTS_0":1,"WEIGHTS_0":2},"targets":[{"POSITION":3},{"POSITION":3}],"material":0}],
                   "extras":{"targetNames":["jawOpen","elbowBent"],
                             "ogPoseDrivers":[{"target":"elbowBent","joint":"l_lowarm","rotation":bent,"cone":1.5707964}]}},
                  {"primitives":[{"attributes":{"POSITION":0},"material":1}]},
                  {"primitives":[{"attributes":{"POSITION":0},"material":2}]}],
        "nodes":[
            {"name":"l_lowarm","children":[1,2]},
            {"name":"l_lowarm_twist1_proc","translation":[0.05,0,0],
             "extras":{"ogTwist":{"source":"l_wrist","fraction":0.2,"axis":"X"}}},
            {"name":"l_wrist_twist","translation":[0.25,0,0],"children":[3]},
            {"name":"l_wrist"},
            {"name":"body","mesh":0,"skin":0},
            {"name":"eye","mesh":1},
            {"name":"cards","mesh":2}],
        "skins":[{"joints":[0,1,2,3]}],"scenes":[{"nodes":[0,4,5,6]}],"scene":0
    });
    std::fs::write(root.join("assets/arm.bin"), bytes).unwrap();
    let path = root.join("assets/arm.gltf");
    std::fs::write(&path, source.to_string()).unwrap();
    crate::declare_import(&root, "arm", "model", "assets/arm.gltf");
    let options = CookOptions::default();
    let report = cook_project(&root, &options).unwrap();
    assert!(report.ok(), "{:?}", report.errors());
    let bundle = Bundle::open(&root.join("cooked")).unwrap();
    let s = bundle.load_animation("base/arm").unwrap().skeleton;
    let i = |name| s.node(name).unwrap() as usize;

    let twist = s.constraints.iter().find(|c| c.kind == TWIST).unwrap();
    assert_eq!(
        (twist.node, twist.source, twist.axis, twist.weight),
        (
            i("l_lowarm_twist1_proc") as u32,
            i("l_wrist") as u32,
            1,
            0.2
        )
    );
    // A fifth of the forearm's turn, whichever joint carries it, with the
    // wrist's swing left out.
    for carrier in ["l_wrist", "l_wrist_twist"] {
        let mut pose = s.rest_pose();
        pose[i(carrier)].rotation = Quat::from_rotation_z(0.7) * Quat::from_rotation_x(1.0);
        s.apply_node_constraints(&mut pose);
        let got = pose[i("l_lowarm_twist1_proc")].rotation;
        assert!(
            got.angle_between(Quat::from_rotation_x(0.2)) < 1e-4,
            "{carrier}: {got:?}"
        );
    }

    let mut pose = s.rest_pose();
    let mut weights = [0.0, 0.0];
    s.drive_morphs(&pose, s.driven_mesh(), &mut weights);
    assert_eq!(weights, [0.0, 0.0]);
    pose[i("l_lowarm")].rotation = Quat::from_xyzw(bent[0], bent[1], bent[2], bent[3]);
    s.drive_morphs(&pose, s.driven_mesh(), &mut weights);
    assert_eq!(s.driven_mesh(), 0);
    assert!(
        weights[0] == 0.0 && (weights[1] - 1.0).abs() < 1e-5,
        "{weights:?}"
    );

    let model = bundle.load_model("base/arm").unwrap();
    let material = |name: &str| model.materials.iter().find(|m| m.name == name).unwrap();
    let (skin, eye, hair) = (material("skin"), material("eye"), material("hair"));
    assert_eq!(skin.surface.subsurface, 0.6);
    assert_eq!(skin.surface.subsurface_radius, [0.004, 0.002, 0.001]);
    assert_eq!(skin.physical.thickness, 0.01);
    assert_eq!(
        (eye.surface.iris_radius, eye.surface.iris_depth),
        (0.2, 0.5)
    );
    assert_eq!(hair.surface.hair, 1.0);
    assert!(skin.needs_standard() && eye.needs_standard() && hair.needs_standard());
    let drawn = model.standard_material(
        model
            .materials
            .iter()
            .position(|m| m.name == "skin")
            .unwrap(),
        &[],
    );
    assert_eq!(drawn.subsurfaceRadius, Vec3::new(0.004, 0.002, 0.001));
    assert_eq!(drawn.thickness, 0.01);

    let text = source.to_string();
    for (from, to, reason) in [
        (
            "\"source\":\"l_wrist\"",
            "\"source\":\"r_wrist\"",
            "no node is named 'r_wrist'",
        ),
        (
            "\"source\":\"l_wrist\"",
            "\"source\":\"body\"",
            "hang below its parent",
        ),
        ("\"fraction\":0.2", "\"fraction\":1.5", "fraction"),
        ("\"axis\":\"X\"", "\"axis\":\"W\"", "axis"),
        (
            "\"target\":\"elbowBent\"",
            "\"target\":\"knee\"",
            "targetNames has no 'knee'",
        ),
        ("\"cone\":1.5707964", "\"cone\":0", "cone"),
    ] {
        assert!(text.contains(from), "{from}");
        std::fs::write(&path, text.replace(from, to)).unwrap();
        let errors = match cook_project(&root, &options) {
            Ok(report) => format!("{:?}", report.errors()),
            Err(e) => e.to_string(),
        };
        assert!(errors.contains(reason), "{reason}: {errors}");
    }
}
