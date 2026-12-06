//! The typed wire readers (src/wire.rs over the generated types): what the
//! IDL refuses, the engine refuses.

use super::temp;

fn encode(value: serde_json::Value) -> Vec<u8> {
    og_runtime::wire::encode_value(&og_runtime::wire::WireValue::from(value))
}

/// Tune discovers checked targets even for unnamed prefab instances; runtime
/// ids and overridden instance names are not author identities.
#[test]
fn tune_discovers_authored_targets_from_live_scene_placements() {
    use og_runtime::*;
    use serde_json::{Value, json};
    use std::rc::Rc;
    struct Files;
    impl Hooks for Files {
        fn dispatch(&self, _: &Dispatch) -> Result<Value, String> {
            Ok(Value::Null)
        }
        fn read_asset(&self, path: &str) -> Fetch<Vec<u8>> {
            match std::fs::read(path) {
                Ok(bytes) => Fetch::Ready(bytes),
                Err(e) => Fetch::Failed(e.to_string()),
            }
        }
    }
    let root = temp::TempDir::new("tune-authored-targets");
    crate::init_project(&root);
    std::fs::create_dir_all(root.join("content")).unwrap();
    std::fs::write(root.join("content/rig.ts"), "import {file} from '@origingame/engine/author';export default file.prefab({entity:{name:'rig',children:[{name:'lens',components:{'og.OrbitCamera':{distance:13}}}]}});").unwrap();
    std::fs::write(root.join("content/room.ts"), "import {file,ref} from '@origingame/engine/author';export default file.scene({entities:[{name:'placed',prefab:ref('base/rig'),edits:[{kind:'override',path:'lens',components:{'og.OrbitCamera':{azimuth:0.7}}}]}]});").unwrap();
    let report = og_cook::cook_project(&root, &og_cook::CookOptions::default()).unwrap();
    assert!(report.ok(), "{:?}", report.errors());
    set_hooks(Rc::new(Files));
    og_host_begin_bundle();
    let game = og_game_game(Some(&encode(json!({"seed":1}))));
    let engine = og_engine_create(game, &encode(json!({"root":root.to_str().unwrap()}))).unwrap();
    let scene = og_load_scene(engine, "base/room".into()).unwrap() as f64;
    og_world_instantiate(engine, scene, None).unwrap();
    let bounds =
        wire::ToJson::to_json(&og_runtime_probe_bounds(engine, "placed/lens".into()).unwrap());
    for field in ["distance", "azimuth"] {
        assert_eq!(
            bounds[format!("og.OrbitCamera.{field}")]["authoredTarget"],
            json!({"scene":"base/room","entity":"placed/placed/lens","component":"og.OrbitCamera","field":field})
        );
    }
    assert!(
        bounds["og.OrbitCamera.polar"]
            .get("authoredTarget")
            .is_none()
    );
    let prefab = og_load_prefab(engine, "base/rig".into()).unwrap() as f64;
    for _ in 0..2 {
        let placed = og_world_instantiate(engine, prefab, None).unwrap() as f64;
        let rig = og_world_children(engine, placed)[0] as f64;
        let lens = og_world_children(engine, rig)[0] as f64;
        let entity = og_ecs::Entity::from_bits(lens as u64);
        let id = format!("#{}.{}", entity.index(), entity.generation());
        let bounds = wire::ToJson::to_json(&og_runtime_probe_bounds(engine, id).unwrap());
        assert_eq!(
            bounds["og.OrbitCamera.distance"]["authoredTarget"],
            json!({"scene":"base/rig","entity":"rig/lens","component":"og.OrbitCamera","field":"distance"})
        );
        assert!(
            bounds["og.OrbitCamera.azimuth"]
                .get("authoredTarget")
                .is_none()
        );
    }
    // A source site is development data, not a second authoring path in a
    // publish blob. Even a development probe cannot recover it after refresh.
    let published = og_cook::cook_project(
        &root,
        &og_cook::CookOptions {
            publish: true,
            ..Default::default()
        },
    )
    .unwrap();
    assert!(published.ok(), "{:?}", published.errors());
    let refreshed = dev_refresh(engine).unwrap();
    assert!(refreshed.warnings.is_empty());
    let bounds =
        wire::ToJson::to_json(&og_runtime_probe_bounds(engine, "placed/lens".into()).unwrap());
    assert!(bounds.as_object().is_some_and(|rows| !rows.is_empty()));
    assert!(
        bounds
            .as_object()
            .unwrap()
            .values()
            .all(|row| row.get("authoredTarget").is_none())
    );
    assert!(og_engine_destroy(engine));
}

/// A delivery dependency is available before its parent's completion, cannot
/// be released under that parent, and cannot shadow an already-open identity.
#[test]
fn delivery_dependencies_are_pinned_and_asset_identities_are_global() {
    use og_runtime::*;
    use serde_json::{Value, json};
    use std::{cell::Cell, rc::Rc};
    struct Files(Rc<Cell<bool>>);
    impl Hooks for Files {
        fn dispatch(&self, _: &Dispatch) -> Result<Value, String> {
            Ok(Value::Null)
        }
        fn read_asset(&self, path: &str) -> Fetch<Vec<u8>> {
            if self.0.get() && path.ends_with("delivery/shared/bundle.ogb") {
                return Fetch::Pending;
            }
            match std::fs::read(path) {
                Ok(bytes) => Fetch::Ready(bytes),
                Err(e) => Fetch::Failed(e.to_string()),
            }
        }
    }
    let root = temp::TempDir::new("runtime-delivery");
    crate::init_project(&root);
    std::fs::create_dir_all(root.join("content")).unwrap();
    std::fs::write(root.join("project.ts"), "import {defineProject,ref} from '@origingame/engine/author';export default defineProject({name:'delivery',id:'delivery',entry:'src/main.ts',packs:[{id:'shared',include:['base/shared'],roots:[ref('base/shared')]},{id:'north',include:['base/north'],dependsOn:['shared'],roots:[ref('base/north')]}]});").unwrap();
    for name in ["shared", "north"] {
        std::fs::write(root.join(format!("content/{name}.ts")), format!("import {{file}} from '@origingame/engine/author';export default file.scene({{entities:[{{name:'{name}',components:{{'og.Transform':{{position:[2,3,0],quaternion:[0,0,0,1],scale:[1,1,1]}}}}}}]}});")).unwrap();
    }
    let report = og_cook::cook_project(&root, &og_cook::CookOptions::default()).unwrap();
    assert!(report.ok(), "{:?}", report.errors());
    let delayed = Rc::new(Cell::new(true));
    set_hooks(Rc::new(Files(delayed.clone())));
    og_host_begin_bundle();
    let game = og_game_game(Some(&encode(json!({"seed":1}))));
    let engine = og_engine_create(game, &encode(json!({"root":root.to_str().unwrap()}))).unwrap();
    let north = og_load_bundle(engine, "cooked/delivery/north".into()).unwrap() as f64;
    assert_eq!(og_load_status(engine, north), "pending");
    delayed.set(false);
    let frame = og_engine_advance(engine, 1);
    assert!(frame.ok, "{frame:?}");
    assert_eq!(og_load_status(engine, north), "ready");
    let scene = og_load_scene(engine, "base/shared".into()).unwrap() as f64;
    let placed = og_world_instantiate(engine, scene, None).unwrap() as f64;
    let entity = og_world_children(engine, placed)[0] as f64;
    // Runtime state on an unedited field must survive the source refresh.
    og_world_insert(
        engine,
        entity,
        "og.Transform".into(),
        Some(&encode(json!({"scale":{"x":4,"y":5,"z":6}}))),
    )
    .unwrap();
    std::fs::write(root.join("content/shared.ts"), "import {file} from '@origingame/engine/author';export default file.scene({entities:[{name:'shared',components:{'og.Transform':{position:[7,4,1],quaternion:[0,0,0,1],scale:[1,1,1]}}}]});").unwrap();
    let updated = og_cook::cook_project(&root, &og_cook::CookOptions::default()).unwrap();
    assert!(updated.ok(), "{:?}", updated.errors());
    let refreshed = dev_refresh(engine).unwrap();
    assert!(refreshed.warnings.is_empty(), "{refreshed:?}");
    assert_eq!(og_load_status(engine, north), "ready");
    let wire::WireValue::Object(transform) =
        og_world_get(engine, entity, "og.Transform".into()).unwrap()
    else {
        panic!("expected Transform fields");
    };
    assert_eq!(
        transform["position"],
        wire::WireValue::from(json!({"x":7.0,"y":4.0,"z":1.0}))
    );
    assert_eq!(
        transform["scale"],
        wire::WireValue::from(json!({"x":4.0,"y":5.0,"z":6.0}))
    );
    // The updated cooked scene, not a retained edit, is used by later spawns.
    og_world_despawn(engine, placed).unwrap();
    let later = og_world_instantiate(engine, scene, None).unwrap() as f64;
    let later_entity = og_world_children(engine, later)[0] as f64;
    let wire::WireValue::Object(later_transform) =
        og_world_get(engine, later_entity, "og.Transform".into()).unwrap()
    else {
        panic!("expected Transform fields");
    };
    assert_eq!(
        later_transform["position"],
        wire::WireValue::from(json!({"x":7.0,"y":4.0,"z":1.0}))
    );
    assert_eq!(
        later_transform["scale"],
        wire::WireValue::from(json!({"x":1.0,"y":1.0,"z":1.0}))
    );
    let shared = og_load_bundle(engine, "cooked/delivery/shared".into()).unwrap() as f64;
    og_load_release(engine, shared).unwrap();
    assert!(
        og_load_error(engine, shared)
            .unwrap()
            .contains("still requires")
    );
    // A failed release keeps the original manifest alive; another bundle
    // cannot take over its IDs even when the bytes are identical.
    let duplicate = root.join("duplicate");
    std::fs::create_dir_all(&duplicate).unwrap();
    std::fs::copy(
        root.join("cooked/delivery/north/bundle.ogb"),
        duplicate.join("bundle.ogb"),
    )
    .unwrap();
    let other = og_load_bundle(engine, duplicate.to_str().unwrap().into()).unwrap() as f64;
    assert!(
        og_load_error(engine, other)
            .unwrap()
            .contains("duplicate global asset identity")
    );
    assert!(og_engine_destroy(engine));
}

#[test]
fn a_system_desc_the_idl_refuses_refuses_the_engine() {
    use og_runtime::{og_engine_create, og_game_game, og_host_begin_bundle};
    og_host_begin_bundle();
    // Read by hand, a `when` the IDL does not name ran as `during`.
    og_runtime::og_system_define_system(
        "late".into(),
        &encode(serde_json::json!({"when":"after"})),
        0,
    );
    let game = og_game_game(Some(&encode(serde_json::json!({"seed":1}))));
    let answer = og_engine_create(game, &encode(serde_json::json!({}))).unwrap_err();
    assert!(
        answer.contains("og.system 'late': desc.when: 'after' is not a StateWhen"),
        "{answer}"
    );
}

/// Metadata is generated OGWire; native component bytes remain an in-place view.
#[test]
fn memory_view_metadata_and_resource_epochs_use_the_declared_wire_records() {
    use og_runtime::{wire, *};
    use serde_json::json;

    og_host_begin_bundle();
    let fields = encode(json!([
        {"name":"left","kind":"f64","default":3,"options":{}},
        {"name":"right","kind":"f64","default":11,"options":{}}
    ]));
    og_reflect_define_component("WirePair".into(), &fields).unwrap();
    og_reflect_define_resource("WireSettings".into(), &fields).unwrap();
    let game = og_game_game(Some(&encode(
        json!({"resources":[{"kind":"resource","name":"WireSettings"}]}),
    )));
    let engine = og_engine_create(game, &encode(json!({}))).unwrap();
    let entity = og_world_spawn(engine, None).unwrap() as f64;
    og_world_insert(engine, entity, "WirePair".into(), Some(&encode(json!({})))).unwrap();
    let query = og_world_query(
        engine,
        Some(&encode(
            json!({"with":[{"kind":"component","name":"WirePair"}]}),
        )),
    )
    .unwrap();
    assert_eq!(og_engine_query_archetypes(query, 0), 1);
    // SAFETY: no host call runs while this thread reads its shared buffer (binary MQP2 at SCRATCH_OFFSET).
    let (total, page_epoch, count, types) = unsafe {
        let bytes =
            std::slice::from_raw_parts(shared::address(), og_api::shared_layout::SHARED_BYTES);
        let s = &bytes[og_api::shared_layout::SCRATCH_OFFSET..];
        let w = |i: usize| u32::from_le_bytes(s[i * 4..i * 4 + 4].try_into().unwrap());
        assert_eq!(w(0), og_api::shared_layout::MQP2_MAGIC);
        let total = w(1);
        let epoch = w(3);
        assert_eq!(w(4), 1);
        let count = w(6);
        let n_types = w(7) as usize;
        let types: Vec<u32> = (0..n_types).map(|k| w(8 + k)).collect();
        (total, epoch, count, types)
    };
    assert_eq!(total, 1);
    assert_eq!(count, 1);
    let layout = og_engine_component_layout(engine, "WirePair".into()).unwrap();
    assert!(types.contains(&layout.id));
    assert_eq!(
        og_engine_read_component(engine, entity, layout.id),
        page_epoch
    );
    let (field_idx, field) = layout
        .fields
        .iter()
        .enumerate()
        .find(|(_, f)| f.name == "right")
        .unwrap();
    // SAFETY: no host call runs while this thread updates its shared buffer scratch + 64-bit dirty mask.
    unsafe {
        let bytes =
            std::slice::from_raw_parts_mut(shared::address(), og_api::shared_layout::SHARED_BYTES);
        let off = og_api::shared_layout::SCRATCH_OFFSET + field.offset as usize;
        bytes[off..off + 8].copy_from_slice(&29f64.to_le_bytes());
    }
    og_runtime::data_plane::frame_header::set_dirty_field_mask(1u64 << field_idx);
    assert_eq!(
        og_engine_write_component(engine, entity, layout.id, page_epoch),
        page_epoch
    );
    let pair = og_world_get(engine, entity, "WirePair".into()).unwrap();
    assert_eq!(
        pair,
        wire::WireValue::from(json!({"left":3.0,"right":29.0}))
    );

    let mut copy = og_engine_read_resource(engine, "WireSettings".into(), 0.0).unwrap();
    // Read again at the clock it answered: no bytes while nothing wrote it.
    let clock = copy.written.unwrap();
    assert!(clock > 0.0);
    let same = og_engine_read_resource(engine, "WireSettings".into(), clock).unwrap();
    assert_eq!((same.written, same.bytes.len()), (Some(clock), 0));
    let resource = og_engine_resource_layout(engine, "WireSettings".into()).unwrap();
    let left = resource
        .fields
        .iter()
        .find(|f| f.name == "left")
        .unwrap()
        .offset as usize;
    copy.bytes[left..left + 8].copy_from_slice(&47f64.to_le_bytes());
    og_engine_write_resource_bytes(engine, "WireSettings".into(), &wire::encode_value(&copy))
        .unwrap();
    assert_eq!(
        og_world_resource(engine, "WireSettings".into()).unwrap(),
        wire::WireValue::from(json!({"left":47.0,"right":11.0}))
    );
    // A write moves the clock: the old one gets the new bytes.
    let after = og_engine_read_resource(engine, "WireSettings".into(), clock).unwrap();
    assert!(after.written.unwrap() > clock);
    assert_eq!(after.bytes, copy.bytes);
    copy.epoch = copy.epoch.wrapping_sub(1);
    assert!(
        og_engine_write_resource_bytes(engine, "WireSettings".into(), &wire::encode_value(&copy))
            .unwrap_err()
            .contains("layout")
    );
    assert!(og_engine_destroy(engine));
}
