//! A `shrinkTo` element draws what it lays out larger than its parent's box
//! smaller, and scrolls what even its smallest size cannot hold.

use crate::support::Batch;
use og_api::wire::UiHostTag;
use og_draw::glyphs::Atlas;
use og_text::fonts::Collection;
use og_ui::classes::{Classes, ClassesResolver, Env};
use og_ui::icons::IconAtlas;
use og_ui::pack::Pack;
use og_ui::tree::Tree;

const LAST: u32 = 9;

/// A phone's 800 by 360 with a padded frame, a column in it that may shrink
/// to `0.7`, and `items` in that; the last item is [`LAST`].
fn screen(layout: &str, items: &[&str]) -> Tree {
    let mut tree = Tree::new();
    tree.resize(800.0, 360.0);
    tree.set_resolver(Box::new(ClassesResolver::new(
        Classes::from_compiled(&Pack::default_pack().compiled_theme(false)),
        Env {
            window: [800.0, 360.0],
            ..Env::default()
        },
    )));
    let mut b = Batch::default();
    b.create(1, UiHostTag::View);
    b.class(1, "absolute inset-0 p-[10px]");
    b.create(2, UiHostTag::View);
    b.class(2, &format!("relative size-full {layout}"));
    b.prop(2, "shrinkTo", "0.7");
    for (i, item) in items.iter().enumerate() {
        let id = LAST + 1 + i as u32 - items.len() as u32;
        b.create(id, UiHostTag::View);
        b.class(id, item);
        b.insert(2, id);
    }
    b.insert(1, 2);
    b.insert(0, 1);
    tree.apply(b.ops()).unwrap();
    frame(&mut tree);
    tree
}

fn frame(tree: &mut Tree) {
    tree.frame(
        &mut Collection::new(),
        &mut Atlas::default(),
        &IconAtlas::default(),
    );
}

/// The box `id` is seen in: x, y, width, height.
fn seen(tree: &Tree, id: u32) -> [f32; 4] {
    tree.dump_ops()
        .iter()
        .find(|n| n.id == id)
        .map(|n| n.bounds)
        .map(|[x0, y0, x1, y1]| [x0, y0, x1 - x0, y1 - y0])
        .expect("the node")
}

#[test]
fn a_screen_taller_than_the_phone_is_drawn_smaller_until_it_fits() {
    // 400 tall in 340: 0.85 holds it, 0.9 does not.
    let tree = screen(
        "flex-col",
        &[
            "h-[300px] w-[200px] flex-none",
            "h-[100px] w-[200px] flex-none",
        ],
    );
    let [x, y, w, h] = seen(&tree, LAST);
    assert!(
        (x - 10.0).abs() < 0.6 && (y - (10.0 + 255.0)).abs() < 0.6,
        "{x} {y}"
    );
    assert!((w - 170.0).abs() < 0.6 && (h - 85.0).abs() < 0.6, "{w} {h}");
}

#[test]
fn a_screen_that_fits_and_what_lies_over_the_edge_on_purpose_leave_the_size_alone() {
    let tree = screen(
        "flex-col",
        &[
            "absolute -end-20 h-[900px] w-[90px]",
            "h-[340px] w-[200px] flex-none",
        ],
    );
    assert_eq!(seen(&tree, LAST), [10.0, 10.0, 200.0, 340.0]);
}

#[test]
fn a_centred_screen_too_tall_for_its_smallest_size_scrolls_from_its_top_to_its_end() {
    let mut tree = screen(
        "flex-col justify-center",
        &[
            "h-[300px] w-[200px] flex-none",
            "h-[300px] w-[200px] flex-none",
        ],
    );
    let [_, top, _, _] = seen(&tree, LAST - 1);
    assert!((top - 10.0).abs() < 0.6, "starts at its top: {top}");
    tree.wheel(100.0, 100.0, 0.0, 1000.0);
    frame(&mut tree);
    let [_, y, _, h] = seen(&tree, LAST);
    assert!((y + h - 350.0).abs() < 0.6, "ends at its end: {}", y + h);
}

#[test]
fn a_row_too_wide_for_its_smallest_size_starts_at_its_first_piece_and_scrolls_to_its_last() {
    let mut tree = screen(
        "flex-row justify-center",
        &[
            "h-[100px] w-[700px] flex-none",
            "h-[100px] w-[700px] flex-none",
        ],
    );
    let [left, _, _, _] = seen(&tree, LAST - 1);
    assert!((left - 10.0).abs() < 0.6, "starts at its start: {left}");
    tree.set_device(true, false);
    tree.pointer(700.0, 300.0, true, false);
    for x in [600.0, 300.0, 20.0] {
        tree.pointer(x, 300.0, false, false);
    }
    frame(&mut tree);
    let [x, _, w, _] = seen(&tree, LAST);
    assert!((x + w - 790.0).abs() < 0.6, "ends at its end: {}", x + w);
}
