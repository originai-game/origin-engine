use super::*;
use og_api::wire::{UiCreateOp, UiHostTag, UiInsertOp, UiListenOp, UiOp, UiPropOp};

#[test]
fn a11y_act_respects_horizontal_orientation_and_rtl() {
    let mut tree = Tree::new();
    tree.apply(&[
        UiOp::Create(UiCreateOp {
            id: 1,
            tag: UiHostTag::View,
        }),
        UiOp::Insert(UiInsertOp {
            parent: 0,
            child: 1,
            before: u32::MAX,
        }),
        UiOp::SetProp(UiPropOp {
            id: 1,
            name: "role".into(),
            value: "slider".into(),
        }),
        UiOp::SetProp(UiPropOp {
            id: 1,
            name: "data-orientation".into(),
            value: "horizontal".into(),
        }),
        UiOp::Listen(UiListenOp {
            id: 1,
            event: OpEvent::Key,
            on: true,
        }),
    ])
    .unwrap();
    let e = tree
        .els
        .iter()
        .position(|el| !el.dead && el.js == 1)
        .unwrap();
    let node = tree.els[e].node;

    assert!(tree.a11y_act(node, Some(true)));
    assert_eq!(tree.events.pop().unwrap().key.as_ref(), "ArrowRight");
    assert!(tree.a11y_act(node, Some(false)));
    assert_eq!(tree.events.pop().unwrap().key.as_ref(), "ArrowLeft");

    // In RTL, Increment maps to ArrowLeft and Decrement maps to ArrowRight.
    tree.rtl = true;
    assert!(tree.a11y_act(node, Some(true)));
    assert_eq!(tree.events.pop().unwrap().key.as_ref(), "ArrowLeft");
    assert!(tree.a11y_act(node, Some(false)));
    assert_eq!(tree.events.pop().unwrap().key.as_ref(), "ArrowRight");

    // Explicit vertical orientation uses ArrowUp / ArrowDown regardless of RTL.
    tree.apply(&[UiOp::SetProp(UiPropOp {
        id: 1,
        name: "data-orientation".into(),
        value: "vertical".into(),
    })])
    .unwrap();
    assert!(tree.a11y_act(node, Some(true)));
    assert_eq!(tree.events.pop().unwrap().key.as_ref(), "ArrowUp");
    assert!(tree.a11y_act(node, Some(false)));
    assert_eq!(tree.events.pop().unwrap().key.as_ref(), "ArrowDown");
}
