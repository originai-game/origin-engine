//! Host-neutral retained UI observations (`Seam 5`); no GPU readback or simulation.
//!
//! Supplies both the canonical pure-fact `UiFacts` protocol (`facts.rs`, consumed by
//! `og probe ui_facts`, `og inspect ui`, and `ui-check.ts` v2) and the native wire
//! snapshot (`legacy.rs`). Zero taste judgments and zero `fixHint` strings live here.

#[cfg(not(feature = "publish"))]
mod facts;
mod snapshot;

#[cfg(not(feature = "publish"))]
pub use facts::ui_facts;
pub use snapshot::ui_frame;

#[cfg(not(feature = "publish"))]
use serde::{Deserialize, Serialize};
#[cfg(not(feature = "publish"))]
use std::collections::BTreeMap;

#[cfg(not(feature = "publish"))]
fn default_true() -> bool {
    true
}

/// Shared query parameters for `og probe ui_facts` and `og inspect ui`.
#[cfg(not(feature = "publish"))]
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UiFactsParams {
    #[serde(default = "default_true")]
    pub include_elements: bool,
    #[serde(default = "default_true")]
    pub include_text_lines: bool,
    #[serde(default)]
    pub include_motion: bool,
}

#[cfg(not(feature = "publish"))]
impl Default for UiFactsParams {
    fn default() -> Self {
        Self {
            include_elements: true,
            include_text_lines: true,
            include_motion: false,
        }
    }
}

/// Authored text overflow policy on a retained UI text element.
#[cfg(not(feature = "publish"))]
#[repr(u8)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum UiTextOverflowPolicy {
    #[default]
    Wrap = 0,
    Clip = 1,
    Ellipsis = 2,
    FitShrink = 3,
}

/// Scroll container geometry and offset facts in CSS pixels.
#[cfg(not(feature = "publish"))]
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UiScrollFact {
    pub path: String,
    pub rect: [f32; 4],
    pub offset_x: f32,
    pub offset_y: f32,
    pub view_width: f32,
    pub view_height: f32,
    pub content_width: f32,
    pub content_height: f32,
}

/// Pure factual observation of one retained UI element.
#[cfg(not(feature = "publish"))]
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UiElementFact {
    pub id: u32,
    pub parent: u32,
    pub path: String,
    pub tag: String,
    pub layer: String,
    pub modal: bool,
    pub modal_depth: u8,
    pub role: String,
    pub name: String,
    pub agent_id: String,
    pub rect: [f32; 4],
    pub bounds: [f32; 4],
    pub visible: [f32; 4],
    pub clip: Option<[f32; 4]>,
    pub clipped: bool,
    pub scrollable: bool,
    pub in_flow: bool,
    pub allow_overlap: bool,
    pub is_visual: bool,
    pub is_touch_control: bool,
    pub has_interactive_feedback: bool,
    pub has_tooltip: bool,
    pub disabled: bool,
    pub focusable: bool,
    pub focused: bool,
    pub states: Vec<String>,
    pub occluded_by: Option<String>,
    pub text_overflow: UiTextOverflowPolicy,
    pub text_raw: String,
}

/// Per-line text layout & truncation fact.
#[cfg(not(feature = "publish"))]
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UiTextLineFact {
    pub source_path: String,
    pub line_index: u16,
    pub source_text: String,
    pub laid_text: String,
    pub truncated: bool,
    pub overflow_unclipped: [f32; 2],
    pub broken_words: Vec<String>,
    pub base_font_size: f32,
    pub drawn_font_size: f32,
    pub bounds: [f32; 4],
    pub clip: [f32; 4],
    pub ink_srgb: [u8; 4],
    pub halo: Option<[f32; 5]>,
    pub contrast_ratio: Option<f32>,
}

/// Real per-frame retained UI statistics.
#[cfg(not(feature = "publish"))]
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UiFrameStats {
    pub elements: u32,
    pub ops_applied: u32,
    pub laid_out_nodes: u32,
    pub layout_passes: u8,
    pub paint_quads: u32,
    pub retabled: bool,
    pub filter_layers: u8,
    pub atlas_pages: u16,
    pub frame_ms: f32,
    pub layout_ms: f32,
}

/// Per-element state and transition presence facts.
#[cfg(not(feature = "publish"))]
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UiMotionFact {
    pub path: String,
    pub active_states: Vec<String>,
    pub tracked_states: Vec<String>,
    pub has_enter: bool,
    pub has_exit: bool,
    pub settling: bool,
}

/// Viewport facts in `UiFacts` (matching `NativeUiViewport` camelCase wire layout).
#[cfg(not(feature = "publish"))]
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UiViewportFact {
    pub width: f32,
    pub height: f32,
    pub dpr: f32,
    pub safe_area: [f32; 4],
    pub coarse_pointer: bool,
    pub high_contrast: bool,
    pub reduced_motion: bool,
    pub covered: [f32; 4],
    pub breakpoint: String,
}

/// Overlap fact in `UiFacts`.
#[cfg(not(feature = "publish"))]
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UiOverlapFact {
    pub path: String,
    pub other: String,
    pub rect: [f32; 4],
    pub in_flow: bool,
}

/// Fill fact in `UiFacts`.
#[cfg(not(feature = "publish"))]
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UiFillFact {
    pub rect: [f32; 4],
    pub color: [f32; 4],
}

/// Accessibility node fact in `UiFacts`.
#[cfg(not(feature = "publish"))]
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UiA11yNodeFact {
    pub path: String,
    pub role: String,
    pub states: Vec<String>,
    pub rect: [f32; 4],
}

/// Accessibility summary in `UiFacts`.
#[cfg(not(feature = "publish"))]
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UiA11yFact {
    pub focused: String,
    pub focus_order: Vec<String>,
    pub nodes: Vec<UiA11yNodeFact>,
}

/// Unified pure-fact UI observation snapshot (`Seam 5` canonical contract).
#[cfg(not(feature = "publish"))]
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UiFacts {
    pub tick: u64,
    pub viewport: UiViewportFact,
    pub style: String,
    pub contrast: String,
    pub sounds: BTreeMap<String, bool>,
    pub primary_swatches: Vec<[f32; 4]>,
    pub elements: Vec<UiElementFact>,
    pub text_lines: Vec<UiTextLineFact>,
    pub overlaps: Vec<UiOverlapFact>,
    pub fills: Vec<UiFillFact>,
    pub scrolls: Vec<UiScrollFact>,
    pub a11y: UiA11yFact,
    pub motion: Vec<UiMotionFact>,
    pub stats: UiFrameStats,
    pub warnings: Vec<String>,
}

/// Resolves the active pack's accent/primary linear RGBA swatches from the compiled binary `PackBlob`.
#[cfg(not(feature = "publish"))]
pub(super) fn resolve_primary_swatches(high_contrast: bool) -> Vec<[f32; 4]> {
    let blob = og_ui::pack::PackBlob::default_cached();
    let mut out = Vec::new();
    for key in [
        "accent",
        "accent-hover",
        "accent-active",
        "primary",
        "primary-hover",
        "primary-active",
    ] {
        let rgba = if high_contrast {
            blob.contrast
                .colors
                .get(key)
                .or_else(|| blob.theme.colors.get(key))
        } else {
            blob.theme.colors.get(key)
        };
        if let Some(&[r, g, b, a]) = rgba {
            let lin = [
                og_core::color::srgb_to_linear(f32::from(r) / 255.0),
                og_core::color::srgb_to_linear(f32::from(g) / 255.0),
                og_core::color::srgb_to_linear(f32::from(b) / 255.0),
                f32::from(a) / 255.0,
            ];
            if !out.contains(&lin) {
                out.push(lin);
            }
        }
    }
    out
}

#[cfg(not(feature = "publish"))]
pub(super) fn tracked_state_names(class: &str) -> Vec<String> {
    let mut out = Vec::new();
    for state in [
        "hover",
        "active",
        "focus",
        "focus-visible",
        "disabled",
        "checked",
        "selected",
    ] {
        let prefix = format!("{state}:");
        if class.split_whitespace().any(|tok| tok.contains(&prefix)) {
            out.push(state.to_string());
        }
    }
    out
}

#[cfg(not(feature = "publish"))]
pub(super) fn collect_live_stats(
    engine: u32,
    element_count: u32,
    paint_draws: u32,
) -> (UiFrameStats, u64, bool) {
    let Ok(eng) = crate::engine::engine(engine) else {
        return (
            UiFrameStats {
                elements: element_count,
                paint_quads: paint_draws,
                ..Default::default()
            },
            0,
            false,
        );
    };
    let tick = eng.world_ref().map_or(0, |w| w.time().tick);
    let Ok(rs) = eng.render.try_borrow() else {
        return (
            UiFrameStats {
                elements: element_count,
                paint_quads: paint_draws,
                ..Default::default()
            },
            tick,
            false,
        );
    };
    let Some(next) = rs.ui.as_ref() else {
        return (
            UiFrameStats {
                elements: element_count,
                paint_quads: paint_draws,
                ..Default::default()
            },
            tick,
            false,
        );
    };
    let paint = if rs.scene.ui.paint.generation >= next.paint.generation {
        &rs.scene.ui.paint
    } else {
        &next.paint
    };
    let settling = next.moving();
    let laid_out_nodes = (next.spans.elements as u32).max(element_count);
    let stats = UiFrameStats {
        elements: element_count,
        ops_applied: next.spans.ops_applied.max(next.pending_ops),
        laid_out_nodes,
        layout_passes: u8::from(next.spans.layout > 0.0 || laid_out_nodes > 0),
        paint_quads: (paint.quads.len() as u32).max(paint_draws),
        retabled: paint.same_quads_as.is_some(),
        filter_layers: paint.groups.len().min(u8::MAX as usize) as u8,
        atlas_pages: paint
            .quads
            .iter()
            .filter(|q| q.kind == og_render::paint::PaintKind::Raster as u32)
            .map(|q| q.b as u16 + 1)
            .max()
            .unwrap_or(0),
        frame_ms: next.spans.frame as f32,
        layout_ms: next.spans.layout as f32,
    };
    (stats, tick, settling)
}
