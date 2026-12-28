use super::*;

/// Public TS cook/load contract: canonical refs, native fields and rejection
/// stay the same on a warm cook, including an imported source's physical ID.
#[test]
fn typed_motion_actions_resolve_refs_and_load_native_fields() {
    let root = crate::temp::TempDir::new("typed-reaction");
    crate::init_project(&root);
    let write = |file: &str, text: &str| {
        let path = root.join(file);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    };
    write(
        "assets/brace.gltf",
        r#"{"asset":{"version":"2.0"},"scene":0,"scenes":[{"nodes":[0]}],"nodes":[{"name":"Root"}]}"#,
    );
    crate::declare_import(&root, "brace", "model", "assets/brace.gltf");
    write(
        "content/human.ts",
        "import {file} from '@origingame/engine/author';export default file.rig({scheme:'auto'});",
    );
    let declaration = "import {file,ref} from '@origingame/engine/author';\nexport default file['motion-action']({source:ref('base/brace'),clip:'brace-右',rig:ref('base/human'),holdStart:0.375,holdEnd:1.625,hand:'right',handTarget:[0.125,-0.25,0.75]});";
    write("content/actions/brace.ts", declaration);
    write(
        "content/actions/plain.ts",
        "import {file,ref} from '@origingame/engine/author';export default file['motion-action']({source:ref('base/brace'),clip:'idle',holdEnd:0.75});",
    );
    let options = CookOptions::default();
    let mut previous = None;
    for _ in 0..2 {
        let report = cook_project(&root, &options).unwrap();
        assert!(report.ok(), "{:?}", report.errors());
        let bundle = Bundle::open(&root.join("cooked")).unwrap();
        let bytes = bundle.read("base/actions/brace").unwrap();
        let action = bundle.motion_action("base/actions/brace", &bytes).unwrap();
        assert_eq!(
            (
                action.source.as_str(),
                action.rig.as_str(),
                action.clip.as_str()
            ),
            ("base/brace", "base/human", "brace-右")
        );
        assert_eq!((action.hold_start, action.hold_end), (0.375, 1.625));
        assert_eq!(action.hand, "right");
        assert_eq!(action.hand_target, [0.125, -0.25, 0.75]);
        let plain = bundle.read("base/actions/plain").unwrap();
        let plain = bundle.motion_action("base/actions/plain", &plain).unwrap();
        assert_eq!((plain.hold_start, plain.hold_end), (0.0, 0.75));
        assert!(plain.rig.is_empty() && plain.hand.is_empty());
        assert_eq!(plain.hand_target, [0.0; 3]);
        if let Some(previous) = &previous {
            assert_eq!(previous, &bytes.to_vec());
        }
        previous = Some(bytes.to_vec());
    }
    for (from, to, expected) in [
        ("holdEnd:1.625", "holdEnd:0.375", "holdStart < holdEnd"),
        ("base/brace", "base/missing", "base/missing"),
        ("base/brace", "base/human", "model"),
    ] {
        write("content/actions/brace.ts", &declaration.replace(from, to));
        let error = match cook_project(&root, &options) {
            Err(e) => e.to_string(),
            Ok(report) => format!("{:?}", report.errors()),
        };
        assert!(error.contains(expected), "{error}");
        assert!(error.contains("content/actions/brace.ts:2"), "{error}");
    }
    write("content/actions/brace.ts", declaration);
    write(
        "assets/old.ogt",
        "type motion-action\n---\nsource \"brace.gltf\"\nclip \"brace\"\nholdEnd 1\n",
    );
    let report = cook_project(&root, &options).unwrap();
    assert!(!report.ok(), "old motion-action author entry was accepted");
}

/// A model names a move and its cook solves the move on the model's own
/// skeleton: the clip puts the weapon's node where each tick's keys say,
/// carries the cues as markers, and is cooked again when the move changes.
#[test]
fn a_model_cooks_the_moves_it_names_onto_its_skeleton() {
    use og_anim::cooked::BundleAnim;
    use og_core::glam::{Quat, Vec3};
    let root = crate::temp::TempDir::new("typed-move");
    crate::init_project(&root);
    let write = |file: &str, text: &str| {
        let path = root.join(file);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    };
    let fixture =
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../tests/fixtures/motion/assets");
    std::fs::create_dir_all(root.join("assets/models")).unwrap();
    std::fs::copy(
        fixture.join("models/strider.glb"),
        root.join("assets/models/strider.glb"),
    )
    .unwrap();
    let model = |animation: &str| {
        format!(
            "import {{file,ref}} from '@origingame/engine/author';export default file.import({{kind:'model',source:'assets/models/strider.glb'{animation}}});"
        )
    };
    write("content/models/strider.ts", &model(""));
    let options = CookOptions::default();
    let skeleton = || {
        let report = cook_project(&root, &options).unwrap();
        assert!(report.ok(), "{:?}", report.errors());
        let bundle = Bundle::open(&root.join("cooked")).unwrap();
        (
            report,
            bundle.load_animation("base/models/strider").unwrap(),
        )
    };
    // Where the right arm can reach, read off the model as it cooks.
    let (_, plain) = skeleton();
    assert!(plain.clip("Cut").is_none());
    let s = &plain.skeleton;
    let rest = s.model_space(&s.rest_pose());
    let hand = s.node("mixamorig:RightHand").unwrap();
    let shoulder = rest[s.node("mixamorig:RightArm").unwrap() as usize].translation;
    let reach = rest[hand as usize].translation.distance(shoulder);
    let from = shoulder + Vec3::new(-0.3, -0.4, 0.9).normalize() * (0.6 * reach);
    let to = shoulder + Vec3::new(0.4, 0.1, 0.8).normalize() * (0.8 * reach);
    let turned = Quat::from_axis_angle(Vec3::new(0.3, 1.0, -0.2).normalize(), 1.2);
    let numbers = |v: &[f32]| format!("{v:?}");
    let declaration = |to: Vec3, node: &str, last: u32| {
        format!(
            "import {{file}} from '@origingame/engine/author';\nexport default file.move({{name:'Cut',ticks:30,limits:false,assist:{{torso:0,balance:0,timing:0}},\nweapon:{{node:'{node}',position:{{keys:[{{tick:0,values:{}}},{{tick:{last},values:{}}}]}},rotation:{{keys:[{{tick:0,values:[0,0,0,1]}},{{tick:30,values:{}}}]}}}},\ncues:[{{tick:12,name:'hit'}}]}});",
            numbers(&from.to_array()),
            numbers(&to.to_array()),
            numbers(&turned.to_array()),
        )
    };
    write(
        "content/moves/cut.ts",
        &declaration(to, "mixamorig:RightHand", 30),
    );
    write(
        "content/models/strider.ts",
        &model(",animation:{moves:[ref('base/moves/cut')]}"),
    );
    let track = |anim: &og_anim::cooked::CookedAnimation| {
        let s = &anim.skeleton;
        let map = og_anim::HumanoidMap::detect(s);
        let clip = anim.clip("Cut").expect("the move's clip");
        assert_eq!(clip.duration, 0.5);
        let events: Vec<_> = clip
            .events
            .iter()
            .map(|e| (e.name.as_str(), e.time))
            .collect();
        assert_eq!(events, [("hit", 0.2)]);
        og_anim::track_move(s, clip, &og_anim::MoveProbe::humanoid(&map, hand, 0))
    };
    let (report, solved) = skeleton();
    let markdown = report.to_markdown();
    assert!(
        markdown
            .contains("move 'base/moves/cut': clip 'Cut' solved (30 ticks, every goal reached)"),
        "{markdown}"
    );
    let ticks = track(&solved).ticks;
    assert_eq!(ticks.len(), 31);
    for (k, tick) in ticks.iter().enumerate() {
        let u = k as f32 / 30.0;
        let asked = from + (to - from) * u;
        assert!(
            tick.hand.distance(asked) < 1e-3 * reach,
            "tick {k}: {} is not {asked}",
            tick.hand
        );
    }
    assert!(ticks[0].hand_rotation.angle_between(Quat::IDENTITY) < 1e-3);
    assert!(ticks[30].hand_rotation.angle_between(turned) < 1e-3);
    // Half way along the shortest arc at the middle tick.
    assert!((ticks[15].hand_rotation.angle_between(turned) - 0.6).abs() < 1e-3);
    let (grip, reference) = og_cook::cook::anim::authored_grip(&root, "base/models/strider", "Cut")
        .unwrap()
        .unwrap();
    assert_eq!(grip, "mixamorig:RightHand");
    assert_eq!(reference.len(), ticks.len());
    assert!((reference[15].angle_between(turned) - 0.6).abs() < 1e-3);

    // Keys without tangents run smooth. A hold stays held and the hand
    // eases out of it into the next key without passing either: the cubic
    // that is flat at both ends, 2/27 of the way a sixth of the time in.
    let along = |keys: &[(u32, f32)]| {
        let keys: Vec<String> = keys
            .iter()
            .map(|&(tick, s)| {
                let at = (from + (to - from) * s).to_array();
                format!("{{tick:{tick},values:{}}}", numbers(&at))
            })
            .collect();
        format!(
            "import {{file}} from '@origingame/engine/author';\nexport default file.move({{name:'Cut',ticks:30,\nweapon:{{node:'mixamorig:RightHand',position:{{keys:[{}]}},rotation:{{keys:[{{tick:0,values:[0,0,0,1]}}]}}}},\ncues:[{{tick:12,name:'hit'}}]}});",
            keys.join(",")
        )
    };
    let way = |anim: &og_anim::cooked::CookedAnimation| -> Vec<f32> {
        let line = to - from;
        track(anim)
            .ticks
            .iter()
            .map(|t| {
                let s = (t.hand - from).dot(line) / line.length_squared();
                assert!(t.hand.distance(from + line * s) < 1e-3 * reach);
                s
            })
            .collect()
    };
    write(
        "content/moves/cut.ts",
        &along(&[(0, 0.0), (10, 0.0), (16, 1.0), (30, 1.0)]),
    );
    let (_, swing) = skeleton();
    let s = way(&swing);
    assert!(s[..=10].iter().all(|s| s.abs() < 1e-3), "{s:?}");
    // Before the grip leaves its hold the pelvis has already turned
    // against the torso. Compare model frames, not parent-local rotations.
    let skeleton_asset = &swing.skeleton;
    let map = og_anim::HumanoidMap::detect(skeleton_asset);
    let clip = swing.clip("Cut").unwrap();
    let binding = og_anim::bind(skeleton_asset, clip);
    let frame = |tick: f32| {
        let mut pose = og_anim::Pose::rest(skeleton_asset);
        og_anim::sample(
            skeleton_asset,
            clip,
            &binding,
            tick / 60.,
            og_anim::NONE,
            &mut pose,
        );
        skeleton_asset.model_space(&pose.nodes)
    };
    let (start, ready) = (frame(0.), frame(9.));
    let turn = |bone| {
        let i = map.node(bone).unwrap() as usize;
        (ready[i].rotation * start[i].rotation.conjugate() * Vec3::Z).x
    };
    assert!(turn("hips") < -0.01 && turn("spine") > 0.01);
    assert!(s[16..].iter().all(|s| (s - 1.0).abs() < 1e-3), "{s:?}");
    assert!((s[11] - 2.0 / 27.0).abs() < 2e-3, "{s:?}");
    assert!((s[13] - 0.5).abs() < 2e-3, "{s:?}");
    // Through a key between two others the hand keeps its speed where
    // straight runs would halve it, and it never turns back.
    write(
        "content/moves/cut.ts",
        &along(&[(0, 0.0), (10, 0.5), (30, 1.0)]),
    );
    let s = way(&skeleton().1);
    assert!((s[10] - 0.5).abs() < 1e-3, "{s:?}");
    assert!(s.windows(2).all(|w| w[1] > w[0] - 1e-4), "{s:?}");
    let (before, after) = (s[10] - s[9], s[11] - s[10]);
    assert!((before - after).abs() < 0.1 * before, "{before} {after}");

    // The move is an input of the model's clips: a warm cook follows it.
    let nearer = shoulder + Vec3::new(0.4, 0.1, 0.8).normalize() * (0.5 * reach);
    write(
        "content/moves/cut.ts",
        &declaration(nearer, "mixamorig:RightHand", 30),
    );
    let (_, changed) = skeleton();
    assert!(track(&changed).ticks[30].hand.distance(nearer) < 1e-3 * reach);

    // Out of reach is a warning of the cook, not a failure, and a warm cook
    // that solves nothing says it again.
    assert!(report.warnings.iter().all(|w| !w.contains("move ")));
    let far = shoulder + Vec3::new(0.4, 0.1, 0.8).normalize() * (1.5 * reach);
    write(
        "content/moves/cut.ts",
        &declaration(far, "mixamorig:RightHand", 30),
    );
    let short = format!(
        "move 'base/moves/cut': clip 'Cut' is out of reach by weapon {:.1} mm at tick 30",
        0.5 * reach * 1e3
    );
    for _ in 0..2 {
        let (report, _) = skeleton();
        let said = report.warnings.iter().filter(|w| w.contains(&short));
        assert_eq!(said.count(), 1, "{short}\n{:?}", report.warnings);
    }

    // A free wrist, without a weapon or authored body keys, reaches below
    // the standing arm's reach while the stance feet stay planted.
    let low = shoulder + Vec3::new(0., -1.2, 0.45) * reach;
    write(
        "content/moves/cut.ts",
        &format!(
            "import {{file}} from '@origingame/engine/author';export default file.move({{name:'Lift',ticks:30,hands:{{right:{{keys:[{{tick:0,values:{:?}}},{{tick:30,values:{:?}}}]}}}}}});",
            from.to_array(),
            low.to_array()
        ),
    );
    let (_, lift) = skeleton();
    let s = &lift.skeleton;
    let map = og_anim::HumanoidMap::detect(s);
    let result = og_anim::track_move(
        s,
        lift.clip("Lift").unwrap(),
        &og_anim::MoveProbe::humanoid(&map, hand, 0),
    );
    assert!(result.ticks[30].hand.distance(low) < 1e-3 * reach);
    for (i, name) in ["leftFoot", "rightFoot"].into_iter().enumerate() {
        let planted = rest[map.node(name).unwrap() as usize].translation;
        assert!(
            result
                .ticks
                .iter()
                .all(|t| t.feet[i].distance(planted) < 1e-3 * reach)
        );
    }

    for (text, expected) in [
        (
            declaration(to, "mixamorig:Nope", 30),
            "node 'mixamorig:Nope'",
        ),
        (
            declaration(to, "mixamorig:Spine", 30),
            "is not under a hand",
        ),
        (declaration(to, "mixamorig:RightHand", 31), "end by tick 30"),
    ] {
        write("content/moves/cut.ts", &text);
        let error = match cook_project(&root, &options) {
            Err(e) => e.to_string(),
            Ok(report) => format!("{:?}", report.errors()),
        };
        assert!(error.contains(expected), "{error}");
        assert!(error.contains("content/moves/cut.ts"), "{error}");
    }
}
