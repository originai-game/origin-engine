//! `og-ui` contract tests:
//! - 1× StyleResolver (`style_probe_count <= 130` for 100 unique classes)
//! - `Tree::paint()` zero-clone retabling + `DirectXf` `ScaleX` fast path
//! - Binary `PackBlob` (`default/pack.ogp`) roundtrip & `Theme::from_compiled()` 0-JSON parity
//! - Native Rust `<Scroll>` single-op creation & child routing
//! - Binary `PatchOp` (`CMD_UI_PATCH_SLICE`) codec roundtrip
//! - Every class the vocabulary (`og api`, kind `class`) names resolves
//! - A skin layer's values reach every class that names them; a name the theme lacks is refused

use og_api::wire::{UiCreateOp, UiHostTag, UiInsertOp, UiOp, UiPropOp, UiTextOp};
use og_draw::glyphs::Atlas;
use og_text::fonts::Collection;
use og_ui::classes::{ClassMeta, Classes, ClassesResolver, Env, StyleResolver};
use og_ui::icons::IconAtlas;
use og_ui::ops_codec::{BoolProp, PatchOp, ScalarProp, decode_ops, encode_ops};
use og_ui::pack::{Layer, Pack, PackBlob};
use og_ui::record::{Record, Rgba};
use og_ui::tree::Tree;
use std::cell::Cell;
use std::rc::Rc;

struct CountingResolver {
    inner: ClassesResolver,
    resolve_calls: Rc<Cell<usize>>,
    meta_calls: Rc<Cell<usize>>,
}

impl StyleResolver for CountingResolver {
    fn resolve(&self, class: &str, style: &str, states: u16, data: &str) -> Record {
        self.resolve_calls.set(self.resolve_calls.get() + 1);
        self.inner.resolve(class, style, states, data)
    }

    fn class_meta(&self, class: &str) -> ClassMeta {
        self.meta_calls.set(self.meta_calls.get() + 1);
        self.inner.class_meta(class)
    }

    fn tone(&self, role: &str) -> Rgba {
        self.inner.tone(role)
    }
}

#[test]
fn style_probe_count_100_unique_classes_at_most_130() {
    let pack = Pack::default_pack();
    let classes = Classes::from_compiled(&pack.compiled_theme(false));
    let resolve_calls = Rc::new(Cell::new(0usize));
    let meta_calls = Rc::new(Cell::new(0usize));

    let mut tree = Tree::new();
    tree.resize(1280.0, 720.0);
    tree.set_resolver(Box::new(CountingResolver {
        inner: ClassesResolver::new(
            classes,
            Env {
                window: [1280.0, 720.0],
                ..Env::default()
            },
        ),
        resolve_calls: resolve_calls.clone(),
        meta_calls: meta_calls.clone(),
    }));
    // Reset counter after `take_root` bootstrap (4 theme queries).
    resolve_calls.set(0);
    meta_calls.set(0);

    let mut ops = Vec::with_capacity(300);
    ops.push(UiOp::Create(UiCreateOp {
        id: 1,
        tag: UiHostTag::View,
    }));
    ops.push(UiOp::SetClass(UiTextOp {
        id: 1,
        text: "flex flex-col size-full".into(),
    }));
    ops.push(UiOp::Insert(UiInsertOp {
        parent: 0,
        child: 1,
        before: u32::MAX,
    }));
    for i in 0..100u32 {
        let id = i + 2;
        ops.push(UiOp::Create(UiCreateOp {
            id,
            tag: UiHostTag::View,
        }));
        // Mix interaction states, disabled, checked, and 10 presence-animated classes.
        let cls = if i < 10 {
            format!(
                "w-[{}px] h-8 bg-layer-1 hover:bg-accent active:scale-95 disabled:opacity-50 starting:opacity-0 exit:opacity-0",
                40 + i
            )
        } else {
            format!(
                "w-[{}px] h-8 bg-layer-1 hover:bg-accent active:bg-accent-active focus-visible:ring-2 checked:border-accent disabled:opacity-40",
                40 + i
            )
        };
        ops.push(UiOp::SetClass(UiTextOp { id, text: cls }));
        ops.push(UiOp::Insert(UiInsertOp {
            parent: 1,
            child: id,
            before: u32::MAX,
        }));
    }
    tree.apply(&ops).expect("apply 100 unique styled nodes");

    let probes = resolve_calls.get();
    // 100 unique classes + 1 root + 10*2 starting/exit presence resolves = 121 <= 130.
    // (Old 18-probe tracks() would have issued ~1,800 resolve() calls!)
    assert!(
        probes <= 130,
        "expected <= 130 style resolve() calls for 100 unique classes, got {probes}"
    );
    assert!(meta_calls.get() >= 100);
}

#[test]
fn writing_direction_reorders_rows_and_logical_sides_but_not_physical_insets() {
    use crate::support::Batch;
    use og_i18n::Direction;

    let theme = Pack::default_pack().compiled_theme(false);
    let mut tree = Tree::new();
    tree.resize(200.0, 100.0);
    let mut batch = Batch::default();
    for (id, class) in [
        (1, "relative size-full flex-row ps-2"),
        (2, "size-5"),
        (3, "size-5"),
        (4, "absolute size-5 top-6 start-3"),
        (5, "absolute size-5 top-6 end-4"),
        (6, "absolute size-5 top-12 left-3"),
        (7, "absolute size-5 top-12 right-4"),
    ] {
        batch.create(id, UiHostTag::View);
        batch.class(id, class);
        batch.insert(if id == 1 { 0 } else { 1 }, id);
    }
    let mut fonts = Collection::new();
    let mut atlas = Atlas::default();
    let icons = IconAtlas::default();
    for (direction, locale, expected) in [
        (Direction::Ltr, "en", [8.0, 28.0, 12.0, 164.0]),
        (Direction::Rtl, "ar", [172.0, 152.0, 168.0, 16.0]),
    ] {
        tree.set_writing(direction, locale);
        tree.set_resolver(Box::new(ClassesResolver::new(
            Classes::from_compiled(&theme),
            Env {
                window: [200.0, 100.0],
                rtl: direction == Direction::Rtl,
                ..Env::default()
            },
        )));
        if direction == Direction::Ltr {
            tree.apply(batch.ops()).unwrap();
        }
        tree.present(&mut fonts, &mut atlas, &icons);
        assert_eq!([2, 3, 4, 5].map(|id| tree.op_box(id).unwrap()[0]), expected);
        assert_eq!(tree.op_box(6).unwrap(), [12.0, 48.0, 20.0, 20.0]);
        assert_eq!(tree.op_box(7).unwrap(), [164.0, 48.0, 20.0, 20.0]);
    }
}

#[test]
fn retable_shares_arc_paint_geometry_and_direct_xf_scale_x_zero_clone() {
    let pack = Pack::new(&[Layer::default_pack()]);
    let classes = Classes::from_compiled(&pack.compiled_theme(false));
    let mut tree = Tree::new();
    tree.resize(800.0, 600.0);
    tree.set_resolver(Box::new(ClassesResolver::new(
        classes,
        Env {
            window: [800.0, 600.0],
            ..Env::default()
        },
    )));
    let mut fonts = Collection::new();
    let mut atlas = Atlas::default();
    let icons = IconAtlas::default();

    tree.apply(&[
        UiOp::Create(UiCreateOp {
            id: 1,
            tag: UiHostTag::View,
        }),
        UiOp::SetClass(UiTextOp {
            id: 1,
            text: "relative w-48 h-12 bg-layer-1".into(),
        }),
        UiOp::Create(UiCreateOp {
            id: 2,
            tag: UiHostTag::View,
        }),
        UiOp::SetClass(UiTextOp {
            id: 2,
            text: "absolute inset-0 origin-left bg-accent".into(),
        }),
        UiOp::SetProp(UiPropOp {
            id: 2,
            name: "scaleX".into(),
            value: "0.25".into(),
        }),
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
    ])
    .unwrap();

    let (laid1, painted1) = tree.present(&mut fonts, &mut atlas, &icons);
    assert!(laid1 && painted1);
    let quads_before = tree.drawn.quads.clone();
    let serial_before = tree.drawn.serial;
    assert!(!quads_before.is_empty());

    // Drive `scaleX` via binary `PatchOp::SetScalar` (`CMD_UI_PATCH_SLICE` path).
    let bytes = encode_ops(&[PatchOp::SetScalar {
        id: 2,
        prop: ScalarProp::ScaleX,
        value: 0.75,
    }]);
    tree.apply_patch_bytes(&bytes).unwrap();

    let (laid2, painted2) = tree.present(&mut fonts, &mut atlas, &icons);
    assert!(!laid2, "DirectXf scaleX must bypass Taffy relayout");
    assert!(painted2, "DirectXf scaleX must retable transforms");
    assert_eq!(
        tree.drawn.same_quads_as,
        Some(serial_before),
        "retable() must keep the exact quad geometry serial without repainting quads"
    );
    assert_eq!(tree.drawn.quads, quads_before);
}

#[test]
fn pack_blob_roundtrip_and_compiled_theme_zero_json_parity() {
    let default_blob = PackBlob::default_cached();
    assert!(!default_blob.theme.colors.is_empty());
    assert!(!default_blob.theme.duration_ms.is_empty());
    assert!(default_blob.theme.font_family.contains_key("serif"));
    assert!(default_blob.theme.font_family.contains_key("title"));
    assert!(default_blob.theme.font_family.contains_key("mono"));

    // Binary roundtrip equality.
    let encoded = default_blob.to_bytes();
    let decoded = PackBlob::from_bytes(&encoded).expect("roundtrip PackBlob");
    assert_eq!(*default_blob, decoded);

    // `Classes::from_compiled` resolves identically to JSON theme.
    let mut from_compiled = Classes::from_compiled(&default_blob.theme);
    let pack = Pack::default_pack();
    let (mut from_json, _) = Classes::new(Some(&pack.theme_json())).unwrap();
    let env = Env {
        window: [1280.0, 720.0],
        ..Env::default()
    };
    let sample = "bg-layer-1 text-fg border border-border rounded-button p-4";
    assert_eq!(
        from_compiled.record(sample, &env),
        from_json.record(sample, &env)
    );
}

#[test]
fn native_scroll_creates_internal_document_and_scrollbars_from_one_op() {
    let pack = Pack::default_pack();
    let classes = Classes::from_compiled(&pack.compiled_theme(false));
    let mut tree = Tree::new();
    tree.resize(400.0, 300.0);
    tree.set_resolver(Box::new(ClassesResolver::new(
        classes,
        Env {
            window: [400.0, 300.0],
            ..Env::default()
        },
    )));
    let mut fonts = Collection::new();
    let mut atlas = Atlas::default();
    let icons = IconAtlas::default();

    let bytes = encode_ops(&[
        PatchOp::Create {
            id: 1,
            tag: UiHostTag::Scroll,
        },
        PatchOp::SetClass {
            id: 1,
            text: "w-48 h-24".into(),
        },
        PatchOp::SetContentClass {
            id: 1,
            text: "flex flex-col gap-2".into(),
        },
        PatchOp::Create {
            id: 2,
            tag: UiHostTag::View,
        },
        PatchOp::SetClass {
            id: 2,
            text: "w-full h-96 bg-accent".into(),
        },
        PatchOp::Insert {
            parent: 1,
            child: 2,
            before: u32::MAX,
        },
        PatchOp::Insert {
            parent: 0,
            child: 1,
            before: u32::MAX,
        },
        PatchOp::SetProp {
            id: 1,
            name: "scrollbar".into(),
            value: "false".into(),
        },
    ]);
    tree.apply_patch_bytes(&bytes)
        .expect("apply native <Scroll> ops");
    let (laid, painted) = tree.present(&mut fonts, &mut atlas, &icons);
    assert!(laid && painted);
    let scroll_box = tree.op_box(1).expect("scroll viewport laid out");
    let child_box = tree
        .op_box(2)
        .expect("child inside scroll document laid out");
    assert!(scroll_box[2] > 0.0 && scroll_box[3] > 0.0);
    assert!(child_box[3] > scroll_box[3]);
    // Verify `scrollbar="false"` suppresses scrollbar quads compared to `scrollbar="true"`.
    let quads_hidden = tree.drawn.quads.len();
    let show_bytes = encode_ops(&[PatchOp::SetProp {
        id: 1,
        name: "scrollbar".into(),
        value: "true".into(),
    }]);
    tree.apply_patch_bytes(&show_bytes)
        .expect("enable scrollbar");
    let (_, painted_on) = tree.present(&mut fonts, &mut atlas, &icons);
    assert!(painted_on);
    let quads_shown = tree.drawn.quads.len();
    assert!(
        quads_hidden < quads_shown,
        "scrollbar=false must paint fewer quads than scrollbar=true ({quads_hidden} vs {quads_shown})"
    );
}

#[test]
fn patch_wire_roundtrip_all_op_variants() {
    let ops = vec![
        PatchOp::Create {
            id: 1,
            tag: UiHostTag::View,
        },
        PatchOp::CreateText {
            id: 2,
            text: "HP 100".into(),
        },
        PatchOp::SetText {
            id: 2,
            text: "HP 99".into(),
        },
        PatchOp::SetClass {
            id: 1,
            text: "flex gap-2".into(),
        },
        PatchOp::SetStyle {
            id: 1,
            text: "opacity: 0.9".into(),
        },
        PatchOp::SetContentClass {
            id: 1,
            text: "gap-4".into(),
        },
        PatchOp::SetScalar {
            id: 1,
            prop: ScalarProp::ScaleX,
            value: 0.5,
        },
        PatchOp::SetBool {
            id: 1,
            prop: BoolProp::Disabled,
            value: true,
        },
        PatchOp::SetProp {
            id: 1,
            name: "role".into(),
            value: "button".into(),
        },
        PatchOp::Listen {
            id: 1,
            event: og_api::wire::UiEventKind::Press,
            on: true,
        },
        PatchOp::Insert {
            parent: 0,
            child: 1,
            before: u32::MAX,
        },
        PatchOp::Remove {
            parent: 0,
            child: 1,
        },
        PatchOp::Release { id: 2 },
        PatchOp::Placeholder { id: 3 },
        PatchOp::Strings {
            id: "ui.hud".into(),
        },
        PatchOp::Refresh { begin: true },
        PatchOp::SetPoints {
            id: 1,
            points: vec![[0.0, 0.0], [10.0, 20.0]],
        },
        PatchOp::SetViewBox {
            id: 1,
            bounds: Some([0.0, 0.0, 100.0, 50.0]),
        },
    ];
    let bytes = encode_ops(&ops);
    let decoded = decode_ops(&bytes).expect("decode PatchOp");
    assert_eq!(ops, decoded);
}

#[test]
fn every_class_the_vocabulary_names_resolves() {
    let pack = Pack::default_pack();
    let (mut classes, _) = Classes::new(Some(&pack.theme_json())).unwrap();
    classes.set_effects(&pack, |_| None, |_| None);
    classes.set_images(
        pack.images()
            .iter()
            .map(|(n, i)| (n.clone(), og_ui::classes::nine_slice(i, 0)))
            .collect(),
    );
    let families = og_ui::classes::vocabulary::families(&pack);
    // The scales a theme names and the engine's own utilities are all there.
    for name in [
        "class:color",
        "class:size",
        "class:image",
        "class:surface",
        "class:inset",
    ] {
        assert!(families.iter().any(|f| f.name == name), "no {name}");
    }
    let mut unknown = Vec::new();
    for family in &families {
        assert!(!family.rows.is_empty(), "{} names nothing", family.name);
        for class in family.classes() {
            if !classes.unknown(&class).is_empty() {
                unknown.push(format!("{}: {class}", family.name));
            }
        }
    }
    assert!(
        unknown.is_empty(),
        "the vocabulary names classes that do not resolve:\n{}",
        unknown.join("\n")
    );
}

#[test]
fn a_class_that_paints_is_told_from_one_that_places() {
    let (mut classes, _) = Classes::new(Some(&Pack::default_pack().theme_json())).unwrap();
    let paints = "bg-black/50 hover:bg-layer-1 border border-s-4 rounded-md md:shadow-float text-fg \
                  text-white/70 text-[#fff3dc] group-data-[lit=true]/part:text-accent \
                  data-[a:b]:from-shade/75 text-shadow-lg surface-brushed";
    let places = "absolute -start-2 inset-x-0 w-[46%] text-sm text-center text-[12px] text-trim \
                  text-fit hover:scale-105 opacity-65 transition top-hud-4 font-bold tracking-wide \
                  bottom-6";
    assert_eq!(
        classes.paints(&format!("{paints} {places}")),
        paints.split_whitespace().collect::<Vec<_>>()
    );
}

#[test]
fn a_skin_layer_recolours_the_classes_that_name_its_roles() {
    let skin = |json: &str| -> serde_json::Map<String, serde_json::Value> {
        serde_json::from_str(json).unwrap()
    };
    let over = skin(r##"{"colors":{"accent":"#3ce6d8"},"radius":{"control":0}}"##);
    let default = Pack::default_pack();
    assert!(default.skin_errors(&over).is_empty());
    let pack = Pack::new(&[
        Layer::default_pack(),
        Layer {
            theme: over,
            ..Default::default()
        },
    ]);
    let env = Env::default();
    let mut themed = Classes::from_compiled(&pack.compiled_theme(false));
    let mut plain = Classes::from_compiled(&default.compiled_theme(false));
    // sRGB #3ce6d8, linear.
    let fill = themed.record("bg-accent", &env).skin.fill;
    let want = [0x3c, 0xe6, 0xd8].map(og_core::color::srgb8_to_linear);
    for (got, want) in fill.iter().zip(want) {
        assert!((got - want).abs() < 1e-4, "bg-accent is {fill:?}");
    }
    assert_ne!(fill, plain.record("bg-accent", &env).skin.fill);
    assert_eq!(themed.record("rounded-control", &env).skin.radius, [0.0; 4]);
    // A role the skin left alone keeps the engine's value.
    assert_eq!(
        themed.record("text-fg", &env).skin.ink,
        plain.record("text-fg", &env).skin.ink
    );
    // The accent's shades it did not name follow it, readable on it and as an
    // ink; the one it named is its own.
    let hover = themed.record("bg-accent-hover", &env).skin.fill;
    assert!(hover[2] > hover[0], "a teal's hover is no gold: {hover:?}");
    let luminance = |c: [f32; 4]| 0.2126 * c[0] + 0.7152 * c[1] + 0.0722 * c[2];
    let ratio = |a: [f32; 4], b: [f32; 4]| {
        let (a, b) = (luminance(a), luminance(b));
        (a.max(b) + 0.05) / (a.min(b) + 0.05)
    };
    for (colors, on_light) in [
        (r##"{"accent":"#3ce6d8"}"##, false),
        (r##"{"accent":"#2036c8"}"##, false),
        // A middling accent: its ink has to give up more of its colour.
        (r##"{"accent":"#c2410c"}"##, false),
        // Its ink is all but black, and still a colour of its own.
        (r##"{"accent":"#448899"}"##, false),
        (r##"{"accent":"#ffc21a","layer-1":"#fff6e0"}"##, true),
    ] {
        let pack = Pack::new(&[
            Layer::default_pack(),
            Layer {
                theme: skin(&format!(r##"{{"colors":{colors}}}"##)),
                ..Default::default()
            },
        ]);
        let mut c = Classes::from_compiled(&pack.compiled_theme(false));
        let mut fill = |class: &str| c.record(class, &env).skin.fill;
        let (accent, on) = (fill("bg-accent"), fill("bg-accent-fg"));
        let (ink, ground) = (fill("bg-accent-ink"), fill("bg-layer-1"));
        assert!(ratio(accent, on) >= 4.5, "{colors}: the ink on the accent");
        assert!(ratio(ink, ground) >= 4.5, "{colors}: the accent as an ink");
        assert_eq!(luminance(ink) < luminance(ground), on_light, "{colors}");
    }
    let own = Pack::new(&[
        Layer::default_pack(),
        Layer {
            theme: skin(r##"{"colors":{"accent":"#3ce6d8","accent-ink":"#ff0000"}}"##),
            ..Default::default()
        },
    ]);
    let ink = Classes::from_compiled(&own.compiled_theme(false)).record("bg-accent-ink", &env);
    assert_eq!(ink.skin.fill, [1.0, 0.0, 0.0, 1.0]);
    // A name the theme lacks and a value it cannot read are both refused.
    let errors = default.skin_errors(&skin(
        r##"{"colors":{"brand":"#fff","accent":"teal-ish"}}"##,
    ));
    assert!(
        errors.iter().any(|e| e.contains("colors.brand")),
        "{errors:?}"
    );
    assert!(errors.iter().any(|e| e.contains("accent")), "{errors:?}");
}
