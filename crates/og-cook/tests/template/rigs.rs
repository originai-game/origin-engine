use super::*;

#[test]
fn graph_checks_rest_ancestors_before_directly_mixing_clips() {
    let root = crate::temp::TempDir::new("graph-rest");
    crate::init_project(&root);
    std::fs::create_dir_all(root.join("assets")).unwrap();
    std::fs::create_dir_all(root.join("content")).unwrap();
    let rig = |name: &str, length: f32, unit: f32| {
        let other = name == "b";
        let scene = serde_json::json!({"asset":{"version":"2.0"}, "scene":0,
            "scenes":[{"nodes":[0]}], "skins":[{"joints":[2,3,4]}], "nodes":[
                {"name":if other {"Export"} else {"Scene"},"children":[1],"translation":[if other {0.2} else {0.0},0,0]},
                {"name":if other {"Armature.001"} else {"Armature"},"children":[2],"translation":[if other {-0.2} else {0.0},0,0],"scale":[unit,unit,unit]},
                {"name":"hips","children":[3]},
                {"name":"spine_01","children":[4],"translation":[0,length,0]}, {"name":"hand"}]});
        std::fs::write(root.join(format!("assets/{name}.gltf")), scene.to_string()).unwrap();
    };
    for name in ["a", "b"] {
        std::fs::write(root.join(format!("content/{name}.ts")), r#"import {file} from '@origingame/engine/author';
            export default file.import({kind:'model',source:'assets/NAME.gltf',animation:{clips:[{name:'reach',channels:[{node:'hand',path:'translation',keys:[{time:0,values:[1,0,0]},{time:1,values:[2,0,0]}]}]}]}});"#.replace("NAME", name)).unwrap();
    }
    std::fs::write(root.join("content/pair.ts"), r#"import {file,ref} from '@origingame/engine/author';
        export default file.animgraph({bindings:[{name:'a',source:ref('base/a'),clip:'reach'},{name:'b',source:ref('base/b'),clip:'reach'}],
          motions:{a:{kind:'clip',clip:'a'},b:{kind:'clip',clip:'b'}},layers:[{name:'body',entry:'a',states:[{name:'a',motion:'a'},{name:'b',motion:'b'}]}]});"#).unwrap();
    // The same 20 cm spine, expressed in metres, centimetres and larger units.
    for unit in [1.0, 0.01, 10.0] {
        rig("a", 0.2 / unit, unit);
        rig("b", 0.2009 / unit, unit);
        let report = cook_project(&root, &CookOptions::default()).unwrap();
        assert!(report.ok(), "unit {unit}: {:?}", report.errors());
        for length in [0.2011, 0.225] {
            rig("b", length / unit, unit);
            let errors = cook_project(&root, &CookOptions::default())
                .unwrap()
                .errors()
                .join(" ");
            assert!(
                errors.contains("'spine_01'") && errors.contains("animation.libraries"),
                "unit {unit}, length {length}: {errors}"
            );
        }
    }
}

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

/// A person's own bone names and rest axes end with its import: the cooked
/// skeleton has the standard ones, what it draws stays where it was, and an
/// edited rig reaches everything made with it.
#[test]
fn a_person_imports_onto_the_standard_skeleton() {
    use og_anim::cooked::BundleAnim;
    let root = crate::temp::TempDir::new("standard-skeleton");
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
    std::fs::create_dir_all(root.join("assets")).unwrap();
    for (path, name) in [
        ("models/strider", "strider"),
        ("anims/humanoid-clips", "clips"),
    ] {
        std::fs::copy(
            fixture.join(format!("{path}.glb")),
            root.join(format!("assets/{name}.glb")),
        )
        .unwrap();
    }
    let import = |id: &str, name: &str, animation: &str| {
        write(
            &format!("content/{id}.ts"),
            &format!(
                "import {{file,ref}} from '@origingame/engine/author';export default file.import({{kind:'model',source:'assets/{name}.glb',{animation}}});"
            ),
        );
    };
    let walks = "libraries:[ref('base/clips')],mirrors:[{clip:'walk',name:'walkMirror'}]";
    import(
        "strider",
        "strider",
        &format!("relaxSkin:true,animation:{{rig:ref('cast/rigs/hero'),{walks}}}"),
    );
    import("clips", "clips", "");
    // A scheme none of the names follow finds nobody, so the file stays as it is.
    write(
        "content/nobody.ts",
        "import {file} from '@origingame/engine/author';export default file.rig({scheme:'vrm'});",
    );
    import(
        "strider-raw",
        "strider",
        "animation:{rig:ref('base/nobody')}",
    );
    import(
        "clips-raw",
        "clips",
        "animation:{rig:ref('base/nobody'),compress:false}",
    );
    import("clips-exact", "clips", "animation:{compress:false}");
    let declaration = "import {file} from '@origingame/engine/author';\nexport default file.rig({scheme:'mixamo',bones:{hips:'mixamorig:Hips',leftToes:null}});";
    write("modules/cast/content/rigs/hero.ts", declaration);
    let options = CookOptions::default();
    let cook = || {
        let report = cook_project(&root, &options).unwrap();
        assert!(report.ok(), "{:?}", report.errors());
        (
            report.to_markdown(),
            Bundle::open(&root.join("cooked")).unwrap(),
        )
    };
    let (markdown, bundle) = cook();
    let draft = markdown
        .lines()
        .find(|line| line.contains("rig draft:") && line.contains("strider"))
        .unwrap_or_else(|| panic!("{markdown}"));
    assert!(draft.contains(r#""hips":"mixamorig:Hips""#) && draft.contains(r#""leftToes":null"#));

    let anim = |id: &str| bundle.load_animation(id).unwrap();
    let level = |s: &og_anim::SkeletonAsset, node: u32| {
        let q = s.model_space(&s.rest_pose())[node as usize].rotation;
        q.angle_between(og_core::glam::Quat::IDENTITY) < 1e-3
    };
    let mut turned = false;
    for (standard, raw) in [
        ("base/strider", "base/strider-raw"),
        ("base/clips-exact", "base/clips-raw"),
    ] {
        let (new, old) = (anim(standard), anim(raw));
        let map = og_anim::HumanoidMap::standard(&new.skeleton).unwrap();
        assert!(og_anim::HumanoidMap::standard(&old.skeleton).is_none());
        for (bone, name) in map.bones(&new.skeleton) {
            assert_eq!(bone, name);
            let node = map.node(bone).unwrap();
            assert!(level(&new.skeleton, node), "{standard} {bone}");
            turned |= !level(&old.skeleton, node);
        }
        // Points on every joint's skin, or its own axes, are where they were.
        let drawn =
            |a: &og_anim::cooked::CookedAnimation, clip: Option<&og_anim::ClipAsset>, t: f32| {
                let s = &a.skeleton;
                let mut p = og_anim::Pose::rest(s);
                if let Some(clip) = clip {
                    og_anim::sample(s, clip, &og_anim::bind(s, clip), t, og_anim::NONE, &mut p);
                }
                let world = s.model_matrices(&p.nodes);
                let mut points: Vec<_> = world.iter().map(|m| m.w_axis.truncate()).collect();
                for skin in &s.skins {
                    for (joint, bind) in skin.joints.iter().zip(&skin.inverse_bind) {
                        let m = world[*joint as usize] * *bind;
                        points.extend(
                            [og_core::glam::Vec3::X, og_core::glam::Vec3::Y]
                                .map(|p| m.transform_point3(p)),
                        );
                    }
                }
                points
            };
        let same = |a: Vec<og_core::glam::Vec3>, b: Vec<og_core::glam::Vec3>, what: &str| {
            assert_eq!(a.len(), b.len());
            for (i, (a, b)) in a.iter().zip(&b).enumerate() {
                assert!(
                    a.distance(*b) < 1e-3,
                    "{standard} {what}: point {i} at {a}, was {b}"
                );
            }
        };
        same(drawn(&new, None, 0.0), drawn(&old, None, 0.0), "rest");
        for clip in &old.clips {
            for k in 0..5 {
                let t = clip.duration * k as f32 / 4.0;
                same(
                    drawn(&new, new.clip(&clip.name), t),
                    drawn(&old, Some(clip), t),
                    &clip.name,
                );
            }
        }
    }
    assert!(turned, "the fixtures stand with the world's axes already");

    let strider = anim("base/strider");
    assert!(strider.skeleton.node("leftToes").is_none());
    assert!(strider.clip("walk").is_some() && strider.clip("walkMirror").is_some());
    let model = |bundle: &Bundle| bundle.read("base/strider").unwrap().to_vec();
    let before = model(&bundle);
    assert_eq!(before, model(&cook().1), "a cook repeats itself");
    // A library-only change can alter the relaxed mesh before welding, even
    // though the character's file and settings have not changed.
    import("clips", "clips", "animation:{rate:17}");
    assert_ne!(before, model(&cook().1));
    import("clips", "clips", "");
    write(
        "modules/cast/content/rigs/hero.ts",
        &declaration.replace(",leftToes:null", ""),
    );
    let named = cook().1.load_animation("base/strider").unwrap().skeleton;
    assert!(named.node("leftToes").is_some(), "the old rig was reused");

    for (from, to, expected) in [
        ("'mixamo'", "'unknown'", "scheme"),
        ("leftToes:null", "tail:null", "tail"),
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
}
