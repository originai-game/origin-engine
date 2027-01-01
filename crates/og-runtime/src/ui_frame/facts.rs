//! Canonical Seam 5 `UiFacts` producer (`ui_facts`) and analytic WCAG contrast helper.

use super::{
    UiA11yFact, UiA11yNodeFact, UiElementFact, UiFacts, UiFactsParams, UiFillFact, UiMotionFact,
    UiOverlapFact, UiScrollFact, UiTextLineFact, UiTextOverflowPolicy, UiViewportFact,
    collect_live_stats, resolve_primary_swatches, tracked_state_names,
};
use std::collections::{BTreeMap, BTreeSet};

/// Computes relative WCAG 2.1 luminance from linear RGB `[0..=1]`.
fn relative_luminance_linear(rgb: [f32; 3]) -> f32 {
    (0.2126 * rgb[0] + 0.7152 * rgb[1] + 0.0722 * rgb[2]).max(0.0)
}

/// Computes analytic WCAG contrast ratio between sRGB8 ink and the topmost opaque UI fill covering `bounds`.
fn analytic_contrast_ratio(
    ink_srgb: [u8; 4],
    bounds: [f32; 4],
    fills: &[UiFillFact],
) -> Option<f32> {
    if ink_srgb[3] == 0 || bounds[2] <= 0.0 || bounds[3] <= 0.0 {
        return None;
    }
    let cx = bounds[0] + bounds[2] * 0.5;
    let cy = bounds[1] + bounds[3] * 0.5;
    let bg = fills.iter().rev().find(|f| {
        f.color[3] >= 0.95
            && cx >= f.rect[0]
            && cx <= f.rect[0] + f.rect[2]
            && cy >= f.rect[1]
            && cy <= f.rect[1] + f.rect[3]
    })?;
    let fg_lin = [
        og_core::color::srgb_to_linear(f32::from(ink_srgb[0]) / 255.0),
        og_core::color::srgb_to_linear(f32::from(ink_srgb[1]) / 255.0),
        og_core::color::srgb_to_linear(f32::from(ink_srgb[2]) / 255.0),
    ];
    let l1 = relative_luminance_linear(fg_lin);
    let l2 = relative_luminance_linear([bg.color[0], bg.color[1], bg.color[2]]);
    let (hi, lo) = if l1 >= l2 { (l1, l2) } else { (l2, l1) };
    Some(((hi + 0.05) / (lo + 0.05) * 100.0).round() / 100.0)
}

fn parse_text_overflow(class: &str, style: &str) -> UiTextOverflowPolicy {
    if class
        .split_whitespace()
        .any(|t| t == "truncate" || t == "text-ellipsis")
        || style.contains("text-overflow: ellipsis")
    {
        UiTextOverflowPolicy::Ellipsis
    } else if class.split_whitespace().any(|t| t.starts_with("text-fit")) {
        UiTextOverflowPolicy::FitShrink
    } else if class
        .split_whitespace()
        .any(|t| t == "text-clip" || t == "overflow-hidden")
        || style.contains("text-overflow: clip")
    {
        UiTextOverflowPolicy::Clip
    } else {
        UiTextOverflowPolicy::Wrap
    }
}

fn has_interactive_classes(class: &str, press: bool) -> bool {
    press
        || class.split_whitespace().any(|tok| {
            tok.starts_with("hover:")
                || tok.starts_with("active:")
                || tok.starts_with("focus:")
                || tok.starts_with("focus-visible:")
                || tok.starts_with("pressed:")
        })
}

fn is_visual_element(
    tag: &str,
    text: &str,
    class: &str,
    style: &str,
    has_frame: bool,
    opaque: bool,
) -> bool {
    opaque
        || has_frame
        || !text.trim().is_empty()
        || matches!(
            tag,
            "text" | "image" | "icon" | "input" | "line" | "effect" | "path"
        )
        || class.split_whitespace().any(|t| {
            t.starts_with("bg-")
                || t.starts_with("border")
                || t.starts_with("ring")
                || t.starts_with("shadow")
                || t.starts_with("nine-")
                || t.starts_with("material-")
        })
        || style.contains("background")
        || style.contains("border")
}

fn path_within(path: &str, anc: &str) -> bool {
    path == anc
        || path
            .strip_prefix(anc)
            .is_some_and(|rest| rest.starts_with('/'))
}

/// Produces the canonical Seam 5 pure-fact [`UiFacts`] snapshot for `engine`.
pub fn ui_facts(engine: u32, params: &UiFactsParams) -> Result<UiFacts, String> {
    if cfg!(feature = "publish") {
        return Err("UI facts inspection is unavailable in publish builds".into());
    }
    let (vp, sound_list) = crate::ui_surface(engine).ok_or("this engine has no UI")?;
    let theme = crate::og_ui_theme(engine);
    let sounds: BTreeMap<String, bool> = [
        "hover", "focus", "press", "open", "close", "success", "error",
    ]
    .iter()
    .map(|e| (e.to_string(), sound_list.iter().any(|s| s == e)))
    .collect();
    let (raw_elements, focus_order, warnings) = crate::ui_dump(engine);
    let paint = crate::ui_check_paint(engine);
    let (stats, tick, settling) =
        collect_live_stats(engine, raw_elements.len() as u32, paint.draws);
    let high_contrast = vp.high_contrast || matches!(theme.contrast, og_api::wire::Contrast::High);
    let primary_swatches = resolve_primary_swatches(engine, high_contrast);

    let fills: Vec<UiFillFact> = paint
        .fills
        .iter()
        .map(|f| UiFillFact {
            rect: [
                f.rect.first().copied().unwrap_or(0.0),
                f.rect.get(1).copied().unwrap_or(0.0),
                f.rect.get(2).copied().unwrap_or(0.0),
                f.rect.get(3).copied().unwrap_or(0.0),
            ],
            color: [
                f.color.first().copied().unwrap_or(0.0),
                f.color.get(1).copied().unwrap_or(0.0),
                f.color.get(2).copied().unwrap_or(0.0),
                f.color.get(3).copied().unwrap_or(0.0),
            ],
        })
        .collect();

    let overlaps: Vec<UiOverlapFact> = paint
        .overlaps
        .iter()
        .map(|o| UiOverlapFact {
            path: o.path.clone(),
            other: o.other.clone(),
            rect: [
                o.rect.first().copied().unwrap_or(0.0),
                o.rect.get(1).copied().unwrap_or(0.0),
                o.rect.get(2).copied().unwrap_or(0.0),
                o.rect.get(3).copied().unwrap_or(0.0),
            ],
            in_flow: o.in_flow,
        })
        .collect();

    let modal_paths: Vec<&str> = raw_elements
        .iter()
        .filter(|e| {
            e.detail
                .get("modal")
                .and_then(|v| v.as_bool())
                .unwrap_or(false)
        })
        .map(|e| e.path.as_str())
        .collect();

    let c = vp.covered;
    let s = vp.safe_area;
    let viewport = UiViewportFact {
        width: vp.width,
        height: vp.height,
        dpr: if vp.dpr > 0.0 { vp.dpr } else { 1.0 },
        safe_area: [s.left, s.top, s.right, s.bottom],
        coarse_pointer: vp.coarse_pointer,
        high_contrast: vp.high_contrast,
        reduced_motion: theme.reduced_motion,
        covered: [c.x, c.y, c.width, c.height],
        breakpoint: vp.breakpoint().name().to_string(),
    };

    let a11y = UiA11yFact {
        focused: raw_elements
            .iter()
            .find(|e| e.states.iter().any(|st| st == "focused"))
            .map_or(String::new(), |e| e.path.clone()),
        focus_order: focus_order.clone(),
        nodes: raw_elements
            .iter()
            .filter(|e| !e.role.is_empty())
            .map(|e| UiA11yNodeFact {
                path: e.path.clone(),
                role: e.role.clone(),
                states: e.states.clone(),
                rect: [e.x, e.y, e.width, e.height],
            })
            .collect(),
    };

    let mut scrolls = Vec::new();
    let mut elements = Vec::new();
    let mut text_lines = Vec::new();
    let mut motion = Vec::new();

    let mut lines_by_path: BTreeMap<&str, Vec<&og_api::wire::NativeUiText>> = BTreeMap::new();
    for t in &paint.texts {
        if let Some(p) = t.source.as_ref().and_then(|s| s.path.as_deref()) {
            lines_by_path.entry(p).or_default().push(t);
        }
    }

    let focus_set: BTreeSet<&str> = focus_order.iter().map(String::as_str).collect();

    for e in &raw_elements {
        let class = e.detail.get("class").and_then(|v| v.as_str()).unwrap_or("");
        let style_str = e.detail.get("style").and_then(|v| v.as_str()).unwrap_or("");
        let layer = e
            .detail
            .get("layer")
            .and_then(|v| v.as_str())
            .unwrap_or("hud")
            .to_string();
        let modal = e
            .detail
            .get("modal")
            .and_then(|v| v.as_bool())
            .unwrap_or(false);
        let modal_depth = modal_paths
            .iter()
            .filter(|&&mp| path_within(&e.path, mp))
            .count()
            .min(u8::MAX as usize) as u8;
        let press = e
            .detail
            .get("press")
            .and_then(|v| v.as_bool())
            .unwrap_or(false);
        let has_frame = e.detail.contains_key("frame");
        let presence: Vec<&str> = e
            .detail
            .get("presence")
            .and_then(|v| v.as_array())
            .map(|arr| arr.iter().filter_map(|v| v.as_str()).collect())
            .unwrap_or_default();
        let clip = e
            .detail
            .get("clip")
            .and_then(|v| v.as_array())
            .and_then(|a| {
                if a.len() >= 4 {
                    let x = a[0].as_f64()? as f32;
                    let y = a[1].as_f64()? as f32;
                    let w = a[2].as_f64()? as f32;
                    let h = a[3].as_f64()? as f32;
                    Some([x, y, x + w, y + h])
                } else {
                    None
                }
            });
        let broken_words: Vec<String> = e
            .detail
            .get("brokenWords")
            .and_then(|v| v.as_array())
            .map(|a| {
                a.iter()
                    .filter_map(|v| v.as_str().map(str::to_owned))
                    .collect()
            })
            .unwrap_or_default();
        let focusable =
            focus_set.contains(e.path.as_str()) || e.states.iter().any(|st| st == "focused");
        let focused = e.states.iter().any(|st| st == "focused");
        let text_overflow = parse_text_overflow(class, style_str);
        let occluded_by = if c.width > 0.0
            && c.height > 0.0
            && e.x < c.x + c.width
            && e.x + e.width > c.x
            && e.y < c.y + c.height
            && e.y + e.height > c.y
        {
            Some("shell:covered".to_string())
        } else {
            None
        };

        if e.kind == "scroll" {
            scrolls.push(UiScrollFact {
                path: e.path.clone(),
                rect: [e.x, e.y, e.width, e.height],
                offset_x: 0.0,
                offset_y: 0.0,
                view_width: e.width,
                view_height: e.height,
                content_width: e.width,
                content_height: e.height,
            });
        }

        if params.include_elements {
            let op = |key: &str| {
                e.detail
                    .get("op")
                    .and_then(|o| o[key].as_u64())
                    .unwrap_or(0) as u32
            };
            let vis = [e.x, e.y, e.x + e.width, e.y + e.height];
            elements.push(UiElementFact {
                id: op("id"),
                parent: op("parent"),
                path: e.path.clone(),
                tag: e.kind.clone(),
                layer,
                modal,
                modal_depth,
                role: e.role.clone(),
                name: e.name.clone(),
                agent_id: if e.id == op("id").to_string() {
                    String::new()
                } else {
                    e.id.clone()
                },
                rect: [e.x, e.y, e.width, e.height],
                bounds: vis,
                visible: vis,
                clip,
                clipped: e.clipped,
                scrollable: e.kind == "scroll",
                in_flow: true,
                allow_overlap: false,
                opening: e
                    .detail
                    .get("opening")
                    .and_then(|v| v.as_str())
                    .unwrap_or("")
                    .to_owned(),
                is_visual: is_visual_element(
                    &e.kind, &e.text, class, style_str, has_frame, e.opaque,
                ),
                draws: !e.detail.contains_key("draws"),
                is_touch_control: e.detail.contains_key("touchControl"),
                pointer_only: e.detail.contains_key("pointerOnly"),
                grows: e.detail.contains_key("grows"),
                has_interactive_feedback: has_interactive_classes(class, press),
                has_tooltip: !e.name.is_empty() && e.name != e.text,
                disabled: e.disabled,
                focusable,
                focused,
                states: e.states.clone(),
                occluded_by,
                text_overflow,
                text_raw: e.text.clone(),
            });
        }

        if params.include_text_lines
            && let Some(lines) = lines_by_path.get(e.path.as_str())
        {
            let ink_srgb = e
                .detail
                .get("ink")
                .and_then(|v| v.as_array())
                .and_then(|a| {
                    if a.len() >= 4 {
                        Some([
                            a[0].as_u64().unwrap_or(255).min(255) as u8,
                            a[1].as_u64().unwrap_or(255).min(255) as u8,
                            a[2].as_u64().unwrap_or(255).min(255) as u8,
                            ((a[3].as_f64().unwrap_or(1.0).clamp(0.0, 1.0)) * 255.0).round() as u8,
                        ])
                    } else {
                        None
                    }
                })
                .unwrap_or([255, 255, 255, 255]);
            let halo = e
                .detail
                .get("halo")
                .and_then(|v| v.as_array())
                .and_then(|a| {
                    if a.len() >= 5 {
                        Some([
                            a[0].as_f64()? as f32,
                            a[1].as_f64()? as f32,
                            a[2].as_f64()? as f32,
                            a[3].as_f64()? as f32,
                            a[4].as_f64()? as f32,
                        ])
                    } else {
                        None
                    }
                });
            let base_font_size = e
                .detail
                .get("fontSize")
                .and_then(|v| v.as_f64())
                .map_or(0.0, |v| v as f32);

            for (idx, line) in lines.iter().enumerate() {
                let b = [
                    line.bounds.first().copied().unwrap_or(0.0),
                    line.bounds.get(1).copied().unwrap_or(0.0),
                    line.bounds.get(2).copied().unwrap_or(0.0),
                    line.bounds.get(3).copied().unwrap_or(0.0),
                ];
                let cl = [
                    line.clip.first().copied().unwrap_or(0.0),
                    line.clip.get(1).copied().unwrap_or(0.0),
                    line.clip.get(2).copied().unwrap_or(vp.width),
                    line.clip.get(3).copied().unwrap_or(vp.height),
                ];
                let overflow_x = (b[2] - e.width).max(0.0);
                let overflow_y = ((b[1] + b[3]) - (e.y + e.height)).max(0.0);
                let laid_text = line.text.clone();
                let truncated = ((laid_text.trim_end().ends_with('…')
                    || laid_text.trim_end().ends_with("..."))
                    && !(e.text.trim_end().ends_with('…') || e.text.trim_end().ends_with("...")))
                    || (text_overflow == UiTextOverflowPolicy::Ellipsis && overflow_x > 1.0);
                let contrast_ratio = analytic_contrast_ratio(ink_srgb, b, &fills);

                text_lines.push(UiTextLineFact {
                    source_path: e.path.clone(),
                    line_index: idx as u16,
                    source_text: e.text.clone(),
                    laid_text,
                    truncated,
                    overflow_unclipped: [overflow_x, overflow_y],
                    broken_words: broken_words.clone(),
                    base_font_size: if base_font_size > 0.0 {
                        base_font_size
                    } else {
                        line.size
                    },
                    drawn_font_size: line.size,
                    bounds: b,
                    clip: cl,
                    ink_srgb,
                    halo,
                    contrast_ratio,
                });
            }
        }

        if params.include_motion {
            let tracked = tracked_state_names(class);
            let has_enter = presence.contains(&"enter");
            let has_exit = presence.contains(&"exit");
            if !tracked.is_empty() || has_enter || has_exit || press {
                motion.push(UiMotionFact {
                    path: e.path.clone(),
                    active_states: e.states.clone(),
                    tracked_states: tracked,
                    has_enter,
                    has_exit,
                    settling,
                });
            }
        }
    }

    Ok(UiFacts {
        tick,
        viewport,
        style: String::new(),
        contrast: match theme.contrast {
            og_api::wire::Contrast::High => "high".into(),
            og_api::wire::Contrast::Standard => "standard".into(),
        },
        sounds,
        primary_swatches,
        elements,
        text_lines,
        overlaps,
        fills,
        scrolls,
        a11y,
        motion,
        stats,
        warnings,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ui_frame::UiFrameStats;

    #[test]
    fn primary_swatches_resolve_from_compiled_pack_blob() {
        let swatches = resolve_primary_swatches(u32::MAX, false);
        assert!(
            !swatches.is_empty(),
            "default PackBlob must expose primary/accent swatches"
        );
        for c in &swatches {
            assert!(c[3] > 0.0 && c[3] <= 1.0);
        }
    }

    #[test]
    fn analytic_contrast_ratio_computes_wcag_for_black_on_white() {
        let fills = vec![UiFillFact {
            rect: [0.0, 0.0, 200.0, 100.0],
            color: [1.0, 1.0, 1.0, 1.0],
        }];
        let ratio = analytic_contrast_ratio([0, 0, 0, 255], [10.0, 10.0, 80.0, 20.0], &fills)
            .expect("covered by opaque fill");
        assert!((ratio - 21.0).abs() < 0.05, "expected ~21:1, got {ratio}");
        assert!(
            analytic_contrast_ratio([0, 0, 0, 255], [250.0, 10.0, 80.0, 20.0], &fills).is_none()
        );
    }

    #[test]
    fn ui_facts_serializes_strictly_camel_case_with_zero_fix_hints() {
        let facts = UiFacts {
            tick: 42,
            stats: UiFrameStats {
                elements: 3,
                laid_out_nodes: 3,
                layout_passes: 1,
                paint_quads: 12,
                retabled: true,
                ..Default::default()
            },
            ..Default::default()
        };
        let v = serde_json::to_value(&facts).expect("serialize UiFacts");
        assert_eq!(v["tick"], 42);
        assert!(v.get("primarySwatches").is_some());
        assert!(v.get("textLines").is_some());
        assert_eq!(v["stats"]["laidOutNodes"], 3);
        assert_eq!(v["stats"]["paintQuads"], 12);
        assert_eq!(v["stats"]["retabled"], true);
        let text = v.to_string();
        assert!(
            !text.contains("fixHint"),
            "engine Rust facts must contain zero fixHint"
        );
    }
}
