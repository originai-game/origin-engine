//! Wave 2.2 Track 2D contract tests:
//! - 1× StyleResolver (`style_probe_count <= 130` for 100 unique classes)
//! - `Tree::retable()` zero-clone `Arc<PaintGeometry>` sharing + `DirectXf` `ScaleX` fast path
//! - Binary `PackBlob` (`default/pack.ogp`) roundtrip & `Theme::from_compiled()` 0-JSON parity
//! - Native Rust `<Scroll>` single-op creation & child routing
//! - Binary `UiOpV2` (`CMD_UI_PATCH_SLICE`) codec roundtrip

use og_api::wire::{UiCreateOp, UiHostTag, UiInsertOp, UiOp, UiPropOp, UiTextOp};
use og_draw::glyphs::Atlas;
use og_text::fonts::Collection;
use og_ui_next::classes::{ClassMeta, Classes, ClassesResolver, Env, StyleResolver};
use og_ui_next::icons::IconAtlas;
use og_ui_next::pack::{Layer, Pack, PackBlob};
use og_ui_next::record::{Record, Rgba};
use og_ui_next::tree::Tree;
use og_ui_next::wire_v2::{BoolProp, ScalarProp, UiOpV2, decode_v2_ops, encode_v2_ops};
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
    let pack = Pack::new(&[Layer::default_pack()]);
    let mut classes = Classes::from_compiled(&pack.compiled_theme(false));
    classes.set_variants(pack.variants().clone());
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
    let geom_before = tree.drawn_shared.geometry.clone();
    assert!(!geom_before.quads.is_empty());

    // Drive `scaleX` via binary `UiOpV2::SetScalar` (`CMD_UI_PATCH_SLICE` path).
    let bytes = encode_v2_ops(&[UiOpV2::SetScalar {
        id: 2,
        prop: ScalarProp::ScaleX,
        value: 0.75,
    }]);
    tree.apply_v2(&bytes).unwrap();

    let (laid2, painted2) = tree.present(&mut fonts, &mut atlas, &icons);
    assert!(!laid2, "DirectXf scaleX must bypass Taffy relayout");
    assert!(painted2, "DirectXf scaleX must retable transforms");
    assert!(
        tree.retained_shared().shares_geometry(&tree.drawn_shared),
        "retable() must share Arc<PaintGeometry> with zero geometry cloning"
    );
    assert!(
        std::sync::Arc::ptr_eq(&geom_before, &tree.drawn_shared.geometry),
        "drawn_shared must point to the exact same Arc<PaintGeometry> allocation"
    );
}

#[test]
fn pack_blob_roundtrip_and_theme_from_compiled_zero_json_parity() {
    let default_blob = PackBlob::default_cached();
    assert!(!default_blob.theme.colors.is_empty());
    assert!(!default_blob.theme.duration_ms.is_empty());
    assert!(!default_blob.variants.is_empty());

    // Binary roundtrip equality.
    let encoded = default_blob.to_bytes();
    let decoded = PackBlob::from_bytes(&encoded).expect("roundtrip PackBlob");
    assert_eq!(*default_blob, decoded);

    // Parity with JSON-parsed DEFAULT_PACK.
    let json_input: og_ui_next::pack::input::PackInput =
        serde_json::from_str(og_ui_next::pack::design::DEFAULT_PACK).unwrap();
    let json_layer = Layer::from_input(json_input, Clone::clone).unwrap();
    assert_eq!(default_blob.variants, json_layer.variants);
    assert_eq!(default_blob.icons, json_layer.icons);
    assert_eq!(default_blob.icon_set, json_layer.icon_set);
    assert_eq!(default_blob.materials, json_layer.materials);
    assert_eq!(default_blob.effects, json_layer.effects);
    assert_eq!(default_blob.images, json_layer.images);
    assert_eq!(default_blob.sounds, json_layer.sounds);

    // `Theme::from_compiled` + `Classes::from_compiled` resolve identically to JSON.
    let compiled_theme = og_ui_next::theme::Theme::from_compiled(&default_blob.theme);
    assert!(compiled_theme.layer().is_ok());

    let mut from_compiled = Classes::from_compiled(&default_blob.theme);
    let pack = Pack::new(&[json_layer]);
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

    // Direct OKLCH -> sRGB8 hex conversion works without CSS string parsing.
    let hex_str = og_ui_next::theme::hex(og_ui_next::theme::Lch {
        l: 0.72,
        c: 0.16,
        h: 85.0,
    });
    assert!(hex_str.starts_with('#') && hex_str.len() == 7);
}

#[test]
fn native_scroll_creates_internal_document_and_scrollbars_from_one_op() {
    let pack = Pack::new(&[Layer::default_pack()]);
    let mut classes = Classes::from_compiled(&pack.compiled_theme(false));
    classes.set_variants(pack.variants().clone());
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

    let bytes = encode_v2_ops(&[
        UiOpV2::Create {
            id: 1,
            tag: UiHostTag::Scroll,
        },
        UiOpV2::SetClass {
            id: 1,
            text: "w-48 h-24".into(),
        },
        UiOpV2::SetContentClass {
            id: 1,
            text: "flex flex-col gap-2".into(),
        },
        UiOpV2::Create {
            id: 2,
            tag: UiHostTag::View,
        },
        UiOpV2::SetClass {
            id: 2,
            text: "w-full h-96 bg-accent".into(),
        },
        UiOpV2::Insert {
            parent: 1,
            child: 2,
            before: u32::MAX,
        },
        UiOpV2::Insert {
            parent: 0,
            child: 1,
            before: u32::MAX,
        },
        UiOpV2::SetBool {
            id: 1,
            prop: BoolProp::Scrollbar,
            value: false,
        },
    ]);
    tree.apply_v2(&bytes).expect("apply native <Scroll> ops");
    let (laid, painted) = tree.present(&mut fonts, &mut atlas, &icons);
    assert!(laid && painted);
    let scroll_box = tree.op_box(1).expect("scroll viewport laid out");
    let child_box = tree
        .op_box(2)
        .expect("child inside scroll document laid out");
    assert!(scroll_box[2] > 0.0 && scroll_box[3] > 0.0);
    assert!(child_box[3] > scroll_box[3]);
}

#[test]
fn wire_v2_roundtrip_all_op_variants() {
    let ops = vec![
        UiOpV2::Create {
            id: 1,
            tag: UiHostTag::View,
        },
        UiOpV2::CreateText {
            id: 2,
            text: "HP 100".into(),
        },
        UiOpV2::SetText {
            id: 2,
            text: "HP 99".into(),
        },
        UiOpV2::SetClass {
            id: 1,
            text: "flex gap-2".into(),
        },
        UiOpV2::SetStyle {
            id: 1,
            text: "opacity: 0.9".into(),
        },
        UiOpV2::SetContentClass {
            id: 1,
            text: "gap-4".into(),
        },
        UiOpV2::SetScalar {
            id: 1,
            prop: ScalarProp::ScaleX,
            value: 0.5,
        },
        UiOpV2::SetBool {
            id: 1,
            prop: BoolProp::Disabled,
            value: true,
        },
        UiOpV2::SetProp {
            id: 1,
            name: "role".into(),
            value: "button".into(),
        },
        UiOpV2::Listen {
            id: 1,
            event: og_api::wire::UiEventKind::Press,
            on: true,
        },
        UiOpV2::Insert {
            parent: 0,
            child: 1,
            before: u32::MAX,
        },
        UiOpV2::Remove {
            parent: 0,
            child: 1,
        },
        UiOpV2::Release { id: 2 },
        UiOpV2::Placeholder { id: 3 },
        UiOpV2::Strings {
            id: "ui.hud".into(),
        },
        UiOpV2::Refresh { begin: true },
        UiOpV2::SetPoints {
            id: 1,
            points: vec![[0.0, 0.0], [10.0, 20.0]],
        },
        UiOpV2::SetViewBox {
            id: 1,
            bounds: Some([0.0, 0.0, 100.0, 50.0]),
        },
    ];
    let bytes = encode_v2_ops(&ops);
    let decoded = decode_v2_ops(&bytes).expect("decode UiOpV2");
    assert_eq!(ops, decoded);
}
