//! Executable UI invariants derived from empirical GPU failure analysis.
//!
//! 1. `inv1_frame_content_inset`:
//!    - Live `Tree` layout test: a child inside a framed box with `p-0` stays
//!      strictly inside the frame's content safe area (`content_inset`).
//! 2. `inv2_silhouette_containment_fill_inset`:
//!    - Live `Tree` paint test: `Solid`/`Gradient` fills on a framed box are strictly
//!      inset inside the outer frame quad rect.
//! 3. `inv3_hollow_frames_emit_after_children_over_bezel`:
//!    - Live `Tree` paint test (both normal order and `z-10` stacking reorder):
//!      hollow frames (`!fill`, `FrameLayer::Over`) emit AFTER all child quads so children never bury the bezel.
//! 4. `r1_engine_frame_box_model_contracts`:
//!    - Nine-slice `content_inset`, `fill_inset`, `ThreeCenter` ornament, rounded-full clip.
//! 5. `inv7_scroll_flex_row_text_wraps_inside_viewport`
//! 6. `inv8_positive_z_child_escapes_over_frame_bezel`
//! 7. `inv9_direct_view_frame_prop_renders_without_pack_slot`
//! 8. `hud_text_wears_the_scene_halo_and_menu_text_does_not`

use og_api::wire::{UiCreateOp, UiHostTag, UiInsertOp, UiOp, UiTextOp};
use og_draw::glyphs::Atlas;
use og_draw::paint::PaintKind;
use og_text::fonts::Collection;
use og_ui::classes::{Classes, ClassesResolver, Env, nine_slice};
use og_ui::icons::IconAtlas;
use og_ui::pack::{FrameLayer, FrameMode, Layer, NineSlice, Pack};
use og_ui::tree::Tree;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .and_then(Path::parent)
        .expect("workspace root")
        .to_path_buf()
}

#[test]
fn inv1_frame_content_inset() {
    let mut failures = Vec::new();

    // Live Tree layout test proving framed element with `p-0` enforces content safe area.
    let pack = Pack::new(&[Layer::default_pack()]);
    let mut classes = Classes::from_compiled(&pack.compiled_theme(false));
    let mut imgs = BTreeMap::new();
    imgs.insert(
        "test-frame".into(),
        nine_slice(
            &NineSlice {
                src: "test-frame.png".into(),
                slice: [24.0, 32.0, 24.0, 32.0],
                width: Some([12.0, 20.0, 12.0, 20.0]),
                fill: false,
                tile: false,
                tint: false,
                size: Some([256, 128]),
                mode: FrameMode::Nine,
                layer: FrameLayer::Over,
                content_inset: [12.0, 20.0, 12.0, 20.0],
                fill_inset: [0.0; 4],
                center_width: None,
            },
            1,
        ),
    );
    classes.set_images(imgs);

    let mut tree = Tree::new();
    tree.resize(400.0, 200.0);
    tree.set_resolver(Box::new(ClassesResolver::new(
        classes,
        Env {
            window: [400.0, 200.0],
            ..Env::default()
        },
    )));
    tree.apply(&[
        UiOp::Create(UiCreateOp {
            id: 1,
            tag: UiHostTag::View,
        }),
        UiOp::SetClass(UiTextOp {
            id: 1,
            text: "w-[200px] h-[60px] p-0 nine-test-frame".into(),
        }),
        UiOp::Create(UiCreateOp {
            id: 2,
            tag: UiHostTag::View,
        }),
        UiOp::SetClass(UiTextOp {
            id: 2,
            text: "size-full bg-accent".into(),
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

    let mut fonts = Collection::new();
    let mut atlas = Atlas::default();
    let icons = IconAtlas::default();
    tree.present(&mut fonts, &mut atlas, &icons);

    let child_solid = tree
        .drawn
        .quads
        .iter()
        .find(|q| q.kind == PaintKind::Solid as u32)
        .expect("child solid quad");
    if child_solid.rect[0] < 19.5
        || child_solid.rect[1] < 11.5
        || child_solid.rect[2] > 160.5
        || child_solid.rect[3] > 36.5
    {
        failures.push(format!(
            "live Tree content_inset violation: child inside 200x60 framed box with width=[12,20,12,20] laid out at {:?} (expected inset [20, 12, 160, 36])",
            child_solid.rect
        ));
    }

    assert!(
        failures.is_empty(),
        "INV-1 failures ({}):\n  - {}",
        failures.len(),
        failures.join("\n  - ")
    );
}

#[test]
fn inv2_silhouette_containment_fill_inset() {
    let mut failures = Vec::new();

    // Live Tree paint test verifying Solid fill is strictly inset inside frame rect.
    let pack = Pack::new(&[Layer::default_pack()]);
    let mut classes = Classes::from_compiled(&pack.compiled_theme(false));
    let mut imgs = BTreeMap::new();
    imgs.insert(
        "carved-frame".into(),
        nine_slice(
            &NineSlice {
                src: "carved.png".into(),
                slice: [24.0, 24.0, 24.0, 24.0],
                width: Some([12.0, 12.0, 12.0, 12.0]),
                fill: false,
                tile: false,
                tint: false,
                size: Some([256, 256]),
                mode: FrameMode::Nine,
                layer: FrameLayer::Over,
                content_inset: [0.0; 4],
                fill_inset: [8.0, 12.0, 8.0, 12.0],
                center_width: None,
            },
            1,
        ),
    );
    classes.set_images(imgs);

    let mut tree = Tree::new();
    tree.resize(400.0, 200.0);
    tree.set_resolver(Box::new(ClassesResolver::new(
        classes,
        Env {
            window: [400.0, 200.0],
            ..Env::default()
        },
    )));
    tree.apply(&[
        UiOp::Create(UiCreateOp {
            id: 1,
            tag: UiHostTag::View,
        }),
        UiOp::SetClass(UiTextOp {
            id: 1,
            text: "w-[200px] h-[80px] bg-layer-2 nine-carved-frame".into(),
        }),
        UiOp::Insert(UiInsertOp {
            parent: 0,
            child: 1,
            before: u32::MAX,
        }),
    ])
    .unwrap();

    let mut fonts = Collection::new();
    let mut atlas = Atlas::default();
    let icons = IconAtlas::default();
    tree.present(&mut fonts, &mut atlas, &icons);

    let solid = tree
        .drawn
        .quads
        .iter()
        .find(|q| q.kind == PaintKind::Solid as u32)
        .expect("background solid quad");
    let frame = tree
        .drawn
        .quads
        .iter()
        .find(|q| q.kind == PaintKind::Image as u32)
        .expect("frame image quad");
    if solid.rect[0] <= frame.rect[0]
        || solid.rect[1] <= frame.rect[1]
        || solid.rect[2] >= frame.rect[2]
        || solid.rect[3] >= frame.rect[3]
    {
        failures.push(format!(
            "live Tree fill_inset violation: background Solid rect {:?} is not strictly inset inside frame rect {:?}",
            solid.rect, frame.rect
        ));
    }

    assert!(
        failures.is_empty(),
        "INV-2 failures ({}):\n  - {}",
        failures.len(),
        failures.join("\n  - ")
    );
}

#[test]
fn inv3_hollow_frames_emit_after_children_over_bezel() {
    let run_case = |with_z_reorder: bool| -> Result<(), String> {
        let pack = Pack::new(&[Layer::default_pack()]);
        let mut classes = Classes::from_compiled(&pack.compiled_theme(false));
        let mut imgs = BTreeMap::new();
        let bar_img = NineSlice {
            src: "bar.png".into(),
            slice: [16.0, 24.0, 16.0, 24.0],
            width: Some([6.0, 12.0, 6.0, 12.0]),
            fill: false,
            tile: false,
            tint: false,
            size: Some([512, 128]),
            mode: FrameMode::Nine,
            layer: FrameLayer::Over,
            content_inset: [0.0; 4],
            fill_inset: [0.0; 4],
            center_width: None,
        };
        imgs.insert("bar-frame".into(), nine_slice(&bar_img, 1));
        classes.set_images(imgs);

        let mut tree = Tree::new();
        tree.resize(400.0, 200.0);
        tree.set_resolver(Box::new(ClassesResolver::new(
            classes,
            Env {
                window: [400.0, 200.0],
                ..Env::default()
            },
        )));
        let mut ops = vec![
            UiOp::Create(UiCreateOp {
                id: 1,
                tag: UiHostTag::View,
            }),
            UiOp::SetClass(UiTextOp {
                id: 1,
                text: if with_z_reorder {
                    "relative z-10 w-[240px] h-[24px] bg-layer-1 nine-bar-frame".into()
                } else {
                    "relative w-[240px] h-[24px] bg-layer-1 nine-bar-frame".into()
                },
            }),
            UiOp::Create(UiCreateOp {
                id: 2,
                tag: UiHostTag::View,
            }),
            UiOp::SetClass(UiTextOp {
                id: 2,
                text: "w-[120px] h-full bg-accent".into(),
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
        ];
        if with_z_reorder {
            // Sibling with lower z-index forces `Stacking::reorder` (`self.changed == true`).
            ops.push(UiOp::Create(UiCreateOp {
                id: 3,
                tag: UiHostTag::View,
            }));
            ops.push(UiOp::SetClass(UiTextOp {
                id: 3,
                text: "relative z-0 w-[100px] h-[20px] bg-layer-2".into(),
            }));
            ops.push(UiOp::Insert(UiInsertOp {
                parent: 0,
                child: 3,
                before: u32::MAX,
            }));
        }
        tree.apply(&ops).unwrap();

        let mut fonts = Collection::new();
        let mut atlas = Atlas::default();
        let icons = IconAtlas::default();
        tree.present(&mut fonts, &mut atlas, &icons);

        // Identify the child fill quad (width ~120px) and the hollow bar-frame Image quad.
        let child_idx = tree
            .drawn
            .quads
            .iter()
            .position(|q| q.kind == PaintKind::Solid as u32 && (q.rect[2] - 120.0).abs() < 2.0)
            .ok_or_else(|| "missing child fill Solid quad".to_owned())?;
        let frame_idx = tree
            .drawn
            .quads
            .iter()
            .position(|q| q.kind == PaintKind::Image as u32)
            .ok_or_else(|| "missing hollow frame Image quad".to_owned())?;

        if frame_idx <= child_idx {
            return Err(format!(
                "z_reorder={with_z_reorder}: hollow bar-frame quad index ({frame_idx}) <= child fill quad index ({child_idx}); children bury hollow bezel!"
            ));
        }
        Ok(())
    };

    let mut failures = Vec::new();
    if let Err(e) = run_case(false) {
        failures.push(e);
    }
    if let Err(e) = run_case(true) {
        failures.push(e);
    }
    assert!(
        failures.is_empty(),
        "INV-3 failures:\n  - {}",
        failures.join("\n  - ")
    );
}

#[test]
fn r1_engine_frame_box_model_contracts() {
    let pack = Pack::new(&[Layer::default_pack()]);
    let mut classes = Classes::from_compiled(&pack.compiled_theme(false));
    let mut imgs = BTreeMap::new();
    imgs.insert(
        "box-frame".into(),
        nine_slice(
            &NineSlice {
                src: "box.png".into(),
                slice: [24.0, 32.0, 24.0, 32.0],
                width: Some([12.0, 20.0, 12.0, 20.0]),
                fill: false,
                tile: false,
                tint: false,
                size: Some([256, 128]),
                mode: FrameMode::Nine,
                layer: FrameLayer::Over,
                content_inset: [12.0, 20.0, 12.0, 20.0],
                fill_inset: [6.0, 10.0, 6.0, 10.0],
                center_width: None,
            },
            1,
        ),
    );
    imgs.insert(
        "divider".into(),
        nine_slice(
            &NineSlice {
                src: "divider.png".into(),
                slice: [0.0, 64.0, 0.0, 64.0],
                width: Some([0.0, 24.0, 0.0, 24.0]),
                fill: true,
                tile: false,
                tint: false,
                size: Some([512, 64]),
                mode: FrameMode::ThreeCenter,
                layer: FrameLayer::Under,
                content_inset: [0.0; 4],
                fill_inset: [0.0; 4],
                center_width: Some(96.0),
            },
            2,
        ),
    );
    classes.set_images(imgs);

    let mut tree = Tree::new();
    tree.resize(600.0, 400.0);
    tree.set_resolver(Box::new(ClassesResolver::new(
        classes,
        Env {
            window: [600.0, 400.0],
            ..Env::default()
        },
    )));
    tree.apply(&[
        // 1+2+4: Framed box with p-0, bg-layer-2, rarity border-2, and a child.
        UiOp::Create(UiCreateOp {
            id: 1,
            tag: UiHostTag::View,
        }),
        UiOp::SetClass(UiTextOp {
            id: 1,
            text: "w-[200px] h-[60px] p-0 bg-layer-2 border-2 border-accent nine-box-frame".into(),
        }),
        UiOp::Create(UiCreateOp {
            id: 2,
            tag: UiHostTag::View,
        }),
        UiOp::SetClass(UiTextOp {
            id: 2,
            text: "size-full bg-accent".into(),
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
        // 3: ThreeCenter divider (320x16 -> center medallion width = 96 * 16/64 = 24px).
        UiOp::Create(UiCreateOp {
            id: 3,
            tag: UiHostTag::View,
        }),
        UiOp::SetClass(UiTextOp {
            id: 3,
            text: "w-[320px] h-[16px] nine-divider".into(),
        }),
        UiOp::Insert(UiInsertOp {
            parent: 0,
            child: 3,
            before: u32::MAX,
        }),
        // 5: Rounded-full framed circular widget must clip frame image (`q.round != 0`).
        UiOp::Create(UiCreateOp {
            id: 4,
            tag: UiHostTag::View,
        }),
        UiOp::SetClass(UiTextOp {
            id: 4,
            text: "w-[64px] h-[64px] rounded-full nine-box-frame".into(),
        }),
        UiOp::Insert(UiInsertOp {
            parent: 0,
            child: 4,
            before: u32::MAX,
        }),
    ])
    .unwrap();

    let mut fonts = Collection::new();
    let mut atlas = Atlas::default();
    let icons = IconAtlas::default();
    tree.present(&mut fonts, &mut atlas, &icons);

    // Check (1) content_inset: child inside 200x60 framed box with border-2 and content_inset [12,20,12,20]
    // sits at x >= 20, y >= 12, w <= 160, h <= 36.
    let child_solid = tree
        .drawn
        .quads
        .iter()
        .find(|q| q.kind == PaintKind::Solid as u32 && q.rect[2] < 170.0)
        .expect("child solid quad");
    assert!(
        child_solid.rect[0] >= 19.5
            && child_solid.rect[1] >= 11.5
            && child_solid.rect[2] <= 160.5
            && child_solid.rect[3] <= 36.5,
        "content_inset failed: child rect = {:?}",
        child_solid.rect
    );

    // Check (2) fill_inset: parent background Solid is inset by [6, 10, 6, 10] -> [10, 6, 180, 48].
    let bg_solid = tree
        .drawn
        .quads
        .iter()
        .find(|q| q.kind == PaintKind::Solid as u32 && (q.rect[2] - 180.0).abs() < 1.0)
        .expect("inset background solid quad");
    assert!(
        (bg_solid.rect[0] - 10.0).abs() < 0.5
            && (bg_solid.rect[1] - 6.0).abs() < 0.5
            && (bg_solid.rect[3] - 48.0).abs() < 0.5,
        "fill_inset failed: bg rect = {:?}",
        bg_solid.rect
    );

    // Check (4) Border is NOT suppressed on framed box and draws on fill_rect.
    let border_quad = tree
        .drawn
        .quads
        .iter()
        .find(|q| q.kind == PaintKind::Border as u32)
        .expect("rarity/box border must still emit on framed element");
    assert!(
        (border_quad.rect[0] - 10.0).abs() < 0.5 && (border_quad.rect[2] - 180.0).abs() < 0.5,
        "border on framed box should align with fill_rect, got {:?}",
        border_quad.rect
    );

    // Check (3) ThreeCenter emits 5 quads with center medallion width = 96 * (16 / 64) = 24px.
    let divider_quads: Vec<_> = tree
        .drawn
        .quads
        .iter()
        .filter(|q| q.kind == PaintKind::Image as u32 && (q.rect[3] - 16.0).abs() < 0.5)
        .collect();
    assert_eq!(
        divider_quads.len(),
        5,
        "ThreeCenter divider must emit 5 quads, got {}",
        divider_quads.len()
    );
    assert!(
        (divider_quads[2].rect[2] - 24.0).abs() < 0.5,
        "ThreeCenter center medallion width must preserve aspect ratio (24px), got {:?}",
        divider_quads[2].rect
    );

    // Check (5) rounded-full framed circular widget clips its Image quad (`round != 0`).
    let circle_frame = tree
        .drawn
        .quads
        .iter()
        .find(|q| {
            q.kind == PaintKind::Image as u32
                && (q.rect[2] - 64.0).abs() < 0.5
                && (q.rect[3] - 64.0).abs() < 0.5
        })
        .expect("rounded-full frame image quad");
    assert_ne!(
        circle_frame.round, 0,
        "rounded-full framed widget must clip frame image to PaintRound"
    );
}

/// Regression invariant for `narrative-ui-journal.png` mid-word text clipping:
/// A `flex-row` card containing a fixed thumbnail and a `flex-1 min-w-0` text column
/// inside a vertical `<Scroll>` must clamp to the scroll viewport width and wrap long
/// prose onto multiple lines rather than expanding to unwrapped max-content width.
#[test]
fn inv7_scroll_flex_row_text_wraps_inside_viewport() {
    let pack = Pack::default_pack();
    let classes = Classes::from_compiled(&pack.compiled_theme(false));
    let mut tree = Tree::new();
    tree.resize(360.0, 240.0);
    tree.set_resolver(Box::new(ClassesResolver::new(
        classes,
        Env {
            window: [360.0, 240.0],
            ..Env::default()
        },
    )));
    tree.apply(&[
        // Case A: Vertical <Scroll> containing a flex-row card with fixed thumbnail + flex-1 min-w-0 prose.
        UiOp::Create(UiCreateOp {
            id: 1,
            tag: UiHostTag::Scroll,
        }),
        UiOp::SetClass(UiTextOp {
            id: 1,
            text: "w-[360px] h-[200px]".into(),
        }),
        UiOp::SetProp(og_api::wire::UiPropOp {
            id: 1,
            name: "contentClass".into(),
            value: "flex-col gap-y-2 p-3".into(),
        }),
        UiOp::Create(UiCreateOp {
            id: 2,
            tag: UiHostTag::View,
        }),
        UiOp::SetClass(UiTextOp {
            id: 2,
            text: "flex-row items-start gap-x-3 p-2.5".into(),
        }),
        UiOp::Create(UiCreateOp {
            id: 3,
            tag: UiHostTag::View,
        }),
        UiOp::SetClass(UiTextOp {
            id: 3,
            text: "size-11 shrink-0".into(),
        }),
        UiOp::Create(UiCreateOp {
            id: 4,
            tag: UiHostTag::View,
        }),
        UiOp::SetClass(UiTextOp {
            id: 4,
            text: "flex-1 min-w-0 flex-col".into(),
        }),
        UiOp::Create(UiCreateOp {
            id: 5,
            tag: UiHostTag::Text,
        }),
        UiOp::SetClass(UiTextOp {
            id: 5,
            text: "text-sm".into(),
        }),
        UiOp::CreateText(UiTextOp {
            id: 6,
            text: "Amber iron-gall ink dried less than an hour ago beside the vaulted cipher index in the study.".into(),
        }),
        UiOp::Insert(UiInsertOp { parent: 5, child: 6, before: u32::MAX }),
        UiOp::Insert(UiInsertOp { parent: 4, child: 5, before: u32::MAX }),
        UiOp::Insert(UiInsertOp { parent: 2, child: 3, before: u32::MAX }),
        UiOp::Insert(UiInsertOp { parent: 2, child: 4, before: u32::MAX }),
        UiOp::Insert(UiInsertOp { parent: 1, child: 2, before: u32::MAX }),
        UiOp::Insert(UiInsertOp { parent: 0, child: 1, before: u32::MAX }),
        // Case B: Non-scroll w-fit wrapper constrained inside a 360px container (isolates Taffy flexbox fit-content bug).
        UiOp::Create(UiCreateOp {
            id: 10,
            tag: UiHostTag::View,
        }),
        UiOp::SetClass(UiTextOp {
            id: 10,
            text: "w-[360px] flex-col".into(),
        }),
        UiOp::Create(UiCreateOp {
            id: 11,
            tag: UiHostTag::View,
        }),
        UiOp::SetClass(UiTextOp {
            id: 11,
            text: "w-fit min-w-full flex-col".into(),
        }),
        UiOp::Create(UiCreateOp {
            id: 12,
            tag: UiHostTag::View,
        }),
        UiOp::SetClass(UiTextOp {
            id: 12,
            text: "flex-row items-start gap-x-3 p-2.5".into(),
        }),
        UiOp::Create(UiCreateOp {
            id: 13,
            tag: UiHostTag::View,
        }),
        UiOp::SetClass(UiTextOp {
            id: 13,
            text: "size-11 shrink-0".into(),
        }),
        UiOp::Create(UiCreateOp {
            id: 14,
            tag: UiHostTag::View,
        }),
        UiOp::SetClass(UiTextOp {
            id: 14,
            text: "flex-1 min-w-0 flex-col".into(),
        }),
        UiOp::Create(UiCreateOp {
            id: 15,
            tag: UiHostTag::Text,
        }),
        UiOp::SetClass(UiTextOp {
            id: 15,
            text: "text-sm".into(),
        }),
        UiOp::CreateText(UiTextOp {
            id: 16,
            text: "Amber iron-gall ink dried less than an hour ago beside the vaulted cipher index in the study.".into(),
        }),
        UiOp::Insert(UiInsertOp { parent: 15, child: 16, before: u32::MAX }),
        UiOp::Insert(UiInsertOp { parent: 14, child: 15, before: u32::MAX }),
        UiOp::Insert(UiInsertOp { parent: 12, child: 13, before: u32::MAX }),
        UiOp::Insert(UiInsertOp { parent: 12, child: 14, before: u32::MAX }),
        UiOp::Insert(UiInsertOp { parent: 11, child: 12, before: u32::MAX }),
        UiOp::Insert(UiInsertOp { parent: 10, child: 11, before: u32::MAX }),
        UiOp::Insert(UiInsertOp { parent: 0, child: 10, before: u32::MAX }),
    ])
    .unwrap();

    let mut fonts = Collection::new();
    let font_path = repo_root().join("templates/styles/shared/InstrumentSans-Regular.ttf");
    let face = fonts
        .add(std::sync::Arc::new(
            std::fs::read(&font_path).expect("read test font"),
        ))
        .expect("register test font");
    let family = format!("\"{}\"", fonts.family_name(face).expect("font family"));
    fonts.set_generic(og_text::fonts::GenericFamily::SansSerif, &family);
    let mut atlas = Atlas::default();
    let icons = IconAtlas::default();
    tree.present(&mut fonts, &mut atlas, &icons);

    let card = tree.op_box(2).expect("card bounds");
    let text = tree.op_box(5).expect("text bounds");
    assert!(
        card[2] <= 360.0 + 0.5,
        "Case A: card inside 360px vertical Scroll overflowed viewport width: card={card:?}, text={text:?}"
    );
    assert!(
        text[3] > 32.0,
        "Case A: long prose inside flex-1 min-w-0 column did not wrap to multiple lines: card={card:?}, text={text:?}"
    );

    let fit_card = tree.op_box(12).expect("fit card bounds");
    let fit_text = tree.op_box(15).expect("fit text bounds");
    assert!(
        fit_card[2] <= 360.0 + 0.5,
        "Case B: w-fit flex-row card overflowed 360px container: card={fit_card:?}, text={fit_text:?}"
    );
    assert!(
        fit_text[3] > 32.0,
        "Case B: long prose inside w-fit flex-row did not wrap: card={fit_card:?}, text={fit_text:?}"
    );
}

/// A padded row that wraps, as wide as its content inside another box as wide as
/// its own, keeps its padding: its items stay on one line.
#[test]
fn a_nested_fit_content_row_keeps_its_padding() {
    let pack = Pack::default_pack();
    let mut tree = Tree::new();
    tree.resize(360.0, 240.0);
    tree.set_resolver(Box::new(ClassesResolver::new(
        Classes::from_compiled(&pack.compiled_theme(false)),
        Env {
            window: [360.0, 240.0],
            ..Env::default()
        },
    )));
    let nested = [
        (1, 0, "w-[360px] flex-col items-end"),
        (2, 1, "flex-col items-end"),
        (3, 2, "flex-row flex-wrap gap-x-5 px-4 py-1"),
        (4, 3, "w-[92px] h-8"),
        (5, 3, "w-[74px] h-8"),
    ];
    let ops: Vec<UiOp> = nested
        .into_iter()
        .flat_map(|(id, parent, class)| {
            [
                UiOp::Create(UiCreateOp {
                    id,
                    tag: UiHostTag::View,
                }),
                UiOp::SetClass(UiTextOp {
                    id,
                    text: class.into(),
                }),
                UiOp::Insert(UiInsertOp {
                    parent,
                    child: id,
                    before: u32::MAX,
                }),
            ]
        })
        .collect();
    tree.apply(&ops).unwrap();
    tree.present(
        &mut Collection::new(),
        &mut Atlas::default(),
        &IconAtlas::default(),
    );
    let row = tree.op_box(3).expect("row bounds");
    // 92 + 20 + 74, and 16 on each side.
    assert_eq!([row[2], row[3]], [218.0, 40.0], "row={row:?}");
}

/// A positive `z-index` descendant (e.g. a `z-10` nameplate or corner badge)
/// inside a framed element with `FrameLayer::Over` must escape above its
/// ancestor's bezel while normal `z-auto` children stay underneath the bezel:
/// `normal_child < over_frame < positive_z_child`.
#[test]
fn inv8_over_frame_allows_positive_z_child_escape() {
    let run_case = |with_z_reorder: bool| -> Result<(), String> {
        let pack = Pack::new(&[Layer::default_pack()]);
        let mut classes = Classes::from_compiled(&pack.compiled_theme(false));
        let mut imgs = BTreeMap::new();
        imgs.insert(
            "bezel".into(),
            nine_slice(
                &NineSlice {
                    src: "bezel.png".into(),
                    slice: [16.0; 4],
                    width: Some([10.0; 4]),
                    fill: false,
                    tile: false,
                    tint: false,
                    size: Some([256, 128]),
                    mode: FrameMode::Nine,
                    layer: FrameLayer::Over,
                    content_inset: [0.0; 4],
                    fill_inset: [0.0; 4],
                    center_width: None,
                },
                1,
            ),
        );
        classes.set_images(imgs);

        let mut tree = Tree::new();
        tree.resize(400.0, 200.0);
        tree.set_resolver(Box::new(ClassesResolver::new(
            classes,
            Env {
                window: [400.0, 200.0],
                ..Env::default()
            },
        )));
        let mut ops = vec![
            UiOp::Create(UiCreateOp {
                id: 1,
                tag: UiHostTag::View,
            }),
            UiOp::SetClass(UiTextOp {
                id: 1,
                text: "relative w-[240px] h-[80px] bg-layer-1 nine-bezel".into(),
            }),
        ];
        if with_z_reorder {
            // Put z-10 badge BEFORE normal child so Stacking::reorder must sort [1, normal, <over>, badge].
            ops.extend([
                UiOp::Create(UiCreateOp {
                    id: 2,
                    tag: UiHostTag::View,
                }),
                UiOp::SetClass(UiTextOp {
                    id: 2,
                    text: "relative z-10 w-[40px] h-[16px] bg-warn".into(),
                }),
                UiOp::Create(UiCreateOp {
                    id: 3,
                    tag: UiHostTag::View,
                }),
                UiOp::SetClass(UiTextOp {
                    id: 3,
                    text: "w-[120px] h-[20px] bg-accent".into(),
                }),
                UiOp::Insert(UiInsertOp {
                    parent: 1,
                    child: 2,
                    before: u32::MAX,
                }),
                UiOp::Insert(UiInsertOp {
                    parent: 1,
                    child: 3,
                    before: u32::MAX,
                }),
            ]);
        } else {
            // Put normal child BEFORE z-10 badge so structural order already matches paint order (self.changed == false).
            ops.extend([
                UiOp::Create(UiCreateOp {
                    id: 3,
                    tag: UiHostTag::View,
                }),
                UiOp::SetClass(UiTextOp {
                    id: 3,
                    text: "w-[120px] h-[20px] bg-accent".into(),
                }),
                UiOp::Create(UiCreateOp {
                    id: 2,
                    tag: UiHostTag::View,
                }),
                UiOp::SetClass(UiTextOp {
                    id: 2,
                    text: "relative z-10 w-[40px] h-[16px] bg-warn".into(),
                }),
                UiOp::Insert(UiInsertOp {
                    parent: 1,
                    child: 3,
                    before: u32::MAX,
                }),
                UiOp::Insert(UiInsertOp {
                    parent: 1,
                    child: 2,
                    before: u32::MAX,
                }),
            ]);
        }
        ops.push(UiOp::Insert(UiInsertOp {
            parent: 0,
            child: 1,
            before: u32::MAX,
        }));
        tree.apply(&ops).unwrap();

        let mut fonts = Collection::new();
        let mut atlas = Atlas::default();
        let icons = IconAtlas::default();
        tree.present(&mut fonts, &mut atlas, &icons);

        let normal_idx = tree
            .drawn
            .quads
            .iter()
            .position(|q| q.kind == PaintKind::Solid as u32 && (q.rect[2] - 120.0).abs() < 1.0)
            .ok_or_else(|| "missing normal child quad".to_owned())?;
        let first_frame_idx = tree
            .drawn
            .quads
            .iter()
            .position(|q| q.kind == PaintKind::Image as u32)
            .ok_or_else(|| "missing over frame quad".to_owned())?;
        let last_frame_idx = tree
            .drawn
            .quads
            .iter()
            .rposition(|q| q.kind == PaintKind::Image as u32)
            .ok_or_else(|| "missing over frame quad".to_owned())?;
        let badge_idx = tree
            .drawn
            .quads
            .iter()
            .position(|q| q.kind == PaintKind::Solid as u32 && (q.rect[2] - 40.0).abs() < 1.0)
            .ok_or_else(|| "missing z-10 badge quad".to_owned())?;

        if !(normal_idx < first_frame_idx && last_frame_idx < badge_idx) {
            return Err(format!(
                "z_reorder={with_z_reorder}: expected normal({normal_idx}) < over_frame({first_frame_idx}..={last_frame_idx}) < z10_badge({badge_idx})"
            ));
        }
        Ok(())
    };

    let mut failures = Vec::new();
    for reorder in [false, true] {
        if let Err(e) = run_case(reorder) {
            failures.push(e);
        }
    }
    assert!(
        failures.is_empty(),
        "INV-8 failures:\n  - {}",
        failures.join("\n  - ")
    );
}

/// Direct `<View frame={{ ... }} />` prop must emit 9-slice Image quads,
/// enforce `contentInset` on children, enforce `fillInset` on background Solid,
/// and respect `layer: "over"` vs `"under"` without any pack `nine-*` class.
#[test]
fn inv9_direct_view_frame_prop_emits_nine_slice_and_insets() {
    let pack = Pack::new(&[Layer::default_pack()]);
    let classes = Classes::from_compiled(&pack.compiled_theme(false));
    let mut tree = Tree::new();
    tree.resize(400.0, 200.0);
    tree.set_resolver(Box::new(ClassesResolver::new(
        classes,
        Env {
            window: [400.0, 200.0],
            ..Env::default()
        },
    )));
    tree.set_textures(Box::new(|h| {
        if (h - 7.0).abs() < 0.1 {
            (7, [256.0, 128.0])
        } else {
            (0, [0.0, 0.0])
        }
    }));
    tree.apply(&[
        UiOp::Create(UiCreateOp {
            id: 1,
            tag: UiHostTag::View,
        }),
        UiOp::SetClass(UiTextOp {
            id: 1,
            text: "w-[200px] h-[80px] p-0 bg-layer-2".into(),
        }),
        UiOp::SetProp(og_api::wire::UiPropOp {
            id: 1,
            name: "frame".into(),
            value: r#"{"src":7,"slice":[24,32,24,32],"width":[12,20,12,20],"fill":false,"contentInset":[12,20,12,20],"fillInset":[6,10,6,10]}"#.into(),
        }),
        UiOp::Create(UiCreateOp {
            id: 2,
            tag: UiHostTag::View,
        }),
        UiOp::SetClass(UiTextOp {
            id: 2,
            text: "size-full bg-accent".into(),
        }),
        UiOp::Insert(UiInsertOp { parent: 1, child: 2, before: u32::MAX }),
        UiOp::Insert(UiInsertOp { parent: 0, child: 1, before: u32::MAX }),
    ])
    .unwrap();

    let mut fonts = Collection::new();
    let mut atlas = Atlas::default();
    let icons = IconAtlas::default();
    tree.present(&mut fonts, &mut atlas, &icons);

    let frame_quads: Vec<_> = tree
        .drawn
        .quads
        .iter()
        .enumerate()
        .filter(|(_, q)| q.kind == PaintKind::Image as u32)
        .collect();
    assert_eq!(
        frame_quads.len(),
        1,
        "hollow 9-slice direct frame must emit 1 GPU nine-slice Image quad, got {}",
        frame_quads.len()
    );
    assert_eq!(
        frame_quads[0].1.b & og_draw::paint::IMAGE_FILL,
        0,
        "hollow direct frame (fill:false) must not set IMAGE_FILL flag"
    );

    let bg_solid = tree
        .drawn
        .quads
        .iter()
        .enumerate()
        .find(|(_, q)| q.kind == PaintKind::Solid as u32 && (q.rect[2] - 180.0).abs() < 1.0)
        .expect("fillInset background solid quad [10, 6, 180, 68]");
    assert!(
        (bg_solid.1.rect[0] - 10.0).abs() < 0.5 && (bg_solid.1.rect[1] - 6.0).abs() < 0.5,
        "fillInset failed: {:?}",
        bg_solid.1.rect
    );

    let child_solid = tree
        .drawn
        .quads
        .iter()
        .enumerate()
        .find(|(_, q)| q.kind == PaintKind::Solid as u32 && (q.rect[2] - 160.0).abs() < 1.0)
        .expect("contentInset child solid quad [20, 12, 160, 56]");
    assert!(
        (child_solid.1.rect[0] - 20.0).abs() < 0.5 && (child_solid.1.rect[1] - 12.0).abs() < 0.5,
        "contentInset failed: {:?}",
        child_solid.1.rect
    );
    assert!(
        frame_quads[0].0 > child_solid.0,
        "hollow direct frame (fill:false) must default to Over layer and emit after child ({} <= {})",
        frame_quads[0].0,
        child_solid.0
    );
}

#[test]
fn inv10_text_glyph_preserves_text_across_paragraph_composition() {
    let pack = Pack::new(&[Layer::default_pack()]);
    let classes = Classes::from_compiled(&pack.compiled_theme(false));
    let mut tree = Tree::new();
    tree.resize(400.0, 200.0);
    tree.set_resolver(Box::new(ClassesResolver::new(
        classes,
        Env {
            window: [400.0, 200.0],
            ..Env::default()
        },
    )));
    tree.apply(&[
        UiOp::Create(UiCreateOp {
            id: 1,
            tag: UiHostTag::View,
        }),
        UiOp::SetClass(UiTextOp {
            id: 1,
            text: "flex items-center justify-center px-2 py-1 text-sm text-white".into(),
        }),
        UiOp::Create(UiCreateOp {
            id: 2,
            tag: UiHostTag::Text,
        }),
        UiOp::SetClass(UiTextOp {
            id: 2,
            text: "leading-none text-current whitespace-nowrap".into(),
        }),
        UiOp::SetProp(og_api::wire::UiPropOp {
            id: 2,
            name: "glyph".into(),
            value: "confirm".into(),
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

    assert!(tree.glyphs_wanted(), "glyph prop must mark glyphs_wanted");
    tree.set_glyphs(&|action| (action == "confirm").then(|| ("Enter".to_owned(), 0)));

    let mut fonts = Collection::new();
    let font_path = repo_root().join("templates/styles/shared/InstrumentSans-Regular.ttf");
    let face = fonts
        .add(std::sync::Arc::new(
            std::fs::read(&font_path).expect("read test font"),
        ))
        .expect("register test font");
    let family = format!("\"{}\"", fonts.family_name(face).expect("font family"));
    fonts.set_generic(og_text::fonts::GenericFamily::SansSerif, &family);
    let mut atlas = Atlas::default();
    let icons = IconAtlas::default();
    tree.present(&mut fonts, &mut atlas, &icons);

    let text_box = tree.op_box(2).expect("glyph text bounds");
    assert!(
        text_box[2] > 10.0 && text_box[3] > 6.0,
        "text-mode <Text glyph> must keep non-zero layout bounds across compose_paras, got {:?}",
        text_box
    );
    let glyph_quads = tree
        .drawn
        .quads
        .iter()
        .filter(|q| q.kind == PaintKind::Raster as u32)
        .count();
    assert!(
        glyph_quads >= 5,
        "text-mode <Text glyph> ('Enter') must emit painted glyph quads, got {}",
        glyph_quads
    );
}

#[test]
fn a_glyph_text_shows_its_fallback_on_a_device_its_action_has_no_binding_on() {
    let mut tree = Tree::new();
    tree.resize(400.0, 200.0);
    let prop = |name: &str, value: &str| {
        UiOp::SetProp(og_api::wire::UiPropOp {
            id: 1,
            name: name.into(),
            value: value.into(),
        })
    };
    tree.apply(&[
        UiOp::Create(UiCreateOp {
            id: 1,
            tag: UiHostTag::Text,
        }),
        prop("glyph", "item1"),
        prop("glyphFallback", "1"),
        UiOp::Insert(UiInsertOp {
            parent: 0,
            child: 1,
            before: u32::MAX,
        }),
    ])
    .unwrap();
    let mut fonts = Collection::new();
    let font = repo_root().join("templates/styles/shared/InstrumentSans-Regular.ttf");
    fonts
        .add(std::sync::Arc::new(
            std::fs::read(&font).expect("read test font"),
        ))
        .expect("register test font");
    let (mut atlas, icons) = (Atlas::default(), IconAtlas::default());
    let mut text = |tree: &mut Tree| {
        tree.present(&mut fonts, &mut atlas, &icons);
        tree.dump_ops()
            .iter()
            .find(|n| n.id == 1)
            .map(|n| n.text.to_owned())
    };
    // A pad in use, the action bound only to a key.
    tree.set_glyphs(&|_| None);
    assert_eq!(text(&mut tree).as_deref(), Some("1"));
    // A device it is bound on.
    tree.set_glyphs(&|_| Some(("Y".to_owned(), 0)));
    assert_eq!(text(&mut tree).as_deref(), Some("Y"));
}

/// The glyph quads a root on `layer` draws for one line of text in `class`.
fn glyph_quads_on(layer: &str, class: &str) -> usize {
    hud_line(layer, class)
        .drawn
        .quads
        .iter()
        .filter(|q| q.kind == PaintKind::Raster as u32)
        .count()
}

/// A tree presenting one line of text in `class` under a root on `layer`.
fn hud_line(layer: &str, class: &str) -> Tree {
    let pack = Pack::new(&[Layer::default_pack()]);
    let classes = Classes::from_compiled(&pack.compiled_theme(false));
    let mut tree = Tree::new();
    tree.resize(400.0, 200.0);
    tree.set_resolver(Box::new(ClassesResolver::new(
        classes,
        Env {
            window: [400.0, 200.0],
            ..Env::default()
        },
    )));
    tree.apply(&[
        UiOp::Create(UiCreateOp {
            id: 1,
            tag: UiHostTag::View,
        }),
        UiOp::SetProp(og_api::wire::UiPropOp {
            id: 1,
            name: "layer".into(),
            value: layer.into(),
        }),
        UiOp::Create(UiCreateOp {
            id: 2,
            tag: UiHostTag::Text,
        }),
        UiOp::SetClass(UiTextOp {
            id: 2,
            text: class.into(),
        }),
        UiOp::CreateText(UiTextOp {
            id: 3,
            text: "Stamina".into(),
        }),
        UiOp::Insert(UiInsertOp {
            parent: 2,
            child: 3,
            before: u32::MAX,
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
    let mut fonts = Collection::new();
    let font_path = repo_root().join("templates/styles/shared/InstrumentSans-Regular.ttf");
    let face = fonts
        .add(std::sync::Arc::new(
            std::fs::read(&font_path).expect("read test font"),
        ))
        .expect("register test font");
    let family = format!("\"{}\"", fonts.family_name(face).expect("font family"));
    fonts.set_generic(og_text::fonts::GenericFamily::SansSerif, &family);
    let mut atlas = Atlas::default();
    let icons = IconAtlas::default();
    tree.present(&mut fonts, &mut atlas, &icons);
    tree
}

#[test]
fn hud_text_wears_the_scene_halo_and_menu_text_does_not() {
    let bare = glyph_quads_on("menu", "text-sm text-white");
    assert!(bare >= 7, "the line draws its glyphs, got {bare}");
    let hud = glyph_quads_on("hud", "text-sm text-white");
    assert!(
        hud > bare,
        "text on the hud layer draws its halo under its glyphs: {hud} quads against {bare} bare"
    );
    assert_eq!(
        glyph_quads_on("hud", "text-sm text-white text-shadow-none"),
        bare,
        "text-shadow-none takes the halo off"
    );
    assert_eq!(
        glyph_quads_on("hud", "text-sm text-white text-shadow-tag"),
        hud,
        "the halo is the theme's text-shadow-tag"
    );
}

#[test]
fn the_scene_halo_is_dark_under_coloured_ink_and_light_under_near_black() {
    use og_ui::record::{Shadow, TextShadows};
    let layer = Shadow {
        color: [0.0, 0.0, 0.0, 0.5],
        ..Shadow::default()
    };
    let halo = |ink: [f32; 3]| {
        TextShadows::color(
            &layer,
            nsh_tailwind::ShadowInk::ContrastCurrent,
            [ink[0], ink[1], ink[2], 1.0],
        )
    };
    // Linear RGB of white, red-600 (#dc2626), blue-700 (#1d4ed8) and zinc-900 (#18181b).
    assert_eq!(halo([1.0, 1.0, 1.0]), [0.0, 0.0, 0.0, 0.5]);
    assert_eq!(halo([0.716, 0.019, 0.019]), [0.0, 0.0, 0.0, 0.5]);
    assert_eq!(halo([0.012, 0.076, 0.687]), [0.0, 0.0, 0.0, 0.5]);
    assert_eq!(halo([0.009, 0.009, 0.011]), [1.0, 1.0, 1.0, 0.5]);
}

#[test]
fn an_unknown_layer_is_warned_of() {
    let mut tree = hud_line("menus", "text-sm text-white");
    let warnings = tree.take_warnings();
    assert!(
        warnings.iter().any(|w| w.contains("\"menus\"")),
        "the misspelt layer is named: {warnings:?}"
    );
    assert!(
        hud_line("menu", "text-sm text-white")
            .take_warnings()
            .is_empty()
    );
}

/// A picture that is kept draws its images fitted to the textures that came
/// since the tree was presented: a placeholder's square is not their shape.
#[test]
fn an_image_whose_texture_came_late_is_settled_to_its_proportions() {
    let pack = Pack::new(&[Layer::default_pack()]);
    let classes = Classes::from_compiled(&pack.compiled_theme(false));
    let mut tree = Tree::new();
    tree.resize(1000.0, 800.0);
    tree.set_resolver(Box::new(ClassesResolver::new(
        classes,
        Env {
            window: [1000.0, 800.0],
            ..Env::default()
        },
    )));
    let size = std::rc::Rc::new(std::cell::Cell::new([4.0; 2]));
    let read = size.clone();
    tree.set_textures(Box::new(move |h| (h as u32, read.get())));
    tree.apply(&[
        UiOp::Create(UiCreateOp {
            id: 1,
            tag: UiHostTag::Image,
        }),
        UiOp::SetClass(UiTextOp {
            id: 1,
            text: "object-contain w-[400px] h-[200px]".into(),
        }),
        UiOp::SetProp(og_api::wire::UiPropOp {
            id: 1,
            name: "src".into(),
            value: "7".into(),
        }),
        UiOp::Insert(UiInsertOp {
            parent: 0,
            child: 1,
            before: u32::MAX,
        }),
    ])
    .unwrap();
    let (mut fonts, mut atlas) = (Collection::new(), Atlas::default());
    let icons = IconAtlas::default();
    let drawn = |tree: &Tree| {
        let quads = &tree.drawn.quads;
        let image = quads.iter().find(|q| q.kind == PaintKind::Image as u32);
        image.unwrap().rect
    };
    tree.present(&mut fonts, &mut atlas, &icons);
    assert_eq!(drawn(&tree), [100.0, 0.0, 200.0, 200.0]);
    size.set([800.0, 200.0]);
    assert!(!tree.settle(false, &mut fonts, &mut atlas, &icons));
    assert!(tree.settle(true, &mut fonts, &mut atlas, &icons));
    assert_eq!(drawn(&tree), [0.0, 50.0, 400.0, 100.0]);
}

/// `break-keep`: Chinese breaks at its spaces and not between two letters, so a
/// label's least width is its longest run.
#[test]
fn break_keep_holds_chinese_together_between_its_spaces() {
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../templates/fonts/latin/assets/fonts/latin/NotoSans-Latin.ttf"
    );
    let mut fonts = Collection::new();
    let face = fonts
        .add(std::sync::Arc::new(std::fs::read(path).unwrap()))
        .unwrap();
    let family = format!("\"{}\"", fonts.family_name(face).unwrap());
    fonts.set_generic(og_text::fonts::GenericFamily::SansSerif, &family);
    fonts.set_fallback(None, &[face]);
    let mut lines = |class: &str, text: &str| {
        let mut tree = Tree::new();
        tree.resize(360.0, 240.0);
        tree.set_resolver(Box::new(ClassesResolver::new(
            Classes::from_compiled(&Pack::default_pack().compiled_theme(false)),
            Env {
                window: [360.0, 240.0],
                ..Env::default()
            },
        )));
        let mut b = crate::support::Batch::default();
        b.create(1, UiHostTag::View);
        b.class(1, "flex-col items-start w-[20px]");
        b.create(2, UiHostTag::Text);
        b.class(2, &format!("text-[20px] leading-[30px] {class}"));
        b.text(3, text);
        b.insert(2, 3);
        b.insert(1, 2);
        b.insert(0, 1);
        tree.apply(b.ops()).unwrap();
        tree.frame(&mut fonts, &mut Atlas::default(), &IconAtlas::default());
        let [_, top, _, bottom] = tree.dump_ops().iter().find(|n| n.id == 2).unwrap().bounds;
        ((bottom - top) / 30.0).round() as i32
    };
    assert_eq!(lines("", "第一波"), 3);
    assert_eq!(lines("break-keep", "第一波"), 1);
    assert_eq!(lines("break-keep", "第一波 开始"), 2);
}
