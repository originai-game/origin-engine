//! A class that names an effect, a material or a shape image of the default
//! UI which the game's bundle left out, because only data writes it.
use og_runtime::wire::{
    self, UiCreateOp, UiHostTag, UiInsertOp, UiOp, UiPatch, UiPatchReply, UiTextOp, WireValue,
};
use og_runtime::*;
use serde_json::{Value, json};
use std::rc::Rc;

fn wire(v: Value) -> Vec<u8> {
    wire::encode_value(&WireValue::from(v))
}

struct Disk;

impl Hooks for Disk {
    fn dispatch(&self, _call: &Dispatch) -> Result<Value, String> {
        Ok(Value::Null)
    }
    fn read_asset(&self, path: &str) -> Fetch<Vec<u8>> {
        match std::fs::read(path) {
            Ok(bytes) => Fetch::Ready(bytes),
            Err(e) => Fetch::Failed(e.to_string()),
        }
    }
}

fn node(id: u32, tag: UiHostTag, class: &str) -> [UiOp; 3] {
    [
        UiOp::Create(UiCreateOp { id, tag }),
        UiOp::SetClass(UiTextOp {
            id,
            text: class.into(),
        }),
        UiOp::Insert(UiInsertOp {
            parent: 0,
            child: id,
            before: u32::MAX,
        }),
    ]
}

#[test]
fn a_class_whose_effect_the_bundle_left_out_says_once_how_to_keep_it() {
    let root = std::path::PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
        .join(format!("default-ui-{}", std::process::id()));
    crate::init_project(&root);
    // The code writes one effect; the others come from data.
    let options = og_cook::CookOptions {
        entry_only: true,
        code: og_cook::cook::CodeGraph {
            tsx: true,
            files: vec![root.join("src/main.ts")],
            classes: ["effect-sparks".to_owned()].into(),
            ..Default::default()
        },
        ..Default::default()
    };
    let cooked = og_cook::cook_project(&root, &options).unwrap();
    assert!(cooked.ok(), "{:?}", cooked.errors());
    set_hooks(Rc::new(Disk));
    og_host_begin_bundle();
    let game = og_game_game(Some(&wire(json!({ "seed": 1 }))));
    let engine = og_engine_create(game, &wire(json!({ "root": root }))).unwrap();
    let mut ops = Vec::new();
    ops.extend(node(1, UiHostTag::Effect, "size-16 effect-sparks"));
    ops.extend(node(2, UiHostTag::Effect, "size-16 effect-fire"));
    ops.extend(node(3, UiHostTag::Effect, "size-24 effect-fire"));
    ops.extend(node(4, UiHostTag::Effect, "size-16 effect-fyre"));
    ops.extend(node(5, UiHostTag::Effect, "size-16 effect-none"));
    ops.extend(node(6, UiHostTag::View, "size-16 material-shine"));
    let patch = wire::encode_value(&UiPatch {
        ops,
        ..Default::default()
    });
    let reply: UiPatchReply =
        wire::decode(Some(&og_engine_ui_patch(engine, &patch)), "reply").unwrap();
    assert!(reply.refusal.is_empty(), "{}", reply.refusal);
    for _ in 0..4 {
        og_engine_frame(engine, 1000.0 / 60.0);
    }
    let told: Vec<String> = og_engine_take_log(engine)
        .into_iter()
        .map(|l| l.text)
        .filter(|t| t.contains("draws nothing"))
        .collect();
    og_engine_destroy(engine);
    let _ = std::fs::remove_dir_all(&root);
    assert_eq!(told.len(), 2, "{told:?}");
    let left_out = told.iter().find(|t| t.contains("`effect-fire`")).unwrap();
    assert!(left_out.contains("`effect-${kind}`"), "{left_out}");
    assert!(told.iter().any(|t| t.contains("`effect-fyre`")), "{told:?}");
}
