//! A UI component's `id` (its element's `agentId`) is what the probe names
//! it by: its element's id in `dump_ui`, the target of `touch`, and the
//! `#id` of `ui` when the component carries it on a wrapper around its
//! control.
use og_runtime::wire::{
    UiCreateOp, UiHostTag, UiInsertOp, UiNodeOp, UiOp, UiPatch, UiPatchReply, UiPropOp, UiRemoveOp,
    UiTextOp, Viewport,
};
use og_runtime::{
    Dispatch, Fetch, Hooks, og_engine_create, og_engine_frame, og_engine_probe_commands,
    og_engine_take_log, og_engine_take_outputs, og_engine_ui_patch, og_game_game,
    og_host_begin_bundle, set_hooks, set_viewport,
};
use serde_json::{Value, json};
use std::rc::Rc;

struct NoAssets;

impl Hooks for NoAssets {
    fn dispatch(&self, _call: &Dispatch) -> Result<Value, String> {
        Ok(Value::Null)
    }
    fn read_asset(&self, path: &str) -> Fetch<Vec<u8>> {
        Fetch::Failed(format!("{path}: no assets in this test"))
    }
}

fn wire(v: Value) -> Vec<u8> {
    og_runtime::wire::encode_value(&og_runtime::wire::WireValue::from(v))
}

fn view(id: u32, parent: u32, class: &str, props: &[(&str, &str)]) -> Vec<UiOp> {
    let mut ops = vec![
        UiOp::Create(UiCreateOp {
            id,
            tag: UiHostTag::View,
        }),
        UiOp::SetClass(UiTextOp {
            id,
            text: class.into(),
        }),
    ];
    ops.extend(props.iter().map(|(name, value)| {
        UiOp::SetProp(UiPropOp {
            id,
            name: (*name).into(),
            value: (*value).into(),
        })
    }));
    ops.push(UiOp::Insert(UiInsertOp {
        parent,
        child: id,
        before: u32::MAX,
    }));
    ops
}

#[test]
fn a_component_id_names_its_element_in_dump_ui_touch_and_the_ui_selector() {
    set_hooks(Rc::new(NoAssets));
    og_host_begin_bundle();
    let game = og_game_game(Some(&wire(json!({ "seed": 1 }))));
    let engine = og_engine_create(game, &wire(json!({}))).unwrap();
    set_viewport(
        engine,
        Viewport {
            width: 320.0,
            height: 180.0,
            ..Default::default()
        },
    )
    .unwrap();
    // A joystick-like root carrying its id, and a component that carries its
    // id on a wrapper around its button.
    let mut ops = view(1, 0, "w-20 h-20", &[("agentId", "stick")]);
    ops.extend(view(2, 0, "w-24 h-10", &[("agentId", "bind")]));
    ops.extend(view(
        3,
        2,
        "w-24 h-10",
        &[("role", "button"), ("tabIndex", "0"), ("label", "Jump")],
    ));
    // A labelled field: its id on the group, its text box inside.
    ops.extend(view(
        4,
        0,
        "w-24 h-10",
        &[("agentId", "say"), ("role", "group"), ("label", "Say")],
    ));
    ops.extend(view(
        5,
        4,
        "w-24 h-10",
        &[("role", "textbox"), ("tabIndex", "0"), ("label", "Say")],
    ));
    let patch = UiPatch {
        ops,
        ..Default::default()
    };
    let reply = og_engine_ui_patch(engine, &og_runtime::wire::encode_value(&patch));
    let reply: UiPatchReply = og_runtime::wire::decode(Some(&reply), "reply").unwrap();
    assert!(reply.refusal.is_empty(), "{}", reply.refusal);
    let script = "wait:0.1;touch:1:down:stick;wait:0.05;touch:1:up:stick;wait:0.05;ui:focus:#bind;wait:0.05;ui:focus:#say;wait:0.05;dump_ui:ui.json;wait:0.1;quit";
    og_engine_probe_commands(engine, script.into()).unwrap();
    for _ in 0..60 {
        if og_engine_frame(engine, 1000.0 / 60.0).quit == Some(true) {
            break;
        }
    }
    let log = og_engine_take_log(engine);
    let refused: Vec<_> = log
        .iter()
        .filter(|l| {
            ["not found", "no UI node", "is not something"]
                .iter()
                .any(|refusal| l.text.contains(refusal))
        })
        .map(|l| &l.text)
        .collect();
    assert!(refused.is_empty(), "the steps were refused: {refused:?}");
    let dump = og_engine_take_outputs(engine)
        .into_iter()
        .find(|o| o.file == "ui.json")
        .expect("dump_ui wrote ui.json");
    let dump: Value = serde_json::from_str(&dump.data).unwrap();
    let ids: Vec<&str> = dump["elements"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|e| e["id"].as_str())
        .collect();
    assert!(ids.contains(&"stick") && ids.contains(&"bind"), "{ids:?}");
    let button = dump["elements"]
        .as_array()
        .unwrap()
        .iter()
        .find(|e| e["role"] == "button")
        .expect("the button");
    assert_eq!(button["path"], "bind/3");
}

#[test]
fn a_text_waited_for_has_its_button_that_frame_while_other_elements_come_and_go() {
    og_host_begin_bundle();
    let game = og_game_game(Some(&wire(json!({ "seed": 1 }))));
    let engine = og_engine_create(game, &wire(json!({}))).unwrap();
    set_viewport(
        engine,
        Viewport {
            width: 320.0,
            height: 180.0,
            ..Default::default()
        },
    )
    .unwrap();
    let patch = |ops: Vec<UiOp>| {
        let patch = UiPatch {
            ops,
            ..Default::default()
        };
        let reply = og_engine_ui_patch(engine, &og_runtime::wire::encode_value(&patch));
        let reply: UiPatchReply = og_runtime::wire::decode(Some(&reply), "reply").unwrap();
        assert!(reply.refusal.is_empty(), "{}", reply.refusal);
    };
    let script = "wait:1:ui:text:Out of time;ui:activate:#retry;wait:0.1;quit";
    og_engine_probe_commands(engine, script.into()).unwrap();
    for frame in 0..60 {
        if frame == 5 {
            let mut page = view(1, 0, "w-40 h-20", &[]);
            page.extend([
                UiOp::Create(UiCreateOp {
                    id: 2,
                    tag: UiHostTag::Text,
                }),
                UiOp::CreateText(UiTextOp {
                    id: 3,
                    text: "Out of time".into(),
                }),
            ]);
            page.extend([(2, 3), (1, 2)].map(|(parent, child)| {
                UiOp::Insert(UiInsertOp {
                    parent,
                    child,
                    before: u32::MAX,
                })
            }));
            page.extend(view(
                4,
                1,
                "w-24 h-10",
                &[
                    ("agentId", "retry"),
                    ("role", "button"),
                    ("tabIndex", "0"),
                    ("label", "Retry"),
                ],
            ));
            patch(page);
        }
        // A spark of its own every frame, as a page that celebrates has.
        let mut spark = view(100 + frame, 0, "size-4", &[]);
        if frame > 0 {
            spark.push(UiOp::Remove(UiRemoveOp {
                parent: 0,
                child: 99 + frame,
            }));
            spark.push(UiOp::Release(UiNodeOp { id: 99 + frame }));
        }
        patch(spark);
        if og_engine_frame(engine, 1000.0 / 60.0).quit == Some(true) {
            break;
        }
    }
    let log: Vec<_> = og_engine_take_log(engine)
        .into_iter()
        .map(|l| l.text)
        .filter(|l| !l.starts_with("og.ui: built-in"))
        .collect();
    assert!(
        log.iter().any(|l| l.contains("held after")),
        "the text never showed: {log:?}"
    );
    assert!(
        !log.iter().any(|l| l.contains("no UI node")),
        "the button beside it was not there: {log:?}"
    );
}

#[test]
fn world_marker_uses_the_ui_frames_aspect_ratio() {
    set_hooks(Rc::new(NoAssets));
    og_host_begin_bundle();
    let game = og_game_game(Some(&wire(json!({ "seed": 1 }))));
    let engine = og_engine_create(game, &wire(json!({}))).unwrap();
    set_viewport(
        engine,
        Viewport {
            width: 844.0,
            height: 390.0,
            ..Default::default()
        },
    )
    .unwrap();
    og_runtime::og_engine_write_resource(
        engine,
        "og.Camera".into(),
        &wire(json!({
            "orthographic": true, "height": 10.0, "position": {"x": 0, "y": 0, "z": 10}
        })),
    )
    .unwrap();
    let patch = UiPatch {
        ops: view(
            1,
            0,
            "size-4",
            &[("agentId", "marker"), ("anchor", "4 1 0")],
        ),
        ..Default::default()
    };
    og_engine_ui_patch(engine, &og_runtime::wire::encode_value(&patch));
    og_engine_probe_commands(engine, "wait:0.1;dump_ui:marker.json;wait:0.1;quit".into()).unwrap();
    for _ in 0..20 {
        if og_engine_frame(engine, 1000.0 / 60.0).quit == Some(true) {
            break;
        }
    }
    let dump = og_engine_take_outputs(engine)
        .into_iter()
        .find(|o| o.file == "marker.json")
        .unwrap();
    let ui: Value = serde_json::from_str(&dump.data).unwrap();
    let marker = ui["elements"]
        .as_array()
        .unwrap()
        .iter()
        .find(|e| e["id"] == "marker")
        .unwrap();
    // 39 px per metre on both axes, relative to the centre (422, 195).
    assert_eq!(marker["x"], 578.0);
    assert_eq!(marker["y"], 156.0);
}
