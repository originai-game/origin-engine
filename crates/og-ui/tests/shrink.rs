//! A `shrinkTo` element draws what it lays out larger than its parent's box
//! smaller, and scrolls what even its smallest size cannot hold.

use crate::support::Batch;
use og_api::wire::{UiEventKind, UiHostTag};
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

/// The screen's two rows of 52, drawn at 0.7, on a phone.
fn two_small_rows(prop: (&str, &str)) -> Tree {
    let mut tree = screen(
        "flex-col",
        &[
            "h-[380px] w-[200px] flex-none",
            "h-[52px] w-[40px] flex-none",
            "h-[52px] w-[40px] flex-none",
        ],
    );
    tree.set_device(true, false);
    let mut b = Batch::default();
    for id in [LAST - 1, LAST] {
        b.prop(id, prop.0, prop.1);
        b.listen(id, UiEventKind::Press);
    }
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
fn a_screen_whose_content_comes_and_goes_has_the_size_it_would_have_had_at_first() {
    let mut tree = screen("flex-col", &["h-[300px] flex-none", "h-[100px] flex-none"]);
    // 340 px hold each of these at: 1, 0.8, 0.7 and scrolling, 0.95, 0.85.
    for (height, scale) in [(40, 1.0), (120, 0.8), (400, 0.7), (55, 0.95), (100, 0.85)] {
        let mut b = Batch::default();
        b.class(LAST, &format!("h-[{height}px] flex-none"));
        tree.apply(b.ops()).unwrap();
        frame(&mut tree);
        let [_, _, _, h] = seen(&tree, LAST);
        assert!(
            (h - height as f32 * scale).abs() < 0.6,
            "{height} px drawn {h} high, not at {scale}"
        );
    }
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

#[test]
fn a_control_drawn_smaller_than_a_finger_takes_the_finger_beside_it_and_leaves_its_neighbours_theirs()
 {
    let mut tree = two_small_rows(("name", "row"));
    let [x, y, w, h] = seen(&tree, LAST);
    assert!(h < 37.0 && w < 29.0, "{w} by {h}");
    let [_, above, _, _] = seen(&tree, LAST - 1);
    // Below it and beside it; on the last of its neighbour; past 44 px.
    for (px, py, hit) in [
        (x + 5.0, y + h + 3.0, Some(LAST)),
        (x + w + 7.0, y + 9.0, Some(LAST)),
        (x + 5.0, y - 1.0, Some(LAST - 1)),
        (x + 5.0, above + 1.0, Some(LAST - 1)),
        (x + w + 12.0, y + 9.0, None),
    ] {
        tree.take_events();
        tree.pointer(px, py, true, false);
        frame(&mut tree);
        tree.pointer(px, py, false, true);
        frame(&mut tree);
        let pressed = tree
            .take_events()
            .iter()
            .find(|e| e.event == UiEventKind::Press)
            .map(|e| e.id);
        assert_eq!(pressed, hit, "at {px}, {py}");
    }
}

#[test]
fn a_track_thinner_than_a_finger_is_dragged_from_beside_it_by_a_finger_and_not_by_a_mouse() {
    let mut tree = screen("flex-col", &["mt-[100px] h-[10px] w-[200px] flex-none"]);
    let mut b = Batch::default();
    b.listen(LAST, UiEventKind::PointerDown);
    b.listen(LAST, UiEventKind::PointerMove);
    tree.apply(b.ops()).unwrap();
    frame(&mut tree);
    let [_, y, _, h] = seen(&tree, LAST);
    assert!((h - 10.0).abs() < 0.1, "drawn {h} high");
    // 44 px reach 17 px to either side of it.
    for (touch, below, held) in [
        (true, 15.0, true),
        (true, 19.0, false),
        (false, 15.0, false),
    ] {
        tree.set_device(touch, false);
        tree.take_events();
        let at = y + h + below;
        tree.pointer(60.0, at, true, false);
        tree.pointer(90.0, at + 30.0, false, false);
        let heard: Vec<_> = tree.take_events().iter().map(|e| (e.id, e.event)).collect();
        for event in [UiEventKind::PointerDown, UiEventKind::PointerMove] {
            assert_eq!(
                heard.contains(&(LAST, event)),
                held,
                "{event:?} {below} px below it, touch {touch}: {heard:?}"
            );
        }
        tree.pointer(90.0, at + 30.0, false, true);
        frame(&mut tree);
    }
}

#[test]
fn a_touch_control_is_held_where_it_is_drawn() {
    let mut tree = two_small_rows(("touchButton", "jump"));
    let drawn = seen(&tree, LAST);
    let zones = tree.take_zones().expect("its zones");
    let r = zones.last().unwrap().rect;
    for (a, b) in [r.x, r.y, r.width, r.height].into_iter().zip(drawn) {
        assert!((a - b).abs() < 0.1, "{r:?} is drawn at {drawn:?}");
    }
}
