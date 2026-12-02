//! The paint a frame of motion alone keeps: when transforms and opacities
//! are all that moved, the tree writes them into the last paint's tables
//! (`Paint::same_quads_as`), and that paint is the one a full repaint of
//! the same frame makes. Two trees from the same ops, one painted afresh
//! every frame, must draw the same paint frame after frame: a spinning
//! icon, a bouncing label, a pulsing badge and a faded panel of two
//! children, under the default pack and a real face.

use og_api::wire::UiHostTag;
use og_ui_next::icons::IconAtlas;
use og_ui_next::tree::Tree;
mod support;
use support::Batch;

/// The default pack's classes at 1280x720 and 1.5 device px a CSS px.
fn pack_tree() -> Tree {
    let mut t = Tree::new();
    t.resize(1280.0, 720.0);
    t.set_scale(1.5);
    let pack = og_ui_next::pack::Pack::new(&[og_ui_next::pack::Layer::default_pack()]);
    let theme = pack.theme_json();
    let classes =
        std::cell::RefCell::new(og_ui_next::classes::Classes::new(Some(&theme)).unwrap().0);
    let env = og_ui_next::classes::Env {
        window: [1280.0, 720.0],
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

/// The default Latin face as the sans.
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

/// A box of `class` holding the text `label`, in `parent`.
fn labelled(b: &mut Batch, id: u32, parent: u32, class: &str, label: &str) {
    b.create(id, UiHostTag::View);
    b.class(id, class);
    b.create(id + 1, UiHostTag::Text);
    b.text(id + 2, label);
    b.insert(id + 1, id + 2);
    b.insert(id, id + 1);
    b.insert(parent, id);
}

fn ops() -> Batch {
    let mut b = Batch::default();
    b.create(1, UiHostTag::View);
    b.class(1, "absolute inset-0 flex flex-col gap-4 p-8 bg-bg text-fg");
    b.insert(0, 1);
    labelled(
        &mut b,
        10,
        1,
        "w-12 h-12 rounded-full bg-primary animate-spin",
        "S",
    );
    labelled(
        &mut b,
        20,
        1,
        "px-4 py-2 rounded border bg-surface animate-bounce",
        "Bounce 1",
    );
    labelled(
        &mut b,
        30,
        1,
        "px-3 py-1 rounded-full bg-danger animate-pulse",
        "3 new",
    );
    // A panel faded as one: its two children overlap in its layer.
    b.create(40, UiHostTag::View);
    b.class(
        40,
        "relative w-64 h-24 opacity-50 rounded-lg bg-surface shadow-lg",
    );
    b.insert(1, 40);
    labelled(
        &mut b,
        50,
        40,
        "absolute inset-2 bg-primary animate-pulse",
        "Inside",
    );
    labelled(
        &mut b,
        60,
        40,
        "absolute inset-4 border-2 translate-x-1/3",
        "Over",
    );
    b
}

/// What a paint draws, its bookkeeping left out.
fn drawn(t: &Tree) -> og_draw::paint::Paint {
    let mut p = t.drawn.clone();
    (p.generation, p.serial, p.same_quads_as) = (0, 0, None);
    p
}

#[test]
fn a_frame_of_motion_alone_draws_what_a_full_repaint_draws() {
    let icons = IconAtlas::default();
    let (mut fonts_a, mut fonts_b) = (face(), face());
    let mut atlas_a = og_draw::glyphs::Atlas::default();
    let mut atlas_b = og_draw::glyphs::Atlas::default();
    let (mut a, mut b) = (pack_tree(), pack_tree());
    let batch = ops();
    a.apply(batch.ops()).unwrap();
    b.apply(batch.ops()).unwrap();
    let mut kept = 0;
    for f in 0..240u32 {
        let t = f64::from(f) / 60.0;
        a.set_time(t, false);
        b.set_time(t, false);
        // The other is painted afresh each frame.
        b.repaint_images();
        a.frame(&mut fonts_a, &mut atlas_a, &icons);
        b.frame(&mut fonts_b, &mut atlas_b, &icons);
        kept += usize::from(a.drawn.same_quads_as.is_some());
        assert!(
            drawn(&a) == drawn(&b),
            "frame {f} ({}) draws otherwise than a full repaint",
            if a.drawn.same_quads_as.is_some() {
                "tables only"
            } else {
                "afresh"
            }
        );
    }
    assert!(
        kept > 120,
        "only {kept} of 240 frames of motion alone kept their quads"
    );
}
