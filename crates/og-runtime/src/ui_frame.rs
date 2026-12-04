//! Host-neutral retained UI observations; no GPU readback or simulation.
use og_api::wire::{
    NativeUiA11y, NativeUiA11yNode, NativeUiElement, NativeUiFrame, NativeUiStats, NativeUiViewport,
};

pub fn ui_frame(engine: u32) -> Result<NativeUiFrame, String> {
    if cfg!(feature = "publish") {
        return Err("UI inspection is unavailable in publish builds".into());
    }
    let (vp, sounds) = crate::ui_surface(engine).ok_or("this engine has no UI")?;
    let theme = crate::og_ui_theme(engine);
    let sounds = [
        "hover", "focus", "press", "open", "close", "success", "error",
    ]
    .iter()
    .map(|e| (e.to_string(), sounds.iter().any(|s| s == e)))
    .collect();
    let (elements, focus_order, warnings) = crate::ui_next_dump(engine);
    let paint = crate::ui_next_check_paint(engine);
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
        overlaps: paint.overlaps,
        stats: NativeUiStats {
            elements: count,
            rebuilt: 0,
            laid_out: 0,
            kept_commands: paint.draws,
        },
        draws: paint.draws,
        texts: paint.texts,
        fills: paint.fills,
        a11y,
        motion: Vec::new(),
        warnings,
    })
}
