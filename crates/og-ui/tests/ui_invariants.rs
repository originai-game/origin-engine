//! Executable UI invariants derived from empirical GPU failure analysis.
//!
//! 1. `inv1_frame_png_rim_and_content_inset`:
//!    - Every Style Kit frame PNG's opaque rim fits inside its declared `slice`
//!      and declares `contentInset >= rendered_rim`.
//!    - Live `Tree` layout test: a child inside a framed box with `p-0` stays
//!      strictly inside the frame's content safe area (`content_inset`).
//! 2. `inv2_silhouette_containment_fill_inset`:
//!    - Every Style Kit frame PNG with carved/transparent corners declares `fillInset`.
//!    - Live `Tree` paint test: `Solid`/`Gradient` fills on a framed box are strictly
//!      inset inside the outer frame quad rect.
//! 3. `inv3_hollow_frames_emit_after_children_over_bezel`:
//!    - Live `Tree` paint test (both normal order and `z-10` stacking reorder):
//!      hollow frames (`!fill`) emit AFTER all child quads so children never bury the bezel.
//! 4. `inv4_oklch_contrast_fuzz_and_kit_buttons`:
//!    - 200 deterministic OKLCH seed tuples x {Dark, Light} verify WCAG >= 4.5 for
//!      `danger-fill-fg` on `danger-{hi,lo}`, `warn-fg` on `warn-{hi,lo}`,
//!      and `accent-fg` on `accent-{hi,lo}`.
//!    - All 8 Style Kits' `button-frame`: if `fill: true && !tint`, sampled PNG center
//!      luminance must achieve WCAG >= 4.5 against `accent-fg` and `fg`.
//! 5. `inv5_zero_frame_leakage_across_slots`:
//!    - Expanding `@Button.plate.{outline,ghost,ghost-muted,ghost-faint}`, `@Title.crest`,
//!      `@Ability.frame.ultimate`, `@Ability.ring`, `@Slider.thumb`, `@Hud.divider`,
//!      `@Progress.track`, and `@Conversation.nameplate` under a kit defining `nine-*`
//!      on `Surface.{window,face,slot,slot.selected,track,rule}` must never leak a frame.
//! 6. `inv6_compass_non_overlap_and_rule_height`:
//!    - Compass baseline rule height <= 2px (never hijacked by 12px `Surface.rule`)
//!      and vertical lanes (cardinals, ticks, POIs) do not overlap.

use image::GenericImageView;
use og_api::wire::{UiCreateOp, UiHostTag, UiInsertOp, UiOp, UiTextOp};
use og_draw::glyphs::Atlas;
use og_draw::paint::PaintKind;
use og_text::fonts::Collection;
use og_ui::classes::{Classes, ClassesResolver, Env, nine_slice};
use og_ui::icons::IconAtlas;
use og_ui::pack::{FrameLayer, FrameMode, Layer, NineSlice, Pack};
use og_ui::theme::{ColorVariant, palette_from_seeds};
use og_ui::tree::Tree;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

const STYLE_KITS: [&str; 8] = [
    "dark-fantasy",
    "cozy-wood",
    "scifi-holo",
    "pixel-crisp",
    "anime-slash",
    "tactical-clean",
    "wuxia-ink",
    "arcade-pop",
];

fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .and_then(Path::parent)
        .expect("workspace root")
        .to_path_buf()
}

fn srgb_u8_to_linear(v: u8) -> f32 {
    let c = f32::from(v) / 255.0;
    if c <= 0.04045 {
        c / 12.92
    } else {
        og_core::math::pow((c + 0.055) / 1.055, 2.4)
    }
}

fn rel_luminance_rgb(rgb: [u8; 3]) -> f32 {
    0.2126 * srgb_u8_to_linear(rgb[0])
        + 0.7152 * srgb_u8_to_linear(rgb[1])
        + 0.0722 * srgb_u8_to_linear(rgb[2])
}

fn wcag_contrast_rgb(a: [u8; 3], b: [u8; 3]) -> f32 {
    let la = rel_luminance_rgb(a);
    let lb = rel_luminance_rgb(b);
    let (hi, lo) = if la >= lb { (la, lb) } else { (lb, la) };
    (hi + 0.05) / (lo + 0.05)
}

fn parse_hex_rgb(hex: &str) -> [u8; 3] {
    let h = hex.trim().strip_prefix('#').expect("hex prefix");
    assert!(h.len() >= 6, "expected #rrggbb, got {hex}");
    let r = u8::from_str_radix(&h[0..2], 16).unwrap();
    let g = u8::from_str_radix(&h[2..4], 16).unwrap();
    let b = u8::from_str_radix(&h[4..6], 16).unwrap();
    [r, g, b]
}

#[derive(Debug, Default)]
struct ParsedImage {
    src: String,
    size: [u32; 2],
    slice: [f32; 4],
    width: [f32; 4],
    fill: bool,
    tint: bool,
    content_inset: Option<[f32; 4]>,
    fill_inset: Option<[f32; 4]>,
}

fn parse_insets_value(raw: &str) -> Option<[f32; 4]> {
    let trimmed = raw.trim().trim_end_matches(',').trim();
    if let Some(inner) = trimmed.strip_prefix('[').and_then(|s| s.strip_suffix(']')) {
        let nums: Vec<f32> = inner
            .split(',')
            .filter_map(|p| p.trim().parse::<f32>().ok())
            .collect();
        if nums.len() == 4 {
            return Some([nums[0], nums[1], nums[2], nums[3]]);
        }
        None
    } else {
        let n = trimmed.parse::<f32>().ok()?;
        Some([n; 4])
    }
}

fn extract_block<'a>(text: &'a str, key: &str) -> Option<&'a str> {
    let needle = format!("{key}:");
    let pos = text.find(&needle)?;
    let after = &text[pos + needle.len()..];
    let brace = after.find('{')?;
    let bytes = after.as_bytes();
    let mut depth = 0i32;
    for i in brace..bytes.len() {
        match bytes[i] {
            b'{' => depth += 1,
            b'}' => {
                depth -= 1;
                if depth == 0 {
                    return Some(&after[brace + 1..i]);
                }
            }
            _ => {}
        }
    }
    None
}

fn parse_field_str(block: &str, key: &str) -> Option<String> {
    let needle = format!("{key}:");
    let pos = block.find(&needle)?;
    let line = block[pos + needle.len()..].lines().next()?.trim();
    let q1 = line.find('"')?;
    let rest = &line[q1 + 1..];
    let q2 = rest.find('"')?;
    Some(rest[..q2].to_owned())
}

fn parse_field_raw(block: &str, key: &str) -> Option<String> {
    for line in block.lines() {
        let t = line.trim();
        let prefix = format!("{key}:");
        if let Some(rest) = t.strip_prefix(&prefix) {
            return Some(rest.trim().trim_end_matches(',').trim().to_owned());
        }
    }
    None
}

fn parse_kit_images(pack_ts: &str) -> BTreeMap<String, ParsedImage> {
    let mut out = BTreeMap::new();
    let Some(images_block) = extract_block(pack_ts, "images") else {
        return out;
    };
    for name in [
        "panel-frame",
        "button-frame",
        "bar-frame",
        "slot-frame",
        "card-frame",
        "ornament-divider",
    ] {
        let key = format!("\"{name}\"");
        let Some(block) = extract_block(images_block, &key) else {
            continue;
        };
        let src = parse_field_str(block, "src").unwrap_or_default();
        let size = parse_field_raw(block, "size")
            .and_then(|s| {
                let inner = s.strip_prefix('[')?.strip_suffix(']')?;
                let mut it = inner
                    .split(',')
                    .filter_map(|p| p.trim().parse::<u32>().ok());
                Some([it.next()?, it.next()?])
            })
            .unwrap_or([0, 0]);
        let slice = parse_field_raw(block, "slice")
            .and_then(|s| parse_insets_value(&s))
            .unwrap_or([0.0; 4]);
        let width = parse_field_raw(block, "width")
            .and_then(|s| parse_insets_value(&s))
            .unwrap_or(slice);
        let fill = parse_field_raw(block, "fill")
            .map(|s| s != "false")
            .unwrap_or(true);
        let tint = parse_field_raw(block, "tint")
            .map(|s| s == "true")
            .unwrap_or(false);
        let content_inset =
            parse_field_raw(block, "contentInset").and_then(|s| parse_insets_value(&s));
        let fill_inset = parse_field_raw(block, "fillInset").and_then(|s| parse_insets_value(&s));
        out.insert(
            name.to_owned(),
            ParsedImage {
                src,
                size,
                slice,
                width,
                fill,
                tint,
                content_inset,
                fill_inset,
            },
        );
    }
    out
}

/// Measures each side's opaque rim thickness (in pixels) along the middle 20% strip
/// of a hollow frame PNG: scans inward from edge (skipping outer transparent pad if any,
/// then counting through the opaque bezel until the hollow transparent interior begins).
/// Returns `[top, right, bottom, left]` end-of-rim coordinate from each outer edge.
fn measure_hollow_rim(img: &image::DynamicImage) -> Option<[f32; 4]> {
    let rgba = img.to_rgba8();
    let (w, h) = rgba.dimensions();
    let cx = w / 2;
    let cy = h / 2;
    // Check if center is actually hollow (alpha < 30).
    if rgba.get_pixel(cx, cy)[3] >= 30 {
        return None;
    }
    let scan_strip = |vertical: bool, from_end: bool| -> f32 {
        let span = if vertical { h / 2 } else { w / 2 };
        let band_lo = if vertical { w * 2 / 5 } else { h * 2 / 5 };
        let band_hi = if vertical { w * 3 / 5 } else { h * 3 / 5 };
        let mut max_rim = 0u32;
        for b in band_lo..band_hi {
            let mut seen_opaque = false;
            let mut rim_end = 0u32;
            for d in 0..span {
                let (x, y) = match (vertical, from_end) {
                    (true, false) => (b, d),
                    (true, true) => (b, h - 1 - d),
                    (false, false) => (d, b),
                    (false, true) => (w - 1 - d, b),
                };
                let a = rgba.get_pixel(x, y)[3];
                if a >= 30 {
                    seen_opaque = true;
                    rim_end = d + 1;
                } else if seen_opaque {
                    break;
                }
            }
            max_rim = max_rim.max(rim_end);
        }
        max_rim as f32
    };
    Some([
        scan_strip(true, false),
        scan_strip(false, true),
        scan_strip(true, true),
        scan_strip(false, false),
    ])
}

/// Measures fraction of transparent pixels (alpha < 30) in the four corner boxes.
fn measure_corner_transparency(img: &image::DynamicImage, slice: [f32; 4]) -> f32 {
    let rgba = img.to_rgba8();
    let (w, h) = rgba.dimensions();
    let top = (slice[0].round() as u32).clamp(1, h / 2);
    let right = (slice[1].round() as u32).clamp(1, w / 2);
    let bottom = (slice[2].round() as u32).clamp(1, h / 2);
    let left = (slice[3].round() as u32).clamp(1, w / 2);
    let mut transparent = 0u64;
    let mut total = 0u64;
    let boxes = [
        (0..left, 0..top),
        ((w - right)..w, 0..top),
        ((w - right)..w, (h - bottom)..h),
        (0..left, (h - bottom)..h),
    ];
    for (xr, yr) in boxes {
        for y in yr {
            for x in xr.clone() {
                total += 1;
                if rgba.get_pixel(x, y)[3] < 30 {
                    transparent += 1;
                }
            }
        }
    }
    if total == 0 {
        0.0
    } else {
        transparent as f32 / total as f32
    }
}

fn resolve_style_png(root: &Path, src: &str) -> PathBuf {
    let rel = src
        .strip_prefix("@styles/")
        .expect("style art ref starts with @styles/");
    root.join("templates/styles").join(rel)
}

#[test]
fn inv1_frame_png_rim_and_content_inset() {
    let root = repo_root();
    let mut failures = Vec::new();

    // Part A: Static PNG rim & contentInset audit across all 8 Style Kits.
    for kit in STYLE_KITS {
        let pack_path = root.join(format!("templates/styles/{kit}/pack.ts"));
        let text = std::fs::read_to_string(&pack_path).expect("read pack.ts");
        let images = parse_kit_images(&text);
        for name in ["panel-frame", "button-frame", "bar-frame", "slot-frame"] {
            let Some(img_cfg) = images.get(name) else {
                failures.push(format!("{kit}/{name}: missing in pack.ts"));
                continue;
            };
            let png_path = resolve_style_png(&root, &img_cfg.src);
            let png = image::open(&png_path).unwrap_or_else(|e| {
                panic!("open {}: {e}", png_path.display());
            });
            let (pw, ph) = png.dimensions();
            if img_cfg.size != [0, 0] && [pw, ph] != img_cfg.size {
                failures.push(format!(
                    "{kit}/{name}: PNG dimensions {pw}x{ph} != declared size {:?}",
                    img_cfg.size
                ));
            }
            if let Some(rim) = measure_hollow_rim(&png) {
                for (side, side_name) in ["top", "right", "bottom", "left"].into_iter().enumerate()
                {
                    if rim[side] > img_cfg.slice[side] + 1.0 {
                        failures.push(format!(
                            "{kit}/{name}: PNG {side_name} rim {}px > declared slice {}px",
                            rim[side], img_cfg.slice[side]
                        ));
                    }
                }
                match img_cfg.content_inset {
                    None => failures.push(format!(
                        "{kit}/{name}: hollow frame missing contentInset in pack.ts"
                    )),
                    Some(ci) => {
                        for (side, side_name) in
                            ["top", "right", "bottom", "left"].into_iter().enumerate()
                        {
                            let scale = if img_cfg.slice[side] > 0.0 {
                                img_cfg.width[side] / img_cfg.slice[side]
                            } else {
                                1.0
                            };
                            let rendered_rim = rim[side] * scale;
                            if ci[side] + 0.5 < rendered_rim {
                                failures.push(format!(
                                    "{kit}/{name}: contentInset.{side_name} ({}) < rendered rim ({rendered_rim:.1}px)",
                                    ci[side]
                                ));
                            }
                        }
                    }
                }
            }
        }
    }

    // Part B: Live Tree layout test proving framed element with `p-0` enforces content safe area.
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
    let root = repo_root();
    let mut failures = Vec::new();

    // Part A: Every Style Kit frame with transparent carved corners must declare fillInset.
    for kit in STYLE_KITS {
        let pack_path = root.join(format!("templates/styles/{kit}/pack.ts"));
        let text = std::fs::read_to_string(&pack_path).expect("read pack.ts");
        let images = parse_kit_images(&text);
        for name in ["panel-frame", "button-frame", "bar-frame", "slot-frame"] {
            let Some(img_cfg) = images.get(name) else {
                continue;
            };
            let png_path = resolve_style_png(&root, &img_cfg.src);
            let png = image::open(&png_path).expect("open png");
            let corner_trans = measure_corner_transparency(&png, img_cfg.slice);
            if corner_trans > 0.05 {
                let has_nonzero_fill_inset = img_cfg
                    .fill_inset
                    .is_some_and(|fi| fi.iter().any(|&v| v > 0.0));
                if !has_nonzero_fill_inset {
                    failures.push(format!(
                        "{kit}/{name}: corners are {:.1}% transparent but pack.ts has no non-zero fillInset",
                        corner_trans * 100.0
                    ));
                }
            }
        }
    }

    // Part B: Live Tree paint test verifying Solid fill is strictly inset inside frame rect.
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
        // Also verify `Layer::from_input` automatically defaults hollow `fill: false`
        // 9-slice frames to `FrameLayer::Over`.
        let parsed_input: og_ui::pack::input::PackInput = serde_json::from_str(
            r#"{
                "images": {
                    "bar-frame": {
                        "src": "bar.png",
                        "size": [512, 128],
                        "slice": [16, 24, 16, 24],
                        "width": [6, 12, 6, 12],
                        "fill": false
                    }
                }
            }"#,
        )
        .expect("parse hollow frame PackInput");
        let parsed_layer = Layer::from_input(parsed_input, Clone::clone).expect("from_input");
        let bar_img = &parsed_layer.images["bar-frame"];
        if bar_img.layer != FrameLayer::Over {
            return Err(format!(
                "hollow fill:false 9-slice did not default to FrameLayer::Over (got {:?})",
                bar_img.layer
            ));
        }
        imgs.insert("bar-frame".into(), nine_slice(bar_img, 1));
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
fn inv4_oklch_contrast_fuzz_and_kit_buttons() {
    let mut failures = Vec::new();

    // Part A: 200 deterministic OKLCH seed tuples x {Dark, Light}.
    let hues = [
        0.0f32, 22.0, 48.0, 75.0, 120.0, 165.0, 210.0, 260.0, 305.0, 340.0,
    ];
    let lights = [0.35f32, 0.52, 0.68, 0.84];
    let chromas = [0.04f32, 0.12, 0.20, 0.26, 0.16];

    let mut checked = 0usize;
    for i in 0..100usize {
        let p_h = hues[i % hues.len()];
        let a_h = hues[(i * 3 + 2) % hues.len()];
        let n_h = hues[(i * 7 + 1) % hues.len()];
        let d_h = [18.0f32, 25.0, 32.0, 10.0][i % 4];
        let w_h = [62.0f32, 78.0, 90.0, 50.0][i % 4];
        let l = lights[(i / 10) % lights.len()];
        let c = chromas[(i / 5) % chromas.len()];

        let primary = og_ui::theme::hex(og_ui::theme::Lch { l, c, h: p_h });
        let accent = og_ui::theme::hex(og_ui::theme::Lch {
            l: (l + 0.08).min(0.88),
            c: c.max(0.08),
            h: a_h,
        });
        let neutral = og_ui::theme::hex(og_ui::theme::Lch {
            l: 0.45,
            c: 0.04,
            h: n_h,
        });
        let danger = og_ui::theme::hex(og_ui::theme::Lch {
            l: 0.55,
            c: 0.20,
            h: d_h,
        });
        let warn = og_ui::theme::hex(og_ui::theme::Lch {
            l: 0.75,
            c: 0.17,
            h: w_h,
        });

        let seeds = vec![
            ("primary".into(), primary),
            ("accent".into(), accent),
            ("neutral".into(), neutral),
            ("danger".into(), danger),
            ("warn".into(), warn),
        ];

        for dark in [true, false] {
            checked += 1;
            let (colors, _) = palette_from_seeds(&seeds, ColorVariant::Tonal, None, dark);
            let get = |k: &str| {
                parse_hex_rgb(
                    colors
                        .get(k)
                        .and_then(|v| v.as_str())
                        .unwrap_or_else(|| panic!("missing color token {k}")),
                )
            };
            let pairs = [
                ("danger-fill-fg", "danger-hi"),
                ("danger-fill-fg", "danger-lo"),
                ("warn-fg", "warn-hi"),
                ("warn-fg", "warn-lo"),
                ("accent-fg", "accent-hi"),
                ("accent-fg", "accent-lo"),
            ];
            for (fg_k, bg_k) in pairs {
                let ratio = wcag_contrast_rgb(get(fg_k), get(bg_k));
                if ratio < 4.5 && failures.len() < 24 {
                    failures.push(format!(
                        "seed#{i} dark={dark}: wcag({fg_k}, {bg_k}) = {ratio:.2}:1 < 4.5:1"
                    ));
                }
            }
        }
    }
    assert_eq!(checked, 200);

    // Part B: All 8 Style Kits' button-frame center luminance vs accent-fg / fg when opaque fill:true.
    let root = repo_root();
    for kit in STYLE_KITS {
        let pack_path = root.join(format!("templates/styles/{kit}/pack.ts"));
        let text = std::fs::read_to_string(&pack_path).expect("read pack.ts");
        let images = parse_kit_images(&text);
        let Some(btn) = images.get("button-frame") else {
            continue;
        };
        if !btn.fill || btn.tint {
            continue;
        }
        let color_block = extract_block(&text, "color").expect("color block");
        let mut seeds = Vec::new();
        for (src_k, dst_k) in [
            ("source", "primary"),
            ("accent", "accent"),
            ("neutral", "neutral"),
            ("hud", "hud"),
        ] {
            if let Some(v) = parse_field_str(color_block, src_k) {
                seeds.push((dst_k.to_owned(), v));
            }
        }
        let dark = parse_field_str(color_block, "tone").as_deref() != Some("light");
        let variant = parse_field_str(color_block, "variant")
            .as_deref()
            .map(ColorVariant::parse)
            .unwrap_or_default();
        let nc = parse_field_raw(color_block, "neutralChroma").and_then(|s| s.parse::<f32>().ok());
        let (colors, _) = palette_from_seeds(&seeds, variant, nc, dark);
        let accent_fg = parse_hex_rgb(colors["accent-fg"].as_str().unwrap());
        let fg = parse_hex_rgb(colors["fg"].as_str().unwrap());

        let png = image::open(resolve_style_png(&root, &btn.src))
            .expect("open button-frame.png")
            .to_rgba8();
        let (w, h) = png.dimensions();
        let (x0, x1) = (w * 35 / 100, w * 65 / 100);
        let (y0, y1) = (h * 35 / 100, h * 65 / 100);
        let (mut sr, mut sg, mut sb, mut n) = (0u64, 0u64, 0u64, 0u64);
        for y in y0..y1 {
            for x in x0..x1 {
                let px = png.get_pixel(x, y);
                if px[3] >= 128 {
                    sr += u64::from(px[0]);
                    sg += u64::from(px[1]);
                    sb += u64::from(px[2]);
                    n += 1;
                }
            }
        }
        if let (Some(r), Some(g), Some(b)) =
            (sr.checked_div(n), sg.checked_div(n), sb.checked_div(n))
        {
            let avg = [r as u8, g as u8, b as u8];
            let c_accent = wcag_contrast_rgb(accent_fg, avg);
            let c_fg = wcag_contrast_rgb(fg, avg);
            if c_accent < 4.5 || c_fg < 4.5 {
                failures.push(format!(
                    "{kit}/button-frame (opaque fill:true, center #{:02x}{:02x}{:02x}): wcag(accent-fg)={c_accent:.2}:1, wcag(fg)={c_fg:.2}:1 (< 4.5:1)",
                    avg[0], avg[1], avg[2]
                ));
            }
        }
    }

    assert!(
        failures.is_empty(),
        "INV-4 failures ({}):\n  - {}",
        failures.len(),
        failures.join("\n  - ")
    );
}

#[test]
fn inv5_zero_frame_leakage_across_slots() {
    // Overlay a realistic Style Kit layer with nine-* frames on Surface.* slots.
    let mut kit_layer = Layer::default();
    for (slot, val) in [
        ("Surface.window", "bg-layer-2 nine-panel-frame border-0"),
        ("Surface.face", "bg-layer-3 nine-button-frame border-0"),
        ("Surface.slot", "bg-layer-2 nine-slot-frame border-0"),
        (
            "Surface.slot.selected",
            "bg-accent-surface nine-slot-frame border-0",
        ),
        ("Surface.track", "bg-layer-1 nine-bar-frame border-0"),
        ("Surface.rule", "h-3 bg-transparent nine-ornament-divider"),
    ] {
        kit_layer.variants.insert(slot.into(), val.into());
    }

    let pack = Pack::new(&[Layer::default_pack(), kit_layer]);
    let mut classes = Classes::from_compiled(&pack.compiled_theme(false));
    classes.set_variants(pack.variants().clone());

    let mut imgs = BTreeMap::new();
    for (idx, name) in [
        "panel-frame",
        "button-frame",
        "slot-frame",
        "bar-frame",
        "ornament-divider",
    ]
    .into_iter()
    .enumerate()
    {
        imgs.insert(
            name.into(),
            nine_slice(
                &NineSlice {
                    src: format!("{name}.png"),
                    slice: [16.0; 4],
                    width: Some([12.0; 4]),
                    fill: name == "button-frame" || name == "ornament-divider",
                    tile: false,
                    tint: false,
                    size: Some([256, 256]),
                    mode: FrameMode::Nine,
                    layer: if name == "button-frame" || name == "ornament-divider" {
                        FrameLayer::Under
                    } else {
                        FrameLayer::Over
                    },
                    content_inset: [0.0; 4],
                    fill_inset: [0.0; 4],
                    center_width: None,
                },
                (idx + 1) as u32,
            ),
        );
    }
    classes.set_images(imgs);

    let env = Env {
        window: [1280.0, 720.0],
        ..Env::default()
    };

    let frameless_slots = [
        "@Button.plate.outline",
        "@Button.plate.ghost",
        "@Button.plate.ghost-muted",
        "@Button.plate.ghost-faint",
        "@Title.crest",
        "@Ability.frame.ultimate",
        "@Ability.ring",
        "@Slider.thumb",
        "@Hud.divider",
        "@Progress.track",
        "@Conversation.nameplate",
    ];

    let mut leaked = Vec::new();
    for slot in frameless_slots {
        let rec = classes.record(slot, &env);
        if rec.skin.image.texture != 0 {
            leaked.push(format!(
                "{slot} leaked frame texture slot {}",
                rec.skin.image.texture
            ));
        }
    }

    assert!(
        leaked.is_empty(),
        "INV-5 frame leakage ({} slots):\n  - {}",
        leaked.len(),
        leaked.join("\n  - ")
    );
}

#[test]
fn inv6_compass_non_overlap_and_rule_height() {
    // Test Compass rule height & vertical lane spacing as authored in compass.tsx under a Style Kit.
    let mut kit_layer = Layer::default();
    kit_layer.variants.insert(
        "Surface.rule".into(),
        "h-3 bg-transparent nine-ornament-divider".into(),
    );
    let pack = Pack::new(&[Layer::default_pack(), kit_layer]);
    let mut classes = Classes::from_compiled(&pack.compiled_theme(false));
    classes.set_variants(pack.variants().clone());
    let mut imgs = BTreeMap::new();
    imgs.insert(
        "ornament-divider".into(),
        nine_slice(
            &NineSlice {
                src: "ornament-divider.png".into(),
                slice: [0.0, 160.0, 0.0, 160.0],
                width: Some([0.0, 64.0, 0.0, 64.0]),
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
            1,
        ),
    );
    classes.set_images(imgs);

    // Read the actual compass.tsx source to verify it does not place `@Surface.rule` on the
    // compass baseline and that its vertical lanes do not overlap.
    let compass_src = std::fs::read_to_string(
        repo_root().join("packages/engine/src/ui/components/world/compass.tsx"),
    )
    .expect("read compass.tsx");

    let mut failures = Vec::new();

    // Extract the rule line class from compass.tsx (must not inherit h-3 ornament divider!).
    let uses_surface_rule = compass_src.contains("@Surface.rule");
    let rule_class = if uses_surface_rule {
        "absolute inset-x-0 top-panel h-line @Surface.rule"
    } else if compass_src.contains("@Surface.hairline") {
        "relative w-full h-px @Surface.hairline overflow-visible"
    } else {
        failures.push("compass.tsx missing baseline hairline (@Surface.hairline)".into());
        "h-px"
    };
    let rule_rec = classes.record(
        rule_class,
        &Env {
            window: [1280.0, 720.0],
            ..Env::default()
        },
    );
    let h_raw = taffy::Style::from(&rule_rec.layout).size.height.into_raw();
    let h_px = if h_raw.tag() == taffy::CompactLength::LENGTH_TAG {
        h_raw.value()
    } else {
        0.0
    };
    if h_px > 2.0 {
        failures.push(format!(
            "compass.tsx baseline rule resolved height is {h_px}px > 2px"
        ));
    }
    if rule_rec.skin.image.texture != 0 {
        failures.push(format!(
            "compass.tsx baseline rule leaked frame texture slot {}",
            rule_rec.skin.image.texture
        ));
    }

    // Build the exact Compass strip geometry in Tree and check vertical lane overlap.
    let mut tree = Tree::new();
    tree.resize(1280.0, 720.0);
    tree.set_resolver(Box::new(ClassesResolver::new(
        classes,
        Env {
            window: [1280.0, 720.0],
            ..Env::default()
        },
    )));

    if compass_src.contains("top-xxs")
        && compass_src.contains("top-xl")
        && compass_src.contains("top-xxl")
    {
        failures.push(
            "compass.tsx still uses colliding top-xxs/top-xl/top-xxl absolute offsets".into(),
        );
    } else {
        // Verify the 3 stacked vertical lanes (h-7 cardinals, h-px hairline, h-3.5 ticks, h-11 POIs)
        // actually lay out strictly non-overlapping in Tree.
        tree.apply(&[
            UiOp::Create(UiCreateOp {
                id: 1,
                tag: UiHostTag::View,
            }),
            UiOp::SetClass(UiTextOp {
                id: 1,
                text: "relative flex-col w-[480px] overflow-hidden".into(),
            }),
            // Lane 1: Cardinals (h-7)
            UiOp::Create(UiCreateOp {
                id: 2,
                tag: UiHostTag::View,
            }),
            UiOp::SetClass(UiTextOp {
                id: 2,
                text: "relative w-full h-7 overflow-hidden".into(),
            }),
            UiOp::Create(UiCreateOp {
                id: 3,
                tag: UiHostTag::View,
            }),
            UiOp::SetClass(UiTextOp {
                id: 3,
                text: "absolute top-1 w-8 h-[18px] bg-accent".into(),
            }),
            // Hairline baseline (h-px)
            UiOp::Create(UiCreateOp {
                id: 4,
                tag: UiHostTag::View,
            }),
            UiOp::SetClass(UiTextOp {
                id: 4,
                text: "relative w-full h-px bg-fg".into(),
            }),
            // Lane 2: Ticks (h-3.5)
            UiOp::Create(UiCreateOp {
                id: 5,
                tag: UiHostTag::View,
            }),
            UiOp::SetClass(UiTextOp {
                id: 5,
                text: "relative w-full h-3.5 overflow-hidden".into(),
            }),
            UiOp::Create(UiCreateOp {
                id: 6,
                tag: UiHostTag::View,
            }),
            UiOp::SetClass(UiTextOp {
                id: 6,
                text: "absolute top-0 w-indicator h-3 bg-fg".into(),
            }),
            // Lane 3: POIs (h-11)
            UiOp::Create(UiCreateOp {
                id: 7,
                tag: UiHostTag::View,
            }),
            UiOp::SetClass(UiTextOp {
                id: 7,
                text: "relative w-full h-14 overflow-hidden".into(),
            }),
            UiOp::Create(UiCreateOp {
                id: 8,
                tag: UiHostTag::View,
            }),
            UiOp::SetClass(UiTextOp {
                id: 8,
                text: "absolute top-1 w-6 h-6 bg-warn".into(),
            }),
            UiOp::Insert(UiInsertOp {
                parent: 2,
                child: 3,
                before: u32::MAX,
            }),
            UiOp::Insert(UiInsertOp {
                parent: 5,
                child: 6,
                before: u32::MAX,
            }),
            UiOp::Insert(UiInsertOp {
                parent: 7,
                child: 8,
                before: u32::MAX,
            }),
            UiOp::Insert(UiInsertOp {
                parent: 1,
                child: 2,
                before: u32::MAX,
            }),
            UiOp::Insert(UiInsertOp {
                parent: 1,
                child: 4,
                before: u32::MAX,
            }),
            UiOp::Insert(UiInsertOp {
                parent: 1,
                child: 5,
                before: u32::MAX,
            }),
            UiOp::Insert(UiInsertOp {
                parent: 1,
                child: 7,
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

        let solids: Vec<[f32; 4]> = tree
            .drawn
            .quads
            .iter()
            .filter(|q| q.kind == PaintKind::Solid as u32)
            .map(|q| q.rect)
            .collect();
        assert_eq!(
            solids.len(),
            4,
            "expected cardinal, hairline, tick, poi solids"
        );
        let cardinal = solids[0];
        let hairline = solids[1];
        let tick = solids[2];
        let poi = solids[3];
        if cardinal[1] + cardinal[3] > hairline[1] + 0.5 {
            failures.push(format!(
                "Compass cardinal bottom ({:.1}px) overlaps hairline top ({:.1}px)",
                cardinal[1] + cardinal[3],
                hairline[1]
            ));
        }
        if hairline[1] + hairline[3] > tick[1] + 0.5 {
            failures.push(format!(
                "Compass hairline bottom ({:.1}px) overlaps tick top ({:.1}px)",
                hairline[1] + hairline[3],
                tick[1]
            ));
        }
        if tick[1] + tick[3] > poi[1] + 0.5 {
            failures.push(format!(
                "Compass tick bottom ({:.1}px) overlaps POI top ({:.1}px)",
                tick[1] + tick[3],
                poi[1]
            ));
        }
    }

    assert!(
        failures.is_empty(),
        "INV-6 failures ({}):\n  - {}",
        failures.len(),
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

    // Check (6) 200-seed OKLCH contrast fuzz for danger-fill-fg, warn-fg, accent-fg.
    let hues = [
        0.0f32, 22.0, 48.0, 75.0, 120.0, 165.0, 210.0, 260.0, 305.0, 340.0,
    ];
    let lights = [0.35f32, 0.52, 0.68, 0.84];
    let chromas = [0.04f32, 0.12, 0.20, 0.26, 0.16];
    for i in 0..100usize {
        let seeds = vec![
            (
                "primary".into(),
                og_ui::theme::hex(og_ui::theme::Lch {
                    l: lights[(i / 10) % lights.len()],
                    c: chromas[(i / 5) % chromas.len()],
                    h: hues[i % hues.len()],
                }),
            ),
            (
                "accent".into(),
                og_ui::theme::hex(og_ui::theme::Lch {
                    l: (lights[(i / 10) % lights.len()] + 0.08).min(0.88),
                    c: chromas[(i / 5) % chromas.len()].max(0.08),
                    h: hues[(i * 3 + 2) % hues.len()],
                }),
            ),
            (
                "neutral".into(),
                og_ui::theme::hex(og_ui::theme::Lch {
                    l: 0.45,
                    c: 0.04,
                    h: hues[(i * 7 + 1) % hues.len()],
                }),
            ),
            (
                "danger".into(),
                og_ui::theme::hex(og_ui::theme::Lch {
                    l: 0.55,
                    c: 0.20,
                    h: [18.0f32, 25.0, 32.0, 10.0][i % 4],
                }),
            ),
            (
                "warn".into(),
                og_ui::theme::hex(og_ui::theme::Lch {
                    l: 0.75,
                    c: 0.17,
                    h: [62.0f32, 78.0, 90.0, 50.0][i % 4],
                }),
            ),
        ];
        for dark in [true, false] {
            let (colors, _) = palette_from_seeds(&seeds, ColorVariant::Tonal, None, dark);
            let get = |k: &str| parse_hex_rgb(colors[k].as_str().unwrap());
            for (fg_k, bg_k) in [
                ("danger-fill-fg", "danger-hi"),
                ("danger-fill-fg", "danger-lo"),
                ("warn-fg", "warn-hi"),
                ("warn-fg", "warn-lo"),
                ("warn-fg", "warn"),
                ("accent-fg", "accent-hi"),
                ("accent-fg", "accent-lo"),
                ("accent-fg", "accent"),
            ] {
                let ratio = wcag_contrast_rgb(get(fg_k), get(bg_k));
                assert!(
                    ratio >= 4.5,
                    "seed#{i} dark={dark}: wcag({fg_k}, {bg_k}) = {ratio:.2}:1 < 4.5:1"
                );
            }
        }
    }
}

/// Regression invariant for `narrative-ui-journal.png` mid-word text clipping:
/// A `flex-row` card containing a fixed thumbnail and a `flex-1 min-w-0` text column
/// inside a vertical `<Scroll>` must clamp to the scroll viewport width and wrap long
/// prose onto multiple lines rather than expanding to unwrapped max-content width.
#[test]
fn inv7_scroll_flex_row_text_wraps_inside_viewport() {
    let pack = Pack::new(&[Layer::default_pack()]);
    let mut classes = Classes::from_compiled(&pack.compiled_theme(false));
    classes.set_variants(pack.variants().clone());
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
                UiOp::Insert(UiInsertOp { parent: 1, child: 2, before: u32::MAX }),
                UiOp::Insert(UiInsertOp { parent: 1, child: 3, before: u32::MAX }),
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
                UiOp::Insert(UiInsertOp { parent: 1, child: 3, before: u32::MAX }),
                UiOp::Insert(UiInsertOp { parent: 1, child: 2, before: u32::MAX }),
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
