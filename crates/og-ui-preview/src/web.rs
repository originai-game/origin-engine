//! The preview as a wasm-bindgen module (`packages/engine/src/ui/preview.ts`
//! loads it): one [`Preview`] a module instance, its frames drawn on an
//! OffscreenCanvas by og-render's renderer, whose scene holds only the
//! UI's paint. Values cross as the engine's: OGWire `UiPatch`,
//! `UiPatchReply`, `Viewport`, `UiLayout`, and `Result` for what can refuse.

use crate::{Preview, Settings};
use og_api::wire;
use og_render::{Backend, RenderDesc, RenderScene, RenderTarget, Renderer};
use std::cell::RefCell;
use wasm_bindgen::prelude::*;

struct State {
    preview: Preview,
    /// The canvas's renderer once attached, and the scene it draws.
    renderer: Option<Renderer>,
    scene: RenderScene,
}

thread_local! {
    static STATE: RefCell<Option<State>> = const { RefCell::new(None) };
}

fn with<T>(f: impl FnOnce(&mut State) -> T) -> T {
    STATE.with(|s| {
        f(s.borrow_mut().get_or_insert_with(|| {
            let preview = Preview::new();
            let mut scene = RenderScene::new();
            scene.ui.glyphs = preview.atlas();
            State {
                preview,
                renderer: None,
                scene,
            }
        }))
    })
}

/// Draws the preview on `canvas` with WebGPU. OGWire `Result<void>`: a
/// refusal where the page has no WebGPU, or only a software adapter, whose
/// frames a canvas cannot present.
#[wasm_bindgen]
pub async fn og_ui_preview_attach(canvas: web_sys::OffscreenCanvas) -> Vec<u8> {
    wire::encode_result(attach(canvas).await)
}

async fn attach(canvas: web_sys::OffscreenCanvas) -> Result<(), String> {
    if !wgpu::util::is_browser_webgpu_supported().await {
        return Err("no WebGPU adapter: this page offers no WebGPU (navigator.gpu)".into());
    }
    let desc = RenderDesc {
        width: canvas.width().max(1),
        height: canvas.height().max(1),
        backend: Backend::WebGpu,
        ..RenderDesc::default()
    };
    let instance = desc.backend.instance();
    // Selected before the canvas is bound: its context type cannot change.
    let adapter = og_render::request_adapter(&instance, &desc, None)
        .await
        .map_err(|e| e.to_string())?;
    if adapter.get_info().device_type == wgpu::DeviceType::Cpu {
        return Err(
            "the WebGPU adapter is a software one, whose frames a canvas cannot present".into(),
        );
    }
    let surface = instance
        .create_surface(wgpu::SurfaceTarget::OffscreenCanvas(canvas))
        .map_err(|e| format!("surface: {e}"))?;
    let renderer = Renderer::on_adapter(&desc, adapter, Some(surface))
        .await
        .map_err(|e| e.to_string())?;
    with(|s| s.renderer = Some(renderer));
    Ok(())
}

/// The surface, CSS px: its size, its device pixel ratio and its safe area
/// (top, right, bottom, left). The canvas's pixels follow.
#[wasm_bindgen]
pub fn og_ui_preview_surface(
    width: f32,
    height: f32,
    dpr: f32,
    safe_top: f32,
    safe_right: f32,
    safe_bottom: f32,
    safe_left: f32,
) {
    with(|s| {
        let mut v = s.preview.css();
        v.width = width.max(1.0);
        v.height = height.max(1.0);
        v.dpr = if dpr > 0.0 { dpr } else { 1.0 };
        v.safe_area = og_ui_model::Insets {
            left: safe_left,
            top: safe_top,
            right: safe_right,
            bottom: safe_bottom,
        };
        s.preview.set_viewport(v);
        if let Some(r) = &mut s.renderer {
            r.resize(
                (v.width * v.dpr).round() as u32,
                (v.height * v.dpr).round() as u32,
            );
        }
    });
}

/// The page's media answers and the settings a game's `UiDesc`, locale and
/// player would give: the scheme, `prefers-contrast: more`, reduced motion,
/// a coarse pointer, the text size, the writing direction and the locale.
#[wasm_bindgen]
pub fn og_ui_preview_settings(
    dark: bool,
    high_contrast: bool,
    reduced_motion: bool,
    coarse_pointer: bool,
    text_scale: f32,
    rtl: bool,
    language: String,
) {
    with(|s| {
        let mut v = s.preview.css();
        v.high_contrast = high_contrast;
        v.reduced_motion = reduced_motion;
        v.coarse_pointer = coarse_pointer;
        s.preview.set_viewport(v);
        s.preview.set_settings(Settings {
            dark,
            text_scale: if text_scale > 0.0 { text_scale } else { 1.0 },
            rtl,
            language,
        });
    });
}

/// A cooked pack's data over the default pack; none leaves the default
/// alone. OGWire `Result<void>`.
#[wasm_bindgen]
pub fn og_ui_preview_pack(bytes: Option<Vec<u8>>) -> Vec<u8> {
    wire::encode_result(with(|s| s.preview.set_pack(bytes.as_deref())))
}

/// A font file texts draw from. OGWire `Result<void>`.
#[wasm_bindgen]
pub fn og_ui_preview_font(bytes: Vec<u8>) -> Vec<u8> {
    wire::encode_result(with(|s| s.preview.add_font(bytes)))
}

/// The TSX renderer's transport: OGWire `UiPatch` to `UiPatchReply`.
#[wasm_bindgen]
pub fn og_ui_preview_patch(bytes: &[u8]) -> Vec<u8> {
    with(|s| s.preview.patch(bytes))
}

/// `og_ui_viewport`'s answer: OGWire `Viewport`.
#[wasm_bindgen]
pub fn og_ui_preview_viewport() -> Vec<u8> {
    with(|s| s.preview.viewport_wire())
}

/// `og_ui_layout`'s answer: OGWire `UiLayout`.
#[wasm_bindgen]
pub fn og_ui_preview_layout() -> Vec<u8> {
    with(|s| s.preview.layout_wire())
}

/// The pointer on the surface, CSS px; `inside` false once it left.
#[wasm_bindgen]
pub fn og_ui_preview_pointer(x: f32, y: f32, inside: bool, pressed: bool, released: bool) {
    with(|s| s.preview.pointer(x, y, inside, pressed, released));
}

#[wasm_bindgen]
pub fn og_ui_preview_wheel(dx: f32, dy: f32) {
    with(|s| s.preview.wheel(dx, dy));
}

/// A key pressed, by its `KeyboardEvent.code`.
#[wasm_bindgen]
pub fn og_ui_preview_key(code: String, shift: bool, ctrl: bool, alt: bool, meta: bool) {
    with(|s| s.preview.key(code, shift, ctrl, alt, meta));
}

/// Text typed into the focused `Input`.
#[wasm_bindgen]
pub fn og_ui_preview_text(text: &str) {
    with(|s| s.preview.text(text));
}

/// `og_i18n_locale`'s answer: OGWire `LocaleInfo`.
#[wasm_bindgen]
pub fn og_ui_preview_locale() -> Vec<u8> {
    with(|s| s.preview.locale_wire())
}

/// One frame at `seconds` of the page's UI clock: input, layout, paint and,
/// on an attached canvas, the draw. The events it fired answer the next op
/// batch. OGWire `Result<void>`.
#[wasm_bindgen]
pub fn og_ui_preview_frame(seconds: f64) -> Vec<u8> {
    wire::encode_result(with(|s| {
        if s.preview.frame(seconds) {
            // The scene's arena is the older one: the tree reuses its capacity.
            std::mem::swap(s.preview.paint_mut(), &mut s.scene.ui.paint);
        }
        s.scene.ui.paint.time = seconds as f32;
        if let Some(r) = &mut s.renderer {
            match r.render(&s.scene, &RenderTarget::Surface) {
                // Neither submitted a frame: the page draws the next one.
                Ok(_)
                | Err(og_render::RenderError::DeviceLost(_))
                | Err(og_render::RenderError::SurfaceOccluded) => {}
                Err(e) => return Err(e.to_string()),
            }
        }
        Ok(())
    }))
}
