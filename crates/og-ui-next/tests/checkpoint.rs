//! Determinism and world-anchor contracts for `og-ui-next`:
//! 1. `Tree::checkpoint` / `Tree::restore` captures and restores focus,
//!    keyboard modality, scroll offsets, `<Input>` text/caret, UI sound PRNG,
//!    and virtual cursor state without emitting spurious JS events, and
//!    survives JSON serialization cleanly.
//! 2. World anchors honour `maxDistance` depth culling, `scaleAt` / `scaleMin`
//!    / `scaleMax` distance scaling, and `lod` (`data-lod-{near,mid,far}`).

use og_api::wire::{UiEventKind, UiHostTag};
use og_draw::glyphs::Atlas;
use og_ui_next::icons::IconAtlas;
use og_ui_next::tree::{
    Cue, CursorPad, CursorPointer, Sighting, SoundTable, Tree, TreeCheckpoint, VirtualCursorDesc,
};
use std::collections::BTreeMap;
use std::rc::Rc;
mod support;
use support::Batch;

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
    let pack = og_ui_next::pack::Pack::new(&[og_ui_next::pack::Layer::default_pack()]);
    let theme = pack.theme_json(og_ui_next::pack::Scheme::Dark);
    let mut classes = og_ui_next::classes::Classes::new(Some(&theme)).unwrap().0;
    classes.set_variants(pack.variants().clone());
    let classes = std::cell::RefCell::new(classes);
    let env = og_ui_next::classes::Env {
        window: [800.0, 600.0],
        dark: true,
        ..Default::default()
    };
    t.set_resolver(Box::new(move |class, style, states, data| {
        classes.borrow_mut().record_data(
            class,
            style,
            &og_ui_next::classes::Env { states, ..env },
            data,
        )
    }));
    t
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
    b.class(3, "absolute inset-0 bg-surface");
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
        b.class(viewport, "@Layout.viewport");
        b.create(viewport + 1, UiHostTag::View);
        b.class(viewport + 1, "@Layout.document");
        b.create(viewport + 2, UiHostTag::View);
        b.style(viewport + 2, &format!("height:{content_height}px"));
        b.insert(viewport + 1, viewport + 2);
        b.insert(viewport, viewport + 1);
        b.insert(1, viewport);
    }
    // Four cards, two rows, each with 48 points of art and 40 of controls.
    // Clipping the art must not let the document squeeze those rows.
    b.create(10, UiHostTag::Scroll);
    b.class(10, "absolute left-90 w-80 h-30 @Layout.viewport");
    b.create(11, UiHostTag::View);
    b.class(11, "@Layout.document");
    b.create(12, UiHostTag::View);
    b.class(12, "@Layout.grid grid-cols-2 gap-0");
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
        b.class(id, &format!("min-h-[{minimum}px] @Layout.action"));
        b.insert(30, id);
    }
    b.insert(0, 30);
    // A no-wrap rail nested in the document must expose its overflow to
    // the viewport, so keyboard focus can reveal its final item.
    b.create(40, UiHostTag::Scroll);
    b.class(40, "absolute top-90 w-80 h-20 @Layout.viewport");
    b.create(41, UiHostTag::View);
    b.class(41, "@Layout.document");
    b.create(42, UiHostTag::View);
    b.class(42, "@Layout.content flex-row flex-nowrap");
    for id in 43..47 {
        b.create(id, UiHostTag::View);
        b.class(id, "@Layout.content w-45 h-16");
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
        b.class(id, "@Layout.action min-h-8");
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
fn focus_ring_takes_the_focus_colour_of_the_ground_it_lies_on() {
    use og_ui_next::{
        classes::{Classes, Env, OTHER_SCHEME},
        pack::{Layer, Pack, Scheme},
    };
    // A dark page over the default pack, resolving each scheme's tokens.
    let mut tree = pack_tree();
    let pack = Pack::new(&[Layer::default_pack()]);
    let classes = std::cell::RefCell::new(Scheme::ALL.map(|scheme| {
        let mut classes = Classes::new(Some(&pack.theme_json(scheme))).unwrap().0;
        classes.set_variants(pack.variants().clone());
        classes
    }));
    tree.set_resolver(Box::new(move |class, style, states, data| {
        let dark = states & OTHER_SCHEME == 0;
        classes.borrow_mut()[usize::from(dark)].record_data(
            class,
            style,
            &Env {
                dark,
                states,
                window: [800.0, 600.0],
                ..Default::default()
            },
            data,
        )
    }));
    let mut fonts = face();
    let mut atlas = Atlas::default();
    let icons = IconAtlas::default();

    let mut b = Batch::default();
    b.create(1, UiHostTag::View);
    b.class(1, "flex-col items-start size-full gap-8 p-8");
    // A control on the page (the dark scheme), beside a swatch of the
    // page's focus colour.
    b.create(2, UiHostTag::View);
    b.class(2, "w-32 h-12 bg-surface");
    b.listen(2, UiEventKind::Press);
    b.insert(1, 2);
    b.create(3, UiHostTag::View);
    b.class(3, "w-6 h-6 bg-focus");
    b.insert(1, 3);
    // A part that fixes the light scheme, holding a control and a swatch of
    // its focus colour.
    b.create(4, UiHostTag::View);
    b.class(4, "scheme-light flex-col items-start gap-8 p-8 bg-surface");
    b.create(5, UiHostTag::View);
    b.class(5, "w-40 h-12 bg-surface");
    b.listen(5, UiEventKind::Press);
    b.insert(4, 5);
    b.create(6, UiHostTag::View);
    b.class(6, "w-7 h-7 bg-focus");
    b.insert(4, 6);
    b.insert(1, 4);
    b.insert(0, 1);
    tree.apply(b.ops()).unwrap();
    tree.set_time(0.1, false);
    tree.present(&mut fonts, &mut atlas, &icons);

    // The ring is the box grown by its offset and width; a swatch is its box.
    let ring = |tree: &Tree, w: f32| {
        let q = tree
            .drawn
            .quads
            .iter()
            .find(|q| q.rect[2] > w && q.rect[2] <= w + 16.0);
        q.expect("the focused control draws a ring").color
    };
    let swatch = |tree: &Tree, w: f32| {
        let q = tree
            .drawn
            .quads
            .iter()
            .find(|q| q.rect[2] == w && q.rect[3] == w);
        q.expect("the swatch is drawn").color
    };
    let (page, part) = (swatch(&tree, 24.0), swatch(&tree, 28.0));
    assert_ne!(page, part, "the two schemes name different focus colours");

    assert!(tree.key("Tab", false, false, false, false));
    assert_eq!(tree.focused_id(), Some(2));
    tree.set_time(1.0, false);
    tree.present(&mut fonts, &mut atlas, &icons);
    assert_eq!(
        ring(&tree, 128.0),
        page,
        "on the page, the page's focus colour"
    );

    assert!(tree.key("Tab", false, false, false, false));
    assert_eq!(tree.focused_id(), Some(5));
    tree.set_time(2.0, false);
    tree.present(&mut fonts, &mut atlas, &icons);
    assert_eq!(
        ring(&tree, 160.0),
        part,
        "on a light part, the light scheme's focus colour"
    );
}

#[test]
fn a_focus_ring_bare_over_the_scene_is_the_dark_schemes_in_a_light_page() {
    // No scheme lightens the scene: a control no surface holds (a hold
    // button on the HUD) wears the dark scheme's ring in a light page too,
    // and so does one a thin scrim holds. One on a surface the page paints,
    // an ancestor or a backdrop laid under it, wears the page's.
    use og_ui_next::{
        classes::{Classes, Env, OTHER_SCHEME},
        pack::{Layer, Pack, Scheme},
    };
    // A light page over the default pack, resolving each scheme's tokens.
    let mut tree = pack_tree();
    let pack = Pack::new(&[Layer::default_pack()]);
    let classes = std::cell::RefCell::new(Scheme::ALL.map(|scheme| {
        let mut classes = Classes::new(Some(&pack.theme_json(scheme))).unwrap().0;
        classes.set_variants(pack.variants().clone());
        classes
    }));
    tree.set_resolver(Box::new(move |class, style, states, data| {
        let dark = states & OTHER_SCHEME != 0;
        classes.borrow_mut()[usize::from(dark)].record_data(
            class,
            style,
            &Env {
                dark,
                states,
                window: [800.0, 600.0],
                ..Default::default()
            },
            data,
        )
    }));
    let mut fonts = face();
    let mut atlas = Atlas::default();
    let icons = IconAtlas::default();

    let mut b = Batch::default();
    b.create(1, UiHostTag::View);
    b.class(1, "flex-col items-start size-full gap-2 p-2");
    // A control bare over the scene, beside a swatch of the page's (the
    // light scheme's) focus colour.
    b.create(2, UiHostTag::View);
    b.class(2, "w-32 h-12 bg-surface");
    b.listen(2, UiEventKind::Press);
    b.insert(1, 2);
    b.create(3, UiHostTag::View);
    b.class(3, "w-6 h-6 bg-focus");
    b.insert(1, 3);
    // A surface the page paints, in the page's scheme, holding a control.
    b.create(4, UiHostTag::View);
    b.class(4, "flex-col items-start p-8 bg-surface");
    b.create(5, UiHostTag::View);
    b.class(5, "w-40 h-12 bg-surface");
    b.listen(5, UiEventKind::Press);
    b.insert(4, 5);
    b.insert(1, 4);
    // A swatch of the dark scheme's focus colour.
    b.create(6, UiHostTag::View);
    b.class(6, "scheme-dark w-7 h-7 bg-focus");
    b.insert(1, 6);
    // A control over a backdrop: a sibling laid across their parent.
    b.create(7, UiHostTag::View);
    b.class(7, "flex-col items-start p-4");
    b.create(8, UiHostTag::View);
    b.class(8, "absolute inset-0 bg-surface");
    b.insert(7, 8);
    b.create(9, UiHostTag::View);
    b.class(9, "w-48 h-12 bg-surface");
    b.listen(9, UiEventKind::Press);
    b.insert(7, 9);
    b.insert(1, 7);
    // A control a scrim holds: the scene shows through it.
    b.create(10, UiHostTag::View);
    b.class(10, "flex-col items-start p-4 bg-scrim");
    b.create(11, UiHostTag::View);
    b.class(11, "w-56 h-12 bg-surface");
    b.listen(11, UiEventKind::Press);
    b.insert(10, 11);
    b.insert(1, 10);
    b.insert(0, 1);
    tree.apply(b.ops()).unwrap();
    tree.set_time(0.1, false);
    tree.present(&mut fonts, &mut atlas, &icons);

    let ring = |tree: &Tree, w: f32| {
        let q = tree
            .drawn
            .quads
            .iter()
            .find(|q| q.rect[2] > w && q.rect[2] <= w + 16.0);
        q.expect("the focused control draws a ring").color
    };
    let swatch = |tree: &Tree, w: f32| {
        let q = tree
            .drawn
            .quads
            .iter()
            .find(|q| q.rect[2] == w && q.rect[3] == w);
        q.expect("the swatch is drawn").color
    };
    let (page, dark) = (swatch(&tree, 24.0), swatch(&tree, 28.0));
    assert_ne!(page, dark, "the two schemes name different focus colours");

    assert!(tree.key("Tab", false, false, false, false));
    assert_eq!(tree.focused_id(), Some(2));
    tree.set_time(1.0, false);
    tree.present(&mut fonts, &mut atlas, &icons);
    assert_eq!(
        ring(&tree, 128.0),
        dark,
        "bare over the scene, the dark scheme's focus colour"
    );

    assert!(tree.key("Tab", false, false, false, false));
    assert_eq!(tree.focused_id(), Some(5));
    tree.set_time(2.0, false);
    tree.present(&mut fonts, &mut atlas, &icons);
    assert_eq!(
        ring(&tree, 160.0),
        page,
        "on a surface the page paints, the page's focus colour"
    );

    assert!(tree.key("Tab", false, false, false, false));
    assert_eq!(tree.focused_id(), Some(9));
    tree.set_time(3.0, false);
    tree.present(&mut fonts, &mut atlas, &icons);
    assert_eq!(
        ring(&tree, 192.0),
        page,
        "over a backdrop the page paints, the page's focus colour"
    );

    assert!(tree.key("Tab", false, false, false, false));
    assert_eq!(tree.focused_id(), Some(11));
    tree.set_time(4.0, false);
    tree.present(&mut fonts, &mut atlas, &icons);
    assert_eq!(
        ring(&tree, 224.0),
        dark,
        "on a scrim over the scene, the dark scheme's focus colour"
    );
}

#[test]
fn a_menu_entry_under_focus_wears_its_bar_and_no_focus_ring() {
    // Focus makes a menu entry the current one, so its `focus-visible:` ink
    // changes nothing: the entry says it draws its own focus with a clear
    // outline, and the pack's ring stays off the bar.
    use og_ui_next::{
        classes::{Classes, Env},
        pack::{Layer, Pack, Scheme},
    };
    // The default pack with its slots, in the dark scheme.
    let mut tree = pack_tree();
    let pack = Pack::new(&[Layer::default_pack()]);
    let mut classes = Classes::new(Some(&pack.theme_json(Scheme::Dark)))
        .unwrap()
        .0;
    classes.set_variants(pack.variants().clone());
    let classes = std::cell::RefCell::new(classes);
    tree.set_resolver(Box::new(move |class, style, states, data| {
        let env = Env {
            dark: true,
            states,
            window: [800.0, 600.0],
            ..Default::default()
        };
        classes.borrow_mut().record_data(class, style, &env, data)
    }));
    let mut fonts = face();
    let mut atlas = Atlas::default();
    let icons = IconAtlas::default();

    let mut b = Batch::default();
    b.create(1, UiHostTag::View);
    b.class(1, "flex-col items-start size-full gap-8 p-8");
    b.create(2, UiHostTag::View);
    b.class(2, "w-32 h-12 bg-surface");
    b.listen(2, UiEventKind::Press);
    b.insert(1, 2);
    b.create(3, UiHostTag::View);
    b.class(3, "w-48");
    b.insert(1, 3);
    for (id, slot) in [(4, "@Button.plate.menu"), (5, "@Button.plate.menu-danger")] {
        b.create(id, UiHostTag::View);
        b.class(id, slot);
        b.prop(id, "data-current", "true");
        b.listen(id, UiEventKind::Press);
        b.insert(3, id);
    }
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
    for (at, (id, w, ring)) in [(2, 128.0, 1), (4, 192.0, 0), (5, 192.0, 0)]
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
    b.class(2, "w-32 h-12 bg-surface");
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
        (102, UiHostTag::View, "w-32 h-12 bg-surface"),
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
fn world_anchor_honours_max_distance_scale_at_and_lod() {
    let mut tree = pack_tree();
    let mut fonts = face();
    let mut atlas = Atlas::default();
    let icons = IconAtlas::default();

    let mut b = Batch::default();
    b.create(1, UiHostTag::View);
    b.class(
        1,
        "w-20 h-10 bg-surface data-lod-near:w-24 data-lod-mid:w-16 data-lod-far:w-8",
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
    b.class(1, "w-20 h-10 bg-surface -translate-x-1/2 -translate-y-full");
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
fn subtree_materials_keep_nested_parameters_filters_and_can_be_removed() {
    use og_api::wire::{OneOf, UiMaterialBinding, UiMaterialOp, UiOp};
    use og_draw::paint::{PaintEffect, PaintMaterial};
    let mut tree = pack_tree();
    tree.set_materials(Box::new(|binding| {
        let Some(OneOf::A(strength)) = binding.params.as_ref().and_then(|p| p.get("strength"))
        else {
            return Err("missing scalar strength".into());
        };
        Ok(PaintMaterial {
            shader: og_draw::ui::UiMaterialHandle(0),
            params: [[*strength as f32, 0.0, 0.0, 0.0]; 4],
        })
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
    b.class(1, "w-64 h-32 bg-surface opacity-50 blur-sm");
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
    assert!((tree.drawn.quads[outer.quad as usize].color[3] - 0.5).abs() < 0.001);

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
fn pack_effect_slots_follow_schemes_states_and_live_pack_replacement() {
    use og_draw::paint::PaintMaterial;
    use og_render_data::{Burst, ParticleEmitter};
    use og_ui_next::{
        classes::{Classes, Env, OTHER_SCHEME},
        pack::{Layer, Pack, Scheme},
    };
    let layer = Layer::from_input(
        serde_json::from_value(serde_json::json!({
            "materials":{"glass":{"light":"base/frost","dark":"base/holo"}},
            "emitters":{"reward":{"light":"base/snow","dark":"base/sparks"}},
            "variants":{"Test.frame":"material-glass data-muted:material-none",
                        "Test.particles":"emitter-reward data-muted:emitter-none"}
        }))
        .unwrap(),
        Clone::clone,
    )
    .unwrap();
    let layer = Layer::from_bytes(&layer.to_bytes().unwrap()).unwrap();
    assert_eq!(
        layer.assets(),
        ["base/frost", "base/holo", "base/snow", "base/sparks"]
    );
    let resolve = |layer: Layer| -> og_ui_next::tree::Resolve {
        let pack = Pack::new(&[Layer::default_pack(), layer]);
        let classes = std::cell::RefCell::new(Scheme::ALL.map(|scheme| {
            let mut classes = Classes::new(Some(&pack.theme_json(scheme))).unwrap().0;
            classes.set_variants(pack.variants().clone());
            classes.set_effects(
                &pack,
                scheme,
                |src| {
                    Some(PaintMaterial {
                        shader: og_draw::ui::UiMaterialHandle(0),
                        params: [[if src == "base/holo" { 0.8 } else { 0.3 }, 0.0, 0.0, 0.0]; 4],
                    })
                },
                |src| Some(if src == "base/sparks" { 202 } else { 101 }),
            );
            assert!(classes.unknown("@Test.frame @Test.particles").is_empty());
            assert_eq!(classes.unknown("material-absent"), ["material-absent"]);
            classes
        }));
        Box::new(move |class, style, states, data| {
            let dark = states & OTHER_SCHEME == 0;
            classes.borrow_mut()[usize::from(dark)].record_data(
                class,
                style,
                &Env {
                    dark,
                    states,
                    window: [800.0, 600.0],
                    ..Default::default()
                },
                data,
            )
        })
    };
    let mut tree = pack_tree();
    tree.set_resolver(resolve(layer.clone()));
    let mut b = Batch::default();
    b.create(1, UiHostTag::View);
    b.class(1, "w-64 h-32 bg-surface @Test.frame");
    b.create(2, UiHostTag::Particles);
    b.class(2, "size-16 text-fg @Test.particles");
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
        if handle == 202.0 {
            Some(&sparks)
        } else {
            Some(&snow)
        }
    };
    let mut fonts = face();
    let mut atlas = Atlas::default();
    let icons = IconAtlas::default();
    tree.set_tick(12, 60);
    let particles = |tree: &Tree| tree.drawn.quads.iter().filter(|q| q.rect[2] == 6.0).count();
    tree.resolve_emitters(&emitters);
    tree.present(&mut fonts, &mut atlas, &icons);
    assert_eq!(tree.drawn.groups[0].material.unwrap().params[0][0], 0.8);
    assert_eq!(particles(&tree), 5, "the dark scheme selects sparks");

    // Subtree scheme changes select both resources without remounting.
    let mut light = Batch::default();
    light.class(1, "scheme-light w-64 h-32 bg-surface @Test.frame");
    tree.apply(light.ops()).unwrap();
    tree.resolve_emitters(&emitters);
    tree.present(&mut fonts, &mut atlas, &icons);
    assert_eq!(tree.drawn.groups[0].material.unwrap().params[0][0], 0.3);
    assert_eq!(particles(&tree), 2, "the light subtree selects snow");

    tree.set_materials(Box::new(|_| {
        Ok(PaintMaterial {
            shader: og_draw::ui::UiMaterialHandle(0),
            params: [[0.6, 0.0, 0.0, 0.0]; 4],
        })
    }));
    let mut explicit = Batch::default();
    explicit.0.push(og_api::wire::UiOp::SetMaterial(
        og_api::wire::UiMaterialOp {
            id: 1,
            material: Some(og_api::wire::UiMaterialBinding::default()),
        },
    ));
    explicit.prop(2, "emitter", "202");
    tree.apply(explicit.ops()).unwrap();
    tree.resolve_emitters(&emitters);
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
    clear.prop(2, "emitter", "");
    tree.apply(clear.ops()).unwrap();
    tree.resolve_emitters(&emitters);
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
    restore.prop(2, "emitter", "0");
    tree.apply(restore.ops()).unwrap();
    tree.present(&mut fonts, &mut atlas, &icons);
    assert_eq!(
        particles(&tree),
        0,
        "explicit zero suppresses the pack emitter"
    );

    // Replacing a pack changes the same slot, not the component's props.
    let mut over = layer;
    over.materials[0].insert("glass".into(), "base/holo".into());
    over.emitters[0].insert("reward".into(), "base/sparks".into());
    tree.set_resolver(resolve(over));
    let mut follow = Batch::default();
    follow.prop(2, "emitter", "");
    tree.apply(follow.ops()).unwrap();
    tree.resolve_emitters(&emitters);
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
}

#[test]
fn ui_particle_trails_draw_history_without_a_head_in_both_spaces() {
    use og_core::glam::Vec3;
    use og_render_data::{Burst, EmitterShape, ParticleEmitter, ParticleTrail, SimulationSpace};

    for space in [SimulationSpace::World, SimulationSpace::Local] {
        let mut tree = pack_tree();
        let mut b = Batch::default();
        b.create(1, UiHostTag::Particles);
        b.class(1, "absolute left-20 top-10 size-10 text-gold");
        b.prop(1, "emitter", "1");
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
        assert!(tree.resolve_emitters(&|_| Some(&emitter)).is_empty());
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
