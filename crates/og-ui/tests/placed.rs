//! A `shrinkPlaced` layer is drawn smaller for the words and controls placed in
//! it by hand that do not fit, and keeps its size whatever moves across it.

use crate::support::Batch;
use og_api::wire::{UiEventKind, UiHostTag};
use og_draw::glyphs::Atlas;
use og_text::fonts::Collection;
use og_ui::classes::{Classes, ClassesResolver, Env};
use og_ui::icons::IconAtlas;
use og_ui::pack::Pack;
use og_ui::tree::Tree;

/// A piece 100 wide in the layer, whose drawn width is the layer's size in percent.
const GAUGE: u32 = 3;
const PIECE: u32 = 4;
const CONTROL: u32 = 5;

/// A phone's 844 by 390 with a layer that holds `piece` and, in it, a control placed by `control`.
fn phone(piece: &str, control: &str) -> Tree {
    let mut tree = Tree::new();
    fill(&mut tree, piece, control, "");
    tree
}

fn fill(tree: &mut Tree, piece: &str, control: &str, style: &str) {
    tree.resize(844.0, 390.0);
    tree.set_resolver(Box::new(ClassesResolver::new(
        Classes::from_compiled(&Pack::default_pack().compiled_theme(false)),
        Env {
            window: [844.0, 390.0],
            ..Env::default()
        },
    )));
    let mut b = Batch::default();
    b.create(1, UiHostTag::View);
    b.class(1, "absolute inset-0");
    b.create(2, UiHostTag::View);
    b.class(2, "absolute start-0 top-0 size-full");
    b.prop(2, "shrinkTo", "0.5");
    b.prop(2, "shrinkPlaced", "true");
    for (id, class) in [
        (GAUGE, "absolute left-0 top-0 h-[10px] w-[100px]"),
        (PIECE, piece),
        (CONTROL, control),
    ] {
        b.create(id, UiHostTag::View);
        b.class(id, class);
    }
    if !style.is_empty() {
        b.style(CONTROL, style);
    }
    b.listen(CONTROL, UiEventKind::Press);
    b.insert(2, GAUGE);
    b.insert(2, PIECE);
    b.insert(PIECE, CONTROL);
    b.insert(1, 2);
    b.insert(0, 1);
    tree.apply(b.ops()).unwrap();
    frame(tree);
}

fn frame(tree: &mut Tree) {
    tree.frame(
        &mut Collection::new(),
        &mut Atlas::default(),
        &IconAtlas::default(),
    );
}

/// The box `id` is seen in: left, top, right, bottom.
fn seen(tree: &Tree, id: u32) -> [f32; 4] {
    tree.dump_ops()
        .iter()
        .find(|n| n.id == id)
        .expect("the node")
        .bounds
}

/// The size the layer is drawn at, in percent.
fn size(tree: &Tree) -> i32 {
    seen(tree, GAUGE)[2].round() as i32
}

const FILLS: &str = "absolute inset-0";

#[test]
fn a_card_laid_out_for_a_monitor_is_drawn_smaller_until_its_button_is_on_the_phone() {
    // The card is 96 down and 500 tall, its button at its foot: 596 of 390 is 0.65.
    let mut tree = phone(
        "absolute right-[40px] top-[96px] h-[500px] w-[390px]",
        "absolute inset-x-0 bottom-0 h-[44px]",
    );
    assert_eq!(size(&tree), 65);
    let [x0, y0, x1, y1] = seen(&tree, CONTROL);
    assert!(
        x0 > 0.0 && y0 > 0.0 && x1 < 844.0 && y1 < 390.5,
        "{x0} {y0} {x1} {y1}"
    );
    // What fills the layer fills the glass still, and its right edge is the glass's.
    assert!((844.0 - x1 - 26.0).abs() < 0.6, "{x1}");
    tree.take_events();
    for down in [true, false] {
        tree.pointer((x0 + x1) / 2.0, (y0 + y1) / 2.0, down, !down);
        frame(&mut tree);
    }
    assert!(
        tree.take_events()
            .iter()
            .any(|e| e.id == CONTROL && e.event == UiEventKind::Press)
    );
}

#[test]
fn what_only_reaches_over_the_edge_or_waits_outside_leaves_the_size_alone() {
    for (piece, control) in [
        // A picture hung over the corner; the control in it stands inside.
        (
            "absolute right-[-80px] top-0 h-[600px] w-[300px]",
            "h-[40px] w-[40px]",
        ),
        // Hung over the edge by its own place.
        (FILLS, "absolute right-[30px] top-[-6px] h-[40px] w-[90px]"),
        // Waiting to slide in.
        (
            FILLS,
            "absolute right-0 top-[40px] h-[40px] w-[90px] translate-x-full",
        ),
        (FILLS, "absolute left-0 top-[400px] h-[40px] w-[90px]"),
        // Centred by its own width.
        (
            FILLS,
            "absolute left-1/2 top-[40px] h-[40px] w-[600px] -translate-x-1/2",
        ),
    ] {
        assert_eq!(size(&phone(piece, control)), 100, "{piece} / {control}");
    }
}

#[test]
fn a_label_the_game_carries_across_the_glass_never_changes_the_size() {
    let mut styled = phone(FILLS, "absolute h-[20px] w-[90px]");
    let mut classed = phone(
        FILLS,
        "absolute h-[20px] w-[90px] left-[-300px] top-[100px]",
    );
    let mut at = 0.0;
    for x in (-200..=1000).step_by(7) {
        at += 1.0 / 60.0;
        let mut b = Batch::default();
        b.style(CONTROL, &format!("left: {x}px; top: 100px"));
        styled.apply(b.ops()).unwrap();
        let mut b = Batch::default();
        b.class(
            CONTROL,
            &format!("absolute h-[20px] w-[90px] left-[{x}px] top-[100px]"),
        );
        classed.apply(b.ops()).unwrap();
        for tree in [&mut styled, &mut classed] {
            tree.set_time(at, false);
            frame(tree);
            assert_eq!(size(tree), 100, "at {x}");
        }
    }
}

#[test]
fn a_piece_opened_by_a_class_counts_where_it_comes_to_rest() {
    let closed =
        "absolute right-0 top-[40px] h-[500px] w-[90px] translate-x-full transition duration-200";
    let mut tree = phone(FILLS, closed);
    assert_eq!(size(&tree), 100);
    let mut b = Batch::default();
    b.class(
        CONTROL,
        &closed.replace("translate-x-full", "translate-x-0"),
    );
    tree.apply(b.ops()).unwrap();
    // From its first frame, at the size it will have: 540 of 390 is 0.7.
    frame(&mut tree);
    assert_eq!(size(&tree), 70);
}

#[test]
fn what_a_style_places_counts_once_it_rests_and_never_after_it_was_carried() {
    let at = |tree: &mut Tree, time: f64, x: i32| {
        tree.set_time(time, false);
        let mut b = Batch::default();
        b.style(CONTROL, &format!("left: {x}px; top: 100px"));
        tree.apply(b.ops()).unwrap();
        frame(tree);
    };
    let wait = |tree: &mut Tree, time: f64| {
        tree.set_time(time, false);
        frame(tree);
        size(tree)
    };
    // From 800 to 900 of 844 is 0.9. Put there later than its layer came, it may be on its way.
    let mut tree = phone(FILLS, "absolute h-[20px] w-[100px]");
    wait(&mut tree, 5.0);
    at(&mut tree, 5.0, 900);
    let inside = size(&tree);
    at(&mut tree, 6.0, 800);
    assert_eq!((inside, size(&tree)), (100, 100));
    assert_eq!(wait(&mut tree, 6.1), 100);
    assert_eq!(wait(&mut tree, 6.3), 90);
    // Carried there instead, it stops at the same place and nothing changes.
    let mut tree = phone(FILLS, "absolute h-[20px] w-[100px]");
    wait(&mut tree, 5.0);
    for (k, x) in [500, 600, 700, 800].into_iter().enumerate() {
        at(&mut tree, 5.0 + k as f64 / 60.0, x);
    }
    assert_eq!(wait(&mut tree, 9.0), 100);
}

#[test]
fn what_a_style_places_with_its_layer_counts_from_the_first_frame() {
    let mut tree = Tree::new();
    tree.set_time(5.0, false);
    fill(
        &mut tree,
        FILLS,
        "absolute h-[20px] w-[100px]",
        "left: 800px; top: 100px",
    );
    assert_eq!(size(&tree), 90);
}
