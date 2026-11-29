//! `og ui check`'s member (packages/engine/src/node/ui-check.ts, docs/ui.md
//! §16.5), development only: `og_node_ui_frame` is an engine's last laid-out
//! UI read between ticks, as OGWire: the TSX tree's elements (CSS px), its
//! accessibility nodes and focus order, and the viewport and theme facts the
//! rules read (safe area, covered region, pointer, contrast mode, the pack's
//! sounds). The drawn text lines, fills, grounds and overlaps come with the
//! paint list's reading; until then they are empty and the rules that need
//! them are "not checkable yet" (ui-check.ts RULES).

// napi registers the exports outside `cfg(test)` only.
#![cfg_attr(test, allow(dead_code))]

use napi::bindgen_prelude::Uint8Array;
use napi_derive::napi;
use og_api::wire::{
    self, NativeUiA11y, NativeUiA11yNode, NativeUiElement, NativeUiFrame, NativeUiStats,
    NativeUiViewport,
};

fn frame(engine: u32) -> Result<NativeUiFrame, String> {
    let (vp, sounds) = og_runtime::ui_surface(engine).ok_or("this engine has no UI")?;
    let theme = og_runtime::og_ui_theme(engine);
    let sounds = ["hover", "press", "open", "close", "success", "error"]
        .iter()
        .map(|e| (e.to_string(), sounds.iter().any(|s| s == e)))
        .collect();
    let (elements, focus_order, warnings) = og_runtime::ui_next_dump(engine);
    let c = vp.covered;
    let s = vp.safe_area;
    let a11y = NativeUiA11y {
        focused: elements
            .iter()
            .find(|e| e.states.iter().any(|s| s == "focused"))
            .map_or(String::new(), |e| e.path.clone()),
        focus_order,
        nodes: elements
            .iter()
            .filter(|e| !e.role.is_empty())
            .map(|e| NativeUiA11yNode {
                path: e.path.clone(),
                role: e.role.clone(),
                states: e.states.clone(),
                rect: vec![e.x, e.y, e.width, e.height],
            })
            .collect(),
    };
    let count = elements.len() as u32;
    Ok(NativeUiFrame {
        viewport: NativeUiViewport {
            width: vp.width,
            height: vp.height,
            dpr: if vp.dpr > 0.0 { vp.dpr } else { 1.0 },
            safe_area: vec![s.left, s.top, s.right, s.bottom],
            coarse_pointer: vp.coarse_pointer,
            high_contrast: vp.high_contrast,
            reduced_motion: theme.reduced_motion,
            covered: vec![c.x, c.y, c.width, c.height],
            breakpoint: vp.breakpoint().name().to_string(),
        },
        style: theme.style,
        contrast: theme.contrast,
        sounds,
        primary: Vec::new(),
        elements: elements
            .into_iter()
            .map(|e| NativeUiElement {
                id: e.id,
                parent: e.parent,
                path: e.path,
                kind: e.kind,
                disabled: e.disabled,
                clipped: e.clipped,
                text: e.text,
                role: e.role,
                name: e.name,
                value: e.value,
                states: e.states,
                opaque: e.opaque,
                x: e.x,
                y: e.y,
                width: e.width,
                height: e.height,
                detail: e.detail.into_iter().map(|(k, v)| (k, v.into())).collect(),
            })
            .collect(),
        overlaps: Vec::new(),
        stats: NativeUiStats {
            elements: count,
            rebuilt: 0,
            laid_out: 0,
            kept_commands: 0,
        },
        draws: 0,
        texts: Vec::new(),
        fills: Vec::new(),
        a11y,
        motion: Vec::new(),
        warnings,
    })
}

/// OGWire Result<NativeUiFrame> for the engine's last laid-out UI frame.
#[napi(js_name = "og_node_ui_frame")]
pub fn og_node_ui_frame(engine: u32) -> Uint8Array {
    wire::encode_result(frame(engine)).into()
}
