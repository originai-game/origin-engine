//! A UI component's `id` (its element's `agentId`) is what the probe names
//! it by: its element's id in `dump_ui`, the target of `touch`, and the
//! `#id` of `ui` when the component carries it on a wrapper around its
//! control.
use og_runtime::wire::{
    UiCreateOp, UiHostTag, UiInsertOp, UiOp, UiPatch, UiPatchReply, UiPropOp, UiTextOp, Viewport,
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
    let patch = UiPatch {
        ops,
        ..Default::default()
    };
    let reply = og_engine_ui_patch(engine, &og_runtime::wire::encode_value(&patch));
    let reply: UiPatchReply = og_runtime::wire::decode(Some(&reply), "reply").unwrap();
    assert!(reply.refusal.is_empty(), "{}", reply.refusal);
    let script = "0.1:touch:1:down:stick;0.15:touch:1:up:stick;0.2:ui:focus:#bind;0.3:dump_ui:ui.json;0.4:quit";
    og_engine_probe_commands(engine, script.into()).unwrap();
    for _ in 0..60 {
        if og_engine_frame(engine, 1000.0 / 60.0).quit == Some(true) {
            break;
        }
    }
    let log = og_engine_take_log(engine);
    let refused: Vec<_> = log
        .iter()
        .filter(|l| l.text.contains("not found") || l.text.contains("no UI node"))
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
