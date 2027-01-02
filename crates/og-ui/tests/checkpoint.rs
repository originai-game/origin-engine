//! Determinism and world-anchor contracts for `og-ui`:
//! 1. `Tree::checkpoint` / `Tree::restore` captures and restores focus,
//!    keyboard modality, scroll offsets, `<Input>` text/caret, UI sound PRNG,
//!    and virtual cursor state without emitting spurious JS events, and
//!    survives JSON serialization cleanly.
//! 2. World anchors honour `maxDistance` depth culling, `scaleAt` / `scaleMin`
//!    / `scaleMax` distance scaling, and `lod` (`data-lod-{near,mid,far}`).

use crate::support::Batch;
use og_api::wire::{UiEventKind, UiHostTag};
use og_draw::glyphs::{Atlas, GlyphTier};
use og_draw::paint::PaintKind;
use og_ui::icons::IconAtlas;
use og_ui::tree::{
    AnchorTarget, Cue, CursorPad, CursorPointer, Sighting, SoundTable, Tree, TreeCheckpoint,
    VirtualCursorDesc,
};
use std::collections::BTreeMap;
use std::rc::Rc;

#[test]
fn layout_events_report_local_boxes_not_camera_transforms() {
    let mut tree = pack_tree();
    let mut fonts = face();
    let mut atlas = Atlas::default();
    let icons = IconAtlas::default();
    let mut b = Batch::default();
    b.create(1, UiHostTag::View);
    b.class(1, "absolute inset-0");
    b.create(2, UiHostTag::View);
    b.style(
        2,
        "position:absolute;left:11px;top:17px;width:123px;height:47px",
    );
    b.listen(2, UiEventKind::Layout);
    b.insert(1, 2);
    b.insert(0, 1);
    tree.apply(b.ops()).unwrap();
    // A mount settles its layout handlers before anything is painted.
    tree.measure(&mut fonts);
    let events = tree.take_events();
    assert_eq!(events.len(), 1);
    assert_eq!(events[0].event, UiEventKind::Layout);
    let bounds = events[0].bounds.as_ref().unwrap();
    assert_eq!(
        [bounds.x, bounds.y, bounds.width, bounds.height],
        [11.0, 17.0, 123.0, 47.0]
    );
    assert!(tree.take_events().is_empty());

    let mut b = Batch::default();
    b.style(1, "position:absolute;inset:0;scale:2;translate:37px 19px");
    tree.apply(b.ops()).unwrap();
    tree.present(&mut fonts, &mut atlas, &icons);
    assert!(
        tree.take_events().is_empty(),
        "pan/zoom must not change measured local boxes"
    );

    let mut b = Batch::default();
    b.style(
        2,
        "position:absolute;left:11px;top:17px;width:207px;height:61px;opacity:0",
    );
    tree.apply(b.ops()).unwrap();
    tree.measure(&mut fonts);
    let events = tree.take_events();
    assert_eq!(events.len(), 1);
    let bounds = events[0].bounds.as_ref().unwrap();
    assert_eq!([bounds.width, bounds.height], [207.0, 61.0]);
    for (class, expected) in [("hidden", 0), ("", 1)] {
        let mut b = Batch::default();
        b.class(1, class);
        tree.apply(b.ops()).unwrap();
        tree.measure(&mut fonts);
        assert_eq!(tree.take_events().len(), expected);
    }
}

fn pack_tree() -> Tree {
    let mut t = Tree::new();
    t.resize(800.0, 600.0);
    let pack = og_ui::pack::Pack::default_pack();
    let classes = og_ui::classes::Classes::from_compiled(&pack.compiled_theme(false));
    let env = og_ui::classes::Env {
        window: [800.0, 600.0],
        ..Default::default()
    };
    t.set_resolver(Box::new(og_ui::classes::ClassesResolver::new(classes, env)));
    t
}

/// How many glyphs were drawn from a distance field, of how many.
fn sharp(tree: &Tree) -> (usize, usize) {
    let glyphs = tree
        .drawn
        .quads
        .iter()
        .filter(|q| q.kind == PaintKind::Raster as u32);
    let (mut fields, mut all) = (0, 0);
    for q in glyphs {
        all += 1;
        fields += usize::from(q.a == GlyphTier::Field as u32);
    }
    (fields, all)
}

#[test]
fn a_kept_picture_has_every_glyph_a_scaling_text_waits_for() {
    let mut tree = pack_tree();
    let mut fonts = face();
    let mut atlas = Atlas::default();
    let icons = IconAtlas::default();
    let rest = "position:absolute;left:0;top:0;font-size:32px";
    let mut b = Batch::default();
    b.create(1, UiHostTag::Text);
    b.style(1, rest);
    b.text(2, "Warden of ash");
    b.insert(1, 2);
    b.insert(0, 1);
    tree.apply(b.ops()).unwrap();
    tree.present(&mut fonts, &mut atlas, &icons);
    atlas.advance();
    let mut b = Batch::default();
    b.style(1, &format!("{rest};scale:1.5;transform-origin:0 0"));
    tree.apply(b.ops()).unwrap();
    tree.present(&mut fonts, &mut atlas, &icons);
    atlas.advance();
    let (fields, all) = sharp(&tree);
    assert!(all > 0 && fields < all, "{fields} of {all}");
    assert!(tree.settle(false, &mut fonts, &mut atlas, &icons));
    assert_eq!(sharp(&tree), (all, all));
    // Nothing waits any more, so what is presented is not painted twice.
    assert!(!tree.settle(false, &mut fonts, &mut atlas, &icons));
}

#[test]
fn removing_a_focused_modal_finishes_its_exit_after_focus_moves() {
    let mut tree = pack_tree();
    let mut fonts = face();
    let mut atlas = Atlas::default();
    let icons = IconAtlas::default();
    let mut b = Batch::default();
    b.create(1, UiHostTag::View);
    b.class(1, "absolute inset-0");
    b.prop(1, "modal", "true");
    b.create(2, UiHostTag::View);
    b.class(2, "absolute inset-0 transition ease-spring-[300,18] starting:opacity-0 starting:scale-95 exit:opacity-0 exit:duration-120 exit:ease-exit focus-visible:bg-accent");
    b.prop(2, "autofocus", "true");
    b.listen(2, UiEventKind::Press);
    b.create(3, UiHostTag::View);
    b.class(3, "absolute inset-0 bg-layer-1");
    b.insert(2, 3);
    b.insert(1, 2);
    b.insert(0, 1);
    tree.apply(b.ops()).unwrap();
    tree.present(&mut fonts, &mut atlas, &icons);
    tree.set_time(0.1, false);
    tree.present(&mut fonts, &mut atlas, &icons);
    tree.set_device(false, true);
    tree.input_done(false);
    tree.key("Tab", false, false, false, false);
    tree.present(&mut fonts, &mut atlas, &icons);
    assert_eq!(tree.focused_id(), Some(2));

    let mut b = Batch::default();
    b.remove(0, 1);
    b.release(1);
    tree.apply(b.ops()).unwrap();
    // Closing the modal clears focus and its focus-visible style while
    // the screen is leaving. That must not restore the ordinary opacity.
    for tick in 7..=36 {
        tree.set_time(f64::from(tick) / 60.0, false);
        tree.present(&mut fonts, &mut atlas, &icons);
        tree.input_done(false);
    }
    assert!(tree.focused_id().is_none());
    assert!(tree.drawn.quads.is_empty());
}

fn face() -> og_text::fonts::Collection {
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../templates/fonts/latin/assets/fonts/latin/NotoSans-Latin.ttf"
    );
    let mut fonts = og_text::fonts::Collection::new();
    let face = fonts
        .add(std::sync::Arc::new(std::fs::read(path).unwrap()))
        .unwrap();
    let family = format!("\"{}\"", fonts.family_name(face).unwrap());
    fonts.set_generic(og_text::fonts::GenericFamily::SansSerif, &family);
    fonts.set_fallback(None, &[face]);
    fonts
}

#[test]
fn scroll_documents_keep_auto_panes_and_clipped_grid_cards_intrinsic() {
    let mut tree = pack_tree();
    let mut fonts = face();
    let mut b = Batch::default();
    // A bounded split: the leading pane takes the remainder, while an
    // auto-row action pane must retain its content contribution.
    b.create(1, UiHostTag::View);
    b.class(
        1,
        "absolute w-80 h-60 grid grid-cols-1 grid-rows-[minmax(0,1fr)_auto]",
    );
    b.insert(0, 1);
    for (viewport, content_height) in [(2, 400), (5, 80)] {
        b.create(viewport, UiHostTag::Scroll);
        b.class(viewport, "flex-auto min-w-0 min-h-0");
        b.create(viewport + 1, UiHostTag::View);
        b.class(viewport + 1, "flex-col flex-none w-full min-h-full");
        b.create(viewport + 2, UiHostTag::View);
        b.style(viewport + 2, &format!("height:{content_height}px"));
        b.insert(viewport + 1, viewport + 2);
        b.insert(viewport, viewport + 1);
        b.insert(1, viewport);
    }
    // Four cards, two rows, each with 48 points of art and 40 of controls.
    // Clipping the art must not let the document squeeze those rows.
    b.create(10, UiHostTag::Scroll);
    b.class(10, "absolute left-90 w-80 h-30 flex-auto min-w-0 min-h-0");
    b.create(11, UiHostTag::View);
    b.class(11, "flex-col flex-none w-full min-h-full");
    b.create(12, UiHostTag::View);
    b.class(12, "grid flex-none min-w-0 grid-cols-2 gap-0");
    for card in [13, 16, 19, 22] {
        b.create(card, UiHostTag::View);
        b.class(card, "overflow-hidden");
        for (child, height) in [(card + 1, 48), (card + 2, 40)] {
            b.create(child, UiHostTag::View);
            b.style(child, &format!("height:{height}px"));
            b.insert(card, child);
        }
        b.insert(12, card);
    }
    b.insert(11, 12);
    b.insert(10, 11);
    b.insert(0, 10);
    // An action row shares width without resetting each control's own
    // block minimum, unlike the bounded panes above.
    b.create(30, UiHostTag::View);
    b.class(30, "absolute top-70 w-80 h-12 flex-row items-center");
    for (id, minimum) in [(31, 37), (32, 41)] {
        b.create(id, UiHostTag::View);
        b.class(id, &format!("min-h-[{minimum}px] flex-1 basis-0"));
        b.insert(30, id);
    }
    b.insert(0, 30);
    // A no-wrap rail nested in the document must expose its overflow to
    // the viewport, so keyboard focus can reveal its final item.
    b.create(40, UiHostTag::Scroll);
    b.class(40, "absolute top-90 w-80 h-20 flex-auto min-w-0 min-h-0");
    b.create(41, UiHostTag::View);
    b.class(41, "flex-col flex-none w-fit min-w-full min-h-full");
    b.create(42, UiHostTag::View);
    b.class(42, "flex-none flex-row flex-nowrap");
    for id in 43..47 {
        b.create(id, UiHostTag::View);
        b.class(id, "flex-none w-45 h-16");
        b.listen(id, UiEventKind::Press);
        b.insert(42, id);
    }
    b.insert(41, 42);
    b.insert(40, 41);
    b.insert(0, 40);
    // Action labels keep their minimum content width; a wrapped footer
    // moves the next action down instead of painting through its edge.
    b.create(50, UiHostTag::View);
    b.class(50, "absolute left-90 top-90 w-44 h-20 flex-row flex-wrap");
    for id in [51, 53] {
        b.create(id, UiHostTag::View);
        b.class(id, "flex-1 basis-0 min-h-8");
        b.create(id + 1, UiHostTag::View);
        b.class(id + 1, "w-30 h-8");
        b.insert(id, id + 1);
        b.insert(50, id);
    }
    b.insert(0, 50);
    tree.apply(b.ops()).unwrap();
    tree.present(&mut fonts, &mut Atlas::default(), &IconAtlas::default());
    assert_eq!(tree.op_box(2).unwrap()[3], 160.0);
    assert_eq!(tree.op_box(5).unwrap()[3], 80.0);
    assert_eq!(tree.op_box(10).unwrap()[3], 120.0);
    assert_eq!(tree.op_box(12).unwrap()[3], 176.0);
    for card in [13, 16, 19, 22] {
        assert_eq!(tree.op_box(card).unwrap()[3], 88.0);
        assert_eq!(tree.op_box(card + 2).unwrap()[3], 40.0);
    }
    assert_eq!(tree.op_box(31).unwrap()[2..], [160.0, 37.0]);
    assert_eq!(tree.op_box(32).unwrap()[2..], [160.0, 41.0]);
    assert_eq!(tree.op_box(51).unwrap()[2], 176.0);
    assert_eq!(tree.op_box(53).unwrap()[2], 176.0);
    assert!(tree.op_box(53).unwrap()[1] > tree.op_box(51).unwrap()[1]);
    for id in 43..47 {
        assert!(tree.key("Tab", false, false, false, false));
        assert_eq!(tree.focused_id(), Some(id));
    }
    assert!(tree.checkpoint().scrolls.contains(&(40, [400.0, 0.0])));

    // A sticky header remains in flow, but clamps to its scroll viewport
    // after scrolling, including through an intervening content wrapper.
    let mut b = Batch::default();
    for (id, tag, style) in [
        (
            60,
            UiHostTag::Scroll,
            "position:absolute;left:500px;top:300px;width:200px;height:100px",
        ),
        (
            61,
            UiHostTag::View,
            "width:200px;height:300px;flex-shrink:0",
        ),
        (
            62,
            UiHostTag::View,
            "position:sticky;top:10px;width:50px;height:20px;flex-shrink:0",
        ),
    ] {
        b.create(id, tag);
        b.style(id, style);
    }
    b.insert(61, 62);
    b.insert(60, 61);
    b.insert(0, 60);
    tree.apply(b.ops()).unwrap();
    tree.present(&mut fonts, &mut Atlas::default(), &IconAtlas::default());
    assert_eq!(tree.op_box(62).unwrap()[1], 310.0);
    tree.wheel(520.0, 340.0, 0.0, 80.0);
    tree.present(&mut fonts, &mut Atlas::default(), &IconAtlas::default());
    assert_eq!(tree.op_box(61).unwrap()[1], 220.0);
    assert_eq!(tree.op_box(62).unwrap()[1], 310.0);
}

#[test]
fn a_menu_entry_under_focus_wears_its_bar_and_no_focus_ring() {
    // Focus makes a menu entry the current one, so its `focus-visible:` ink
    // changes nothing: the entry says it draws its own focus with a clear
    // outline, and the pack's ring stays off the bar.
    use og_ui::{
        classes::{Classes, Env},
        pack::Pack,
    };
    let mut tree = pack_tree();
    let pack = Pack::default_pack();
    let classes = Classes::from_compiled(&pack.compiled_theme(false));
    tree.set_resolver(Box::new(og_ui::classes::ClassesResolver::new(
        classes,
        Env {
            window: [800.0, 600.0],
            ..Default::default()
        },
    )));
    let mut fonts = face();
    let mut atlas = Atlas::default();
    let icons = IconAtlas::default();

    let mut b = Batch::default();
    b.create(1, UiHostTag::View);
    b.class(1, "flex-col items-start size-full gap-8 p-8");
    b.create(2, UiHostTag::View);
    b.class(
        2,
        "w-32 h-12 bg-layer-1 focus-visible:outline-2 focus-visible:outline-accent",
    );
    b.listen(2, UiEventKind::Press);
    b.insert(1, 2);
    b.create(3, UiHostTag::View);
    b.class(3, "w-48");
    b.insert(1, 3);
    for (id, cls) in [
        (4, "w-48 h-10 bg-white/10 focus-visible:outline-0"),
        (5, "w-48 h-10 bg-rose-500/20 focus-visible:outline-0"),
    ] {
        b.create(id, UiHostTag::View);
        b.class(id, cls);
        b.prop(id, "data-current", "true");
        b.listen(id, UiEventKind::Press);
        b.insert(3, id);
    }
    // Plain focusable box with no `focus-visible:` classes must NOT receive a silent forced focus ring.
    b.create(6, UiHostTag::View);
    b.class(6, "w-40 h-12 bg-layer-1");
    b.listen(6, UiEventKind::Press);
    b.insert(1, 6);
    b.insert(0, 1);
    tree.apply(b.ops()).unwrap();
    tree.set_time(0.1, false);
    tree.present(&mut fonts, &mut atlas, &icons);

    // A ring is a visible quad wider than the control it is round.
    let rings = |tree: &Tree, w: f32| {
        let ring = |q: &&og_draw::paint::PaintQuad| {
            q.rect[2] > w && q.rect[2] <= w + 16.0 && q.color[3] > 0.0
        };
        tree.drawn.quads.iter().filter(ring).count()
    };
    for (at, (id, w, ring)) in [(2, 128.0, 1), (4, 192.0, 0), (5, 192.0, 0), (6, 160.0, 0)]
        .into_iter()
        .enumerate()
    {
        assert!(tree.key("Tab", false, false, false, false));
        assert_eq!(tree.focused_id(), Some(id));
        tree.set_time(at as f64 + 1.0, false);
        tree.present(&mut fonts, &mut atlas, &icons);
        assert_eq!(rings(&tree, w), ring, "element {id}");
    }
}

#[test]
fn the_row_in_use_stays_whole_in_its_list_and_others_stay_where_they_were_scrolled() {
    let (mut fonts, mut atlas, icons) = (face(), Atlas::default(), IconAtlas::default());
    // A list 100 high of four rows 40 high, a slider in each, and under it
    // what describes the row.
    let mut tree = pack_tree();
    tree.set_device(true, false);
    let mut b = Batch::default();
    b.create(1, UiHostTag::View);
    b.class(1, "flex-col w-[300px] h-[140px]");
    b.create(2, UiHostTag::Scroll);
    b.class(2, "flex-1 min-h-0");
    b.create(3, UiHostTag::View);
    b.class(3, "flex-none h-[40px]");
    for row in [10, 20, 30, 40] {
        b.create(row, UiHostTag::View);
        b.class(row, "flex-none h-[40px]");
        b.prop(row, "focusCursor", "true");
        b.create(row + 1, UiHostTag::View);
        b.class(row + 1, "w-full h-full");
        b.prop(row + 1, "tabIndex", "0");
        b.listen(row + 1, UiEventKind::PointerDown);
        b.insert(row, row + 1);
        b.insert(2, row);
    }
    for (parent, child) in [(1, 2), (1, 3), (0, 1)] {
        b.insert(parent, child);
    }
    tree.apply(b.ops()).unwrap();
    let mut frame = |tree: &mut Tree, class: &[(u32, &str)]| {
        let mut b = Batch::default();
        for &(id, class) in class {
            b.class(id, class);
        }
        tree.apply(b.ops()).unwrap();
        tree.present(&mut fonts, &mut atlas, &icons);
    };
    let row = |tree: &Tree, id: u32| {
        let ops = tree.dump_ops();
        let [_, y0, _, y1] = ops.iter().find(|n| n.id == id).unwrap().bounds;
        [y0, y1].map(f32::round)
    };
    frame(&mut tree, &[]);
    assert_eq!(row(&tree, 30), [80.0, 120.0], "half of it shows");
    // A finger takes it: it comes into view.
    tree.pointer(100.0, 90.0, true, false);
    frame(&mut tree, &[]);
    assert_eq!(tree.focused_id(), Some(31));
    assert_eq!(row(&tree, 30), [52.0, 92.0]);
    // The description grows by a line, then the rows before it do.
    frame(&mut tree, &[(3, "flex-none h-[70px]")]);
    assert_eq!(row(&tree, 30), [22.0, 62.0]);
    let tall = "flex-none h-[60px]";
    frame(&mut tree, &[(10, tall), (20, tall), (30, tall)]);
    assert_eq!(row(&tree, 30), [5.0, 65.0]);
    tree.pointer(100.0, 30.0, false, true);
    // Scrolled half away by the player it stays there, whatever else moves.
    tree.wheel(100.0, 30.0, 0.0, 35.0);
    frame(&mut tree, &[(40, tall)]);
    assert_eq!(row(&tree, 30), [-30.0, 30.0]);
    // Out of sight, it is not brought back.
    tree.wheel(100.0, 30.0, 0.0, -200.0);
    frame(&mut tree, &[(3, "flex-none h-[40px]")]);
    assert_eq!(row(&tree, 10), [0.0, 60.0]);
}

#[test]
fn a_page_of_rows_focuses_its_first_row_and_a_cursor_row_rings_nothing_in_it() {
    // A menu page's list asks for the focus (`autofocus`) and takes none
    // itself: its first stop gets it. Each row is the focus's cursor
    // (`focusCursor`), so the control inside it draws no ring of its own.
    let mut tree = pack_tree();
    let mut fonts = face();
    let mut atlas = Atlas::default();
    let icons = IconAtlas::default();
    let mut b = Batch::default();
    b.create(1, UiHostTag::View);
    b.class(1, "flex-col items-start size-full gap-8 p-8");
    // A control outside any row rings.
    b.create(2, UiHostTag::View);
    b.class(
        2,
        "w-32 h-12 bg-layer-1 focus-visible:outline-2 focus-visible:outline-accent",
    );
    b.listen(2, UiEventKind::Press);
    b.insert(1, 2);
    // The list: two rows, a control in each.
    b.create(3, UiHostTag::View);
    b.class(3, "flex-col gap-4");
    b.prop(3, "autofocus", "rows");
    b.insert(1, 3);
    for (row, control) in [(4, 5), (6, 7)] {
        b.create(row, UiHostTag::View);
        b.class(row, "w-64 h-12 px-2");
        b.prop(row, "focusCursor", "true");
        b.create(control, UiHostTag::View);
        b.class(
            control,
            "w-48 h-8 bg-layer-1 focus-visible:outline-2 focus-visible:outline-accent",
        );
        b.listen(control, UiEventKind::Press);
        b.insert(row, control);
        b.insert(3, row);
    }
    b.insert(0, 1);
    tree.apply(b.ops()).unwrap();
    tree.set_time(0.1, false);
    tree.present(&mut fonts, &mut atlas, &icons);
    tree.input_done(false);
    assert_eq!(tree.focused_id(), Some(5), "the list's first row's control");

    let rings = |tree: &Tree, w: f32| {
        let ring = |q: &&og_draw::paint::PaintQuad| {
            q.rect[2] > w && q.rect[2] <= w + 16.0 && q.color[3] > 0.0
        };
        tree.drawn.quads.iter().filter(ring).count()
    };
    // Tab: the second row's control, then round to the one outside.
    assert!(tree.key("Tab", false, false, false, false));
    assert_eq!(tree.focused_id(), Some(7));
    tree.set_time(1.0, false);
    tree.present(&mut fonts, &mut atlas, &icons);
    assert_eq!(rings(&tree, 192.0), 0, "no ring in a cursor row");
    assert!(tree.key("Tab", false, false, false, false));
    assert_eq!(tree.focused_id(), Some(2));
    tree.set_time(2.0, false);
    tree.present(&mut fonts, &mut atlas, &icons);
    assert_eq!(rings(&tree, 128.0), 1, "a ring outside one");
}

#[test]
fn tree_checkpoint_restores_focus_scroll_input_sound_rng_and_vcursor() {
    let mut tree = pack_tree();
    let mut fonts = face();
    let mut atlas = Atlas::default();
    let icons = IconAtlas::default();

    let mut sounds: SoundTable = BTreeMap::new();
    let mut root_sounds = BTreeMap::new();
    root_sounds.insert(
        "press".to_string(),
        Cue {
            clips: vec![101, 102, 103, 104],
            volume: [0.5, 1.0],
            pitch: [0.8, 1.2],
        },
    );
    sounds.insert(String::new(), root_sounds);
    tree.set_sounds(Rc::new(sounds));

    let mut b = Batch::default();
    // Root column (id 1)
    b.create(1, UiHostTag::View);
    b.class(1, "flex-col size-full");
    // Button 1 (id 2)
    b.create(2, UiHostTag::View);
    b.class(2, "w-32 h-12 bg-layer-1");
    b.listen(2, UiEventKind::Press);
    b.insert(1, 2);
    // Input (id 3)
    b.create(3, UiHostTag::Input);
    b.class(3, "w-48 h-12");
    b.listen(3, UiEventKind::Change);
    b.insert(1, 3);
    // Scroll (id 4) with tall child (id 5)
    b.create(4, UiHostTag::Scroll);
    b.class(4, "flex-col w-64 h-32 overflow-y-auto");
    b.create(5, UiHostTag::View);
    b.class(5, "shrink-0 w-64 h-96 bg-tile");
    b.insert(4, 5);
    b.insert(1, 4);
    b.insert(0, 1);
    assert!(tree.apply(b.ops()).is_ok());

    tree.set_time(0.1, false);
    tree.present(&mut fonts, &mut atlas, &icons);

    // Move focus to Button (id 2) then Input (id 3) via Tab, type text, scroll,
    // advance virtual cursor, and trigger one press sound to advance sound_rng.
    assert!(tree.key("Tab", false, false, false, false));
    assert_eq!(tree.focused_id(), Some(2));
    // Enter presses focused button and advances sound_rng.
    assert!(tree.key("Enter", false, false, false, false));
    let _ = tree.take_sounds();

    assert!(tree.key("Tab", false, false, false, false));
    assert_eq!(tree.focused_id(), Some(3));
    assert!(tree.type_text("hero"));

    // Scroll inside the scroll container (starts around y = 96..224).
    tree.wheel(40.0, 140.0, 0.0, 64.0);

    // Step virtual cursor via pad stick.
    let desc = Some(VirtualCursorDesc::default());
    let mut pad = CursorPad {
        stick: [0.8, 0.4],
        ..Default::default()
    };
    let mut ptr = CursorPointer::default();
    tree.virtual_cursor(desc, &mut pad, &mut ptr, 60);
    tree.set_time(0.25, false);
    tree.present(&mut fonts, &mut atlas, &icons);

    // Capture checkpoint and verify JSON round-trip.
    let cp = tree.checkpoint();
    assert_eq!(cp.focus, Some(3));
    assert!(cp.focus_keyboard);
    assert!(!cp.scrolls.is_empty());
    assert_eq!(cp.inputs.len(), 1);
    assert_eq!(cp.inputs[0].value, "hero");
    assert_eq!(cp.inputs[0].caret, 4);
    assert_ne!(cp.sound_rng, 0);
    assert!(cp.vcursor.shown);

    let json = serde_json::to_string(&cp).expect("serialize checkpoint");
    let roundtrip: TreeCheckpoint = serde_json::from_str(&json).expect("deserialize checkpoint");
    assert_eq!(roundtrip, cp);

    // Record the exact next press sound after checkpoint in the original run.
    let _ = tree.take_sounds();
    assert!(tree.key("Tab", true, false, false, false)); // Shift+Tab back to Button (id 2)
    assert!(tree.key("Enter", false, false, false, false));
    let expected_sounds = tree.take_sounds();
    assert_eq!(expected_sounds.len(), 1);

    // Mutate everything further.
    assert!(tree.key("Tab", false, false, false, false));
    assert!(tree.type_text("-mutated"));
    tree.wheel(40.0, 140.0, 0.0, 96.0);
    let mut pad2 = CursorPad {
        stick: [-0.9, 0.9],
        ..Default::default()
    };
    tree.virtual_cursor(desc, &mut pad2, &mut ptr, 60);
    tree.set_time(1.0, false);
    tree.present(&mut fonts, &mut atlas, &icons);
    assert_ne!(tree.checkpoint(), cp);

    // Drain events, then restore checkpoint: must emit zero spurious events and
    // reproduce the exact checkpoint and subsequent sound pick.
    tree.events.clear();
    let _ = tree.take_sounds();
    tree.restore(&roundtrip);
    assert!(tree.events.is_empty(), "restore must not emit UI events");
    assert_eq!(tree.checkpoint(), cp);

    assert!(tree.key("Tab", true, false, false, false));
    assert!(tree.key("Enter", false, false, false, false));
    let replayed_sounds = tree.take_sounds();
    assert_eq!(replayed_sounds, expected_sounds);

    // Development replacement changes renderer ids, not the compatible
    // controls' text/caret, focus or scroll position.
    tree.restore(&cp);
    let mut replacement = Batch::default();
    replacement
        .0
        .push(og_api::wire::UiOp::Refresh(og_api::wire::UiRefreshOp {
            begin: true,
        }));
    replacement.remove(0, 1);
    replacement.release(1);
    for (id, tag, class) in [
        (101, UiHostTag::View, "flex-col size-full"),
        (102, UiHostTag::View, "w-32 h-12 bg-layer-1"),
        (103, UiHostTag::Input, "w-48 h-12"),
        (104, UiHostTag::Scroll, "flex-col w-64 h-32 overflow-y-auto"),
        (105, UiHostTag::View, "shrink-0 w-64 h-96 bg-tile"),
    ] {
        replacement.create(id, tag);
        replacement.class(id, class);
    }
    replacement.listen(102, UiEventKind::Press);
    replacement.listen(103, UiEventKind::Change);
    for (parent, child) in [(101, 102), (101, 103), (104, 105), (101, 104), (0, 101)] {
        replacement.insert(parent, child);
    }
    replacement
        .0
        .push(og_api::wire::UiOp::Refresh(og_api::wire::UiRefreshOp {
            begin: false,
        }));
    tree.apply(replacement.ops()).unwrap();
    tree.present(&mut fonts, &mut atlas, &icons);
    let restored = tree.checkpoint();
    assert_eq!(restored.focus, Some(103));
    assert_eq!(restored.scrolls, vec![(104, [0.0, 64.0])]);
    let mut field = cp.inputs[0].clone();
    field.js = 103;
    assert_eq!(restored.inputs, vec![field]);

    // Switching a populated editor to password must redact every semantic
    // consumer, including after an uncontrolled edit and checkpoint restore.
    let mut secret = Batch::default();
    secret.prop(103, "secret", "true");
    tree.apply(secret.ops()).unwrap();
    assert!(tree.type_text("-private"));
    tree.present(&mut fonts, &mut atlas, &icons);
    let (facts, _) = tree.a11y_snapshot();
    assert!(
        facts
            .values()
            .all(|f| !f.value.contains("hero") && !f.value.contains("private"))
    );
    assert!(
        tree.checkpoint().inputs[0].value.contains("private"),
        "the editor still owns the real value"
    );
}

#[test]
fn pinned_world_anchor_keeps_the_point_first_seen_and_outlives_its_entity() {
    let mut tree = pack_tree();
    let mut fonts = face();
    let mut atlas = Atlas::default();
    let icons = IconAtlas::default();

    let mut b = Batch::default();
    b.create(1, UiHostTag::View);
    b.class(1, "w-20 h-10 bg-layer-1");
    b.prop(1, "anchor", "7");
    b.prop(1, "anchorPin", "true");
    b.insert(0, 1);
    assert!(tree.apply(b.ops()).is_ok());

    // The host: entity 7 stands at `entity` (None once it is dead); a
    // point is seen at its x and y as px.
    let mut asked = Vec::new();
    let mut place = |tree: &mut Tree, entity: Option<[f32; 3]>, time: f64| {
        tree.set_time(time, false);
        tree.place_anchors(|target, _, _| {
            asked.push(target);
            let world = match target {
                AnchorTarget::Entity(7) => entity?,
                AnchorTarget::Point(p) => p,
                _ => return None,
            };
            Some(Sighting {
                at: [world[0], world[1]],
                depth: 10.0,
                world,
                ..Default::default()
            })
        });
        tree.present(&mut fonts, &mut atlas, &icons);
    };

    place(&mut tree, Some([100.0, 200.0, 0.0]), 0.1);
    let first = tree.drawn.quads[0].rect;
    // The entity moves, then dies: the node stays where it was first seen.
    place(&mut tree, Some([400.0, 50.0, 0.0]), 0.2);
    assert_eq!(tree.drawn.quads[0].rect, first, "it does not follow");
    place(&mut tree, None, 0.3);
    assert_eq!(tree.drawn.quads.len(), 1, "it outlives its entity");
    assert_eq!(tree.drawn.quads[0].rect, first);
    assert_eq!(
        asked,
        vec![
            AnchorTarget::Entity(7),
            AnchorTarget::Point([100.0, 200.0, 0.0]),
            AnchorTarget::Point([100.0, 200.0, 0.0]),
        ]
    );
}

#[test]
fn effect_plays_a_composed_effects_elements_and_what_it_cues() {
    use og_bundle::vfx::{Vfx, VfxElement, VfxEventKey, VfxKind};
    use og_render_data::{Burst, ParticleEmitter};
    use og_ui::tree::{EffectPart, EffectSource};
    let mut tree = pack_tree();
    let mut fonts = face();
    let mut atlas = Atlas::default();
    let icons = IconAtlas::default();
    let mut b = Batch::default();
    b.create(1, UiHostTag::Effect);
    b.class(1, "absolute left-[100px] top-[100px] size-0 text-white");
    b.prop(1, "effect", "7");
    b.listen(1, UiEventKind::Cue);
    b.insert(0, 1);
    tree.apply(b.ops()).unwrap();
    // One still particle a burst, 4 px across, living past the test.
    let dot = ParticleEmitter {
        rate: 0.0,
        bursts: vec![Burst::once(0.0, 1)],
        size: [4.0; 2],
        lifetime: [10.0; 2],
        speed: [0.0; 2],
        duration: 0.1,
        looping: false,
        shape: og_render_data::EmitterShape::Point,
        ..Default::default()
    };
    // The effect: an emitter at once where the node is, one half a second
    // later 30 units to the right and 20 up, a shake and an event at a
    // quarter of a second.
    let element = |at: f32, offset: [f32; 2], kind: VfxKind| VfxElement {
        muted: false,
        at,
        life: 0.0,
        offset: og_core::glam::Vec3::new(offset[0], offset[1], 0.0),
        rotate: og_core::glam::Vec3::ZERO,
        velocity: og_core::glam::Vec3::ZERO,
        acceleration: og_core::glam::Vec3::ZERO,
        when: None,
        amount: None,
        stretch: None,
        color_source: None,
        kind,
    };
    let emitter = |seed| VfxKind::Emitter {
        id: String::new(),
        seed,
        brightness: og_render_data::EffectValue::Constant(1.0),
    };
    let source = EffectSource {
        vfx: std::sync::Arc::new(Vfx {
            duration: 1.0,
            looping: false,
            sustain: None,
            events: vec![VfxEventKey {
                time: 0.25,
                name: "impact".into(),
            }],
            elements: vec![
                element(0.0, [0.0, 0.0], emitter(0)),
                element(0.5, [30.0, 20.0], emitter(1)),
                element(0.25, [0.0, 0.0], VfxKind::Shake { trauma: 0.4 }),
            ],
            params: Vec::new(),
        }),
        parts: vec![
            EffectPart::Emitter(Box::new(dot.clone())),
            EffectPart::Emitter(Box::new(dot)),
            EffectPart::None,
        ],
    };
    let effect = |_| Some(source.clone());
    let mut centres = |tree: &mut Tree, tick: u64| {
        tree.set_tick(tick, 60);
        tree.set_time(tick as f64 / 60.0, false);
        tree.resolve_effects(&effect);
        tree.present(&mut fonts, &mut atlas, &icons);
        tree.drawn
            .quads
            .iter()
            .map(|q| {
                [
                    (q.rect[0] + q.rect[2] / 2.0).round(),
                    (q.rect[1] + q.rect[3] / 2.0).round(),
                ]
            })
            .collect::<Vec<_>>()
    };
    centres(&mut tree, 0);
    assert_eq!(
        centres(&mut tree, 10),
        vec![[100.0, 100.0]],
        "only the first has begun"
    );
    assert!(tree.take_shakes().is_empty(), "the shake has not come");
    assert_eq!(
        centres(&mut tree, 40),
        vec![[100.0, 100.0], [130.0, 80.0]],
        "the second begins at its time, at its offset with +y up"
    );
    assert_eq!(tree.take_shakes(), vec![0.4], "its shake came once");
    let cues: Vec<_> = tree
        .take_events()
        .into_iter()
        .filter(|f| f.event == UiEventKind::Cue)
        .map(|f| f.key.to_string())
        .collect();
    assert_eq!(cues, vec!["impact"], "its event came once, by name");
}

#[test]
fn an_effects_beams_rings_and_trails_draw_as_lines_in_the_ui() {
    use og_bundle::vfx::Vfx;
    use og_ui::tree::{EffectPart, EffectSource};
    let vfx = Vfx::from_compact_json(
        r#"{
            "duration": 1,
            "elements": [
                {"life":1,"node":{"kind":"beam","to":[3,0,0],"width":0.2,"color":[1,0,0,1]}},
                {"life":1,"offset":[0,2,0],"node":{"kind":"mesh","shape":{"kind":"ring","ring":{"inner":0.8}},"effect":"fx/any"}},
                {"life":1,"velocity":[0,-6,0],"node":{"kind":"trail","width":[0.4,0.1],"lifetime":0.25}}
            ]
        }"#,
    )
    .unwrap();
    let blue = og_render_data::EffectMaterial {
        color: [0.0, 0.0, 1.0, 1.0],
        ..Default::default()
    };
    let source = EffectSource {
        vfx: std::sync::Arc::new(vfx),
        parts: vec![
            EffectPart::None,
            EffectPart::Material(Box::new(blue)),
            EffectPart::None,
        ],
    };
    assert_eq!(source.undrawn(), None);
    let mut tree = pack_tree();
    let mut b = Batch::default();
    b.create(1, UiHostTag::Effect);
    b.class(1, "absolute left-100px top-100px size-0 text-white");
    b.prop(1, "unit", "10");
    b.prop(1, "effect", "7");
    b.insert(0, 1);
    tree.apply(b.ops()).unwrap();
    tree.resolve_effects(&|_| Some(source.clone()));
    let mut fonts = face();
    let mut atlas = Atlas::default();
    let icons = IconAtlas::default();
    for tick in 0..=30 {
        tree.set_tick(tick, 60);
        tree.set_time(tick as f64 / 60.0, false);
        tree.present(&mut fonts, &mut atlas, &icons);
    }
    let lines = tree.drawn.quads.iter();
    let lines: Vec<_> = (lines.filter(|q| q.kind == og_draw::paint::PaintKind::Line as u32))
        .map(|q| {
            let points = &tree.drawn.points[q.a as usize..(q.a + q.b) as usize];
            let on = |a: &[f32; 2]| [q.rect[0] + a[0], q.rect[1] + a[1]];
            (points.iter().map(on).collect::<Vec<_>>(), q.p, q.color)
        })
        .collect();
    let origin = lines[0].0[0];
    let near = |a: [f32; 2], b: [f32; 2]| (a[0] - b[0]).abs() < 0.1 && (a[1] - b[1]).abs() < 0.1;
    // The beam: 30 px to the right, 2 px wide, red.
    assert!(
        near(lines[0].0[1], [origin[0] + 30.0, origin[1]]),
        "{lines:?}"
    );
    assert_eq!((lines[0].1[0], lines[0].2), (2.0, [1.0, 0.0, 0.0, 1.0]));
    // The ring: closed, 9 px round a point 20 px up, in its material's blue.
    let (round, [width, closed, ..], color) = &lines[1];
    assert!((width - 2.0).abs() < 1e-4 && *closed == 1.0);
    assert_eq!(*color, [0.0, 0.0, 1.0, 1.0]);
    for [x, y] in round {
        let (dx, dy) = (x - origin[0], y - origin[1] + 20.0);
        let r = (dx * dx + dy * dy).sqrt();
        assert!((r - 9.0).abs() < 0.01, "{r}");
    }
    // The trail: down from the effect at 60 px a second, a quarter second long.
    let (head, tail) = (lines[2].0[0], lines.last().unwrap().0[1]);
    assert!(near(head, [origin[0], origin[1] + 30.0]), "{head:?}");
    assert!(near(tail, [origin[0], origin[1] + 15.0]), "{tail:?}");
}

#[test]
fn effect_params_select_draws_and_cues_on_each_play() {
    use og_bundle::vfx::Vfx;
    use og_ui::tree::{EffectPart, EffectSource, EffectSprite};
    let vfx = Vfx::from_compact_json(
        r#"{
            "duration": 1,
            "params": [{"name":"on"},{"name":"size","default":1},{"name":"shake"},{"name":"gain"}],
            "events": [{"time":0.25,"name":"impact"}],
            "elements": [
                {"when":"on","amount":"size","life":1,"node":{"kind":"glow","size":10}},
                {"when":"on","amount":"size","life":1,"node":{"kind":"flipbook","asset":"fx/star","size":10}},
                {"when":"on","amount":"shake","at":0.25,"node":{"kind":"shake","trauma":0.5}},
                {"when":"on","amount":"gain","at":0.25,"node":{"kind":"sound","asset":"fx/hit"}}
            ]
        }"#,
    )
    .unwrap();
    let source = EffectSource {
        vfx: std::sync::Arc::new(vfx),
        parts: vec![
            EffectPart::None,
            EffectPart::Sprite(EffectSprite {
                texture: 3,
                frames: vec![([0.0, 0.0, 1.0, 1.0], 1.0)],
                looped: false,
                aspect: 1.0,
            }),
            EffectPart::None,
            EffectPart::Sound(7),
        ],
    };
    let mut tree = pack_tree();
    let mut b = Batch::default();
    b.create(1, UiHostTag::Effect);
    b.class(1, "size-0 text-white");
    b.prop(1, "params", "1,2,0.5,0.75");
    b.prop(1, "effect", "7");
    b.listen(1, UiEventKind::Cue);
    b.insert(0, 1);
    tree.apply(b.ops()).unwrap();
    tree.resolve_effects(&|_| Some(source.clone()));
    let mut fonts = face();
    let mut atlas = Atlas::default();
    let icons = IconAtlas::default();
    let mut frame = |tree: &mut Tree, tick, reduced| {
        tree.set_tick(tick, 60);
        tree.set_time(tick as f64 / 60.0, reduced);
        tree.present(&mut fonts, &mut atlas, &icons);
    };
    let set = |tree: &mut Tree, name: &str, value: &str| {
        let mut b = Batch::default();
        b.prop(1, name, value);
        tree.apply(b.ops()).unwrap();
    };
    frame(&mut tree, 0, false);
    assert_eq!(tree.drawn.quads.len(), 2);
    let glow = &tree.drawn.quads[0];
    assert_eq!(glow.rect[2], 20.0, "glow diameter");
    assert_eq!(glow.kind, og_draw::paint::PaintKind::Gradient as u32);
    let gradient = &tree.drawn.gradients[glow.a as usize];
    assert_eq!(gradient.shape, og_draw::paint::GRADIENT_RADIAL);
    assert!(tree.drawn.stops[gradient.first as usize].color[3] > 0.0);
    assert_eq!(
        tree.drawn.stops[(gradient.first + gradient.count - 1) as usize].color[3],
        0.0
    );
    assert_eq!(tree.drawn.quads[1].rect[3], 20.0, "flipbook");
    set(&mut tree, "params", "1,2.0,0.5,0.75");
    frame(&mut tree, 15, false);
    assert_eq!(
        tree.take_shakes(),
        vec![0.25],
        "equal values did not restart"
    );
    assert_eq!(tree.take_sounds()[0].volume, 0.75);
    let _ = tree.take_events();

    set(&mut tree, "params", "");
    frame(&mut tree, 16, false);
    assert!(tree.drawn.quads.is_empty(), "defaults disable both draws");
    frame(&mut tree, 31, false);
    assert!(tree.take_sounds().is_empty());
    assert!(tree.take_shakes().is_empty());
    let _ = tree.take_events();
    set(&mut tree, "params", "1");
    frame(&mut tree, 32, false);
    assert_eq!(tree.drawn.quads[1].rect[3], 10.0, "default size");

    set(&mut tree, "params", "1,2,0.5,0.75");
    frame(&mut tree, 33, false);
    set(&mut tree, "restart", "again");
    frame(&mut tree, 40, true);
    frame(&mut tree, 48, true);
    assert!(tree.take_sounds().is_empty(), "restart reset the clock");
    frame(&mut tree, 55, true);
    assert!(tree.drawn.quads.is_empty());
    assert!(tree.take_shakes().is_empty());
    assert_eq!(tree.take_sounds()[0].volume, 0.75);
    assert!(
        tree.take_events()
            .iter()
            .any(|e| e.event == UiEventKind::Cue && &*e.key == "impact")
    );
}

#[test]
fn effect_named_controls_resolve_together_against_each_loaded_asset() {
    use og_bundle::vfx::Vfx;
    use og_ui::tree::{EffectPart, EffectSource};
    let mut vfx = Vfx::from_compact_json(
        r#"{
            "duration": 1,
            "params": [{"name":"gain","default":0.5},{"name":"a"},{"name":"b","default":1},{"name":"size"}],
            "elements": [
                {"when":"a","amount":"size","life":1,"node":{"kind":"glow","size":10}},
                {"when":"b","life":1,"node":{"kind":"glow","size":20}},
                {"amount":"gain","at":0.25,"node":{"kind":"sound","asset":"fx/hit"}}
            ]
        }"#,
    )
    .unwrap();
    let source = |vfx| EffectSource {
        vfx: std::sync::Arc::new(vfx),
        parts: vec![EffectPart::None, EffectPart::None, EffectPart::Sound(7)],
    };
    let mut tree = pack_tree();
    let mut b = Batch::default();
    b.create(1, UiHostTag::Effect);
    b.class(1, "size-0 text-white");
    b.prop(1, "solo", r#"["a"]"#);
    b.prop(1, "effect", "7");
    b.prop(1, "params", r#"{"size":3}"#);
    b.insert(0, 1);
    tree.apply(b.ops()).unwrap();
    tree.resolve_effects(&|_| Some(source(vfx.clone())));
    let mut fonts = face();
    let mut atlas = Atlas::default();
    let icons = IconAtlas::default();
    let mut frame = |tree: &mut Tree, tick, props: &[(&str, &str)]| {
        let mut b = Batch::default();
        for &(name, value) in props {
            b.prop(1, name, value);
        }
        tree.apply(b.ops()).unwrap();
        tree.set_tick(tick, 60);
        tree.set_time(tick as f64 / 60.0, false);
        tree.present(&mut fonts, &mut atlas, &icons);
    };
    frame(&mut tree, 0, &[]);
    assert_eq!(tree.drawn.quads.len(), 1);
    assert_eq!(tree.drawn.quads[0].rect[2], 30.0);
    // Both switches change transiently, but the final values stay [0.5,1,0,3].
    frame(
        &mut tree,
        15,
        &[
            ("solo", ""),
            ("mute", r#"["b"]"#),
            ("params", r#"{"size":3,"a":1}"#),
        ],
    );
    assert_eq!(tree.take_sounds()[0].volume, 0.5);
    frame(
        &mut tree,
        16,
        &[("solo", r#"["a","b"]"#), ("params", r#"{"a":0,"size":3}"#)],
    );
    assert!(
        tree.drawn.quads.is_empty(),
        "explicit zero and mute beat solo"
    );
    frame(&mut tree, 17, &[("mute", ""), ("restart", "again")]);
    assert_eq!(tree.drawn.quads.len(), 1);
    assert_eq!(tree.drawn.quads[0].rect[2], 20.0);
    frame(&mut tree, 31, &[("restart", "again")]);
    assert!(tree.take_sounds().is_empty());
    frame(&mut tree, 32, &[]);
    assert_eq!(tree.take_sounds()[0].volume, 0.5);

    vfx.params[0].default = 0.75;
    vfx.params.swap(0, 3);
    vfx.elements[0].amount = Some(0);
    vfx.elements[2].amount = Some(3);
    tree.reload_effects();
    tree.resolve_effects(&|_| Some(source(vfx.clone())));
    frame(&mut tree, 33, &[]);
    frame(&mut tree, 48, &[]);
    assert_eq!(tree.take_sounds()[0].volume, 0.75);
    frame(&mut tree, 49, &[("solo", r#"["size"]"#)]);
    assert!(tree.drawn.quads.is_empty());
    assert!(
        tree.take_warnings()
            .iter()
            .any(|w| w.contains("not a when switch"))
    );
    frame(&mut tree, 50, &[("solo", ""), ("params", r#"{"bad":1}"#)]);
    assert!(
        tree.take_warnings()
            .iter()
            .any(|w| w.contains("unknown param 'bad'"))
    );
    frame(&mut tree, 51, &[("params", "")]);
    assert_eq!(tree.drawn.quads.len(), 1);
}

#[test]
fn flying_node_leaves_its_anchor_for_a_named_node_and_arrives_once() {
    let mut tree = pack_tree();
    let mut fonts = face();
    let mut atlas = Atlas::default();
    let icons = IconAtlas::default();

    let mut b = Batch::default();
    // The counter it flies to: 40 by 20 at 600, 400.
    b.create(1, UiHostTag::View);
    b.class(
        1,
        "absolute left-[600px] top-[400px] w-[40px] h-[20px] bg-layer-1",
    );
    b.prop(1, "name", "coins");
    b.insert(0, 1);
    b.create(2, UiHostTag::View);
    b.class(2, "w-[20px] h-[10px] bg-layer-1");
    b.prop(2, "anchor", "100 200 0");
    b.prop(2, "flyTo", "coins");
    b.prop(2, "flyTime", "1");
    b.prop(2, "flyDelay", "0.5");
    b.prop(2, "flyArc", "80");
    b.listen(2, UiEventKind::Arrive);
    b.insert(0, 2);
    assert!(tree.apply(b.ops()).is_ok());

    let mut at = |tree: &mut Tree, time: f64| {
        tree.set_time(time, false);
        tree.place_anchors(|target, _, _| match target {
            AnchorTarget::Point(p) => Some(Sighting {
                at: [p[0], p[1]],
                depth: 10.0,
                world: p,
                ..Default::default()
            }),
            _ => None,
        });
        tree.present(&mut fonts, &mut atlas, &icons);
        let q = tree.drawn.quads[1];
        let r = q.rect;
        let (cx, cy) = (r[0] + r[2] / 2.0, r[1] + r[3] / 2.0);
        let pos = if q.xf != 0 {
            let m = tree.drawn.transforms[q.xf as usize];
            let w = m[6] * cx + m[7] * cy + 1.0;
            [
                (m[0] * cx + m[2] * cy + m[4]) / w,
                (m[1] * cx + m[3] * cy + m[5]) / w,
            ]
        } else {
            [cx, cy]
        };
        (pos, tree.take_events())
    };
    let arrivals = |events: &[og_api::wire::UiFiredEvent]| {
        events
            .iter()
            .filter(|e| e.event == UiEventKind::Arrive)
            .map(|e| (e.id, e.x, e.y))
            .collect::<Vec<_>>()
    };

    // Two frames settle its box; it rests where it is anchored.
    at(&mut tree, 0.0);
    let (rest, events) = at(&mut tree, 0.25);
    assert!(arrivals(&events).is_empty());
    // Still resting at the end of its delay, then half way and above the
    // straight line by its arc.
    let (held, _) = at(&mut tree, 0.5);
    assert_eq!(held, rest, "it rests through flyDelay");
    let (mid, events) = at(&mut tree, 1.0);
    assert!(arrivals(&events).is_empty());
    assert!((mid[0] - (rest[0] + 620.0) / 2.0).abs() < 1.0);
    assert!((mid[1] - ((rest[1] + 410.0) / 2.0 - 80.0)).abs() < 1.0);
    // It lands on the counter's centre and says so once.
    let (end, events) = at(&mut tree, 1.5);
    assert_eq!(end, [620.0, 410.0]);
    assert_eq!(arrivals(&events), vec![(2, 620.0, 410.0)]);
    let (after, events) = at(&mut tree, 2.0);
    assert_eq!(after, end);
    assert!(arrivals(&events).is_empty(), "it arrives once");
}

#[test]
fn world_anchor_honours_max_distance_scale_at_and_lod() {
    let mut tree = pack_tree();
    let mut fonts = face();
    let mut atlas = Atlas::default();
    let icons = IconAtlas::default();

    let mut b = Batch::default();
    b.create(1, UiHostTag::View);
    b.class(
        1,
        "w-20 h-10 bg-layer-1 data-lod-near:w-24 data-lod-mid:w-16 data-lod-far:w-8",
    );
    b.prop(1, "anchor", "1 2 3");
    b.prop(1, "maxDistance", "50");
    b.prop(1, "scaleAt", "10");
    b.prop(1, "scaleMin", "0.5");
    b.prop(1, "scaleMax", "2");
    b.prop(1, "lod", "10,30");
    b.insert(0, 1);
    assert!(tree.apply(b.ops()).is_ok());

    let mut place_at_depth = |tree: &mut Tree, depth: f32, time: f64| {
        tree.set_time(time, false);
        tree.place_anchors(|_, _, _| {
            Some(Sighting {
                at: [400.0, 300.0],
                depth,
                behind: false,
                occluded: false,
                ..Default::default()
            })
        });
        tree.present(&mut fonts, &mut atlas, &icons);
    };

    // Depth 5 -> near (w-24 = 96px), scale = clamp(10/5, 0.5, 2) = 2.0.
    place_at_depth(&mut tree, 5.0, 0.1);
    assert_eq!(tree.drawn.quads.len(), 1);
    let q_near = tree.drawn.quads[0];
    assert!(
        (q_near.rect[2] - 96.0).abs() < 0.5,
        "near width: {:?}",
        q_near.rect
    );
    let xf_near = tree.drawn.transforms[q_near.xf as usize];
    assert!((xf_near[0] - 2.0).abs() < 1e-3, "near scale x: {xf_near:?}");
    assert!((xf_near[3] - 2.0).abs() < 1e-3, "near scale y: {xf_near:?}");

    // Depth 20 -> mid (w-16 = 64px), scale = clamp(10/20, 0.5, 2) = 0.5.
    place_at_depth(&mut tree, 20.0, 0.2);
    assert_eq!(tree.drawn.quads.len(), 1);
    let q_mid = tree.drawn.quads[0];
    assert!(
        (q_mid.rect[2] - 64.0).abs() < 0.5,
        "mid width: {:?}",
        q_mid.rect
    );
    let xf_mid = tree.drawn.transforms[q_mid.xf as usize];
    assert!((xf_mid[0] - 0.5).abs() < 1e-3, "mid scale x: {xf_mid:?}");

    // Depth 40 -> far (w-8 = 32px), scale clamped at scaleMin = 0.5.
    place_at_depth(&mut tree, 40.0, 0.3);
    assert_eq!(tree.drawn.quads.len(), 1);
    let q_far = tree.drawn.quads[0];
    assert!(
        (q_far.rect[2] - 32.0).abs() < 0.5,
        "far width: {:?}",
        q_far.rect
    );

    // Depth 60 -> past maxDistance (50), hidden completely.
    place_at_depth(&mut tree, 60.0, 0.4);
    assert!(
        tree.drawn.quads.is_empty(),
        "anchor past maxDistance must paint no quads"
    );

    // A transformed world label clears both an occupied top band and a
    // right-hand dock. Moving only upward cannot clear this arrangement:
    // the nearest free position is below the band and left of the dock.
    let mut tree = pack_tree();
    let mut b = Batch::default();
    b.create(1, UiHostTag::View);
    b.class(1, "w-20 h-10 bg-layer-1 -translate-x-1/2 -translate-y-full");
    b.prop(1, "anchor", "1 2 3");
    b.prop(1, "clamp", "edge");
    b.insert(0, 1);
    for (id, style) in [
        (2, "position:absolute;left:0;top:0;width:800px;height:190px"),
        (
            3,
            "position:absolute;left:500px;top:190px;width:300px;height:410px",
        ),
    ] {
        b.create(id, UiHostTag::View);
        b.style(id, style);
        b.prop(id, "data-anchor-obstacle", "true");
        b.insert(0, id);
    }
    tree.apply(b.ops()).unwrap();
    tree.place_anchors(|_, _, _| {
        Some(Sighting {
            at: [540.0, 210.0],
            ..Default::default()
        })
    });
    tree.present(&mut fonts, &mut atlas, &icons);
    let bounds = |tree: &Tree| {
        tree.dump_ops()
            .into_iter()
            .find(|n| n.id == 1)
            .unwrap()
            .bounds
    };
    assert_eq!(bounds(&tree), [418.0, 192.0, 498.0, 232.0]);
    let mut b = Batch::default();
    b.class(2, "hidden");
    tree.apply(b.ops()).unwrap();
    tree.present(&mut fonts, &mut atlas, &icons);
    assert_eq!(bounds(&tree), [500.0, 148.0, 580.0, 188.0]);
    let mut b = Batch::default();
    b.class(3, "hidden");
    tree.apply(b.ops()).unwrap();
    tree.present(&mut fonts, &mut atlas, &icons);
    assert_eq!(bounds(&tree), [500.0, 170.0, 580.0, 210.0]);
}

#[test]
fn a_marker_kept_on_the_screen_stays_off_the_touch_controls_and_others_pass_under_them() {
    let (mut fonts, mut atlas, icons) = (
        og_text::fonts::Collection::new(),
        Atlas::default(),
        IconAtlas::default(),
    );
    // A HUD drawn at 0.5 in the whole 800 by 600: its button, 200 square with
    // its far corner at (1500, 1100) of 1600 by 1200, is at (650, 450), 100
    // square. A stick's zone takes the left half and draws only its ring.
    let mut tree = pack_tree();
    let mut b = Batch::default();
    b.create(1, UiHostTag::View);
    b.class(1, "absolute inset-0");
    b.create(2, UiHostTag::View);
    b.class(2, "relative size-full flex-col");
    b.prop(2, "shrinkTo", "0.5");
    for (id, class) in [
        (3, "h-[1200px] w-[20px] flex-none"),
        (4, "absolute end-[100px] bottom-[100px] size-[200px]"),
        (5, "absolute inset-0 bg-layer-1"),
        (6, "absolute start-0 top-0 h-full w-1/2"),
        (
            7,
            "absolute start-[100px] bottom-[100px] size-[200px] bg-layer-1",
        ),
    ] {
        b.create(id, UiHostTag::View);
        b.class(id, class);
    }
    b.prop(4, "touchButton", "spray");
    b.prop(6, "touchStick", "move");
    for (parent, child) in [(4, 5), (6, 7), (2, 3), (2, 4), (2, 6), (1, 2), (0, 1)] {
        b.insert(parent, child);
    }
    b.create(8, UiHostTag::View);
    b.class(8, "w-[40px] h-[20px] bg-layer-1");
    b.prop(8, "anchor", "1 2 3");
    b.insert(0, 8);
    tree.apply(b.ops()).unwrap();
    let mut marker = |clamp: &str, at: [f32; 2]| {
        let mut b = Batch::default();
        b.prop(8, "clamp", clamp);
        tree.apply(b.ops()).unwrap();
        for _ in 0..2 {
            tree.place_anchors(|_, _, _| {
                Some(Sighting {
                    at,
                    ..Default::default()
                })
            });
            tree.present(&mut fonts, &mut atlas, &icons);
        }
        let ops = tree.dump_ops();
        let button = ops.iter().find(|n| n.id == 5).unwrap().bounds;
        for (drawn, want) in button.into_iter().zip([650.0, 450.0, 750.0, 550.0]) {
            assert!((drawn - want).abs() < 1.0, "the button is at {button:?}");
        }
        let [x, y, ..] = ops.iter().find(|n| n.id == 8).unwrap().bounds;
        [x, y].map(f32::round)
    };
    // Near the button's left edge it goes out to the left of it, 2 px clear.
    assert_eq!(marker("edge", [655.0, 490.0]), [608.0, 490.0]);
    // What does not ask to be kept in sight is where its point is.
    assert_eq!(marker("none", [655.0, 490.0]), [655.0, 490.0]);
    // In the stick's zone it stays, and off the ring.
    assert_eq!(marker("edge", [200.0, 200.0]), [200.0, 200.0]);
    assert_eq!(marker("edge", [145.0, 490.0]), [152.0, 490.0]);
}

#[test]
fn subtree_materials_keep_nested_parameters_filters_and_can_be_removed() {
    use og_api::wire::{OneOf, UiMaterialBinding, UiMaterialOp, UiOp};
    use og_draw::paint::{PaintEffect, PaintMaterial};
    let mut tree = pack_tree();
    tree.set_materials(Box::new(|binding| {
        let Some(OneOf::A(strength)) = binding.params.as_ref().and_then(|p| p.get("strength"))
        else {
            return Err("missing scalar strength".into());
        };
        Ok(PaintMaterial::custom(
            og_draw::ui::UiMaterialHandle(0),
            [[*strength as f32, 0.0, 0.0, 0.0]; 4],
        ))
    }));
    let material = |id, strength| {
        UiOp::SetMaterial(UiMaterialOp {
            id,
            material: Some(UiMaterialBinding {
                shader: 0,
                params: Some(BTreeMap::from([("strength".into(), OneOf::A(strength))])),
            }),
        })
    };
    let mut b = Batch::default();
    b.create(1, UiHostTag::View);
    b.class(1, "w-64 h-32 bg-layer-1 opacity-50 blur-sm");
    b.0.push(material(1, 0.2));
    b.create(2, UiHostTag::View);
    b.class(2, "w-16 h-8 bg-tile");
    b.0.push(material(2, 0.8));
    b.insert(1, 2);
    b.insert(0, 1);
    tree.apply(b.ops()).unwrap();
    let mut fonts = face();
    let mut atlas = Atlas::default();
    let icons = IconAtlas::default();
    tree.present(&mut fonts, &mut atlas, &icons);
    assert_eq!(tree.drawn.groups.len(), 2);
    let inner = tree.drawn.groups[0];
    let outer = tree.drawn.groups[1];
    assert_eq!(inner.material.unwrap().params[0][0], 0.8);
    assert_eq!(outer.material.unwrap().params[0][0], 0.2);
    assert!(inner.quad > outer.quad && inner.end <= outer.end);
    assert!(
        tree.drawn
            .effects
            .iter()
            .any(|f| matches!(f, PaintEffect::Blur(s) if *s > 0.0))
    );
    // Its composite at its opacity: its colour times its opacity entry.
    let composite = &tree.drawn.quads[outer.quad as usize];
    let fade = tree.drawn.alphas[composite.alpha as usize];
    assert!((composite.color[3] * fade - 0.5).abs() < 0.001);

    let mut clear = Batch::default();
    clear.0.push(UiOp::SetMaterial(UiMaterialOp {
        id: 1,
        material: None,
    }));
    clear.0.push(UiOp::SetMaterial(UiMaterialOp {
        id: 2,
        material: None,
    }));
    tree.apply(clear.ops()).unwrap();
    tree.present(&mut fonts, &mut atlas, &icons);
    assert!(tree.drawn.groups.iter().all(|g| g.material.is_none()));
    assert!(
        !tree.drawn.effects.is_empty(),
        "removing materials keeps the blur"
    );
}

#[test]
fn a_replaced_span_is_drawn_once() {
    let mut tree = pack_tree();
    let mut fonts = face();
    let mut atlas = Atlas::default();
    let icons = IconAtlas::default();
    let span = |b: &mut Batch, text: u32, run: u32| {
        b.create(text, UiHostTag::Text);
        b.text(run, "one two three four");
        b.insert(text, run);
    };
    let mut b = Batch::default();
    b.create(1, UiHostTag::Text);
    span(&mut b, 2, 3);
    b.insert(1, 2);
    b.insert(0, 1);
    tree.apply(b.ops()).unwrap();
    tree.present(&mut fonts, &mut atlas, &icons);
    let (_, glyphs) = sharp(&tree);
    assert!(glyphs > 0);
    // The paragraph hears of the old span's leaving before the new one is made.
    let mut b = Batch::default();
    b.remove(1, 2);
    b.release(2);
    span(&mut b, 4, 5);
    b.insert(1, 4);
    tree.apply(b.ops()).unwrap();
    tree.present(&mut fonts, &mut atlas, &icons);
    assert_eq!(sharp(&tree).1, glyphs);
}

#[test]
fn pack_effect_slots_follow_states_and_live_pack_replacement() {
    use og_draw::paint::PaintMaterial;
    use og_render_data::{Burst, ParticleEmitter};
    use og_ui::{
        classes::{Classes, Env},
        pack::{Layer, Pack},
    };
    let mut layer = Layer::default();
    layer.materials.insert("glass".into(), "base/frost".into());
    layer.effects.insert("reward".into(), "base/snow".into());
    assert_eq!(layer.assets(), ["base/frost", "base/snow"]);
    let resolve = |layer: Layer| -> og_ui::tree::Resolve {
        let pack = Pack::new(&[Layer::default_pack(), layer]);
        let classes = {
            let mut classes = Classes::from_compiled(&pack.compiled_theme(false));
            classes.set_effects(
                &pack,
                |src| {
                    Some(PaintMaterial::custom(
                        og_draw::ui::UiMaterialHandle(0),
                        [[if src == "base/holo" { 0.8 } else { 0.3 }, 0.0, 0.0, 0.0]; 4],
                    ))
                },
                |src| Some(if src == "base/sparks" { 202 } else { 101 }),
            );
            assert!(classes.unknown("material-glass effect-reward").is_empty());
            assert_eq!(classes.unknown("material-absent"), ["material-absent"]);
            classes
        };
        Box::new(og_ui::classes::ClassesResolver::new(
            classes,
            Env {
                window: [800.0, 600.0],
                ..Default::default()
            },
        ))
    };
    let mut tree = pack_tree();
    tree.set_resolver(resolve(layer.clone()));
    let mut b = Batch::default();
    b.create(1, UiHostTag::View);
    b.class(
        1,
        "w-64 h-32 bg-layer-1 material-glass data-muted:material-none",
    );
    b.create(2, UiHostTag::Effect);
    b.class(2, "size-16 text-fg effect-reward data-muted:effect-none");
    b.insert(1, 2);
    b.insert(0, 1);
    tree.apply(b.ops()).unwrap();
    let snow = ParticleEmitter {
        rate: 0.0,
        bursts: vec![Burst::once(0.0, 2)],
        size: [6.0; 2],
        lifetime: [10.0; 2],
        ..Default::default()
    };
    let sparks = ParticleEmitter {
        bursts: vec![Burst::once(0.0, 5)],
        ..snow.clone()
    };
    let emitters = |handle| {
        Some(og_ui::tree::EffectSource::of(if handle == 202.0 {
            &sparks
        } else {
            &snow
        }))
    };
    let mut fonts = face();
    let mut atlas = Atlas::default();
    let icons = IconAtlas::default();
    tree.set_tick(12, 60);
    let particles = |tree: &Tree| tree.drawn.quads.iter().filter(|q| q.rect[2] == 6.0).count();
    tree.resolve_effects(&emitters);
    tree.present(&mut fonts, &mut atlas, &icons);
    assert_eq!(tree.drawn.groups[0].material.unwrap().params[0][0], 0.3);
    assert_eq!(particles(&tree), 2, "the pack selects snow");

    tree.set_materials(Box::new(|_| {
        Ok(PaintMaterial::custom(
            og_draw::ui::UiMaterialHandle(0),
            [[0.6, 0.0, 0.0, 0.0]; 4],
        ))
    }));
    let mut explicit = Batch::default();
    explicit.0.push(og_api::wire::UiOp::SetMaterial(
        og_api::wire::UiMaterialOp {
            id: 1,
            material: Some(og_api::wire::UiMaterialBinding::default()),
        },
    ));
    explicit.prop(2, "effect", "202");
    tree.apply(explicit.ops()).unwrap();
    tree.resolve_effects(&emitters);
    tree.present(&mut fonts, &mut atlas, &icons);
    assert_eq!(tree.drawn.groups[0].material.unwrap().params[0][0], 0.6);
    assert_eq!(
        particles(&tree),
        5,
        "explicit props override pack resources"
    );
    let mut clear = Batch::default();
    clear.0.push(og_api::wire::UiOp::SetMaterial(
        og_api::wire::UiMaterialOp {
            id: 1,
            material: None,
        },
    ));
    clear.prop(2, "effect", "");
    tree.apply(clear.ops()).unwrap();
    tree.resolve_effects(&emitters);
    tree.present(&mut fonts, &mut atlas, &icons);
    assert_eq!(tree.drawn.groups[0].material.unwrap().params[0][0], 0.3);
    assert_eq!(particles(&tree), 2, "removing props follows the pack again");

    let mut muted = Batch::default();
    muted.prop(1, "data-muted", "true");
    muted.prop(2, "data-muted", "true");
    tree.apply(muted.ops()).unwrap();
    tree.present(&mut fonts, &mut atlas, &icons);
    assert!(tree.drawn.groups.iter().all(|g| g.material.is_none()));
    assert_eq!(particles(&tree), 0);
    let mut restore = Batch::default();
    restore.prop(1, "data-muted", "");
    restore.prop(2, "data-muted", "");
    restore.prop(2, "effect", "0");
    tree.apply(restore.ops()).unwrap();
    tree.present(&mut fonts, &mut atlas, &icons);
    assert_eq!(
        particles(&tree),
        0,
        "explicit zero suppresses the pack emitter"
    );

    // Replacing a pack changes the same slot, not the component's props.
    let mut over = layer;
    over.materials.insert("glass".into(), "base/holo".into());
    over.effects.insert("reward".into(), "base/sparks".into());
    tree.set_resolver(resolve(over));
    let mut follow = Batch::default();
    follow.prop(2, "effect", "");
    tree.apply(follow.ops()).unwrap();
    tree.resolve_effects(&emitters);
    tree.present(&mut fonts, &mut atlas, &icons);
    assert_eq!(tree.drawn.groups[0].material.unwrap().params[0][0], 0.8);
    assert_eq!(particles(&tree), 5);
    tree.set_time(1.0, true);
    tree.present(&mut fonts, &mut atlas, &icons);
    assert_eq!(
        particles(&tree),
        0,
        "reduced motion suppresses pack particles too"
    );
    tree.set_time(1.0, false);
    tree.present(&mut fonts, &mut atlas, &icons);
    assert_eq!(
        particles(&tree),
        5,
        "leaving reduced motion resumes drawing"
    );
}

#[test]
fn ui_particle_trails_draw_history_without_a_head_in_both_spaces() {
    use og_core::glam::Vec3;
    use og_render_data::{Burst, EmitterShape, ParticleEmitter, ParticleTrail, SimulationSpace};

    for space in [SimulationSpace::World, SimulationSpace::Local] {
        let mut tree = pack_tree();
        let mut b = Batch::default();
        b.create(1, UiHostTag::Effect);
        b.class(1, "absolute left-20 top-10 size-10 text-gold");
        b.prop(1, "effect", "1");
        b.insert(0, 1);
        tree.apply(b.ops()).unwrap();
        let emitter = ParticleEmitter {
            shape: EmitterShape::Point,
            rate: 0.0,
            bursts: vec![Burst::once(0.0, 1)],
            looping: false,
            speed: [0.0; 2],
            gravity: Vec3::new(120.0, -80.0, 0.0),
            size: [8.0; 2],
            lifetime: [2.0; 2],
            space,
            trail: Some(ParticleTrail {
                lifetime: 0.3,
                width: 0.5,
                head: false,
            }),
            ..Default::default()
        };
        assert!(
            tree.resolve_effects(&|_| Some(og_ui::tree::EffectSource::of(&emitter)))
                .is_empty()
        );
        let mut fonts = face();
        let mut atlas = Atlas::default();
        let icons = IconAtlas::default();
        tree.set_tick(0, 60);
        tree.present(&mut fonts, &mut atlas, &icons);
        tree.set_tick(30, 60);
        tree.present(&mut fonts, &mut atlas, &icons);
        assert!(
            !tree.drawn.quads.is_empty(),
            "a trail-only emitter must draw"
        );
        for q in &tree.drawn.quads {
            assert!(
                q.rect[3] > 0.0 && q.rect[3] < 4.0,
                "width tapers, with no 8px head"
            );
            assert!(q.color[3] > 0.0 && q.color[3] < 1.0, "the tail fades");
            let mid = [q.rect[0] + q.rect[2] * 0.5, q.rect[1] + q.rect[3] * 0.5];
            assert!(
                mid[0] > 100.0 && mid[1] > 60.0,
                "history follows its offset emitter, y down"
            );
        }
        tree.set_time(0.6, true);
        tree.present(&mut fonts, &mut atlas, &icons);
        assert!(
            tree.drawn.quads.is_empty(),
            "reduced motion suppresses trails too"
        );
    }
}

#[test]
fn safe_hud_insets_and_container_queries_settle_before_first_paint() {
    let mut tree = pack_tree();
    tree.resize(1280.0, 720.0);
    // Safe area: top=20, right=10, bottom=34, left=10.
    // HUD band (ultrawide): top=20, right=120, bottom=34, left=120.
    tree.set_insets([20.0, 10.0, 34.0, 10.0], [20.0, 120.0, 34.0, 120.0]);
    let mut b = Batch::default();
    // Node 1: safe padding + hud margin.
    b.create(1, UiHostTag::View);
    b.class(1, "pl-safe-2 mt-hud-3 w-40 h-10");
    b.insert(0, 1);
    // Node 2: absolute inset reading hud top + right.
    b.create(2, UiHostTag::View);
    b.class(2, "absolute top-hud-4 right-hud-2 w-20 h-10");
    b.insert(0, 2);
    // Node 3: @container 500px wide -> child 4 switches flex-col -> flex-row at @md (360px in default pack).
    b.create(3, UiHostTag::View);
    b.class(3, "@container w-[500px] h-40");
    b.create(4, UiHostTag::View);
    b.class(4, "flex-col @md:flex-row w-full h-full");
    b.create(5, UiHostTag::View);
    b.class(5, "w-20 h-10");
    b.create(6, UiHostTag::View);
    b.class(6, "w-20 h-10");
    b.insert(4, 5);
    b.insert(4, 6);
    b.insert(3, 4);
    b.insert(0, 3);
    tree.apply(b.ops()).unwrap();

    let mut fonts = face();
    let mut atlas = Atlas::default();
    let icons = IconAtlas::default();
    tree.present(&mut fonts, &mut atlas, &icons);

    let dump = tree.dump_ops();
    let rect_of = |js: u32| dump.iter().find(|n| n.id == js).unwrap().rect;
    // Node 1: mt-hud-3 = 20 + 12 = 32 top margin; pl-safe-2 doesn't shift node's own x (stays 0).
    assert_eq!(rect_of(1)[1], 32.0);
    // Node 2: top-hud-4 = 20 + 16 = 36; right-hud-2 = 120 + 8 = 128 -> x = 1280 - 128 - 80 = 1072.
    assert_eq!(rect_of(2)[1], 36.0);
    assert_eq!(rect_of(2)[0], 1072.0);
    // Container 3 is 500px >= @md (360px), so children 5 and 6 sit side-by-side on first paint.
    let (r5, r6) = (rect_of(5), rect_of(6));
    assert_eq!(r5[1], r6[1], "wide @container lays children in a row");
    assert!(r6[0] > r5[0], "second child sits to the right of first");

    // Shrink container 3 to 240px (< @md): children reflow vertically into a column.
    let mut shrink = Batch::default();
    shrink.class(3, "@container w-[240px] h-40");
    tree.apply(shrink.ops()).unwrap();
    tree.present(&mut fonts, &mut atlas, &icons);
    let dump = tree.dump_ops();
    let rect_of = |js: u32| dump.iter().find(|n| n.id == js).unwrap().rect;
    let (r5, r6) = (rect_of(5), rect_of(6));
    assert_eq!(
        r5[0], r6[0],
        "narrow @container stacks children in a column"
    );
    assert!(r6[1] > r5[1], "second child sits below first");
}

#[test]
fn perspective_hit_test_pixelated_inheritance_and_texture_mask_emit_correctly() {
    use og_draw::paint::{IMAGE_PIXELATED, PaintEffect, PaintKind, is_projective, transform_point};
    use og_ui::classes::{Classes, ClassesResolver, Env};

    let mut classes = Classes::new(None).unwrap().0;
    let mut imgs = std::collections::BTreeMap::new();
    imgs.insert(
        "crest".into(),
        og_ui::record::Slice {
            texture: 4,
            uv: [0.0, 0.0, 1.0, 1.0],
            ..Default::default()
        },
    );
    classes.set_images(imgs);

    let mut tree = pack_tree();
    tree.set_resolver(Box::new(ClassesResolver::new(
        classes,
        Env {
            window: [800.0, 600.0],
            ..Default::default()
        },
    )));
    tree.set_textures(Box::new(|h| (h as u32, [64.0, 64.0])));

    let mut b = Batch::default();
    // 1: 3D tilted clickable card under perspective at (0, 0, 200, 100)
    b.create(1, UiHostTag::View);
    b.class(
        1,
        "absolute left-0 top-0 w-[200px] h-[100px] bg-white perspective-midrange rotate-y-30",
    );
    b.listen(1, UiEventKind::Press);
    // 2: pixelated parent -> 3: descendant image inherits IMAGE_PIXELATED
    b.create(2, UiHostTag::View);
    b.class(2, "absolute left-[300px] top-0 pixelated w-24 h-24");
    b.create(3, UiHostTag::Image);
    b.class(3, "w-16 h-16");
    b.prop(3, "src", "9");
    // 4: texture-masked panel (`mask-nine-crest`)
    b.create(4, UiHostTag::View);
    b.class(
        4,
        "absolute left-[500px] top-0 w-32 h-32 bg-white mask-nine-crest",
    );
    b.insert(2, 3);
    b.insert(0, 1);
    b.insert(0, 2);
    b.insert(0, 4);
    tree.apply(b.ops()).unwrap();

    let mut fonts = face();
    let mut atlas = Atlas::default();
    let icons = IconAtlas::default();
    tree.present(&mut fonts, &mut atlas, &icons);
    let _ = tree.take_events();

    // 1) Verify projective transform was emitted and exact 3D hit-testing works on a projected corner.
    let card_xf = tree
        .drawn
        .transforms
        .iter()
        .copied()
        .find(is_projective)
        .expect("3D perspective transform must be projective");
    let [hit_x, hit_y] = transform_point(&card_xf, 10.0, 10.0).unwrap();
    tree.pointer(hit_x, hit_y, true, false);
    tree.pointer(hit_x, hit_y, false, true);
    let events = tree.take_events();
    assert!(
        events
            .iter()
            .any(|ev| ev.id == 1 && ev.event == UiEventKind::Press),
        "clicking projected 3D point hits card 1 (events: {events:?})"
    );
    // A point well outside the projected trapezoid misses card 1.
    let [miss_x, miss_y] = transform_point(&card_xf, 210.0, 50.0).unwrap();
    tree.pointer(miss_x, miss_y, true, false);
    tree.pointer(miss_x, miss_y, false, true);
    let miss_events = tree.take_events();
    assert!(
        miss_events.iter().all(|ev| ev.id != 1),
        "clicking outside projected 3D trapezoid misses card 1 (events: {miss_events:?})"
    );

    // 2) Verify descendant Image inherited IMAGE_PIXELATED from parent `pixelated`.
    let img_quad = tree
        .drawn
        .quads
        .iter()
        .find(|q| q.kind == PaintKind::Image as u32)
        .expect("image quad");
    assert_ne!(img_quad.b & IMAGE_PIXELATED, 0);

    // 3) Verify `mask-nine-crest` emitted PaintEffect::TextureMask.
    assert!(
        tree.drawn
            .effects
            .iter()
            .any(|e| matches!(e, PaintEffect::TextureMask { .. })),
        "mask-nine-crest should emit PaintEffect::TextureMask"
    );
}

#[test]
fn hdr_glow_slug_path_and_diegetic_3d_world_panel() {
    use og_api::wire::{UiEventKind, UiOp, UiRect, UiViewBoxOp};
    use og_core::glam::Vec3;
    use og_draw::paint::{
        PATH_FILL, PATH_STROKE, PaintKind, ROUND_DEPTH, is_projective, transform_point, unpack_glow,
    };
    use og_ui::tree::Sighting;
    use og_ui::view::WorldView;

    let mut tree = pack_tree();
    let view = WorldView::look_at(
        Vec3::new(0.0, 0.0, 5.0),
        Vec3::ZERO,
        Vec3::Y,
        60.0,
        800.0 / 600.0,
        0.1,
        100.0,
    );
    tree.set_world_view(Some(view));

    let mut b = Batch::default();
    // 1: HDR glowing solid box with a shadow (glow should stamp on solid, NOT shadow).
    b.create(1, UiHostTag::View);
    b.class(
        1,
        "absolute left-0 top-0 w-20 h-10 bg-white shadow-md glow-lg",
    );
    // 2: Slug GPU <Path> with fill + stroke + viewBox.
    b.create(2, UiHostTag::Path);
    b.class(
        2,
        "absolute left-[120px] top-0 w-10 h-10 fill-white stroke-[#ff0000] stroke-2",
    );
    b.prop(2, "d", "M 0 0 L 40 0 L 20 40 Z");
    b.0.push(UiOp::SetViewBox(UiViewBoxOp {
        id: 2,
        bounds: Some(UiRect {
            x: 0.0,
            y: 0.0,
            width: 40.0,
            height: 40.0,
        }),
    }));
    // 3: Diegetic 3D world panel with per-pixel depth-fade occlusion and clickable child 4.
    b.create(3, UiHostTag::View);
    b.class(
        3,
        "w-[200px] h-[100px] bg-white flex items-center justify-center",
    );
    b.prop(3, "anchor", "0,0,0");
    b.prop(3, "worldSize", "2,1");
    b.prop(3, "worldNormal", "0.5,0,0.8660254");
    b.prop(3, "occlusion", "depth-fade");
    b.create(4, UiHostTag::View);
    b.class(4, "w-[100px] h-[50px] bg-white");
    b.listen(4, UiEventKind::Press);
    b.insert(3, 4);
    b.insert(0, 1);
    b.insert(0, 2);
    b.insert(0, 3);
    tree.apply(b.ops()).unwrap();

    tree.place_anchors(|_, _, _| {
        let (x, y, depth) = view.project(Vec3::ZERO, 800.0, 600.0).unwrap();
        Some(Sighting {
            at: [x, y],
            depth,
            world: [0.0, 0.0, 0.0],
            ..Default::default()
        })
    });

    let mut fonts = face();
    let mut atlas = Atlas::default();
    let icons = IconAtlas::default();
    tree.present(&mut fonts, &mut atlas, &icons);
    let _ = tree.take_events();

    // 1) HDR glow stamped on solid quad of node 1, never on its shadow quad.
    assert!(
        tree.drawn
            .quads
            .iter()
            .any(|q| q.kind == PaintKind::Solid as u32 && unpack_glow(q.blend) > 0),
        "glow-lg should stamp non-zero glow on solid quad"
    );
    assert!(
        tree.drawn
            .quads
            .iter()
            .filter(|q| q.kind == PaintKind::Shadow as u32)
            .all(|q| unpack_glow(q.blend) == 0),
        "shadow quads must never carry emissive glow"
    );

    // 2) Slug GPU <Path> emitted PaintKind::Path with banded path_data, fill and stroke.
    let path_q = tree
        .drawn
        .quads
        .iter()
        .find(|q| q.kind == PaintKind::Path as u32)
        .expect("Path quad emitted");
    assert!(!tree.drawn.path_data.is_empty());
    assert_ne!(path_q.a & PATH_FILL, 0);
    assert_ne!(path_q.a & PATH_STROKE, 0);
    assert!(path_q.radius[0] >= 2.0);

    // 3) Diegetic 3D panel emitted projective homography + ROUND_DEPTH clip + accurate 3D click hit!
    let panel_xf = tree
        .drawn
        .transforms
        .iter()
        .copied()
        .find(is_projective)
        .expect("diegetic 3D panel emits projective homography");
    let depth_round = tree
        .drawn
        .rounds
        .iter()
        .find(|r| r.invert == ROUND_DEPTH)
        .expect("depth-fade emits ROUND_DEPTH clip");
    assert!((depth_round.radius[0] - 0.35).abs() < 1e-3);

    // Click the projected 3D center (local 0, 0) where child button 4 sits!
    let [cx, cy] = transform_point(&panel_xf, 0.0, 0.0).unwrap();
    tree.pointer(cx, cy, true, false);
    tree.pointer(cx, cy, false, true);
    let events = tree.take_events();
    assert!(
        events
            .iter()
            .any(|ev| ev.id == 4 && ev.event == UiEventKind::Press),
        "clicking projected 3D diegetic child button hits node 4 (events: {events:?})"
    );
}

#[test]
fn five_layer_surface_stack_and_pixelated_icon_propagation() {
    use og_draw::paint::{IMAGE_PIXELATED, IMAGE_TILE, PaintKind};
    use og_ui::classes::{Classes, Env};
    use og_ui::tree::ClassesResolver;

    let mut classes = Classes::new(None).unwrap().0;
    let mut imgs = std::collections::BTreeMap::new();
    imgs.insert(
        "surface-tex".to_owned(),
        og_ui::record::Slice {
            texture: 21,
            uv: [0.0, 0.0, 1.0, 1.0],
            tile: true,
            ..Default::default()
        },
    );
    imgs.insert(
        "panel-frame".to_owned(),
        og_ui::record::Slice {
            texture: 22,
            slice: [16.0; 4],
            width: [16.0; 4],
            uv: [0.0, 0.0, 1.0, 1.0],
            fill: false,
            ..Default::default()
        },
    );
    classes.set_images(imgs);

    let mut tree = pack_tree();
    tree.set_resolver(Box::new(ClassesResolver::new(
        classes,
        Env {
            window: [640.0, 480.0],
            ..Default::default()
        },
    )));

    let mut b = Batch::default();
    b.create(1, UiHostTag::View);
    b.class(
        1,
        "w-[200px] h-[120px] rounded-[12px] bg-[#223344] bg-tex-surface-tex/40 nine-panel-frame pixelated flex items-center justify-center",
    );
    b.create(2, UiHostTag::Icon);
    b.class(2, "w-6 h-6 text-white");
    b.prop(2, "name", "heart");
    b.insert(1, 2);
    b.insert(0, 1);
    tree.apply(b.ops()).unwrap();

    let mut fonts = face();
    let mut atlas = Atlas::default();
    let icons = IconAtlas {
        texture: og_draw::TextureHandle::from_slot(33),
        columns: 8,
        rows: 4,
        names: vec!["heart".into()],
        pictures: false,
        ..IconAtlas::default()
    };
    tree.present(&mut fonts, &mut atlas, &icons);

    let quads = &tree.drawn.quads;
    let bg_bits = og_draw::TextureHandle::from_slot(21).unwrap().to_bits();
    let frame_bits = og_draw::TextureHandle::from_slot(22).unwrap().to_bits();
    let icon_bits = og_draw::TextureHandle::from_slot(33).unwrap().to_bits();
    let solid_pos = quads
        .iter()
        .position(|q| q.kind == PaintKind::Solid as u32)
        .expect("Layer 1 solid fill");
    let bg_tex_pos = quads
        .iter()
        .position(|q| q.kind == PaintKind::Image as u32 && q.a == bg_bits)
        .expect("Layer 2 bg-tex surface texture");
    let frame_pos = quads
        .iter()
        .position(|q| q.kind == PaintKind::Image as u32 && q.a == frame_bits)
        .expect("Layer 3 nine-slice frame");
    let icon_pos = quads
        .iter()
        .position(|q| q.kind == PaintKind::Image as u32 && q.a == icon_bits)
        .expect("Child raster icon");

    assert!(
        solid_pos < bg_tex_pos && bg_tex_pos < frame_pos && frame_pos < icon_pos,
        "expected paint order Solid({solid_pos}) < bg-tex({bg_tex_pos}) < nine-frame({frame_pos}) < icon({icon_pos})"
    );
    let bg_q = &quads[bg_tex_pos];
    assert_ne!(bg_q.b & IMAGE_TILE, 0, "bg-tex should tile");
    assert_ne!(
        bg_q.b & IMAGE_PIXELATED,
        0,
        "pixelated sets nearest sampling on bg-tex"
    );
    assert!((bg_q.color[3] - 0.40).abs() < 1e-3);
    assert!(bg_q.round > 0, "bg-tex clipped to parent rounded corners");
    assert_ne!(
        quads[icon_pos].b & IMAGE_PIXELATED,
        0,
        "pixelated parent must propagate IMAGE_PIXELATED to IconCell::Image"
    );
}

#[test]
fn phase3_keyframes_v4_typewriter_char_fx_trauma_and_audio_feel() {
    use og_draw::paint::PaintKind;
    use og_ui::motion::KeyframeStop;
    use og_ui::pack::PackBlob;

    // 1. PackBlob v4 custom keyframes round-trip.
    let mut blob = PackBlob::default_cached().clone();
    blob.keyframes.insert(
        "hover-bob".into(),
        vec![
            KeyframeStop {
                at: 0.0,
                ty: 0.0,
                ..KeyframeStop::default()
            },
            KeyframeStop {
                at: 0.5,
                ty: -6.0,
                glow: 0.6,
                ..KeyframeStop::default()
            },
            KeyframeStop {
                at: 1.0,
                ty: 0.0,
                ..KeyframeStop::default()
            },
        ],
    );
    let bytes = blob.to_bytes();
    let decoded = PackBlob::from_bytes(&bytes).expect("v4 decode");
    assert_eq!(decoded.keyframes.get("hover-bob").map(Vec::len), Some(3));
    assert!((decoded.keyframes["hover-bob"][1].ty - (-6.0)).abs() < 1e-4);

    // 2. Native per-character `revealChars`, `charFx="wave"`, and `ui_trauma`.
    let mut tree = pack_tree();
    let mut b = Batch::default();
    b.create(1, UiHostTag::View);
    b.class(1, "w-[320px] h-[120px] p-4");
    b.create(2, UiHostTag::Text);
    // No halo of the hud layer's: the layers counted are the fill and the two strokes.
    b.class(2, "text-base text-white text-shadow-none text-stroke-1 text-stroke-[#000] text-stroke-outer-2 text-stroke-outer-[#ff0000]");
    b.prop(2, "revealChars", "3");
    b.prop(2, "charFx", "wave");
    b.text(3, "HelloWorld");
    b.insert(2, 3);
    b.insert(1, 2);
    b.insert(0, 1);
    tree.apply(b.ops()).unwrap();

    let mut fonts = face();
    let mut atlas = Atlas::default();
    let icons = IconAtlas::default();
    tree.set_time(0.5, false);
    tree.present(&mut fonts, &mut atlas, &icons);
    let partial_rasters = tree
        .drawn
        .quads
        .iter()
        .filter(|q| q.kind == PaintKind::Raster as u32)
        .count();
    // 3 revealed chars × 3 layers (outer_stroke + stroke + fill) = 9 raster quads (not 30!).
    assert_eq!(partial_rasters, 9, "expected 3 revealed chars × 3 layers");

    // Reveal all 10 chars and verify all 30 raster quads appear.
    let mut b2 = Batch::default();
    b2.prop(2, "revealChars", "10");
    tree.apply(b2.ops()).unwrap();
    tree.set_time(0.7, false);
    tree.present(&mut fonts, &mut atlas, &icons);
    let full_rasters = tree
        .drawn
        .quads
        .iter()
        .filter(|q| q.kind == PaintKind::Raster as u32)
        .count();
    assert_eq!(full_rasters, 30, "expected 10 revealed chars × 3 layers");

    // Trauma shake activates top-level transform and decays over time.
    tree.add_ui_trauma(0.8);
    assert!(tree.settling());
    tree.set_time(0.75, false);
    let (_, painted) = tree.present(&mut fonts, &mut atlas, &icons);
    assert!(painted);
    assert!(
        tree.drawn.transforms.len() > 1,
        "trauma should emit a non-identity top-level transform"
    );

    // 3. UI audio stereo pan, cooldown rate-limiting, and Cue::pick_avoid anti-repeat.
    let mut sounds = SoundTable::new();
    let mut generic = BTreeMap::new();
    generic.insert(
        "hover".into(),
        Cue {
            clips: vec![101, 102],
            volume: [0.8, 0.8],
            pitch: [1.0, 1.0],
        },
    );
    sounds.insert(String::new(), generic);
    tree.set_sounds(Rc::new(sounds));

    let mut rng = 42u64;
    let first = Cue {
        clips: vec![101, 102],
        volume: [1.0, 1.0],
        pitch: [1.0, 1.0],
    };
    let p1 = first.pick_avoid(&mut rng, None, Some(101)).unwrap();
    let p2 = first.pick_avoid(&mut rng, None, Some(p1.sound)).unwrap();
    assert_ne!(
        p1.sound, p2.sound,
        "anti-repeat must avoid consecutive duplicate clips"
    );
    assert!(
        (p1.pitch - 1.0).abs() <= 0.026 && (p1.pitch - 1.0).abs() > 0.0,
        "fixed-pitch cues receive subtle ±2.5% micro-jitter: {}",
        p1.pitch
    );
}

#[test]
fn phase4_focus_links_vertical_slider_recovery_drag_and_scroll() {
    let mut tree = pack_tree();
    tree.resize(800.0, 600.0);
    let mut fonts = face();
    let mut atlas = Atlas::default();
    let icons = IconAtlas::default();

    // Build layout:
    // - Row of buttons: btn_a (2), btn_b (3), btn_c (4), where btn_a has focusNextRight="btn_c"
    // - Vertical slider (5) with role="slider", data-orientation="vertical", keys="ArrowUp ArrowDown"
    // - Draggable gridcell (6) wrapping clickable child tile (7), plus dropTarget slot (8)
    // - Scroll container (9) with tall content (10)
    let mut b = Batch::default();
    b.create(1, UiHostTag::View);
    b.class(1, "flex-col size-full gap-4 p-4");

    b.create(11, UiHostTag::View);
    b.class(11, "flex-row gap-4");
    for (id, name) in [(2, "btn_a"), (3, "btn_b"), (4, "btn_c")] {
        b.create(id, UiHostTag::View);
        b.class(id, "w-24 h-10 bg-layer-1");
        b.prop(id, "name", name);
        b.listen(id, UiEventKind::Press);
        b.insert(11, id);
    }
    b.prop(2, "focusNextRight", "btn_c");

    b.create(5, UiHostTag::View);
    b.class(5, "w-10 h-32 bg-layer-1");
    b.prop(5, "role", "slider");
    b.prop(5, "tabIndex", "0");
    b.prop(5, "data-orientation", "vertical");
    b.prop(5, "keys", "ArrowUp ArrowDown");
    b.listen(5, UiEventKind::Key);
    b.insert(11, 5);

    // Draggable wrapper (6) around clickable child tile (7) + dropTarget (8)
    b.create(12, UiHostTag::View);
    b.class(12, "flex-row gap-4");
    b.create(6, UiHostTag::View);
    b.class(6, "w-16 h-16 bg-layer-1 data-dragging:opacity-50");
    b.prop(6, "draggable", "sword");
    b.listen(6, UiEventKind::DragStart);
    b.listen(6, UiEventKind::DragEnd);
    b.create(7, UiHostTag::View);
    b.class(7, "size-full");
    b.listen(7, UiEventKind::Press);
    b.insert(6, 7);
    b.insert(12, 6);

    b.create(8, UiHostTag::View);
    b.class(8, "w-16 h-16 bg-layer-1 data-drop-over:bg-accent");
    b.prop(8, "dropTarget", "slot_weapon");
    b.prop(8, "name", "slot_weapon");
    b.listen(8, UiEventKind::Drop);
    b.insert(12, 8);

    // Scroll container (9) with tall child (10)
    b.create(9, UiHostTag::Scroll);
    b.class(9, "flex-col w-64 h-32 overflow-y-auto");
    b.create(10, UiHostTag::View);
    b.class(10, "shrink-0 w-64 h-96 bg-layer-1");
    b.insert(9, 10);

    b.insert(1, 11);
    b.insert(1, 12);
    b.insert(1, 9);
    b.insert(0, 1);
    tree.apply(b.ops()).unwrap();
    tree.set_time(0.1, false);
    tree.present(&mut fonts, &mut atlas, &icons);

    // 1. Explicit focusNextRight skips btn_b (3) and lands directly on btn_c (4).
    assert!(tree.key("Tab", false, false, false, false));
    assert_eq!(tree.focused_id(), Some(2));
    assert!(tree.nav(og_ui_model::UiNav::Right));
    assert_eq!(
        tree.focused_id(),
        Some(4),
        "focusNextRight must jump straight to btn_c"
    );

    // 2. Vertical slider consumes Up/Down as Key events, while Left moves focus away.
    assert!(tree.nav(og_ui_model::UiNav::Right));
    assert_eq!(tree.focused_id(), Some(5));
    tree.events.clear();
    assert!(tree.nav(og_ui_model::UiNav::Up));
    assert_eq!(
        tree.focused_id(),
        Some(5),
        "vertical slider keeps focus on Up"
    );
    assert!(
        tree.events
            .iter()
            .any(|e| e.id == 5 && e.event == UiEventKind::Key && &*e.key == "ArrowUp"),
        "vertical slider must receive ArrowUp key event"
    );
    tree.events.clear();
    assert!(tree.nav(og_ui_model::UiNav::Left));
    assert_eq!(
        tree.focused_id(),
        Some(4),
        "cross-axis Left moves focus off vertical slider"
    );

    // 3. Unmounting focused element under keyboard modality recovers to nearest surviving stop.
    let mut rm = Batch::default();
    rm.remove(11, 4);
    rm.release(4);
    tree.apply(rm.ops()).unwrap();
    tree.present(&mut fonts, &mut atlas, &icons);
    assert!(
        tree.focused_id().is_some(),
        "removing focused node under keyboard/pad must recover to a surviving stop"
    );
    assert_ne!(tree.focused_id(), Some(4));

    // 4. Clickable child (7) inside draggable parent (6):
    //    - Plain Enter presses tile (7) without starting drag.
    //    - Shift+Enter picks up parent (6) and emits DragStart.
    //    - Focusing dropTarget (8) and confirming emits Drop + DragEnd.
    while tree.focused_id() != Some(7) {
        assert!(tree.key("Tab", false, false, false, false));
    }
    tree.events.clear();
    assert!(tree.key("Enter", false, false, false, false));
    assert!(
        tree.events
            .iter()
            .any(|e| e.id == 7 && e.event == UiEventKind::Press),
        "plain Enter on clickable child of draggable must fire Press"
    );
    assert!(
        !tree
            .events
            .iter()
            .any(|e| e.event == UiEventKind::DragStart),
        "plain Enter on clickable child must not hijack Press into DragStart"
    );
    tree.input_done(false);
    tree.events.clear();

    assert!(tree.key("Enter", true, false, false, false));
    assert!(
        tree.events
            .iter()
            .any(|e| e.id == 6 && e.event == UiEventKind::DragStart && &*e.key == "sword"),
        "Shift+Enter must pick up enclosing draggable ancestor"
    );
    tree.input_done(false);
    tree.events.clear();

    // While carrying by keys, dropTarget (8) becomes focusable; nav Right onto it and drop.
    assert!(tree.nav(og_ui_model::UiNav::Right));
    assert_eq!(tree.focused_id(), Some(8));
    assert!(tree.action_from("confirm", true));
    assert!(
        tree.events
            .iter()
            .any(|e| e.id == 8 && e.event == UiEventKind::Drop && &*e.key == "sword"),
        "confirm over dropTarget must drop carried payload"
    );
    assert!(
        tree.events
            .iter()
            .any(|e| e.id == 6 && e.event == UiEventKind::DragEnd && &*e.value == "slot_weapon"),
        "dragEnd must report target drop id"
    );
    tree.input_done(false);

    // 5. action_from(_, false) does not flip gamepad mode on, and scroll_focused_or_top scrolls scroller (9).
    assert!(tree.key("Tab", false, false, false, false)); // sets gamepad=false
    let _ = tree.action_from("back", false);
    assert!(
        tree.scroll_focused_or_top(0.0, 48.0),
        "scroll_focused_or_top should scroll top visible scroller"
    );
    let cp = tree.checkpoint();
    assert!(
        cp.scrolls.iter().any(|&(id, [_, y])| id == 9 && y >= 47.0),
        "scroller (9) should have scrolled down: {:?}",
        cp.scrolls
    );
}

#[test]
fn the_pointer_is_over_what_a_press_would_take() {
    let mut tree = pack_tree();
    let mut b = Batch::default();
    // 1 over 2: a play screen's button, and over it 3, a mount's empty root
    // with 4, a drawn plate, on its left half.
    for (id, class) in [
        (1, "absolute inset-0"),
        (2, "absolute left-0 top-0 w-[200px] h-[100px]"),
        (3, "absolute inset-0"),
        (4, "absolute left-0 top-0 w-[100px] h-[100px] bg-white"),
    ] {
        b.create(id, UiHostTag::View);
        b.class(id, class);
    }
    b.listen(2, UiEventKind::Press);
    b.listen(2, UiEventKind::PointerEnter);
    b.listen(2, UiEventKind::PointerLeave);
    b.insert(1, 2);
    b.insert(3, 4);
    b.insert(0, 1);
    b.insert(0, 3);
    tree.apply(b.ops()).unwrap();
    tree.present(&mut face(), &mut Atlas::default(), &IconAtlas::default());
    let _ = tree.take_events();
    let mut at = |x: f32| -> Vec<(u32, UiEventKind)> {
        tree.pointer(x, 50.0, false, false);
        let moved = tree.take_events();
        tree.pointer(x, 50.0, true, false);
        tree.pointer(x, 50.0, false, true);
        moved
            .into_iter()
            .chain(tree.take_events())
            .map(|e| (e.id, e.event))
            .collect()
    };
    assert_eq!(
        at(150.0),
        [(2, UiEventKind::PointerEnter), (2, UiEventKind::Press)]
    );
    // Under the plate it is neither lit nor pressed.
    assert_eq!(at(50.0), [(2, UiEventKind::PointerLeave)]);
}
