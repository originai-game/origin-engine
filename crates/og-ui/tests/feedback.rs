//! What an event of the UI feels like comes from the nearest part of the skin
//! around it that answers, then from the skin's own, then from the engine.

use og_api::wire::{UiCreateOp, UiHostTag, UiInsertOp, UiOp, UiPropOp};
use og_ui::pack::parse_haptic;
use og_ui::tree::{HapticTable, SKIN_SCOPE, Tree, felt};
use og_ui_model::Haptic;

fn table(rows: &[(&str, &str, &str)]) -> HapticTable {
    let mut out = HapticTable::new();
    for (scope, event, haptic) in rows {
        out.entry((*scope).into())
            .or_default()
            .insert((*event).into(), parse_haptic(haptic).unwrap());
    }
    out
}

fn prop(id: u32, name: &str, value: &str) -> UiOp {
    UiOp::SetProp(UiPropOp {
        id,
        name: name.into(),
        value: value.into(),
    })
}

fn made(id: u32, parent: u32) -> [UiOp; 2] {
    [
        UiOp::Create(UiCreateOp {
            id,
            tag: UiHostTag::View,
        }),
        UiOp::Insert(UiInsertOp {
            parent,
            child: id,
            before: u32::MAX,
        }),
    ]
}

#[test]
fn a_part_answers_with_what_an_event_falls_back_to_before_the_skin_does() {
    let t = table(&[
        ("order", "press", "thud"),
        (SKIN_SCOPE, "confirm", "tick"),
        ("", "select", "buzz"),
    ]);
    let feel = |event| felt(&t, &["order", SKIN_SCOPE, ""], event);
    assert_eq!(feel("confirm"), parse_haptic("thud"));
    assert_eq!(feel("tab"), parse_haptic("buzz"));
    assert_eq!(feel("open"), None);
    assert_eq!(felt(&t, &[SKIN_SCOPE, ""], "confirm"), parse_haptic("tick"));
}

#[test]
fn a_cue_is_felt_as_the_nearest_part_around_it_says() {
    let mut tree = Tree::new();
    tree.set_haptics(std::rc::Rc::new(table(&[
        ("bar", "shake", "thud"),
        ("bar", "pop", "tick"),
        ("socket", "pop", "double"),
    ])));
    let mut ops = Vec::new();
    ops.extend(made(1, 0));
    ops.extend(made(2, 1));
    ops.extend(made(3, 0));
    ops.push(prop(1, "feedback", "bar"));
    ops.push(prop(2, "feedback", "socket"));
    tree.apply(&ops).unwrap();
    let mut play = |id, cue, key| -> Vec<Haptic> {
        tree.apply(&[prop(id, "cue", cue), prop(id, "cueKey", key)])
            .unwrap();
        tree.take_haptics()
    };
    let of = |name| vec![parse_haptic(name).unwrap()];
    assert_eq!(play(2, "pop", "1"), of("double"));
    // The socket says nothing of a shake: the bar it is in does.
    assert_eq!(play(2, "shake", "2"), of("thud"));
    assert_eq!(play(1, "pop", "1"), of("tick"));
    // Outside a part, a cue only moves.
    assert_eq!(play(3, "shake", "1"), []);
}
