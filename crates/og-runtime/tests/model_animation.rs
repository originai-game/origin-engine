//! A cooked rigid-node animation must reach the host's submitted instances,
//! not only the simulation pose queried by og.anim.
use super::fetched::Fetched;
use og_render::{RenderScene, RgbaImage};
use og_runtime::*;
use serde_json::{Value, json};
use std::{cell::RefCell, rc::Rc};

struct Recorder(Rc<RefCell<Vec<og_core::glam::Mat4>>>);
impl RenderBackend for Recorder {
    fn tier(&self) -> String {
        "none".into()
    }
    fn size(&self) -> (u32, u32) {
        (320, 180)
    }
    fn render(&mut self, scene: &RenderScene) -> Result<(), String> {
        *self.0.borrow_mut() = scene
            .objects
            .instances
            .iter()
            .map(|i| i.transform)
            .chain(scene.objects.skinned_instances.iter().map(|i| {
                let palette = i
                    .deformed
                    .and_then(|d| scene.objects.deformed_vertices[d as usize].garment.as_ref())
                    .map_or(
                        &scene.objects.joint_palettes[i.palette as usize].matrices,
                        |g| &g.palette,
                    );
                i.transform * palette[0]
            }))
            .collect();
        Ok(())
    }
    fn capture(&mut self, _: &RenderScene, _: u32, _: u32) -> Option<RgbaImage> {
        None
    }
}

#[test]
fn cooked_rigid_node_keys_move_the_drawn_model() {
    let root = std::path::PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
        .join(format!("rigid-node-animation-{}", std::process::id()));
    crate::init_project(&root);
    std::fs::create_dir_all(root.join("content")).unwrap();
    std::fs::write(
        root.join("content/panel.ts"),
        r#"import {file} from '@origingame/engine/author';
export default file.model({kind:'geometry',desc:{conform:'off',items:[
 {name:'root',input:{kind:'pivot',desc:{transform:{position:[1,3,0]}}}},
 {name:'panel',input:{kind:'part',desc:{pivot:'root',geometry:{kind:'boxGeometry',desc:{width:1,height:2,depth:0.5}}}}}
],options:{animation:{clips:[{name:'open',channels:[
 {node:'panel',path:'translation',keys:[{time:0,values:[0,0,0]},{time:0.5,values:[2,1,0]}]},
 {node:'panel',path:'rotation',keys:[{time:0,values:[0,0,0,1]},{time:0.5,values:[0,0,0.70710678,0.70710678]}]}
]}]}}}});"#,
    ).unwrap();
    let cooked = og_cook::cook_project(&root, &og_cook::CookOptions::default()).unwrap();
    assert!(cooked.ok(), "{:?}", cooked.errors());
    set_hooks(Rc::new(Fetched::default()));
    og_host_begin_bundle();
    let game = og_game_game(Some(&wire::encode_value(&wire::WireValue::from(
        json!({"seed": 1}),
    ))));
    let engine = og_engine_create(
        game,
        &wire::encode_value(&wire::WireValue::from(json!({"root": root}))),
    )
    .unwrap();
    let drawn = Rc::new(RefCell::new(Vec::new()));
    set_render_backend(engine, Some(Box::new(Recorder(drawn.clone())))).unwrap();
    let model = og_load_gltf(engine, "base/panel".into(), None).unwrap();
    let animation = og_load_animation(engine, "base/panel".into()).unwrap();
    let entity = og_world_spawn(
        engine,
        Some(&wire::encode_value(&wire::WireValue::from(
            json!({"position":{"x":5,"y":2,"z":0}}),
        ))),
    )
    .unwrap() as f64;
    for (component, fields) in [
        ("og.Model", json!({"asset": model})),
        ("og.Skeleton", json!({"asset": animation.skeleton})),
        (
            "og.AnimationPlayer",
            json!({"clip": animation.clips[0].clip, "loop":false,"fade":0}),
        ),
    ] {
        og_world_insert(
            engine,
            entity,
            component.into(),
            Some(&wire::encode_value(&wire::WireValue::from(fields))),
        )
        .unwrap();
    }
    assert!(og_engine_advance(engine, 12).ok);
    let checkpoint = og_world_snapshot(engine, None).unwrap();
    for _ in 0..23 {
        assert!(og_engine_advance(engine, 1).ok);
        assert!(og_engine_frame(engine, 0.0).ok);
    }
    let rendered = drawn.borrow().clone();
    let hash = || {
        let wire::DumpResult::World(world) = og_engine_probe_dump(engine, None).unwrap() else {
            panic!("expected a world dump");
        };
        world.hash
    };
    let end = hash();
    og_world_restore(engine, checkpoint, None).unwrap();
    assert!(og_engine_advance(engine, 23).ok);
    assert!(og_engine_frame(engine, 0.0).ok);
    assert_eq!(hash(), end);
    assert_eq!(*drawn.borrow(), rendered);
    let matrices = drawn.borrow();
    assert_eq!(matrices.len(), 1);
    let m = matrices[0];
    assert!(
        (m.w_axis.x - 8.0).abs() < 0.001 && (m.w_axis.y - 6.0).abs() < 0.001,
        "{m:?}"
    );
    assert!(
        m.x_axis.x.abs() < 0.001 && (m.x_axis.y - 1.0).abs() < 0.001,
        "{m:?}"
    );
    drop(matrices);
    #[cfg(not(feature = "publish"))]
    {
        // A running, paused-at-end player must use revised keys without
        // another spawn, load or command. A bad edit keeps the same player.
        let file = root.join("content/panel.ts");
        let old = std::fs::read_to_string(&file).unwrap();
        let edit = |source: &str| {
            std::fs::write(&file, source).unwrap();
            let report = og_cook::cook_project(&root, &og_cook::CookOptions::default()).unwrap();
            assert!(report.ok(), "{:?}", report.errors());
            let before = hash();
            let refresh = dev_refresh(engine).unwrap();
            assert_eq!(hash(), before);
            assert!(og_engine_advance(engine, 1).ok);
            assert!(og_engine_frame(engine, 0.0).ok);
            refresh.warnings
        };
        let changed = old.replace("[2,1,0]", "[4,1,0]");
        let warning = edit(&changed);
        assert!(warning.is_empty(), "{warning:?}");
        assert!((drawn.borrow()[0].w_axis.x - 10.0).abs() < 0.001);
        let current = og_load_animation(engine, "base/panel".into()).unwrap();
        assert_eq!(animation.skeleton, current.skeleton);
        assert_eq!(animation.clips[0].clip, current.clips[0].clip);
        let warning = edit(&old.replace("name:'open'", "name:'close'"));
        assert!(
            warning.iter().any(|e| e.contains("missing clip")),
            "{warning:?}"
        );
        assert!((drawn.borrow()[0].w_axis.x - 10.0).abs() < 0.001);
        assert!(edit(&old).is_empty());
        assert!((drawn.borrow()[0].w_axis.x - 8.0).abs() < 0.001);
    }
    assert!(og_engine_destroy(engine));
    std::fs::remove_dir_all(root).unwrap();
}

/// The animation/physics boundary: desired root travel must be reported,
/// swept, consumed once, and replayed exactly after a restore.
#[test]
fn controller_root_motion_stops_at_a_wall_and_restores() {
    use og_anim::{
        AnimationPlayer, Channel, ChannelPath, ClipAsset, NONE, ROOT_MOTION_PLANAR, Skeleton,
        SkeletonAsset, SkeletonNode, Trs,
    };
    use og_core::glam::Vec3;
    use og_ecs::transform::Transform;
    use og_ecs::{World, WorldDesc};
    use og_physics::{CharacterController, Collider, Physics};
    let mut w = World::new(&WorldDesc {
        tick_rate: 60,
        seed: 8,
    })
    .unwrap();
    let anim = og_anim::install(&mut w).unwrap();
    let physics = og_physics::install(
        &mut w,
        Physics {
            gravity: Vec3::ZERO,
            ..Default::default()
        },
    )
    .unwrap();
    connect_animation_physics(&mut w, &anim, physics, None).unwrap();
    anim.add_skeleton(
        1,
        SkeletonAsset {
            nodes: vec![SkeletonNode {
                name: "root".into(),
                parent: NONE,
                rest: Trs::default(),
                mesh: NONE,
            }],
            ..Default::default()
        },
    )
    .unwrap();
    anim.add_clip(
        2,
        ClipAsset {
            name: "move".into(),
            duration: 1.0,
            rate: 1.0,
            source_rate: 1.0,
            placement: Default::default(),
            frames: 2,
            channels: vec![Channel {
                node: 0,
                node_name: "root".into(),
                path: ChannelPath::Translation,
                step: false,
                lanes: 3,
                samples: vec![0.0, 0.0, 0.0, 0.0, 0.0, 1.2].into(),
            }],
            events: vec![],
        },
    )
    .unwrap();
    let wall = w
        .spawn((
            Transform::at(Vec3::new(0.0, 1.0, 1.5)),
            Collider::cuboid(Vec3::new(4.0, 4.0, 0.2)),
        ))
        .unwrap();
    let actor = w
        .spawn((
            Transform::default(),
            Skeleton {
                asset: 1,
                root_motion: ROOT_MOTION_PLANAR,
                root_motion_mode: 1,
                ..Default::default()
            },
            AnimationPlayer::new(2),
            Collider::capsule(0.3, 0.8),
            CharacterController {
                gravity_scale: 0.0,
                ..Default::default()
            },
        ))
        .unwrap();
    let mut requested = 0.0;
    for _ in 0..120 {
        w.step().unwrap();
        requested += w.get::<Skeleton>(actor).unwrap().root_delta.z;
        assert_eq!(
            w.get::<CharacterController>(actor).unwrap().root_delta,
            Vec3::ZERO
        );
    }
    let stopped = w.get::<Transform>(actor).unwrap().position.z;
    assert!(
        requested > 2.0 && stopped > 0.9 && stopped < 1.12,
        "requested {requested}, swept to {stopped}"
    );
    let checkpoint = w.snapshot();
    for _ in 0..30 {
        w.step().unwrap();
    }
    let end = w.snapshot();
    w.restore(&checkpoint).unwrap();
    for _ in 0..30 {
        w.step().unwrap();
    }
    assert_eq!(w.snapshot(), end);
    w.despawn(wall).unwrap();
    for _ in 0..60 {
        w.step().unwrap();
    }
    assert!(
        w.get::<Transform>(actor).unwrap().position.z > stopped + 0.8,
        "motion resumes after the obstruction is removed"
    );
}

/// What is attached by a bone's name is drawn where what is attached by its
/// index is, between the ticks a skeleton is posed on too, and as large.
#[test]
fn a_named_bone_attachment_is_drawn_on_its_bone_while_the_pose_is_held() {
    let root = super::temp::TempDir::new("named-socket");
    crate::init_project(&root);
    std::fs::create_dir_all(root.join("content")).unwrap();
    std::fs::write(
        root.join("content/arm.ts"),
        r#"import {file} from '@origingame/engine/author';
export default file.model({kind:'geometry',desc:{conform:'off',items:[
 {name:'root',input:{kind:'pivot',desc:{transform:{position:[1,3,0],scale:[2,2,2]}}}},
 {name:'hand',input:{kind:'part',desc:{pivot:'root',geometry:{kind:'boxGeometry',desc:{width:1,height:1,depth:1}}}}}
],options:{animation:{clips:[{name:'reach',channels:[
 {node:'hand',path:'translation',keys:[{time:0,values:[0,1,0]},{time:1,values:[4,1,0]}]}
]}]}}}});"#,
    )
    .unwrap();
    let cooked = og_cook::cook_project(&root, &og_cook::CookOptions::default()).unwrap();
    assert!(cooked.ok(), "{:?}", cooked.errors());
    set_hooks(Rc::new(Fetched::default()));
    og_host_begin_bundle();
    let encode = |v: Value| wire::encode_value(&wire::WireValue::from(v));
    let game = og_game_game(Some(&encode(json!({"seed": 1}))));
    let engine = og_engine_create(game, &encode(json!({"root": &*root}))).unwrap();
    let drawn = Rc::new(RefCell::new(Vec::new()));
    set_render_backend(engine, Some(Box::new(Recorder(drawn.clone())))).unwrap();
    let model = og_load_gltf(engine, "base/arm".into(), None).unwrap();
    let arm = og_load_animation(engine, "base/arm".into()).unwrap();
    let hand = arm.nodes.iter().position(|n| n == "hand").unwrap();
    assert_ne!(hand, 0);
    let spawn = |desc: Value, components: &[(&str, Value)]| {
        let e = og_world_spawn(engine, Some(&encode(desc))).unwrap() as f64;
        for (name, fields) in components {
            og_world_insert(engine, e, (*name).into(), Some(&encode(fields.clone()))).unwrap();
        }
        e
    };
    let clip = json!({"clip": arm.clips[0].clip, "loop": false, "fade": 0});
    let body = spawn(
        json!({}),
        &[
            (
                "og.Skeleton",
                json!({"asset": arm.skeleton, "updateEvery": 4}),
            ),
            ("og.AnimationPlayer", clip),
        ],
    );
    for socket in [json!({"bone": "hand"}), json!({"node": hand})] {
        spawn(
            json!({"parent": body}),
            &[
                ("og.BoneAttachment", socket),
                ("og.Model", json!({"asset": model})),
            ],
        );
    }
    assert!(og_engine_advance(engine, 12).ok);
    let half = 500.0 / 60.0;
    let mut reached = f32::MIN;
    for frame in 0..16 {
        assert!(og_engine_frame(engine, half).ok);
        if frame % 2 == 1 {
            continue;
        }
        let both = drawn.borrow();
        let [named, indexed] = both[..] else {
            panic!("{} drawn", both.len());
        };
        assert!(named.abs_diff_eq(indexed, 1e-5), "{named} is not {indexed}");
        // The model's own scale, not its bone's too.
        assert!((named.x_axis.length() - 2.0).abs() < 1e-5, "{named}");
        assert!(named.w_axis.x > reached, "{named} went back to {reached}");
        reached = named.w_axis.x;
    }
    assert!(og_engine_destroy(engine));
}

/// A bone attachment on a ragdolled body rides on the simulation's bodies:
/// a hand's child lies where the fallen hips put the hand, not where the
/// animation held it, and replays the same through a restore.
#[test]
fn a_bone_attachment_follows_its_ragdoll() {
    use og_anim::{BoneAttachment, NONE, Skeleton, SkeletonAsset, SkeletonNode, Skin, Trs};
    use og_core::glam::{Mat4, Quat, Vec3};
    use og_ecs::transform::{Parent, Transform};
    use og_ecs::{World, WorldDesc};
    use og_physics::{Collider, Physics, Ragdoll, RagdollBone, RagdollRig};
    let mut w = World::new(&WorldDesc {
        tick_rate: 60,
        seed: 3,
    })
    .unwrap();
    let anim = og_anim::install(&mut w).unwrap();
    let physics = og_physics::install(&mut w, Physics::default()).unwrap();
    connect_animation_physics(&mut w, &anim, physics.clone(), None).unwrap();
    // Hips a metre up; the hand 0.6 m out to the side of them.
    let node = |name: &str, parent: u32, at: Vec3| SkeletonNode {
        name: name.into(),
        parent,
        rest: Trs {
            translation: at,
            ..Trs::default()
        },
        mesh: NONE,
    };
    anim.add_skeleton(
        1,
        SkeletonAsset {
            nodes: vec![
                node("hips", NONE, Vec3::new(0.0, 1.0, 0.0)),
                node("hand", 0, Vec3::new(0.6, 0.0, 0.0)),
            ],
            skins: vec![Skin {
                name: "body".into(),
                joints: vec![0, 1],
                inverse_bind: vec![Mat4::IDENTITY; 2],
            }],
            ..Default::default()
        },
    )
    .unwrap();
    w.spawn((
        Transform::at(Vec3::new(0.0, -0.5, 0.0)),
        Collider::cuboid(Vec3::new(10.0, 1.0, 10.0)),
    ))
    .unwrap();
    let body = w
        .spawn((
            Transform::default(),
            Skeleton {
                asset: 1,
                ..Default::default()
            },
            Ragdoll {
                weight: 1.0,
                blend_time: 0.0,
                bone_mask: og_core::List::from_slice(&[0]).unwrap(),
                layers: 1,
                mask: u32::MAX,
                ..Ragdoll::default()
            },
        ))
        .unwrap();
    physics
        .set_ragdoll_rig(
            body,
            RagdollRig {
                bones: vec![RagdollBone {
                    parent: None,
                    rest: (Vec3::new(0.0, 1.0, 0.0), Quat::IDENTITY),
                    length: 0.6,
                    axis: Vec3::X,
                    ..Default::default()
                }],
                joints: vec![0],
            },
        )
        .unwrap();
    let held = w
        .spawn((
            Transform::default(),
            Parent {
                entity: body.to_bits(),
            },
            BoneAttachment {
                node: 1,
                ..Default::default()
            },
        ))
        .unwrap();
    for _ in 0..60 {
        w.step().unwrap();
    }
    let checkpoint = w.snapshot();
    for _ in 0..120 {
        w.step().unwrap();
    }
    let (p, q) = physics.ragdoll_pose(body).unwrap()[0];
    let hand = w.matrix_world(held).unwrap().w_axis.truncate();
    let expected = p + q * Vec3::new(0.6, 0.0, 0.0);
    assert!(p.y < 0.5, "the hips fell: {p}");
    assert!(
        hand.distance(expected) < 1e-3,
        "the hand's child at {hand}, its bone's body puts it at {expected}"
    );
    let end = w.snapshot();
    w.restore(&checkpoint).unwrap();
    for _ in 0..120 {
        w.step().unwrap();
    }
    assert_eq!(w.matrix_world(held).unwrap().w_axis.truncate(), hand);
    assert_eq!(w.snapshot(), end);
}

/// The host's reads, with a streaming group's pack held pending while
/// `hold` is set: a download that lands at a tick the test picks.
struct Held(Rc<std::cell::Cell<bool>>);
impl Hooks for Held {
    fn dispatch(&self, _: &Dispatch) -> Result<Value, String> {
        Ok(Value::Null)
    }
    fn read_asset(&self, path: &str) -> Fetch<Vec<u8>> {
        if self.0.get() && path.ends_with("stream/cast.ogb") {
            return Fetch::Pending;
        }
        Fetched::default().read_asset(path)
    }
}

/// The number of models a frame drew, rigid or skinned.
struct Counter(Rc<std::cell::Cell<usize>>);
impl RenderBackend for Counter {
    fn tier(&self) -> String {
        "none".into()
    }
    fn size(&self) -> (u32, u32) {
        (320, 180)
    }
    fn render(&mut self, scene: &RenderScene) -> Result<(), String> {
        self.0
            .set(scene.objects.instances.len() + scene.objects.skinned_instances.len());
        Ok(())
    }
    fn capture(&mut self, _: &RenderScene, _: u32, _: u32) -> Option<RgbaImage> {
        None
    }
}

#[test]
fn a_close_up_skips_the_coarse_mesh_but_a_normal_lod_change_still_fades() {
    let root = std::path::PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
        .join(format!("lod-close-up-{}", std::process::id()));
    crate::init_project(&root);
    std::fs::create_dir_all(root.join("assets")).unwrap();
    std::fs::create_dir_all(root.join("content")).unwrap();
    let bytes: Vec<_> = [-0.5f32, -0.5, 0., 0.5, -0.5, 0., 0., 0.5, 0.]
        .into_iter()
        .flat_map(f32::to_le_bytes)
        .collect();
    let source = json!({
        "asset":{"version":"2.0"}, "extensionsUsed":["MSFT_lod"],
        "buffers":[{"uri":"panel.bin","byteLength":bytes.len()}],
        "bufferViews":[{"buffer":0,"byteLength":bytes.len()}],
        "accessors":[{"bufferView":0,"componentType":5126,"count":3,"type":"VEC3","min":[-0.5,-0.5,0],"max":[0.5,0.5,0]}],
        "meshes":[{"primitives":[{"attributes":{"POSITION":0}}]},
                  {"primitives":[{"attributes":{"POSITION":0},"extras":{"ogLevelError":0.1}}]}],
        "nodes":[{"mesh":0,"extensions":{"MSFT_lod":{"ids":[1]}}},{"mesh":1}],
        "scenes":[{"nodes":[0]}], "scene":0
    });
    std::fs::write(root.join("assets/panel.bin"), bytes).unwrap();
    std::fs::write(root.join("assets/panel.gltf"), source.to_string()).unwrap();
    std::fs::write(root.join("content/panel.ts"),
        "import {file} from '@origingame/engine/author';export default file.import({kind:'model',source:'assets/panel.gltf'});").unwrap();
    let cooked = og_cook::cook_project(&root, &og_cook::CookOptions::default()).unwrap();
    assert!(cooked.ok(), "{:?}", cooked.errors());
    set_hooks(Rc::new(Fetched::default()));
    let encode = |v: Value| wire::encode_value(&wire::WireValue::from(v));
    og_host_begin_bundle();
    let game = og_game_game(Some(&encode(json!({"seed": 5}))));
    let engine = og_engine_create(game, &encode(json!({"root": root}))).unwrap();
    let drawn = Rc::new(std::cell::Cell::new(0));
    set_render_backend(engine, Some(Box::new(Counter(drawn.clone())))).unwrap();
    let model = og_load_gltf(engine, "base/panel".into(), None).unwrap();
    let entity = og_world_spawn(engine, None).unwrap() as f64;
    og_world_insert(
        engine,
        entity,
        "og.Model".into(),
        Some(&encode(json!({"asset":model}))),
    )
    .unwrap();
    let frame = |z: f32, ticks| {
        let camera = encode(json!({"position":{"x":0,"y":0,"z":z},"fov":90}));
        og_engine_write_resource(engine, "og.Camera".into(), &camera).unwrap();
        assert!(og_engine_advance(engine, ticks).ok);
        assert!(og_engine_frame(engine, 0.0).ok);
        drawn.get()
    };
    // At 180 pixels high and 90 degrees the old level's error projects
    // to 9 / (z - sqrt(0.5)) pixels at the near side of the panel.
    // Each step is shorter than a camera cut's, which fades nothing.
    assert_eq!(frame(13.5, 1), 1);
    assert_eq!(frame(4., 1), 1, "the close-up still draws both levels");
    assert_eq!(frame(13.5, 1), 2, "the close-up did not promote the mesh");
    assert_eq!(frame(13.5, 30), 1);
    assert_eq!(frame(7., 1), 2, "a normal promotion lost its fade");
    assert!(og_engine_destroy(engine));
    std::fs::remove_dir_all(root).unwrap();
}

/// The mesh an instance drew, with the level the cluster path is told
/// for it.
type Drawn = (og_render::MeshHandle, Option<u8>);

/// What each instance of a frame drew, in order.
struct Meshes(Rc<RefCell<Vec<Drawn>>>);
impl RenderBackend for Meshes {
    fn tier(&self) -> String {
        "none".into()
    }
    fn size(&self) -> (u32, u32) {
        (320, 180)
    }
    fn render(&mut self, scene: &RenderScene) -> Result<(), String> {
        let levels = &scene.objects.instance_levels;
        *self.0.borrow_mut() = scene
            .objects
            .instances
            .iter()
            .enumerate()
            .map(|(i, x)| (x.mesh, levels.get(i).copied()))
            .collect();
        Ok(())
    }
    fn capture(&mut self, _: &RenderScene, _: u32, _: u32) -> Option<RgbaImage> {
        None
    }
}

#[test]
fn a_part_draws_its_own_level_seen_from_where_it_stands() {
    let root = std::path::PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
        .join(format!("lod-parts-{}", std::process::id()));
    crate::init_project(&root);
    std::fs::create_dir_all(root.join("assets")).unwrap();
    std::fs::create_dir_all(root.join("content")).unwrap();
    let bytes: Vec<_> = [-0.5f32, -0.5, 0., 0.5, -0.5, 0., 0., 0.5, 0.]
        .into_iter()
        .flat_map(f32::to_le_bytes)
        .collect();
    // One panel at the origin and one 40 m along x, each with a coarse
    // level 0.1 m off, and a third at the origin whose coarse level is
    // 0.11 m off.
    let source = json!({
        "asset":{"version":"2.0"}, "extensionsUsed":["MSFT_lod"],
        "buffers":[{"uri":"panels.bin","byteLength":bytes.len()}],
        "bufferViews":[{"buffer":0,"byteLength":bytes.len()}],
        "accessors":[{"bufferView":0,"componentType":5126,"count":3,"type":"VEC3","min":[-0.5,-0.5,0],"max":[0.5,0.5,0]}],
        "meshes":[{"primitives":[{"attributes":{"POSITION":0}}]},
                  {"primitives":[{"attributes":{"POSITION":0},"extras":{"ogLevelError":0.1}}]},
                  {"primitives":[{"attributes":{"POSITION":0},"extras":{"ogLevelError":0.11}}]},
                  {"primitives":[{"attributes":{"POSITION":0}}]}],
        "nodes":[{"mesh":0,"extensions":{"MSFT_lod":{"ids":[2]}}},
                 {"mesh":0,"translation":[40,0,0],"extensions":{"MSFT_lod":{"ids":[2]}}},
                 {"mesh":1},
                 {"mesh":3,"extensions":{"MSFT_lod":{"ids":[4]}}},
                 {"mesh":2}],
        "scenes":[{"nodes":[0,1,3]}], "scene":0
    });
    std::fs::write(root.join("assets/panels.bin"), bytes).unwrap();
    std::fs::write(root.join("assets/panels.gltf"), source.to_string()).unwrap();
    std::fs::write(root.join("content/panels.ts"),
        "import {file} from '@origingame/engine/author';export default file.import({kind:'model',source:'assets/panels.gltf'});").unwrap();
    let cooked = og_cook::cook_project(&root, &og_cook::CookOptions::default()).unwrap();
    assert!(cooked.ok(), "{:?}", cooked.errors());
    set_hooks(Rc::new(Fetched::default()));
    let encode = |v: Value| wire::encode_value(&wire::WireValue::from(v));
    og_host_begin_bundle();
    let game = og_game_game(Some(&encode(json!({"seed": 5}))));
    let engine = og_engine_create(game, &encode(json!({"root": root}))).unwrap();
    let drawn = Rc::new(RefCell::new(Vec::new()));
    set_render_backend(engine, Some(Box::new(Meshes(drawn.clone())))).unwrap();
    let model = og_load_gltf(engine, "base/panels".into(), None).unwrap();
    let entity = og_world_spawn(engine, None).unwrap() as f64;
    og_world_insert(
        engine,
        entity,
        "og.Model".into(),
        Some(&encode(json!({"asset":model}))),
    )
    .unwrap();
    let frame = |x: f32, z: f32| {
        let camera = encode(json!({"position":{"x":x,"y":0,"z":z},"fov":90}));
        og_engine_write_resource(engine, "og.Camera".into(), &camera).unwrap();
        assert!(og_engine_advance(engine, 1).ok);
        assert!(og_engine_frame(engine, 0.0).ok);
        drawn.borrow().clone()
    };
    // At 180 pixels high and 90 degrees a level 0.1 m off shows 9 / d
    // pixels at d metres: from 200 m every panel draws its coarse level.
    let far = frame(20., 200.);
    assert_eq!(far.len(), 3);
    // Beside the first panel, inside the model's sphere: 3 pixels on
    // that panel, a quarter of one on the far one, which keeps its level.
    let near = frame(0., 3.);
    assert_eq!(near.len(), 3);
    assert_ne!(near[0], far[0], "the near panel kept its coarse level");
    assert_eq!(near[1], far[1], "the far panel left its coarse level");
    assert_ne!(near[2], far[2], "the near panel kept its coarse level");
    // 11.1 m from the two at the origin, which are flat, so that is how far
    // the nearest of their boxes lies too: 0.81 pixels on the first, which
    // turns to its coarse level, and 0.89 on the third, within the hysteresis
    // of a pixel, which waits. The sphere about them is 0.7 m nearer: from
    // there the first would wait as well.
    let between = frame(0., 11.1);
    assert_eq!(between[0], far[0], "the first panel waited for the third");
    assert_eq!(between.last(), near.last(), "the third panel turned early");
    assert!(og_engine_destroy(engine));
    std::fs::remove_dir_all(root).unwrap();
}

/// An XY triangle on one joint that turns 90 degrees about Y in one second.
pub(super) fn turning_triangle(root: &std::path::Path) {
    crate::init_project(root);
    std::fs::create_dir_all(root.join("assets")).unwrap();
    std::fs::create_dir_all(root.join("content")).unwrap();
    let mut bytes = Vec::new();
    let mut views = Vec::new();
    let mut push = |data: Vec<u8>| {
        views.push(json!({"buffer":0,"byteOffset":bytes.len(),"byteLength":data.len()}));
        bytes.extend(data);
    };
    let floats = |v: &[f32]| v.iter().flat_map(|f| f.to_le_bytes()).collect::<Vec<u8>>();
    push(floats(&[0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0, 0.0]));
    push([0u16; 12].iter().flat_map(|j| j.to_le_bytes()).collect());
    push(floats(&[1.0, 0.0, 0.0, 0.0].repeat(3)));
    push(floats(&[0.0, 1.0]));
    let half = std::f32::consts::FRAC_1_SQRT_2;
    push(floats(&[0.0, 0.0, 0.0, 1.0, 0.0, half, 0.0, half]));
    push(floats(&[0.0, 0.0, 4.0].repeat(3)));
    let source = json!({
        "asset":{"version":"2.0"}, "buffers":[{"uri":"body.bin","byteLength":bytes.len()}],
        "bufferViews":views,
        "accessors":[
            {"bufferView":0,"componentType":5126,"count":3,"type":"VEC3","min":[0,0,0],"max":[1,1,0]},
            {"bufferView":1,"componentType":5123,"count":3,"type":"VEC4"},
            {"bufferView":2,"componentType":5126,"count":3,"type":"VEC4"},
            {"bufferView":3,"componentType":5126,"count":2,"type":"SCALAR","min":[0],"max":[1]},
            {"bufferView":4,"componentType":5126,"count":2,"type":"VEC4"},
            {"bufferView":5,"componentType":5126,"count":3,"type":"VEC3","min":[0,0,4],"max":[0,0,4]}
        ],
        "meshes":[{"primitives":[{"attributes":{"POSITION":0,"JOINTS_0":1,"WEIGHTS_0":2},"targets":[{"POSITION":5}]}]}],
        "nodes":[{"name":"bone"}, {"mesh":0,"skin":0}],
        "skins":[{"joints":[0]}],
        "animations":[{"name":"turn","channels":[{"sampler":0,"target":{"node":0,"path":"rotation"}}],
            "samplers":[{"input":3,"output":4}]}],
        "scenes":[{"nodes":[0,1]}],"scene":0
    });
    std::fs::write(root.join("assets/body.bin"), &bytes).unwrap();
    std::fs::write(root.join("assets/body.gltf"), source.to_string()).unwrap();
    std::fs::write(
        root.join("content/body.ts"),
        "import {file} from '@origingame/engine/author';export default file.import({kind:'model',source:'assets/body.gltf'});",
    )
    .unwrap();
    std::fs::write(root.join("content/dust.ts"),
        "import {file} from '@origingame/engine/author';export default file.particles({shape:{kind:'mesh',mesh:'box'},rate:120,speed:[0,0],events:['birth']});").unwrap();
}

fn split_triangle(assets: &std::path::Path) -> (Value, Vec<u8>) {
    let mut doc: Value =
        serde_json::from_slice(&std::fs::read(assets.join("body.gltf")).unwrap()).unwrap();
    // A fourth vertex inside the triangle lies in the first corner's cell.
    let mut bytes = std::fs::read(assets.join("body.bin")).unwrap();
    for (view, extra) in [
        (0, vec![0.125f32, 0.25, 0.]),
        (1, vec![0.; 2]),
        (2, vec![1., 0., 0., 0.]),
        (5, vec![0., 0., 4.]),
    ] {
        let start = doc["bufferViews"][view]["byteOffset"].as_u64().unwrap() as usize;
        let len = doc["bufferViews"][view]["byteLength"].as_u64().unwrap() as usize;
        doc["bufferViews"][view]["byteOffset"] = json!(bytes.len());
        doc["bufferViews"][view]["byteLength"] = json!(len + 4 * extra.len());
        doc["accessors"][view]["count"] = json!(4);
        bytes.extend_from_within(start..start + len);
        bytes.extend(extra.into_iter().flat_map(f32::to_le_bytes));
    }
    doc["bufferViews"]
        .as_array_mut()
        .unwrap()
        .push(json!({"buffer":0,"byteOffset":bytes.len(),"byteLength":18}));
    bytes.extend(
        [0u16, 1, 3, 1, 2, 3, 2, 0, 3]
            .into_iter()
            .flat_map(u16::to_le_bytes),
    );
    doc["accessors"]
        .as_array_mut()
        .unwrap()
        .push(json!({"bufferView":6,"componentType":5123,"count":9,"type":"SCALAR"}));
    doc["meshes"][0]["primitives"][0]["indices"] = json!(6);
    doc["buffers"][0]["byteLength"] = json!(bytes.len());
    (doc, bytes)
}

/// A model and its deformation are published together. A paused player
/// keeps its clip and the next posed draw sees only matching vertex streams.
#[cfg(not(feature = "publish"))]
#[test]
fn changing_vertex_count_on_a_live_rig_replaces_skin_and_mesh_together() {
    struct Draw(Rc<std::cell::Cell<usize>>);
    impl RenderBackend for Draw {
        fn tier(&self) -> String {
            "none".into()
        }
        fn size(&self) -> (u32, u32) {
            (320, 180)
        }
        fn render(&mut self, scene: &RenderScene) -> Result<(), String> {
            assert_eq!(scene.objects.skinned_instances.len(), 1);
            let h = scene.objects.skinned_instances[0].mesh;
            let n = scene.mesh(h).unwrap().vertices.len();
            let skin = scene.skin(h).unwrap();
            assert_eq!(skin.joints.len(), n);
            assert_eq!(skin.weights.len(), n);
            self.0.set(n);
            Ok(())
        }
        fn capture(&mut self, _: &RenderScene, _: u32, _: u32) -> Option<RgbaImage> {
            None
        }
    }

    let root = super::temp::TempDir::new("resize-live-skin");
    turning_triangle(&root);
    let cook = || {
        let report = og_cook::cook_project(&root, &og_cook::CookOptions::default()).unwrap();
        assert!(report.ok(), "{:?}", report.errors());
    };
    cook();
    set_hooks(Rc::new(Fetched::default()));
    og_host_begin_bundle();
    let encode = |v: Value| wire::encode_value(&wire::WireValue::from(v));
    let game = og_game_game(Some(&encode(json!({"seed":5}))));
    let engine = og_engine_create(game, &encode(json!({"root": &*root}))).unwrap();
    let count = Rc::new(std::cell::Cell::new(0));
    set_render_backend(engine, Some(Box::new(Draw(count.clone())))).unwrap();
    let model = og_load_gltf(engine, "base/body".into(), None).unwrap();
    let anim = og_load_animation(engine, "base/body".into()).unwrap();
    let e = og_world_spawn(engine, None).unwrap() as f64;
    for (name, value) in [
        ("og.Model", json!({"asset":model})),
        ("og.Skeleton", json!({"asset":anim.skeleton})),
        (
            "og.AnimationPlayer",
            json!({"clip":anim.clips[0].clip,"time":0.5,"speed":0}),
        ),
    ] {
        og_world_insert(engine, e, name.into(), Some(&encode(value))).unwrap();
    }
    let draw = || {
        count.set(0);
        assert!(og_engine_advance(engine, 1).ok);
        assert!(og_engine_frame(engine, 0.0).ok);
        count.get()
    };
    assert_eq!(draw(), 3);
    let assets = root.join("assets");
    let (mut doc, bytes) = split_triangle(&assets);
    std::fs::write(assets.join("body.bin"), &bytes).unwrap();
    let change = |doc: &Value| {
        std::fs::write(assets.join("body.gltf"), doc.to_string()).unwrap();
        cook();
        let hash = || {
            let wire::DumpResult::World(world) = og_engine_probe_dump(engine, None).unwrap() else {
                panic!("expected a world dump");
            };
            world.hash
        };
        let before = hash();
        let refresh = dev_refresh(engine).unwrap();
        assert_eq!(hash(), before);
        refresh.warnings
    };
    doc["animations"][0]["name"] = json!("different");
    let warnings = change(&doc);
    assert!(
        warnings.iter().any(|w| w.contains("missing clip")),
        "{warnings:?}"
    );
    assert_eq!(draw(), 3);
    doc["animations"][0]["name"] = json!("turn");
    let warnings = change(&doc);
    assert!(warnings.is_empty(), "{warnings:?}");
    assert!(draw() > 3);
    let current = og_load_animation(engine, "base/body".into()).unwrap();
    assert_eq!(current.clips[0].clip, anim.clips[0].clip);
    assert_eq!(current.skeleton, anim.skeleton);
    assert_eq!(
        model,
        og_load_gltf(engine, "base/body".into(), None).unwrap()
    );
    assert!(og_engine_destroy(engine));
}

struct GarmentDraw(Rc<RefCell<Option<og_render::GarmentDeformation>>>);
impl RenderBackend for GarmentDraw {
    fn tier(&self) -> String {
        "none".into()
    }
    fn size(&self) -> (u32, u32) {
        (320, 180)
    }
    fn render(&mut self, scene: &RenderScene) -> Result<(), String> {
        *self.0.borrow_mut() = scene
            .objects
            .deformed_vertices
            .iter()
            .find_map(|v| v.garment.clone());
        Ok(())
    }
    fn capture(&mut self, _: &RenderScene, _: u32, _: u32) -> Option<RgbaImage> {
        None
    }
}
#[test]
fn generated_garment_keeps_neighbouring_vertices_together() {
    let root = super::temp::TempDir::new("garment-wear");
    crate::init_project(&root);
    std::fs::create_dir_all(root.join("content")).unwrap();
    std::fs::write(root.join("content/body.ts"), r#"import {file} from '@origingame/engine/author';
export default file.model({kind:'geometry',desc:{items:[
 {name:'fabric',input:{kind:'material',desc:{roughness:0.7}}},
 {name:'worker',input:{kind:'human',desc:{height:1.74,sex:-1,weight:0.25,
 materials:{skin:'fabric',suit:'fabric'},wear:[
 {name:'coat',input:{kind:'top',desc:{length:1,sleeve:0.97,chest:0.3,hem:0.34,hemBand:0.03,cuffBand:0.035}},materials:{cloth:'fabric'}}
 ]}}}
]}});"#).unwrap();
    let report = og_cook::cook_project(&root, &Default::default()).unwrap();
    assert!(report.ok(), "{:?}", report.errors());
    set_hooks(Rc::new(Fetched::default()));
    og_host_begin_bundle();
    let encode = |v: Value| wire::encode_value(&wire::WireValue::from(v));
    let game = og_game_game(Some(&encode(json!({"seed":5}))));
    let engine = og_engine_create(game, &encode(json!({"root":&*root}))).unwrap();
    let drawn = Rc::new(RefCell::new(None));
    set_render_backend(engine, Some(Box::new(GarmentDraw(drawn.clone())))).unwrap();
    let model = og_load_gltf(engine, "base/body".into(), None).unwrap();
    let anim = og_load_animation(engine, "base/body".into()).unwrap();
    let e = og_world_spawn(engine, None).unwrap() as f64;
    let insert = |name: &str, v| og_world_insert(engine, e, name.into(), Some(&encode(v))).unwrap();
    insert("og.Model", json!({"asset":model}));
    insert("og.Skeleton", json!({"asset":anim.skeleton}));
    insert("og.Garment", json!({"mesh":3}));
    assert!(og_engine_advance(engine, 36).ok);
    assert!(og_engine_frame(engine, 0.).ok);
    let mut draw = drawn.borrow_mut().take().unwrap();
    let cloth = draw.evaluate();
    draw.points = draw.targets.clone();
    let skin = draw.evaluate();
    let mut offsets = vec![None; draw.topology.rest.len()];
    for (i, &(point, _)) in draw.topology.vertices.iter().enumerate() {
        offsets[point as usize] = Some(cloth.positions[i] - skin.positions[i]);
    }
    let mut worst = 0.0_f32;
    for &[a, b, c] in &draw.topology.triangles {
        for (i, j) in [(a, b), (b, c), (c, a)] {
            if let (Some(x), Some(y)) = (offsets[i as usize], offsets[j as usize]) {
                assert!(x.is_finite() && y.is_finite());
                worst = worst.max(x.distance(y));
            }
        }
    }
    assert!(worst > 0., "the hem must still move");
    assert!(worst < 0.02, "adjacent coat vertices moved {worst} m apart");
    assert!(og_engine_destroy(engine));
}

#[test]
fn painted_garment_simulates_a_proxy_and_draws_the_original_surface() {
    use og_cook::cook::asset::{self, Edit};
    use og_core::glam::Vec3;
    let root = super::temp::TempDir::new("garment-proxy");
    turning_triangle(&root);
    let assets = root.join("assets");
    let (doc, bytes) = split_triangle(&assets);
    let paint = json!({"mesh":0,"primitive":0,"freedom":{"0":1,"3":1}});
    let (glb, _) = asset::process(
        &serde_json::to_vec(&doc).unwrap(),
        &|_| Ok(bytes.clone()),
        Edit::Garment(serde_json::from_value(paint).unwrap()),
    )
    .unwrap();
    std::fs::write(assets.join("cloth.glb"), glb).unwrap();
    std::fs::write(root.join("content/body.ts"),"import {file} from '@origingame/engine/author';export default file.import({kind:'model',source:'assets/cloth.glb'});").unwrap();
    let report = og_cook::cook_project(&root, &Default::default()).unwrap();
    assert!(report.ok(), "{:?}", report.errors());
    set_hooks(Rc::new(Fetched::default()));
    og_host_begin_bundle();
    let encode = |v: Value| wire::encode_value(&wire::WireValue::from(v));
    let game = og_game_game(Some(&encode(json!({"seed":5}))));
    let engine = og_engine_create(game, &encode(json!({"root":&*root}))).unwrap();
    let drawn = Rc::new(RefCell::new(None));
    set_render_backend(engine, Some(Box::new(GarmentDraw(drawn.clone())))).unwrap();
    let model = og_load_gltf(engine, "base/body".into(), None).unwrap();
    let anim = og_load_animation(engine, "base/body".into()).unwrap();
    let e = og_world_spawn(engine, None).unwrap() as f64;
    let insert = |name: &str, v| og_world_insert(engine, e, name.into(), Some(&encode(v))).unwrap();
    insert("og.Model", json!({"asset":model}));
    insert("og.Skeleton", json!({"asset":anim.skeleton}));
    let frame = |spacing: f32| {
        insert(
            "og.Garment",
            json!({"mesh":0,"pinTop":0,"proxySpacing":spacing,"warp":0,"weft":0,"shear":0,
                "bendWarp":0,"bendWeft":0,"maxStretch":10}),
        );
        assert!(og_engine_advance(engine, 4).ok);
        assert!(og_engine_frame(engine, 0.).ok);
        drawn.borrow_mut().take().unwrap()
    };
    assert_eq!(frame(0.).points.len(), 4);
    let draw = frame(0.5);
    assert_eq!(draw.points.len(), 3);
    let vertices = draw.evaluate();
    let at = |p: Vec3| {
        let index = draw
            .topology
            .vertices
            .iter()
            .position(|&(i, _)| draw.topology.rest[i as usize].abs_diff_eq(p, 1e-4))
            .unwrap_or_else(|| panic!("missing {p:?} in {:?}", draw.topology.rest));
        vertices.positions[index] - draw.topology.rest[draw.topology.vertices[index].0 as usize]
    };
    assert_eq!(at(Vec3::X), Vec3::ZERO);
    assert_eq!(at(Vec3::Y), Vec3::ZERO);
    let drop = at(Vec3::ZERO).y;
    assert!(drop < -0.001);
    assert!((at(Vec3::new(0.125, 0.25, 0.)).y - 0.625 * drop).abs() < 1e-5);
    assert_eq!(frame(0.).points.len(), 4);
    insert(
        "og.Garment",
        json!({"mesh":0,"simulation":"visual","sleepDistance":100.,"pinTop":0,"proxySpacing":0.5,
            "substeps":2,"iterations":7,"density":0.,"fabric":5,"warp":350.}),
    );
    for (x, active) in [(0., true), (200., false), (0., true)] {
        insert("og.Transform", json!({"position":{"x":x,"y":0.,"z":0.}}));
        assert!(og_engine_advance(engine, 1).ok);
        assert!(og_engine_frame(engine, 0.).ok);
        assert_eq!(drawn.borrow().is_some(), active);
        if let Some(draw) = drawn.borrow().as_ref() {
            let body = draw.visual.as_ref().unwrap();
            assert_eq!(body.substeps, 2);
            assert_eq!(body.garment.as_ref().unwrap().iterations, 7);
            assert_eq!(body.density, 0.0);
            // Leather, but for what it sets itself.
            assert_eq!((body.fabric.warp, body.fabric.weft), (350.0, 11873.0));
        }
        assert_eq!(og_physics_garment_points(engine, e).unwrap().len(), 3);
    }
    assert!(og_engine_destroy(engine));
}

/// What an import's `wear` found hanging is cloth once placed: the hem
/// follows the hips, lies on the leg as thick as it is, and stays on the
/// skeleton where the game takes the og.Garment off.
#[test]
fn hanging_cloth_an_import_put_on_moves_without_the_game_asking() {
    use og_core::glam::Vec3;
    let root = super::temp::TempDir::new("garment-hanging");
    turning_triangle(&root);
    let file = root.join("assets/body.gltf");
    let mut doc: Value = serde_json::from_slice(&std::fs::read(&file).unwrap()).unwrap();
    doc["nodes"] = json!([{"name":"leftUpperLeg"}, {"mesh":0,"skin":0}, {"name":"hips","translation":[0,2,0],"children":[0]}]);
    doc["skins"][0]["joints"] = json!([0, 2]);
    doc["scenes"][0]["nodes"] = json!([2, 1]);
    doc["meshes"][0]["extras"]["ogHang"] =
        json!({"pinTop":0.5,"pinFade":0,"hem":0,"on":[["hips","leftUpperLeg",0.25,0.125]]});
    std::fs::write(&file, doc.to_string()).unwrap();
    let report = og_cook::cook_project(&root, &Default::default()).unwrap();
    assert!(report.ok(), "{:?}", report.errors());
    set_hooks(Rc::new(Fetched::default()));
    og_host_begin_bundle();
    let encode = |v: Value| wire::encode_value(&wire::WireValue::from(v));
    let game = og_game_game(Some(&encode(json!({"seed":5}))));
    let engine = og_engine_create(game, &encode(json!({"root":&*root}))).unwrap();
    let drawn = Rc::new(RefCell::new(None));
    set_render_backend(engine, Some(Box::new(GarmentDraw(drawn.clone())))).unwrap();
    let model = og_load_gltf(engine, "base/body".into(), None).unwrap();
    let anim = og_load_animation(engine, "base/body".into()).unwrap();
    let e = og_world_instantiate(engine, model as f64, None).unwrap() as f64;
    let skeleton = encode(json!({"asset":anim.skeleton}));
    og_world_insert(engine, e, "og.Skeleton".into(), Some(&skeleton)).unwrap();
    assert!(og_engine_advance(engine, 1).ok);
    assert!(og_engine_frame(engine, 0.).ok);
    let draw = drawn.borrow_mut().take().expect("it is cloth");
    let top = (draw.topology.rest.iter()).fold(f32::MIN, |m, p| m.max(p.y));
    for (p, (joints, weights)) in draw.topology.rest.iter().zip(&draw.topology.skin) {
        let hips: f32 = (0..4).filter(|&k| joints[k] == 1).map(|k| weights[k]).sum();
        assert_eq!(hips, if p.y < top - 0.5 { 1. } else { 0. }, "{p}");
    }
    let body = draw.visual.as_ref().expect("for looks only");
    let capsules = &body.garment.as_ref().unwrap().capsules;
    assert_eq!(capsules.len(), 1);
    let thick = [capsules[0].radius_a, capsules[0].radius_b];
    assert!((0.25..0.26).contains(&thick[0]) && (0.125..0.13).contains(&thick[1]));
    // A leg already in stride: the cloth begins about it, on the skeleton,
    // and is drawn there where nothing simulates it.
    let turn = encode(json!({"clip":anim.clips[0].clip,"time":0.5,"speed":0}));
    og_world_insert(engine, e, "og.AnimationPlayer".into(), Some(&turn)).unwrap();
    assert!(og_engine_advance(engine, 1).ok);
    assert!(og_engine_frame(engine, 0.).ok);
    let draw = drawn.borrow_mut().take().expect("it is cloth");
    let k = (draw.topology.rest.iter().position(|p| p.x > 0.5)).expect("the corner that swings");
    let (begun, follows) = (draw.points[k], draw.targets[k]);
    let half = std::f32::consts::FRAC_1_SQRT_2;
    assert!(
        begun.abs_diff_eq(Vec3::new(half, 2., -half), 1e-3),
        "{begun}"
    );
    assert!(
        follows.abs_diff_eq(Vec3::new(1., 2., 0.), 1e-3),
        "{follows}"
    );
    let shown = draw.evaluate().positions;
    assert!(
        shown.iter().any(|p| p.abs_diff_eq(begun, 1e-3)),
        "{shown:?}"
    );
    og_world_remove(engine, e, "og.Garment".into()).unwrap();
    assert!(og_engine_advance(engine, 1).ok);
    assert!(og_engine_frame(engine, 0.).ok);
    assert!(drawn.borrow().is_none());
    assert!(og_engine_destroy(engine));
}

/// An import says what its clothes are made of and which of them is firmer:
/// the cloth is simulated as that, and a plate goes whole with one bone.
#[test]
fn an_import_names_the_fabric_and_the_pieces_of_its_clothes() {
    use og_core::cloth::{FABRIC_SILK, Fabric, Piece};
    let root = super::temp::TempDir::new("garment-named");
    turning_triangle(&root);
    let file = root.join("assets/body.gltf");
    let mut doc: Value = serde_json::from_slice(&std::fs::read(&file).unwrap()).unwrap();
    let mut bytes = std::fs::read(root.join("assets/body.bin")).unwrap();
    // A plate beside the cloth, skinned by two bones.
    let corners = [2.0f32, 0., 0., 3., 0., 0., 2., 1., 0.];
    let joints = [0u16, 1, 0, 0].repeat(3);
    let weights = [0.6f32, 0.4, 0., 0., 0.3, 0.7, 0., 0., 0.8, 0.2, 0., 0.];
    let floats = |v: &[f32]| v.iter().flat_map(|f| f.to_le_bytes()).collect::<Vec<u8>>();
    let joints = joints.iter().flat_map(|j| j.to_le_bytes()).collect();
    for (data, kind, component) in [
        (floats(&corners), "VEC3", 5126),
        (joints, "VEC4", 5123),
        (floats(&weights), "VEC4", 5126),
    ] {
        let views = doc["bufferViews"].as_array_mut().unwrap();
        views.push(json!({"buffer":0,"byteOffset":bytes.len(),"byteLength":data.len()}));
        let view = views.len() - 1;
        bytes.extend(data);
        let mut accessor =
            json!({"bufferView":view,"componentType":component,"count":3,"type":kind});
        if kind == "VEC3" {
            accessor["min"] = json!([2, 0, 0]);
            accessor["max"] = json!([3, 1, 0]);
        }
        doc["accessors"].as_array_mut().unwrap().push(accessor);
    }
    doc["buffers"][0]["byteLength"] = json!(bytes.len());
    doc["materials"] = json!([{"name":"weave"}, {"name":"mail"}]);
    doc["nodes"] = json!([{"name":"leftUpperLeg"}, {"mesh":0,"skin":0}, {"name":"hips","translation":[0,2,0],"children":[0]}]);
    doc["skins"][0]["joints"] = json!([0, 2]);
    doc["scenes"][0]["nodes"] = json!([2, 1]);
    let mesh = &mut doc["meshes"][0];
    mesh["extras"]["ogHang"] =
        json!({"pinTop":0.5,"pinFade":0,"hem":0,"on":[["hips","leftUpperLeg",0.25,0.125]]});
    mesh["primitives"][0]["material"] = json!(0);
    mesh["primitives"][0]
        .as_object_mut()
        .unwrap()
        .remove("targets");
    let plate = json!({"attributes":{"POSITION":6,"JOINTS_0":7,"WEIGHTS_0":8},"material":1});
    mesh["primitives"].as_array_mut().unwrap().push(plate);
    std::fs::write(&file, doc.to_string()).unwrap();
    std::fs::write(root.join("assets/body.bin"), &bytes).unwrap();
    let cook = |said: &str| {
        let text = format!(
            "import {{file}} from '@origingame/engine/author';export default file.import({{kind:'model',source:'assets/body.gltf',{said}}});"
        );
        std::fs::write(root.join("content/body.ts"), text).unwrap();
        og_cook::cook_project(&root, &Default::default()).unwrap()
    };
    for (said, why) in [
        (
            "fabric:{wool:'silk'}",
            "names material `wool`; the model has weave, mail",
        ),
        ("fabric:{weave:'silk',mail:'leather'}", "wears two fabrics"),
        ("pieces:[{piece:'belt'}]", "says not where it is"),
        (
            "pieces:[{piece:'belt',min:[5,0,0],max:[6,1,1]}]",
            "holds no vertex",
        ),
    ] {
        let errors = format!("{:?}", cook(said).errors());
        assert!(errors.contains(why), "{said}: {errors}");
    }
    let report = cook(
        "fabric:{weave:'silk'},pieces:[{piece:'plate',material:'mail'},{piece:'belt',min:[0.9,1.9,-0.1],max:[1.1,2.1,0.1]}]",
    );
    assert!(report.ok(), "{:?}", report.errors());

    set_hooks(Rc::new(Fetched::default()));
    og_host_begin_bundle();
    let encode = |v: Value| wire::encode_value(&wire::WireValue::from(v));
    let game = og_game_game(Some(&encode(json!({"seed":5}))));
    let engine = og_engine_create(game, &encode(json!({"root":&*root}))).unwrap();
    let drawn = Rc::new(RefCell::new(None));
    set_render_backend(engine, Some(Box::new(GarmentDraw(drawn.clone())))).unwrap();
    let model = og_load_gltf(engine, "base/body".into(), None).unwrap();
    let anim = og_load_animation(engine, "base/body".into()).unwrap();
    let e = og_world_instantiate(engine, model as f64, None).unwrap() as f64;
    let skeleton = encode(json!({"asset":anim.skeleton}));
    og_world_insert(engine, e, "og.Skeleton".into(), Some(&skeleton)).unwrap();
    // Its own points: no proxy leaves the plate out.
    let garment = encode(json!({"mesh":0,"pinTop":0.5,"maxDistance":2,"simulation":"visual"}));
    og_world_insert(engine, e, "og.Garment".into(), Some(&garment)).unwrap();
    assert!(og_engine_advance(engine, 1).ok);
    assert!(og_engine_frame(engine, 0.).ok);
    let draw = drawn.borrow_mut().take().expect("it is cloth");
    let body = draw.visual.as_ref().expect("for looks only");
    assert_eq!(body.fabric, Fabric::named(FABRIC_SILK).unwrap());
    let pieces = &body.garment.as_ref().unwrap().pieces;
    for (k, p) in draw.topology.rest.iter().enumerate() {
        let (joints, weights) = draw.topology.skin[k];
        if p.x > 1.5 {
            assert_eq!(pieces[k], Piece::Plate, "{p}");
            assert_eq!(body.reach[k], 0., "{p}");
            // 1.7 of the three corners' weight is the leg's.
            assert_eq!((joints[0], weights), (0, [1., 0., 0., 0.]), "{p}");
        } else {
            let belt = p.x > 0.5;
            assert_eq!(pieces[k], if belt { Piece::Belt } else { Piece::Cloth });
            assert_eq!(body.reach[k] > 0., p.y < 0.5, "{p}");
        }
    }
    assert!(og_engine_destroy(engine));
}

#[test]
fn garment_binding_never_evicts_an_active_body_joint() {
    use og_cook::cook::asset::{self, Edit};
    let root = super::temp::TempDir::new("garment-slots");
    turning_triangle(&root);
    let assets = root.join("assets");
    let mut doc: Value =
        serde_json::from_slice(&std::fs::read(assets.join("body.gltf")).unwrap()).unwrap();
    doc["nodes"][0]["children"] = json!([2, 3, 4]);
    doc["nodes"]
        .as_array_mut()
        .unwrap()
        .extend([json!({}), json!({}), json!({})]);
    doc["skins"][0]["joints"] = json!([0, 2, 3, 4]);
    let mut bytes = std::fs::read(assets.join("body.bin")).unwrap();
    for (view, data) in [
        (
            1,
            [0u16, 1, 2, 3]
                .into_iter()
                .flat_map(u16::to_le_bytes)
                .collect::<Vec<_>>(),
        ),
        (
            2,
            [0.25f32; 4]
                .into_iter()
                .flat_map(f32::to_le_bytes)
                .collect(),
        ),
    ] {
        let offset = doc["bufferViews"][view]["byteOffset"].as_u64().unwrap() as usize;
        bytes[offset..offset + data.len()].copy_from_slice(&data);
    }
    let bind = |doc: &Value, fraction: f32| {
        let rig = json!({"mesh":0,"primitive":0,"bones":[
            {"name":"hem","parent":"bone","head":[0,0,0],"tail":[1,0,0],"weights":{"0":fraction}}
        ]});
        asset::process(
            &serde_json::to_vec(doc).unwrap(),
            &|_| Ok(bytes.clone()),
            Edit::Garment(serde_json::from_value(rig).unwrap()),
        )
    };
    assert!(bind(&doc, 0.5).unwrap_err().contains("four joints"));
    bind(&doc, 1.).unwrap();
    let attrs = &mut doc["meshes"][0]["primitives"][0]["attributes"];
    attrs["JOINTS_1"] = json!(1);
    attrs["WEIGHTS_1"] = json!(2);
    assert!(
        bind(&doc, 1.)
            .unwrap_err()
            .contains("single four-influence")
    );
}

#[test]
fn garment_chain_follows_the_clip_and_swings_without_moving_the_body() {
    use og_anim::cooked::BundleAnim;
    use og_cook::cook::asset::{self, Edit};
    use og_core::glam::Vec3;
    let root = super::temp::TempDir::new("garment-chain");
    turning_triangle(&root);
    let assets = root.join("assets");
    let source = std::fs::read(assets.join("body.gltf")).unwrap();
    let read = |uri: &str| std::fs::read(assets.join(uri)).map_err(|e| e.to_string());
    let mut rig = json!({"mesh":0,"primitive":0,"bones":[
        {"name":"cuff","parent":"bone","head":[0.25,0,0],"tail":[0.5,0,0],"weights":{"1":1,"2":0.25}},
        {"name":"hem","parent":"cuff","head":[0.5,0,0],"tail":[1,0,0],"weights":{"1":1}}
    ]});
    let bind = |spec| {
        asset::process(
            &source,
            &read,
            Edit::Garment(serde_json::from_value(spec).unwrap()),
        )
    };
    let (glb, _) = bind(rig.clone()).unwrap();
    rig["bones"][1]["weights"] = json!({"0":1});
    assert!(bind(rig).unwrap_err().contains("no influence"));
    std::fs::write(assets.join("bound.glb"), glb).unwrap();
    std::fs::write(root.join("content/body.ts"), "import {file} from '@origingame/engine/author';export default file.import({kind:'model',source:'assets/bound.glb'});").unwrap();
    let report = og_cook::cook_project(&root, &Default::default()).unwrap();
    assert!(report.ok(), "{:?}", report.errors());
    let bundle = og_cook::runtime::Bundle::open(&root.join("cooked")).unwrap();
    let anim = bundle.load_animation("base/body").unwrap();
    let s = &anim.skeleton;
    let clip = anim.clip("turn").unwrap();
    let mut pose = og_anim::Pose::rest(s);
    og_anim::sample(
        s,
        clip,
        &og_anim::bind(s, clip),
        1.,
        og_anim::NONE,
        &mut pose,
    );
    let mut palette = Vec::new();
    s.palette(0, &pose.nodes, &mut palette);
    assert_eq!(palette.len(), 3);
    assert!(palette.iter().all(|m| m.abs_diff_eq(palette[0], 1e-5)));
    let stream = &anim.skin_streams[0];
    assert!(stream.joints.iter().any(|j| j[0] == 2));
    assert!(
        stream
            .joints
            .iter()
            .zip(&stream.weights)
            .any(|(j, w)| j[0] == 0 && j[1] == 1 && (w[1] - 0.25).abs() < 0.00002)
    );
    let hem = s.node("hem").unwrap();
    assert_eq!(s.nodes[hem as usize].parent, s.node("cuff").unwrap());
    assert!(
        s.nodes
            .iter()
            .any(|n| n.parent == hem && n.rest.translation == Vec3::X * 0.5)
    );
    pose.nodes[hem as usize].rotation =
        og_core::math::quat_from_axis_angle(Vec3::Z, std::f32::consts::FRAC_PI_2);
    s.palette(0, &pose.nodes, &mut palette);
    assert!(
        palette[0]
            .transform_point3(Vec3::X)
            .abs_diff_eq(-Vec3::Z, 1e-5)
    );
    assert!(
        palette[2]
            .transform_point3(Vec3::X)
            .abs_diff_eq(Vec3::new(0., 0.5, -0.5), 1e-5)
    );
}

#[test]
fn incompatible_palette_and_unknown_crowd_clip_draw_the_static_model() {
    let root = super::temp::TempDir::new("invalid-palette");
    turning_triangle(&root);
    let mut doc: Value =
        serde_json::from_slice(&std::fs::read(root.join("assets/body.gltf")).unwrap()).unwrap();
    doc["nodes"][0]["name"] = json!("different");
    std::fs::write(root.join("assets/other.gltf"), doc.to_string()).unwrap();
    std::fs::write(root.join("content/other.ts"), "import {file} from '@origingame/engine/author';export default file.import({kind:'model',source:'assets/other.gltf'});").unwrap();
    let cooked = og_cook::cook_project(&root, &Default::default()).unwrap();
    assert!(cooked.ok(), "{:?}", cooked.errors());
    set_hooks(Rc::new(Fetched::default()));
    og_host_begin_bundle();
    let encode = |v: Value| wire::encode_value(&wire::WireValue::from(v));
    let game = og_game_game(Some(&encode(json!({"seed": 5}))));
    let engine = og_engine_create(game, &encode(json!({"root": &*root}))).unwrap();
    let drawn = Rc::new(RefCell::new(Vec::new()));
    set_render_backend(engine, Some(Box::new(Recorder(drawn.clone())))).unwrap();
    let model = og_load_gltf(engine, "base/body".into(), None).unwrap();
    let body = og_load_animation(engine, "base/body".into()).unwrap();
    let other = og_load_animation(engine, "base/other".into()).unwrap();
    for (skeleton, clip, player) in [
        (other.skeleton, other.clips[0].clip, true),
        (other.skeleton, 0, false),
        (body.skeleton, 999999, false),
        (body.skeleton, 0, false),
    ] {
        let e = og_world_spawn(engine, None).unwrap() as f64;
        let insert = |name: &str, fields| {
            og_world_insert(engine, e, name.into(), Some(&encode(fields))).unwrap()
        };
        insert("og.Model", json!({"asset":model}));
        insert(
            "og.CrowdAnimation",
            json!({"skeleton":skeleton,"clip":clip}),
        );
        if player {
            insert("og.Skeleton", json!({"asset":skeleton}));
            insert("og.AnimationPlayer", json!({"clip":clip}));
        }
    }
    assert!(og_engine_advance(engine, 30).ok);
    assert!(og_engine_frame(engine, 0.0).ok);
    // The valid rest clip alone enters the crowd batch, outside Recorder.
    assert_eq!(&*drawn.borrow(), &[og_core::glam::Mat4::IDENTITY; 3]);
    assert!(og_engine_destroy(engine));
}

/// Each rigid part a frame draws, beside where the joint of each crowd's
/// members is, blended as `skin_storage.wgsl` blends it.
type Carried = (Vec<og_core::glam::Mat4>, Vec<og_core::glam::Mat4>);
struct Rigid(Rc<RefCell<Carried>>);
impl RenderBackend for Rigid {
    fn tier(&self) -> String {
        "none".into()
    }
    fn size(&self) -> (u32, u32) {
        (320, 180)
    }
    fn render(&mut self, scene: &RenderScene) -> Result<(), String> {
        let objects = &scene.objects;
        let at = |clip: u32, frame| objects.baked_clips[clip as usize].palette(frame)[0];
        let joint = |m: &og_render::CrowdMember| {
            let now = at(m.pose.clip, m.pose.frame);
            let posed = m.fade.map_or(now, |f| {
                at(f.clip, f.frame) * f.weight + now * (1.0 - f.weight)
            });
            m.transform * posed
        };
        let members = objects.crowds.iter().flat_map(|c| &c.members);
        *self.0.borrow_mut() = (
            objects.instances.iter().map(|i| i.transform).collect(),
            members.map(joint).collect(),
        );
        Ok(())
    }
    fn capture(&mut self, _: &RenderScene, _: u32, _: u32) -> Option<RgbaImage> {
        None
    }
}

/// Ways a crowd's rigid parts (a hat, a coat of hair) could fail: they stay
/// where they were modelled, forget that the bone rests turned or that they
/// hang from it through another node, part from the skin while clips blend,
/// or show under what a makeup hides them with.
#[test]
fn a_crowds_rigid_parts_go_with_the_bone_they_hang_from() {
    use og_core::glam::{Mat4, Quat, Vec3};
    let root = super::temp::TempDir::new("crowd-rigid");
    turning_triangle(&root);
    let path = root.join("assets/body.gltf");
    let mut doc: Value = serde_json::from_slice(&std::fs::read(&path).unwrap()).unwrap();
    doc["materials"] = json!([{"name":"cloth"}, {"name":"felt"}]);
    doc["meshes"][0]["primitives"][0]["material"] = json!(0);
    doc["meshes"]
        .as_array_mut()
        .unwrap()
        .push(json!({"primitives":[{"attributes":{"POSITION":0},"material":1}]}));
    doc["nodes"] = json!([
        {"name":"bone","translation":[0,1,0],"rotation":[0.6,0,0,0.8],"children":[2]},
        {"mesh":0,"skin":0},
        {"name":"socket","translation":[0,0.5,0],"children":[3]},
        {"name":"hat","mesh":1,"translation":[0.5,0,0]},
    ]);
    std::fs::write(&path, doc.to_string()).unwrap();
    let cooked = og_cook::cook_project(&root, &Default::default()).unwrap();
    assert!(cooked.ok(), "{:?}", cooked.errors());
    let encode = |v: Value| wire::encode_value(&wire::WireValue::from(v));
    set_hooks(Rc::new(Fetched::default()));
    og_host_begin_bundle();
    let game = og_game_game(Some(&encode(json!({"seed": 5}))));
    let engine = og_engine_create(game, &encode(json!({"root": &*root}))).unwrap();
    let drawn = Rc::new(RefCell::new(Carried::default()));
    set_render_backend(engine, Some(Box::new(Rigid(drawn.clone())))).unwrap();
    let body = og_load_gltf(engine, "base/body".into(), None).unwrap();
    let rig = og_load_animation(engine, "base/body".into()).unwrap();
    let stand = |more: Value| {
        let e = og_world_spawn(engine, None).unwrap() as f64;
        // Held at the clip's end: the bone a quarter turn about y.
        let mut play = json!({"skeleton": rig.skeleton, "clip": rig.clips[0].clip,
            "loop": false, "offset": 9, "variation": 0});
        for (key, value) in more.as_object().unwrap() {
            play[key] = value.clone();
        }
        for (name, fields) in [
            ("og.Model", json!({"asset": body})),
            ("og.CrowdAnimation", play),
        ] {
            og_world_insert(engine, e, name.into(), Some(&encode(fields))).unwrap();
        }
        e
    };
    let show = |ticks| {
        assert!(og_engine_advance(engine, ticks).ok && og_engine_frame(engine, 0.0).ok);
        drawn.borrow().clone()
    };
    let one = stand(json!({"fade": 1}));
    let (hats, _) = show(1);
    let bone = |turn| Mat4::from_rotation_translation(turn, Vec3::Y);
    let hat = Mat4::from_translation(Vec3::new(0.5, 0.5, 0.0));
    let half = std::f32::consts::FRAC_1_SQRT_2;
    let turned = bone(Quat::from_xyzw(0.0, half, 0.0, half)) * hat;
    assert!(
        turned
            .w_axis
            .abs_diff_eq(Vec3::new(0.0, 1.5, -0.5).extend(1.0), 1e-5)
    );
    assert_eq!(hats.len(), 1);
    assert!(
        hats[0].abs_diff_eq(turned, 1e-4),
        "{} not {turned}",
        hats[0]
    );

    // Half way into the rest pose it is on the skin, neither here nor there.
    let rest = bone(Quat::from_xyzw(0.6, 0.0, 0.0, 0.8)) * hat;
    og_world_set(
        engine,
        one,
        "og.CrowdAnimation".into(),
        &encode(json!({"clip": 0})),
    )
    .unwrap();
    show(1);
    let (hats, joints) = show(30);
    // (The skin binds the bone at the model's origin.)
    assert!(hats[0].abs_diff_eq(joints[0] * hat, 1e-4), "{}", hats[0]);
    assert!(!hats[0].abs_diff_eq(rest, 0.1) && !hats[0].abs_diff_eq(turned, 0.1));
    let (hats, _) = show(60);
    assert!(hats[0].abs_diff_eq(rest, 1e-4), "{} not {rest}", hats[0]);

    // One whose second coat hides the hat shows none.
    let coat = json!({"bodies": [{"model": body}],
        "slots": [{"name": "coat", "pieces": [{"model": body, "hides": ["felt"]}]}]});
    let makeup = og_anim_crowd_makeup(engine, Some(&encode(coat))).unwrap();
    stand(json!({"makeup": makeup}));
    let (hats, joints) = show(1);
    assert_eq!((hats.len(), joints.len()), (1, 3));
    assert!(og_engine_destroy(engine));
}

/// A crowd's layers as the renderer gets them: each crowd's triangles, posed
/// in the world, with the member's tint.
type Layers = Vec<Vec<(Vec<og_core::glam::Vec3>, og_core::glam::Vec3)>>;
struct Crowds(Rc<RefCell<Layers>>);
impl RenderBackend for Crowds {
    fn tier(&self) -> String {
        "none".into()
    }
    fn size(&self) -> (u32, u32) {
        (320, 180)
    }
    fn render(&mut self, scene: &RenderScene) -> Result<(), String> {
        let objects = &scene.objects;
        let posed = |c: &og_render::Crowd, m: &og_render::CrowdMember| {
            let mesh = c.parts[0].levels[0];
            let joints = &scene.skin(mesh).unwrap().joints;
            let clip = &objects.baked_clips[m.pose.clip as usize];
            let frame = &clip.frames[m.pose.frame as usize * clip.joints as usize..];
            let vertices = scene.mesh(mesh).unwrap().vertices.iter().zip(joints);
            let at = vertices.map(|(v, j)| {
                (m.transform * frame[j[0] as usize]).transform_point3(v.position.into())
            });
            (at.collect(), m.fx.tint)
        };
        *self.0.borrow_mut() = (objects.crowds.iter())
            .map(|c| c.members.iter().map(|m| posed(c, m)).collect())
            .collect();
        Ok(())
    }
    fn capture(&mut self, _: &RenderScene, _: u32, _: u32) -> Option<RgbaImage> {
        None
    }
}

/// Ways og.anim.crowdMakeup could fail: a piece hangs off its bone, or stays
/// behind when the bone turns; a coloured material's colour is another's; a
/// member is dealt other things in the next run; a mistake goes unsaid.
#[test]
fn a_crowds_makeup_dresses_each_by_its_seed_on_the_bones_it_names() {
    use og_core::glam::Vec3;
    let root = super::temp::TempDir::new("crowd-makeup");
    turning_triangle(&root);
    let path = root.join("assets/body.gltf");
    let mut doc: Value = serde_json::from_slice(&std::fs::read(&path).unwrap()).unwrap();
    doc["materials"] = json!([{"name":"cloth"}]);
    doc["meshes"][0]["primitives"][0]["material"] = json!(0);
    std::fs::write(&path, doc.to_string()).unwrap();
    std::fs::write(root.join("content/sword.ts"), "import {file} from '@origingame/engine/author';export default file.model({kind:'geometry',desc:{conform:'off',items:[{name:'blade',input:{kind:'part',desc:{geometry:{kind:'boxGeometry',desc:{width:0.2,height:2,depth:0.2}}}}}]}});").unwrap();
    let cooked = og_cook::cook_project(&root, &Default::default()).unwrap();
    assert!(cooked.ok(), "{:?}", cooked.errors());
    let encode = |v: Value| wire::encode_value(&wire::WireValue::from(v));
    let night = || {
        set_hooks(Rc::new(Fetched::default()));
        og_host_begin_bundle();
        let game = og_game_game(Some(&encode(json!({"seed": 5}))));
        let engine = og_engine_create(game, &encode(json!({"root": &*root}))).unwrap();
        let drawn = Rc::new(RefCell::new(Vec::new()));
        set_render_backend(engine, Some(Box::new(Crowds(drawn.clone())))).unwrap();
        let body = og_load_gltf(engine, "base/body".into(), None).unwrap();
        let sword = og_load_gltf(engine, "base/sword".into(), None).unwrap();
        let rig = og_load_animation(engine, "base/body".into()).unwrap();
        let desc = |bone: &str, material: &str| {
            encode(json!({
                "bodies": [{"model": body}],
                "slots": [{"name": "hand", "none": 1, "pieces": [
                    {"model": sword, "bone": bone, "position": {"x": 0, "y": 3, "z": 0}}]}],
                "colours": [{"material": material, "colours": [
                    {"r": 1, "g": 0.5, "b": 0.5}, {"r": 0.5, "g": 0.5, "b": 1}]}],
                "height": {"x": 1, "y": 1}, "girth": {"x": 1, "y": 1},
            }))
        };
        let refused = |d: &[u8]| og_anim_crowd_makeup(engine, Some(d)).unwrap_err();
        assert!(refused(&desc("tail", "cloth")).contains("no bone 'tail'"));
        assert!(refused(&desc("bone", "silk")).contains("named 'silk'"));
        let makeup = og_anim_crowd_makeup(engine, Some(&desc("bone", "cloth"))).unwrap();
        let again = og_anim_crowd_makeup(engine, Some(&desc("bone", "cloth"))).unwrap();
        assert_eq!(makeup, again);
        for seed in 1..=40 {
            let e = og_world_spawn(engine, None).unwrap() as f64;
            let insert = |name: &str, fields| {
                og_world_insert(engine, e, name.into(), Some(&encode(fields))).unwrap()
            };
            insert("og.Model", json!({"asset": body}));
            // Held at the clip's end: the bone a quarter turn about y.
            insert(
                "og.CrowdAnimation",
                json!({"clip": rig.clips[0].clip, "loop": false,
                "offset": 9, "variation": 0, "makeup": makeup, "seed": seed}),
            );
        }
        assert!(og_engine_advance(engine, 30).ok);
        assert!(og_engine_frame(engine, 0.0).ok);
        assert!(og_engine_destroy(engine));
        drawn.take()
    };
    let drawn = night();
    assert_eq!(
        drawn.len(),
        2,
        "one layer for the bodies, one for the swords"
    );
    let (bodies, swords) = (&drawn[0], &drawn[1]);
    assert_eq!(bodies.len(), 40);
    assert!((10..30).contains(&swords.len()), "{} swords", swords.len());
    let red = bodies
        .iter()
        .filter(|b| b.1 == Vec3::new(1.0, 0.5, 0.5))
        .count();
    let blue = bodies
        .iter()
        .filter(|b| b.1 == Vec3::new(0.5, 0.5, 1.0))
        .count();
    assert!(
        red > 8 && blue > 8 && red + blue == 40,
        "{red} red, {blue} blue"
    );
    for (at, tint) in swords {
        assert_eq!(*tint, Vec3::ONE);
        // The bone turns about its own length: the blade stays 3 m along it.
        let (lo, hi) = at
            .iter()
            .fold((Vec3::MAX, Vec3::MIN), |(a, b), &p| (a.min(p), b.max(p)));
        assert!(
            (lo.y - 2.0).abs() < 1e-3 && (hi.y - 4.0).abs() < 1e-3,
            "{lo} to {hi}"
        );
        assert!(
            (lo + hi).x.abs() < 1e-3 && (lo + hi).z.abs() < 1e-3,
            "{lo} to {hi}"
        );
    }
    assert_eq!(night(), drawn);
}

#[test]
fn shared_mesh_uses_each_nodes_skin_even_with_equal_joint_counts() {
    use wire::ToJson;
    let root = super::temp::TempDir::new("node-skins");
    turning_triangle(&root);
    let path = root.join("assets/body.gltf");
    let mut doc: Value = serde_json::from_slice(&std::fs::read(&path).unwrap()).unwrap();
    doc["nodes"] = json!([{"name":"mixamorig:Hips"},{"mesh":0,"skin":1},{"mesh":0,"skin":0},
                          {"name":"other","translation":[3,0,0]}, {"name":"mixamorig:Head","mesh":0,"translation":[7,0,0]}]);
    // Joint 0 on the second skin has its own inverse bind, so merely
    // selecting the right node without applying that bind is wrong too.
    let mut binds = [og_core::glam::Mat4::IDENTITY; 2];
    binds[0].w_axis.x = -1.0;
    let mut bytes = std::fs::read(root.join("assets/body.bin")).unwrap();
    doc["bufferViews"]
        .as_array_mut()
        .unwrap()
        .push(json!({"buffer":0,"byteOffset":bytes.len(),"byteLength":128}));
    bytes.extend(
        binds
            .iter()
            .flat_map(|m| m.to_cols_array())
            .flat_map(f32::to_le_bytes),
    );
    doc["buffers"][0]["byteLength"] = json!(bytes.len());
    std::fs::write(root.join("assets/body.bin"), bytes).unwrap();
    doc["accessors"]
        .as_array_mut()
        .unwrap()
        .push(json!({"bufferView":6,"componentType":5126,"count":2,"type":"MAT4"}));
    doc["skins"] = json!([{"joints":[0,3]},{"joints":[3,0],"inverseBindMatrices":6}]);
    doc["scenes"][0]["nodes"] = json!([0, 1, 2, 3, 4]);
    std::fs::write(path, doc.to_string()).unwrap();
    let cooked = og_cook::cook_project(&root, &og_cook::CookOptions::default()).unwrap();
    assert!(cooked.ok(), "{:?}", cooked.errors());
    set_hooks(Rc::new(Fetched::default()));
    og_host_begin_bundle();
    let encode = |v: Value| wire::encode_value(&wire::WireValue::from(v));
    let game = og_game_game(Some(&encode(json!({"seed": 5}))));
    let engine = og_engine_create(game, &encode(json!({"root": &*root}))).unwrap();
    let drawn = Rc::new(RefCell::new(Vec::new()));
    set_render_backend(engine, Some(Box::new(Recorder(drawn.clone())))).unwrap();
    let model = og_load_gltf(engine, "base/body".into(), None).unwrap();
    let anim = og_load_animation(engine, "base/body".into()).unwrap();
    let emitter = og_load_emitter(engine, "base/dust".into()).unwrap();
    let roles = |skin| {
        og_anim_humanoid(
            engine,
            Some(&encode(json!({"skeleton":anim.skeleton,"skin":skin}))),
        )
    };
    let first = roles(0).unwrap().to_json();
    let second = roles(1).unwrap().to_json();
    assert_eq!(first["bones"][0]["joint"], 0);
    assert_eq!(second["bones"][0]["joint"], 1);
    assert_eq!(first["bones"][0]["weighted"], true);
    assert_eq!(second["bones"][0]["weighted"], false);
    assert_eq!(first["missingCore"][0], "spine");
    assert_eq!(first["invalidChains"], json!(["head"]));
    assert!(first["forward"].is_null());
    assert_eq!(
        second["bones"][0]["nodeIndex"],
        first["bones"][0]["nodeIndex"]
    );
    assert_eq!(second["bones"][1]["bone"], "head");
    assert!(second["bones"][1]["joint"].is_null());
    assert!(roles(2).is_err());
    let rig = og_physics_ragdoll_rig_from_skeleton(
        engine,
        anim.skeleton as f64,
        &encode(json!([0])),
        Some(&encode(json!({"skin":1}))),
    )
    .unwrap();
    assert_eq!(rig.skin, 1);
    assert_eq!(rig.bones[0].position.x, 3.0);
    let e = og_world_spawn(engine, None).unwrap() as f64;
    for (component, fields) in [
        ("og.Model", json!({"asset":model})),
        ("og.Skeleton", json!({"asset":anim.skeleton})),
        ("og.AnimationPlayer", json!({"clip":anim.clips[0].clip})),
        ("og.ParticleSystem", json!({"emitter":emitter})),
        ("og.ParticleSurface", json!({"source":0})),
        ("og.Garment", json!({"mesh":0,"pinTop":2.0})),
    ] {
        og_world_insert(engine, e, component.into(), Some(&encode(fields))).unwrap();
    }
    let births = || og_world_events(engine, "og.ParticleEvent".into());
    assert!(births().is_empty());
    assert!(og_engine_advance(engine, 30).ok);
    let events = births();
    let points = og_physics_garment_points(engine, e).unwrap();
    assert!(og_engine_frame(engine, 0.0).ok);
    let matrices = drawn.borrow();
    assert_eq!(matrices.len(), 3);
    let xs: Vec<_> = events
        .iter()
        .map(|e| e.to_json()["position"]["x"].as_f64().unwrap())
        .collect();
    // Both mesh consumers take the first bound instance: 3 + (-1) = 2.
    assert!(
        !xs.is_empty() && xs.iter().all(|x| (2.0..=3.0).contains(x)),
        "{xs:?}"
    );
    assert_eq!(points.len(), 3);
    assert!(
        points.iter().all(|p| (2.0..=3.0).contains(&p.x)),
        "{points:?}"
    );
    assert_eq!(matrices[0].w_axis.x, 2.0);
    assert!(matrices[1].x_axis.z < -0.5);
    assert_eq!(matrices[2].w_axis.x, 7.0);
    assert_eq!(matrices[2].x_axis.x, 1.0);
    drop(matrices);
    // The same skin passes on the ordinary path, but a single crowd
    // palette cannot draw both joint orders. Keep all three rigid parts.
    let crowd = og_world_spawn(engine, None).unwrap() as f64;
    for (component, fields) in [
        ("og.Model", json!({"asset":model})),
        (
            "og.CrowdAnimation",
            json!({"skeleton":anim.skeleton,"clip":anim.clips[0].clip}),
        ),
    ] {
        og_world_insert(engine, crowd, component.into(), Some(&encode(fields))).unwrap();
    }
    assert!(og_engine_advance(engine, 1).ok);
    assert!(og_engine_frame(engine, 0.0).ok);
    assert_eq!(drawn.borrow().len(), 6);
    assert!(og_engine_destroy(engine));
}

#[test]
fn particle_events_follow_tick_skin_and_morph_restore_and_fall_back_after_despawn() {
    use wire::ToJson;
    let root = std::path::PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
        .join(format!("particle-surface-{}", std::process::id()));
    turning_triangle(&root);
    let cooked = og_cook::cook_project(&root, &og_cook::CookOptions::default()).unwrap();
    assert!(cooked.ok(), "{:?}", cooked.errors());
    set_hooks(Rc::new(Fetched::default()));
    og_host_begin_bundle();
    let encode = |v: Value| wire::encode_value(&wire::WireValue::from(v));
    let game = og_game_game(Some(&encode(json!({"seed":5}))));
    let engine = og_engine_create(game, &encode(json!({"root":root}))).unwrap();
    let animation = og_load_animation(engine, "base/body".into()).unwrap();
    let model = og_load_gltf(engine, "base/body".into(), None).unwrap();
    let emitter = og_load_emitter(engine, "base/dust".into()).unwrap();
    let spawn = |x: i32| {
        og_world_spawn(
            engine,
            Some(&encode(json!({"position":{"x":x,"y":0,"z":0}}))),
        )
        .unwrap() as f64
    };
    let source = spawn(5);
    let system = spawn(-10);
    for (entity, component, fields) in [
        (source, "og.Model", json!({"asset":model})),
        (source, "og.Skeleton", json!({"asset":animation.skeleton})),
        (
            source,
            "og.AnimationPlayer",
            json!({"clip":animation.clips[0].clip,"loop":false,"fade":0}),
        ),
        (source, "og.Blendshapes", json!({"w0":0.5})),
        (system, "og.ParticleSystem", json!({"emitter":emitter})),
        (system, "og.ParticleSurface", json!({"source":source})),
    ] {
        og_world_insert(engine, entity, component.into(), Some(&encode(fields))).unwrap();
    }
    // Enable events before stepping. No frame or backend supplies a pose.
    let births = || {
        og_world_events(engine, "og.ParticleEvent".into())
            .iter()
            .map(|e| e.to_json())
            .collect::<Vec<_>>()
    };
    assert!(births().is_empty());
    let advance = |ticks| {
        assert!(og_engine_advance(engine, ticks).ok);
        let events = births();
        assert!(!events.is_empty());
        events
    };
    // The half-weight morph offsets the triangle by +2Z. The joint then
    // rotates that offset to +2X, relative to the model, not the emitter.
    for event in advance(2) {
        assert!(
            (event["position"]["z"].as_f64().unwrap() - 2.0).abs() < 0.15,
            "{event}"
        );
    }
    let saved = og_world_snapshot(engine, None).unwrap();
    let turned = advance(63);
    let hash = || {
        let wire::DumpResult::World(world) = og_engine_probe_dump(engine, None).unwrap() else {
            panic!("expected a world dump");
        };
        world.hash
    };
    let expected = hash();
    for event in &turned {
        assert!(
            (event["position"]["x"].as_f64().unwrap() - 7.0).abs() < 0.01,
            "{event}"
        );
    }
    og_world_restore(engine, saved, None).unwrap();
    assert_eq!(advance(63), turned);
    assert_eq!(hash(), expected);
    og_world_despawn(engine, source).unwrap();
    for event in advance(1) {
        assert!(
            (event["position"]["x"].as_f64().unwrap() + 10.0).abs() <= 0.501,
            "{event}"
        );
        assert!(
            event["index"].as_f64().unwrap() > turned.last().unwrap()["index"].as_f64().unwrap()
        );
    }
    assert!(og_engine_destroy(engine));
    std::fs::remove_dir_all(root).unwrap();
}

/// Hair on a scalp that only lies on a model goes with its skin: with its
/// joints and its blendshapes, wherever the coat's own entity stands.
#[test]
fn a_scalp_follows_the_skin_it_lies_on() {
    let root = std::path::PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
        .join(format!("groom-skin-{}", std::process::id()));
    turning_triangle(&root);
    let cooked = og_cook::cook_project(&root, &og_cook::CookOptions::default()).unwrap();
    assert!(cooked.ok(), "{:?}", cooked.errors());
    set_hooks(Rc::new(Fetched::default()));
    og_host_begin_bundle();
    let encode = |v: Value| wire::encode_value(&wire::WireValue::from(v));
    let game = og_game_game(Some(&encode(json!({"seed":5}))));
    let engine = og_engine_create(game, &encode(json!({"root":root}))).unwrap();
    let animation = og_load_animation(engine, "base/body".into()).unwrap();
    let model = og_load_gltf(engine, "base/body".into(), None).unwrap();
    let spawn = |x: i32| {
        let at = json!({"position":{"x":x,"y":0,"z":0}});
        og_world_spawn(engine, Some(&encode(at))).unwrap() as f64
    };
    let (body, coat) = (spawn(5), spawn(1));
    for (entity, component, fields) in [
        (body, "og.Model", json!({"asset":model})),
        (body, "og.Skeleton", json!({"asset":animation.skeleton})),
        (
            body,
            "og.AnimationPlayer",
            json!({"clip":animation.clips[0].clip,"loop":false,"fade":0}),
        ),
        (body, "og.Blendshapes", json!({"w0":0.5})),
        (coat, "og.Parent", json!({"entity":body})),
    ] {
        og_world_insert(engine, entity, component.into(), Some(&encode(fields))).unwrap();
    }
    // A centimetre off the model's triangle, sharing no vertex with it.
    let scalp = json!({"positions":[0.2,0.1,0.01, 0.6,0.1,0.01, 0.2,0.5,0.01]});
    let style = json!({"guides":4,"strands":4,"segments":4,"length":0.1});
    let hair = og_groom_create(engine, Some(&encode(scalp)), Some(&encode(style))).unwrap() as f64;
    let step = |skin: Value| {
        let input = json!({"entity":coat,"skin":skin,"gravity":{"x":0,"y":0,"z":0}});
        og_groom_step(engine, hair, 1.0 / 60.0, Some(&encode(input)))
    };
    let skin = json!({"entity":body,"primitive":0});
    let grown = og_groom_guides(engine, hair).unwrap();
    // Not posed before the first tick: the scalp stays where it was given.
    step(skin.clone()).unwrap();
    assert_eq!(og_groom_guides(engine, hair).unwrap()[0], grown[0]);
    for _ in 0..90 {
        assert!(og_engine_advance(engine, 1).ok);
        step(skin.clone()).unwrap();
    }
    // The morph lifts the model by 2 along z and the joint turns z to x; the
    // coat's own entity stands 1 along x in the model.
    let guides = og_groom_guides(engine, hair).unwrap();
    for (guide, was) in guides.chunks(15).zip(grown.chunks(15)) {
        for (axis, at) in [1.01, was[1], -was[0]].into_iter().enumerate() {
            assert!((guide[axis] - at).abs() < 1e-3, "{guide:?} {was:?}");
        }
        assert!(guide[12] - guide[0] > 0.05, "{guide:?}");
    }
    // How far the hair leans from the way out of its scalp a tick on.
    let leans = || {
        assert!(og_engine_advance(engine, 1).ok);
        step(skin.clone()).unwrap();
        let guides = og_groom_guides(engine, hair).unwrap();
        let at = |g: usize, j: usize| glam::Vec3::from_slice(&guides[15 * g + 3 * j..]);
        let out = (at(1, 0) - at(0, 0)).cross(at(2, 0) - at(0, 0)).normalize();
        (0..4)
            .map(|g| og_core::math::acos((at(g, 4) - at(g, 0)).normalize().dot(out).abs()))
            .fold(0f32, f32::max)
    };
    let place = |z: f32| {
        let at = json!({"position":{"x":5,"y":0,"z":z}});
        og_world_set(engine, body, "og.Transform".into(), &encode(at)).unwrap();
    };
    let seek = |time: f32| {
        let to = json!({"time":time});
        og_world_set(engine, body, "og.AnimationPlayer".into(), &encode(to)).unwrap();
    };
    // It goes along where its model is said to be moved and where its clip is
    // sought, but not where the model goes that far by itself.
    let still = leans();
    assert!(still < 0.1, "{still}");
    place(3.0);
    og_render_snap(engine, body).unwrap();
    let snapped = leans();
    assert!(snapped < 0.15, "{snapped}");
    seek(0.0);
    let sought = leans();
    assert!(sought < 0.15, "{sought}");
    seek(5.0);
    for _ in 0..90 {
        leans();
    }
    place(3.5);
    let left = leans();
    assert!(left > 0.3, "{left}");
    assert!(step(json!({"entity":coat,"primitive":0})).is_err());
    assert!(og_engine_destroy(engine));
    std::fs::remove_dir_all(root).unwrap();
}

/// A skinned model in a streaming group animates while its group loads:
/// hidden, with a note naming its group, and the world replays the
/// same whether the group lands early, late, or after a restore taken
/// before it landed.
#[test]
fn a_skinned_model_animates_the_same_while_its_group_loads() {
    use wire::ToJson;
    let root = std::path::PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
        .join(format!("skin-stream-{}", std::process::id()));
    turning_triangle(&root);
    std::fs::write(
        root.join("content/scene.ts"),
        "import {file,ref} from '@origingame/engine/author';export default file.scene({streams:{cast:{assets:[ref('base/body')]}}});",
    )
    .unwrap();
    let cooked = og_cook::cook_project(&root, &og_cook::CookOptions::default()).unwrap();
    assert!(cooked.ok(), "{:?}", cooked.errors());
    let hold = Rc::new(std::cell::Cell::new(true));
    set_hooks(Rc::new(Held(hold.clone())));
    let encode = |v: Value| wire::encode_value(&wire::WireValue::from(v));
    // A fresh engine with the model looping its clip, its group asked for.
    let start = |drawn: Rc<std::cell::Cell<usize>>| {
        og_host_begin_bundle();
        let game = og_game_game(Some(&encode(json!({"seed": 5}))));
        let engine = og_engine_create(game, &encode(json!({"root": root}))).unwrap();
        set_render_backend(engine, Some(Box::new(Counter(drawn)))).unwrap();
        og_stream_request(engine, "cast".into()).unwrap();
        engine
    };
    // Its assets, loaded as a game's boot does.
    let load = |engine: u32| {
        assert!(og_world_events(engine, "og.ParticleEvent".into()).is_empty());
        (
            og_load_gltf(engine, "base/body".into(), None).unwrap(),
            og_load_animation(engine, "base/body".into()).unwrap(),
            og_load_emitter(engine, "base/dust".into()).unwrap(),
        )
    };
    let spawn = |engine: u32| {
        let (model, animation, emitter) = load(engine);
        let entity = og_world_spawn(engine, None).unwrap() as f64;
        for (component, fields) in [
            ("og.Model", json!({"asset": model})),
            ("og.Skeleton", json!({"asset": animation.skeleton})),
            ("og.Blendshapes", json!({"w0":0.5})),
            ("og.Garment", json!({"mesh":0,"simulation":"visual"})),
            ("og.ParticleSystem", json!({"emitter":emitter})),
            ("og.ParticleSurface", json!({"source":0})),
            (
                "og.AnimationPlayer",
                json!({"clip": animation.clips[0].clip, "loop": true, "fade": 0}),
            ),
        ] {
            og_world_insert(engine, entity, component.into(), Some(&encode(fields))).unwrap();
        }
    };
    let hash = |engine: u32| {
        let wire::DumpResult::World(world) = og_engine_probe_dump(engine, None).unwrap() else {
            panic!("expected a world dump");
        };
        world.hash
    };
    // Runs to tick 120 with the pack landing at tick `lands`.
    let run = |engine: u32, from: u32, lands: u32| {
        for tick in from..120 {
            hold.set(tick < lands);
            let a = og_engine_advance(engine, 1);
            assert!(a.ok, "tick {tick}: {a:?}");
        }
        assert!(og_engine_frame(engine, 0.0).ok);
        hash(engine)
    };

    // Ticks until a frame shows what a landed group brings. A resident
    // group's model is still to be decoded, by threads every engine of the
    // process shares: how many ticks that takes is the machine's affair.
    let until = |engine: u32, shows: &dyn Fn() -> bool| {
        for _ in 0..60_000 {
            if shows() {
                return;
            }
            assert!(og_engine_advance(engine, 1).ok);
            assert!(og_engine_frame(engine, 0.0).ok);
            std::thread::sleep(std::time::Duration::from_millis(1));
        }
        panic!(
            "never shown: {:?}",
            og_stream_status(engine, "cast".into()).unwrap()
        );
    };

    // A requested pack is loading, not a missing request.
    let drawn = Rc::new(std::cell::Cell::new(0));
    let early = start(drawn.clone());
    spawn(early);
    hold.set(true);
    assert!(og_engine_advance(early, 10).ok);
    // Even before the first frame or the pack, self-sampling sees the
    // turned, morphed triangle, not the emitter's unit cube.
    let births = og_world_events(early, "og.ParticleEvent".into());
    assert!(!births.is_empty());
    for event in births {
        assert!(event.to_json()["position"]["z"].as_f64().unwrap() > 1.0);
    }
    assert!(og_engine_frame(early, 0.0).ok);
    assert_eq!(drawn.get(), 0, "drawn before its group landed");
    assert!(matches!(
        og_stream_status(early, "cast".into()).unwrap().state,
        wire::StreamState::Loading
    ));
    assert!(
        !og_engine_take_log(early)
            .iter()
            .any(|l| l.text.contains("og.stream.request"))
    );
    let early_hash = run(early, 10, 12);
    assert!(matches!(
        og_stream_status(early, "cast".into()).unwrap().state,
        wire::StreamState::Resident
    ));
    until(early, &|| drawn.get() == 1);
    let cloth = Rc::new(RefCell::new(None));
    set_render_backend(early, Some(Box::new(GarmentDraw(cloth.clone())))).unwrap();
    // The tick after the model is in place poses its garment.
    assert!(og_engine_advance(early, 1).ok);
    assert!(og_engine_frame(early, 0.).ok);
    assert!(cloth.borrow().as_ref().unwrap().visual.is_some());
    og_stream_release(early, "cast".into()).unwrap();
    assert!(og_engine_advance(early, 2).ok);
    assert!(og_engine_frame(early, 0.).ok);
    assert!(cloth.borrow().is_none());
    og_stream_request(early, "cast".into()).unwrap();
    until(early, &|| {
        cloth.borrow().as_ref().is_some_and(|c| c.visual.is_some())
    });
    assert!(og_engine_destroy(early));

    let late = start(Rc::default());
    spawn(late);
    assert_eq!(
        run(late, 0, 100),
        early_hash,
        "a late group changed the world"
    );
    assert!(og_engine_destroy(late));

    // A snapshot taken while the group is still loading restores and
    // replays to the same world.
    let saved = start(Rc::default());
    spawn(saved);
    hold.set(true);
    assert!(og_engine_advance(saved, 40).ok);
    let snap = og_world_snapshot(saved, None).unwrap();
    assert!(og_engine_destroy(saved));
    let restored = start(Rc::default());
    load(restored);
    og_world_restore(restored, snap, None).unwrap();
    assert_eq!(run(restored, 40, 60), early_hash, "the restore diverged");
    assert!(og_engine_destroy(restored));
    std::fs::remove_dir_all(root).unwrap();
}

/// A declared group may intentionally stay unloaded until requested.
#[test]
fn a_model_whose_group_is_never_asked_for_stays_unloaded() {
    let root = std::path::PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
        .join(format!("unasked-stream-{}", std::process::id()));
    crate::init_project(&root);
    std::fs::create_dir_all(root.join("assets")).unwrap();
    std::fs::create_dir_all(root.join("content")).unwrap();
    let bytes: Vec<u8> = [0.0f32, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0, 0.0]
        .iter()
        .flat_map(|f| f.to_le_bytes())
        .collect();
    let source = json!({
        "asset":{"version":"2.0"}, "buffers":[{"uri":"box.bin","byteLength":bytes.len()}],
        "bufferViews":[{"buffer":0,"byteOffset":0,"byteLength":bytes.len()}],
        "accessors":[{"bufferView":0,"componentType":5126,"count":3,"type":"VEC3","min":[0,0,0],"max":[1,1,0]}],
        "meshes":[{"primitives":[{"attributes":{"POSITION":0}}]}],
        "nodes":[{"mesh":0}], "scenes":[{"nodes":[0]}], "scene":0
    });
    std::fs::write(root.join("assets/box.bin"), &bytes).unwrap();
    std::fs::write(root.join("assets/box.gltf"), source.to_string()).unwrap();
    std::fs::write(
        root.join("content/box.ts"),
        "import {file} from '@origingame/engine/author';export default file.import({kind:'model',source:'assets/box.gltf'});",
    )
    .unwrap();
    std::fs::write(
        root.join("content/scene.ts"),
        "import {file,ref} from '@origingame/engine/author';export default file.scene({streams:{race:{assets:[ref('base/box')]}}});",
    )
    .unwrap();
    let cooked = og_cook::cook_project(&root, &og_cook::CookOptions::default()).unwrap();
    assert!(cooked.ok(), "{:?}", cooked.errors());
    set_hooks(Rc::new(Fetched::default()));
    let encode = |v: Value| wire::encode_value(&wire::WireValue::from(v));
    og_host_begin_bundle();
    let game = og_game_game(Some(&encode(json!({"seed": 5}))));
    let engine = og_engine_create(game, &encode(json!({"root": root}))).unwrap();
    let drawn = Rc::new(std::cell::Cell::new(0));
    set_render_backend(engine, Some(Box::new(Counter(drawn.clone())))).unwrap();
    let model = og_load_gltf(engine, "base/box".into(), None).unwrap();
    for _ in 0..2 {
        let entity = og_world_spawn(engine, None).unwrap() as f64;
        let fields = encode(json!({"asset": model}));
        og_world_insert(engine, entity, "og.Model".into(), Some(&fields)).unwrap();
    }
    for _ in 0..3 {
        assert!(og_engine_advance(engine, 5).ok);
        assert!(og_engine_frame(engine, 0.0).ok);
    }
    assert_eq!(drawn.get(), 0, "drawn with its group not resident");
    assert!(matches!(
        og_stream_status(engine, "race".into()).unwrap().state,
        wire::StreamState::Unloaded
    ));
    assert!(
        !og_engine_take_log(engine)
            .iter()
            .any(|l| l.text.contains("\"race\""))
    );
    assert!(og_engine_destroy(engine));
    std::fs::remove_dir_all(root).unwrap();
}

/// A gait's feet over physics' ground: each landing is one step of
/// og.SurfaceContact, with the foot, what lies under it and how fast it came
/// down, whatever it walks over and wherever the run was saved.
#[test]
fn a_gaits_feet_tell_each_landing_once_with_what_they_land_on() {
    use og_anim::{Gait, GaitLeg, NONE, Skeleton, SkeletonAsset, SkeletonNode, Trs};
    use og_core::glam::{Quat, Vec3};
    use og_ecs::transform::Transform;
    use og_ecs::{Entity, World, WorldDesc};
    use og_physics::{
        CharacterController, Collider, Physics, SURFACE_STEP, SurfaceContact, WaterSurface,
    };
    const STAIRS: f32 = 4.0;
    const MUD: f32 = 8.0;
    let height = |z: f32| 0.16 * ((z - STAIRS) / 0.4).floor().clamp(0.0, 5.0);
    let build = || {
        let mut w = World::new(&WorldDesc {
            tick_rate: 60,
            seed: 8,
        })
        .unwrap();
        let anim = og_anim::install(&mut w).unwrap();
        let physics = og_physics::install(&mut w, Physics::default()).unwrap();
        let (queries, start) = physics.query_system();
        w.add_system(queries, start).unwrap();
        w.move_system_before(og_physics::QUERY_SYSTEM_NAME, og_anim::SYSTEM_NAME)
            .unwrap();
        og_physics::enable_surface_contacts(&mut w, og_physics::SYSTEM_NAME).unwrap();
        connect_animation_physics(&mut w, &anim, physics, None).unwrap();
        let node = |name: &str, parent: u32, at: [f32; 3]| SkeletonNode {
            name: name.into(),
            parent,
            rest: Trs::new(Vec3::from(at), Quat::IDENTITY, Vec3::ONE),
            mesh: NONE,
        };
        let legs = SkeletonAsset {
            nodes: vec![
                node("hips", NONE, [0.0, 1.0, 0.0]),
                node("thigh.L", 0, [0.15, 0.0, 0.0]),
                node("shin.L", 1, [0.0, -0.45, 0.0]),
                node("foot.L", 2, [0.0, -0.45, 0.0]),
                node("thigh.R", 0, [-0.15, 0.0, 0.0]),
                node("shin.R", 4, [0.0, -0.45, 0.0]),
                node("foot.R", 5, [0.0, -0.45, 0.0]),
            ],
            ..Default::default()
        };
        anim.add_skeleton(1, legs).unwrap();
        // Stone, a stair of it, then mud with a puddle on it.
        let mut slab = |from: f32, to: f32, top: f32, surface_tag: u32| {
            w.spawn((
                Transform::at(Vec3::new(0.0, top - 0.5, 0.5 * (from + to))),
                Collider {
                    surface_tag,
                    ..Collider::cuboid(Vec3::new(6.0, 1.0, to - from))
                },
            ))
            .unwrap();
        };
        slab(-4.0, STAIRS + 0.4, 0.0, 5);
        for k in 1..5 {
            let z = STAIRS + 0.4 * k as f32;
            slab(z, z + 0.4, height(z + 0.1), 5);
        }
        slab(STAIRS + 2.0, MUD, height(MUD), 5);
        slab(MUD, 30.0, height(MUD), 7);
        w.spawn((
            Transform::at(Vec3::new(0.0, height(MUD) + 0.1, MUD + 4.0)),
            WaterSurface {
                size: 8.0,
                depth: 0.1,
                ..Default::default()
            },
        ))
        .unwrap();
        let walker = w
            .spawn((
                Transform::default(),
                Skeleton {
                    asset: 1,
                    ..Default::default()
                },
                Gait::default(),
            ))
            .unwrap();
        let feet = ["foot.L", "foot.R"].map(|bone| {
            w.spawn((GaitLeg {
                skeleton: walker.to_bits(),
                bone: og_core::Str64::new(bone).unwrap(),
                ..Default::default()
            },))
                .unwrap()
        });
        (w, walker, feet)
    };
    // Walks on for `ticks`: the steps told, and the feet seen to land.
    let walk = |w: &mut World, walker: Entity, feet: [Entity; 2], speed: f32, ticks: u32| {
        let stands = |w: &World| feet.map(|f| w.get::<GaitLeg>(f).unwrap().planted);
        let (mut told, mut landed) = (Vec::new(), Vec::new());
        for _ in 0..ticks {
            let mut at = w.get::<Transform>(walker).unwrap();
            at.position.z += speed / 60.0;
            at.position.y = height(at.position.z);
            w.insert(walker, at).unwrap();
            let stood = stands(w);
            w.step().unwrap();
            for (k, now) in stands(w).into_iter().enumerate() {
                if now && !stood[k] {
                    landed.push(k as u32 + 1);
                }
            }
            let steps = w.pending_events::<SurfaceContact>().unwrap();
            told.extend(steps.into_iter().filter(|c| c.kind == SURFACE_STEP));
        }
        (told, landed)
    };
    let (mut w, walker, feet) = build();
    // Standing up is no step.
    let (none, _) = walk(&mut w, walker, feet, 0.0, 30);
    assert_eq!(none, []);
    let (told, landed) = walk(&mut w, walker, feet, 1.2, 600);
    let parts: Vec<u32> = told.iter().map(|c| c.part).collect();
    assert_eq!(parts, landed);
    let (mut dry, mut wet) = (0, 0);
    for c in &told {
        assert_eq!(c.entity, walker.to_bits());
        assert!(c.approach > 0.05, "a silent step: {c:?}");
        let mud = c.point.z > MUD;
        assert_eq!(c.other_surface_tag, if mud { 7 } else { 5 }, "{c:?}");
        assert_eq!(c.water_depth > 0.05, mud, "{c:?}");
        *if mud { &mut wet } else { &mut dry } += 1;
    }
    assert!(dry > 10 && wet > 5, "{dry} on stone, {wet} in the puddle");

    // It comes down harder the faster it goes.
    let hard = |speed: f32| {
        let (mut w, walker, feet) = build();
        let (told, _) = walk(&mut w, walker, feet, speed, (3.0 / speed * 60.0) as u32);
        told.iter().map(|c| c.approach).sum::<f32>() / told.len() as f32
    };
    let [slow, walks, runs] = [0.6, 1.2, 3.0].map(hard);
    assert!(
        slow < walks && 1.4 * walks < runs,
        "{slow}, {walks}, {runs} m/s"
    );

    // In a controller that counts strides of its own each foot is still told
    // once: falling to the ground, standing there and walking off.
    let (mut w, walker, feet) = build();
    w.insert(walker, Transform::at(Vec3::Y * 1.5)).unwrap();
    let capsule = Collider {
        offset: Vec3::Y * 0.7,
        ..Collider::capsule(0.3, 0.8)
    };
    w.insert(walker, capsule).unwrap();
    let controller = CharacterController {
        step_length: 0.4,
        ..Default::default()
    };
    w.insert(walker, controller).unwrap();
    let (mut told, mut landed) = (Vec::new(), 0);
    for tick in 0..240 {
        if tick == 90 {
            let mut c = w.get::<CharacterController>(walker).unwrap();
            c.movement = Vec3::Z * 1.2;
            w.insert(walker, c).unwrap();
        }
        let stood = feet.map(|f| w.get::<GaitLeg>(f).unwrap().planted);
        w.step().unwrap();
        let stands = feet.map(|f| w.get::<GaitLeg>(f).unwrap().planted);
        if tick >= 90 {
            landed += (0..2).filter(|&k| stands[k] && !stood[k]).count();
        }
        let steps = w.pending_events::<SurfaceContact>().unwrap();
        told.extend(
            steps
                .into_iter()
                .filter(|c| c.kind == SURFACE_STEP)
                .map(|c| (tick, c)),
        );
    }
    let (_, fell) = told.remove(0);
    assert_eq!((fell.entity, fell.part), (walker.to_bits(), 0));
    assert!(fell.approach > 3.0, "{fell:?}");
    assert!(told.len() > 3 && told.len() == landed, "{landed}: {told:?}");
    assert!(
        told.iter().all(|(tick, c)| *tick >= 90 && c.part > 0),
        "{told:?}"
    );

    // Posed every few ticks, it lands in ones time stands still in too, and
    // the puddle is as deep then.
    let (mut w, walker, feet) = build();
    let start = Transform::at(Vec3::new(0.0, height(MUD), MUD + 0.5));
    w.insert(walker, start).unwrap();
    let mut slow = w.get::<Skeleton>(walker).unwrap();
    slow.update_every = 4;
    w.insert(walker, slow).unwrap();
    let mut stopped = 0;
    for tick in 0..300 {
        let still = tick > 30 && tick % 3 != 0;
        if still {
            w.hit_stop(1).unwrap();
        }
        let (told, _) = walk(&mut w, walker, feet, 1.2, 1);
        for c in told {
            assert!(c.water_depth > 0.05, "tick {tick}, still {still}: {c:?}");
            stopped += u32::from(still);
        }
    }
    assert!(stopped > 2, "{stopped} steps while time stood still");

    // Saved in mid stride, it goes on with the same steps.
    let (mut w, walker, feet) = build();
    walk(&mut w, walker, feet, 1.2, 97);
    let save = w.snapshot();
    let (rest, _) = walk(&mut w, walker, feet, 1.2, 300);
    let (mut again, ..) = build();
    for world in [&mut w, &mut again] {
        world.restore(&save).unwrap();
        assert_eq!(walk(world, walker, feet, 1.2, 300).0, rest);
    }
}
