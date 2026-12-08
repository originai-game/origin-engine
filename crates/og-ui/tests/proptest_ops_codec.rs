//! Property-based tests for the `og-ui` binary `PatchOp` codec and direct
//! zero-string patch execution (`Tree::apply_patch_bytes` vs `Tree::apply`).
//!
//! Guards:
//! 1. Lossless round-trip of `encode_ops` -> `decode_ops` across all 18 opcodes,
//!    all 11 `ScalarProp` variants, and all 7 `BoolProp` variants.
//! 2. Differential equivalence: executing arbitrary sequences of `SetScalar` and
//!    `SetBool` patches via `Tree::apply_patch_bytes` produces bit-identical
//!    paint quads, transforms, accessibility facts, modal state, and layout
//!    compared to `Tree::apply` over `to_wire_op`.
//! 3. Panic-free `decode_ops` on arbitrary corrupted/truncated byte buffers.

use og_api::wire::{UiEventKind, UiHostTag};
use og_draw::glyphs::Atlas;
use og_text::fonts::Collection;
use og_ui::classes::{Classes, ClassesResolver, Env};
use og_ui::icons::IconAtlas;
use og_ui::ops_codec::{BoolProp, PatchOp, ScalarProp, decode_ops, encode_ops, to_wire_op};
use og_ui::pack::Pack;
use og_ui::tree::Tree;
use proptest::prelude::*;

fn arb_host_tag() -> impl Strategy<Value = UiHostTag> {
    prop_oneof![
        Just(UiHostTag::View),
        Just(UiHostTag::Text),
        Just(UiHostTag::Image),
        Just(UiHostTag::Scroll),
        Just(UiHostTag::Input),
        Just(UiHostTag::Icon),
        Just(UiHostTag::Line),
        Just(UiHostTag::Effect),
        Just(UiHostTag::Path),
    ]
}

fn arb_event_kind() -> impl Strategy<Value = UiEventKind> {
    prop_oneof![
        Just(UiEventKind::Press),
        Just(UiEventKind::Tap),
        Just(UiEventKind::PointerDown),
        Just(UiEventKind::PointerMove),
        Just(UiEventKind::PointerEnter),
        Just(UiEventKind::PointerLeave),
        Just(UiEventKind::PointerUp),
        Just(UiEventKind::Wheel),
        Just(UiEventKind::Focus),
        Just(UiEventKind::Blur),
        Just(UiEventKind::Key),
        Just(UiEventKind::Change),
        Just(UiEventKind::Action),
        Just(UiEventKind::LongPress),
        Just(UiEventKind::Hold),
        Just(UiEventKind::DragStart),
        Just(UiEventKind::DragMove),
        Just(UiEventKind::DragEnd),
        Just(UiEventKind::Drop),
        Just(UiEventKind::Pinch),
        Just(UiEventKind::Rotate),
        Just(UiEventKind::Swipe),
        Just(UiEventKind::ContextMenu),
        Just(UiEventKind::Scroll),
        Just(UiEventKind::Agent),
        Just(UiEventKind::Layout),
        Just(UiEventKind::Arrive),
        Just(UiEventKind::Cue),
    ]
}

fn arb_scalar_prop() -> impl Strategy<Value = ScalarProp> {
    prop_oneof![
        Just(ScalarProp::Opacity),
        Just(ScalarProp::ScaleX),
        Just(ScalarProp::ScaleY),
        Just(ScalarProp::TranslateX),
        Just(ScalarProp::TranslateY),
        Just(ScalarProp::RotateRad),
        Just(ScalarProp::Wipe),
        Just(ScalarProp::Hold),
        Just(ScalarProp::ScrollLeft),
        Just(ScalarProp::ScrollTop),
        Just(ScalarProp::Delay),
    ]
}

fn arb_bool_prop() -> impl Strategy<Value = BoolProp> {
    prop_oneof![
        Just(BoolProp::Disabled),
        Just(BoolProp::Selected),
        Just(BoolProp::Checked),
        Just(BoolProp::Expanded),
        Just(BoolProp::Busy),
        Just(BoolProp::Invalid),
        Just(BoolProp::Modal),
    ]
}

fn arb_finite_f32() -> impl Strategy<Value = f32> {
    (-1000.0_f32..1000.0_f32).prop_filter("finite", |v| v.is_finite())
}

fn arb_patch_op() -> impl Strategy<Value = PatchOp> {
    prop_oneof![
        (any::<u32>(), arb_host_tag()).prop_map(|(id, tag)| PatchOp::Create { id, tag }),
        (any::<u32>(), ".{0,24}").prop_map(|(id, text)| PatchOp::CreateText { id, text }),
        (any::<u32>(), ".{0,24}").prop_map(|(id, text)| PatchOp::SetText { id, text }),
        (any::<u32>(), ".{0,24}").prop_map(|(id, text)| PatchOp::SetClass { id, text }),
        (any::<u32>(), ".{0,24}").prop_map(|(id, text)| PatchOp::SetStyle { id, text }),
        (any::<u32>(), ".{0,24}").prop_map(|(id, text)| PatchOp::SetContentClass { id, text }),
        (any::<u32>(), arb_scalar_prop(), arb_finite_f32())
            .prop_map(|(id, prop, value)| PatchOp::SetScalar { id, prop, value }),
        (any::<u32>(), arb_bool_prop(), any::<bool>())
            .prop_map(|(id, prop, value)| PatchOp::SetBool { id, prop, value }),
        (any::<u32>(), "[a-zA-Z]{1,12}", ".{0,24}")
            .prop_map(|(id, name, value)| PatchOp::SetProp { id, name, value }),
        (any::<u32>(), arb_event_kind(), any::<bool>())
            .prop_map(|(id, event, on)| PatchOp::Listen { id, event, on }),
        (any::<u32>(), any::<u32>(), any::<u32>()).prop_map(|(parent, child, before)| {
            PatchOp::Insert {
                parent,
                child,
                before,
            }
        }),
        (any::<u32>(), any::<u32>()).prop_map(|(parent, child)| PatchOp::Remove { parent, child }),
        any::<u32>().prop_map(|id| PatchOp::Release { id }),
        any::<u32>().prop_map(|id| PatchOp::Placeholder { id }),
        ".{0,24}".prop_map(|id| PatchOp::Strings { id }),
        any::<bool>().prop_map(|begin| PatchOp::Refresh { begin }),
        (
            any::<u32>(),
            prop::collection::vec((arb_finite_f32(), arb_finite_f32()), 0..8)
        )
            .prop_map(|(id, pts)| PatchOp::SetPoints {
                id,
                points: pts.into_iter().map(|(x, y)| [x, y]).collect(),
            }),
        (
            any::<u32>(),
            prop::option::of((
                arb_finite_f32(),
                arb_finite_f32(),
                arb_finite_f32(),
                arb_finite_f32(),
            ))
        )
            .prop_map(|(id, bounds)| PatchOp::SetViewBox {
                id,
                bounds: bounds.map(|(x, y, w, h)| [x, y, w, h]),
            }),
    ]
}

/// Mounted tree fixture with a View (id 2), a Scroll container (id 3), and an Effect (id 4).
fn setup_tree() -> Tree {
    let pack = Pack::default_pack();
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
    let bootstrap = [
        PatchOp::Create {
            id: 1,
            tag: UiHostTag::View,
        },
        PatchOp::SetClass {
            id: 1,
            text: "flex flex-col gap-2 w-full h-full bg-layer-1".into(),
        },
        PatchOp::Insert {
            parent: 0,
            child: 1,
            before: u32::MAX,
        },
        PatchOp::Create {
            id: 2,
            tag: UiHostTag::View,
        },
        PatchOp::SetClass {
            id: 2,
            text: "w-48 h-12 bg-accent disabled:opacity-50".into(),
        },
        PatchOp::Insert {
            parent: 1,
            child: 2,
            before: u32::MAX,
        },
        PatchOp::Create {
            id: 3,
            tag: UiHostTag::Scroll,
        },
        PatchOp::SetClass {
            id: 3,
            text: "w-48 h-24".into(),
        },
        PatchOp::Insert {
            parent: 1,
            child: 3,
            before: u32::MAX,
        },
        PatchOp::Create {
            id: 4,
            tag: UiHostTag::Effect,
        },
        PatchOp::SetClass {
            id: 4,
            text: "w-24 h-24".into(),
        },
        PatchOp::Insert {
            parent: 1,
            child: 4,
            before: u32::MAX,
        },
    ];
    let bytes = encode_ops(&bootstrap);
    tree.apply_patch_bytes(&bytes).expect("bootstrap tree");
    tree
}

fn arb_diff_patch() -> impl Strategy<Value = PatchOp> {
    // Route each scalar/bool prop to an element that exercises it (View=2, Scroll=3, Effect=4).
    prop_oneof![
        (2u32..=4u32, arb_scalar_prop(), -200.0_f32..200.0_f32).prop_map(|(id, prop, raw)| {
            // Normalize -0.0 to 0.0 and keep values finite for string-format parity.
            let value = if raw == 0.0 { 0.0 } else { raw };
            PatchOp::SetScalar { id, prop, value }
        }),
        (2u32..=4u32, arb_bool_prop(), any::<bool>())
            .prop_map(|(id, prop, value)| PatchOp::SetBool { id, prop, value }),
    ]
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(128))]

    #[test]
    fn ops_codec_roundtrips_all_variants(ops in prop::collection::vec(arb_patch_op(), 0..32)) {
        let bytes = encode_ops(&ops);
        let decoded = decode_ops(&bytes).expect("encoded PatchOps must decode cleanly");
        prop_assert_eq!(ops, decoded);
    }

    #[test]
    fn binary_direct_patch_matches_wire_op_path(
        patches in prop::collection::vec(arb_diff_patch(), 1..20)
    ) {
        let mut tree_bin = setup_tree();
        let mut tree_wire = setup_tree();
        let mut fonts_bin = Collection::new();
        let mut fonts_wire = Collection::new();
        let mut atlas_bin = Atlas::default();
        let mut atlas_wire = Atlas::default();
        let icons = IconAtlas::default();

        // Establish initial laid-out frame on both trees.
        tree_bin.present(&mut fonts_bin, &mut atlas_bin, &icons);
        tree_wire.present(&mut fonts_wire, &mut atlas_wire, &icons);

        // Apply the same patch batch via binary direct path vs stringified UiOp wire path.
        let encoded = encode_ops(&patches);
        let wire_ops: Vec<_> = patches.into_iter().map(to_wire_op).collect();
        tree_bin.apply_patch_bytes(&encoded).expect("binary apply");
        tree_wire.apply(&wire_ops).expect("wire apply");

        tree_bin.present(&mut fonts_bin, &mut atlas_bin, &icons);
        tree_wire.present(&mut fonts_wire, &mut atlas_wire, &icons);

        prop_assert_eq!(tree_bin.has_modal(), tree_wire.has_modal());
        prop_assert_eq!(tree_bin.drawn.quads.len(), tree_wire.drawn.quads.len());
        prop_assert_eq!(&tree_bin.drawn.quads, &tree_wire.drawn.quads);
        prop_assert_eq!(&tree_bin.drawn.transforms, &tree_wire.drawn.transforms);
        prop_assert_eq!(&tree_bin.drawn.alphas, &tree_wire.drawn.alphas);
        prop_assert_eq!(&tree_bin.drawn.rounds, &tree_wire.drawn.rounds);

        let (a11y_bin, order_bin) = tree_bin.a11y_snapshot();
        let (a11y_wire, order_wire) = tree_wire.a11y_snapshot();
        prop_assert_eq!(order_bin, order_wire);
        prop_assert_eq!(a11y_bin.len(), a11y_wire.len());
        for (id, facts_bin) in &a11y_bin {
            let facts_wire = a11y_wire.get(id).expect("matching a11y node id");
            prop_assert_eq!(facts_bin, facts_wire);
        }
    }

    #[test]
    fn decode_ops_never_panics_on_arbitrary_bytes(
        bytes in prop::collection::vec(any::<u8>(), 0..256)
    ) {
        let _ = decode_ops(&bytes);
    }
}
