//! Native wire snapshot (`ui_frame`) upgraded with live stats, PackBlob primary swatches, and motion.

#[cfg(not(feature = "publish"))]
use super::{collect_live_stats, resolve_primary_swatches, tracked_state_names};
use og_api::wire::NativeUiFrame;
#[cfg(not(feature = "publish"))]
use og_api::wire::{
    NativeUiA11y, NativeUiA11yNode, NativeUiElement, NativeUiMotion, NativeUiStats,
    NativeUiViewport,
};

/// Native wire snapshot upgraded with real `stats`, `primary` swatches, and `motion`.
#[cfg(feature = "publish")]
pub fn ui_frame(_engine: u32) -> Result<NativeUiFrame, String> {
    Err("UI inspection is unavailable in publish builds".into())
}

/// Native wire snapshot upgraded with real `stats`, `primary` swatches, and `motion`.
#[cfg(not(feature = "publish"))]
pub fn ui_frame(engine: u32) -> Result<NativeUiFrame, String> {
    let (vp, sounds) = crate::ui_surface(engine).ok_or("this engine has no UI")?;
    let theme = crate::og_ui_theme(engine);
    let sounds = [
        "hover", "focus", "press", "open", "close", "success", "error",
    ]
    .iter()
    .map(|e| (e.to_string(), sounds.iter().any(|s| s == e)))
    .collect();
    let (elements, focus_order, warnings) = crate::ui_dump(engine);
    let paint = crate::ui_check_paint(engine);
    let (live_stats, _, _) = collect_live_stats(engine, elements.len() as u32, paint.draws);
    let high_contrast = vp.high_contrast || matches!(theme.contrast, og_api::wire::Contrast::High);
    let primary: Vec<Vec<f32>> = resolve_primary_swatches(engine, high_contrast)
        .into_iter()
        .map(|c| c.to_vec())
        .collect();
    let motion: Vec<NativeUiMotion> = elements
        .iter()
        .filter_map(|e| {
            let class = e.detail.get("class").and_then(|v| v.as_str()).unwrap_or("");
            let press = e
                .detail
                .get("press")
                .and_then(|v| v.as_bool())
                .unwrap_or(false);
            let tracked = tracked_state_names(class);
            if tracked.is_empty() && !press {
                return None;
            }
            let states: Vec<Vec<String>> = tracked
                .into_iter()
                .map(|s| {
                    let active = if e.states.iter().any(|st| st == &s) {
                        "on"
                    } else {
                        "off"
                    };
                    vec![s, active.into()]
                })
                .collect();
            Some(NativeUiMotion {
                path: e.path.clone(),
                states,
            })
        })
        .collect();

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
        style: String::new(),
        contrast: theme.contrast,
        sounds,
        primary,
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
        overlaps: paint.overlaps,
        stats: NativeUiStats {
            elements: live_stats.elements,
            rebuilt: live_stats.ops_applied,
            laid_out: live_stats.laid_out_nodes,
            kept_commands: live_stats.paint_quads,
        },
        draws: paint.draws,
        texts: paint.texts,
        fills: paint.fills,
        a11y,
        motion,
        warnings,
    })
}
