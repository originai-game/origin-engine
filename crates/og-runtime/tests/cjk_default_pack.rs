//! A TSX UI with a Chinese string table and no font pack of its own draws
//! the table's Han with the engine's bundled `chinese-simplified` pack.
use og_runtime::wire::{
    self, UiCreateOp, UiHostTag, UiInsertOp, UiOp, UiPatch, UiPatchReply, UiPropOp, UiTextOp,
    WireValue,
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

#[test]
fn a_chinese_table_draws_in_the_bundled_pack_without_one_installed() {
    let root = std::path::PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
        .join(format!("cjk-default-pack-{}", std::process::id()));
    crate::init_project(&root);
    std::fs::create_dir_all(root.join("content/strings")).unwrap();
    std::fs::write(
        root.join("content/strings/game.zh-CN.ts"),
        r#"import {file} from '@origingame/engine/author';
export default file.strings({base:false,direction:'ltr',fonts:[],locale:'zh-CN',entries:{"day":"第 {day} 天"}});"#,
    )
    .unwrap();
    // As `og` cooks a game: its entry's reach, the table imported.
    let options = og_cook::CookOptions {
        entry_only: true,
        code: og_cook::cook::CodeGraph {
            tsx: true,
            files: vec![root.join("src/main.ts")],
            ids: ["base/strings/game.zh-CN".to_owned()].into(),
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
    set_viewport(
        engine,
        wire::Viewport {
            width: 320.0,
            height: 180.0,
            ..Default::default()
        },
    )
    .unwrap();
    og_i18n_load(engine, "base/strings/game.zh-CN".into()).unwrap();
    og_i18n_set_locale(engine, "zh-CN".into());
    let text = og_i18n_t(engine, "day".into(), Some(&wire(json!({ "day": 2 }))));
    let ops = vec![
        UiOp::Create(UiCreateOp {
            id: 1,
            tag: UiHostTag::View,
        }),
        UiOp::SetProp(UiPropOp {
            id: 1,
            name: "agentId".into(),
            value: "today".into(),
        }),
        UiOp::CreateText(UiTextOp { id: 2, text }),
        UiOp::Insert(UiInsertOp {
            parent: 1,
            child: 2,
            before: u32::MAX,
        }),
        UiOp::Insert(UiInsertOp {
            parent: 0,
            child: 1,
            before: u32::MAX,
        }),
    ];
    let patch = wire::encode_value(&UiPatch {
        ops,
        ..Default::default()
    });
    let reply: UiPatchReply =
        wire::decode(Some(&og_engine_ui_patch(engine, &patch)), "reply").unwrap();
    assert!(reply.refusal.is_empty(), "{}", reply.refusal);
    og_engine_probe_commands(engine, "wait:0.2;dump_ui:ui.json;wait:0.1;quit".into()).unwrap();
    for _ in 0..60 {
        if og_engine_frame(engine, 1000.0 / 60.0).quit == Some(true) {
            break;
        }
    }
    let info = og_i18n_locale(engine);
    let log: Vec<String> = og_engine_take_log(engine)
        .into_iter()
        .map(|l| l.text)
        .collect();
    assert!(
        info.fonts
            .iter()
            .any(|f| f.starts_with("@fonts/chinese-simplified/")),
        "the chain is {:?}; log {log:?}",
        info.fonts
    );
    let dump = og_engine_take_outputs(engine)
        .into_iter()
        .find(|o| o.file == "ui.json")
        .expect("dump_ui wrote ui.json");
    let dump: Value = serde_json::from_str(&dump.data).unwrap();
    let day = dump["elements"]
        .as_array()
        .unwrap()
        .iter()
        .find(|e| e["text"].as_str().is_some_and(|t| t.contains('第')))
        .unwrap_or_else(|| panic!("no element draws the day: {dump}"));
    // Each Han character is a full em wide.
    let size = day["fontSize"].as_f64().unwrap();
    let width = day["textLines"][0][2].as_f64().unwrap();
    assert!(
        width >= 2.0 * size,
        "'{}' is {width} px at {size} px; chain {:?}; log {log:?}",
        day["text"],
        info.fonts
    );
    // A check finds a drawn line's element by its path, a component's `id` in it.
    let frame = ui_frame(engine).unwrap();
    let sources: Vec<_> = frame
        .texts
        .iter()
        .map(|t| t.source.as_ref().and_then(|s| s.path.as_deref()))
        .collect();
    assert_eq!(sources, [Some("today/2")]);
    assert_eq!(day["path"], "today/2");
}
