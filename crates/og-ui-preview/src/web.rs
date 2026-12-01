//! The preview as a wasm-bindgen module (`packages/engine/src/ui/preview.ts`
//! loads it): one [`Preview`] a module instance, its frames drawn on an
//! OffscreenCanvas by og-ui-paint's paint pass on a WebGPU device of its
//! own, with no renderer. Values cross as the engine's: OGWire `UiPatch`,
//! `UiPatchReply`, `Viewport`, `UiLayout`, and `Result` for what can refuse.

use crate::{Preview, Settings};
use og_api::wire;
use og_ui_paint::{GroupCx, PaintBind, PaintRenderer, Under};
use std::cell::RefCell;
use wasm_bindgen::prelude::*;

/// The canvas's device, its surface and the paint pass drawing on it.
struct Canvas {
    device: wgpu::Device,
    queue: wgpu::Queue,
    surface: wgpu::Surface<'static>,
    config: wgpu::SurfaceConfiguration,
    paint: PaintRenderer,
    sprite_layout: wgpu::BindGroupLayout,
    sampler: wgpu::Sampler,
    /// What a run that samples nothing binds as group 1.
    white: wgpu::BindGroup,
}

struct State {
    preview: Preview,
    canvas: Option<Canvas>,
}

thread_local! {
    static STATE: RefCell<Option<State>> = const { RefCell::new(None) };
}

fn with<T>(f: impl FnOnce(&mut State) -> T) -> T {
    STATE.with(|s| {
        f(s.borrow_mut().get_or_insert_with(|| State {
            preview: Preview::new(),
            canvas: None,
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
    let (width, height) = (canvas.width().max(1), canvas.height().max(1));
    let instance = wgpu::Instance::new(wgpu::InstanceDescriptor {
        backends: wgpu::Backends::BROWSER_WEBGPU,
        ..wgpu::InstanceDescriptor::new_without_display_handle()
    });
    let surface = instance
        .create_surface(wgpu::SurfaceTarget::OffscreenCanvas(canvas))
        .map_err(|e| format!("surface: {e}"))?;
    let adapter = instance
        .request_adapter(&wgpu::RequestAdapterOptions {
            power_preference: wgpu::PowerPreference::HighPerformance,
            compatible_surface: Some(&surface),
            force_fallback_adapter: false,
            // The paint pass's needs, as the renderer's (og-render's init.rs).
            feature_level: wgpu::FeatureLevel::Compatibility,
            ..Default::default()
        })
        .await
        .map_err(|e| format!("no WebGPU adapter: {e}"))?;
    if adapter.get_info().device_type == wgpu::DeviceType::Cpu {
        return Err(
            "the WebGPU adapter is a software one, whose frames a canvas cannot present".into(),
        );
    }
    let (device, queue) = adapter
        .request_device(&wgpu::DeviceDescriptor {
            label: Some("og-ui-preview"),
            ..Default::default()
        })
        .await
        .map_err(|e| format!("no WebGPU device: {e}"))?;
    // The canvas's plain format: the paint pass blends encoded values in
    // it as CSS does, with no layer of its own.
    let caps = surface.get_capabilities(&adapter);
    let format = caps
        .formats
        .iter()
        .copied()
        .find(|f| {
            matches!(
                f,
                wgpu::TextureFormat::Bgra8Unorm | wgpu::TextureFormat::Rgba8Unorm
            )
        })
        .ok_or("the canvas offers no 8-bit format")?;
    // Premultiplied: the page shows through what the UI leaves clear.
    let alpha_mode = if caps
        .alpha_modes
        .contains(&wgpu::CompositeAlphaMode::PreMultiplied)
    {
        wgpu::CompositeAlphaMode::PreMultiplied
    } else {
        wgpu::CompositeAlphaMode::Opaque
    };
    let config = wgpu::SurfaceConfiguration {
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
        format,
        width,
        height,
        present_mode: wgpu::PresentMode::Fifo,
        alpha_mode,
        color_space: wgpu::SurfaceColorSpace::Srgb,
        view_formats: Vec::new(),
        desired_maximum_frame_latency: 2,
    };
    surface.configure(&device, &config);
    let sprite_layout = og_gpu::sprite_layout(&device);
    let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
        label: Some("ui preview"),
        address_mode_u: wgpu::AddressMode::ClampToEdge,
        address_mode_v: wgpu::AddressMode::ClampToEdge,
        mag_filter: wgpu::FilterMode::Linear,
        min_filter: wgpu::FilterMode::Linear,
        ..Default::default()
    });
    let white = og_gpu::target_texture(
        &device,
        "ui preview white",
        1,
        1,
        wgpu::TextureFormat::Rgba8Unorm,
        wgpu::TextureUsages::TEXTURE_BINDING,
    )
    .create_view(&Default::default());
    let white =
        og_gpu::sprite_bind_group(&device, &queue, &sprite_layout, &white, &sampler, [0.0; 4]);
    let paint = PaintRenderer::new(&device, format, &sprite_layout);
    with(|s| {
        s.canvas = Some(Canvas {
            device,
            queue,
            surface,
            config,
            paint,
            sprite_layout,
            sampler,
            white,
        })
    });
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
        if let Some(c) = &mut s.canvas {
            c.config.width = ((v.width * v.dpr).round() as u32).max(1);
            c.config.height = ((v.height * v.dpr).round() as u32).max(1);
            c.surface.configure(&c.device, &c.config);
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

/// The manifest of the bundle string tables come from. OGWire `Result<void>`.
#[wasm_bindgen]
pub fn og_ui_preview_bundle(manifest: &[u8]) -> Vec<u8> {
    wire::encode_result(with(|s| s.preview.set_bundle(manifest)))
}

/// The cooked string table `id`. OGWire `Result<void>`.
#[wasm_bindgen]
pub fn og_ui_preview_strings(id: &str, bytes: &[u8]) -> Vec<u8> {
    wire::encode_result(with(|s| s.preview.add_strings(id, bytes)))
}

#[wasm_bindgen]
pub fn og_ui_preview_t(key: String, args: Option<Vec<u8>>) -> String {
    with(|s| s.preview.t(key, args.as_deref()))
}

#[wasm_bindgen]
pub fn og_ui_preview_has(key: &str) -> bool {
    with(|s| s.preview.localization().catalog.has(key))
}

#[wasm_bindgen]
pub fn og_ui_preview_format_number(value: f64, format: Option<Vec<u8>>) -> String {
    with(|s| og_ui_next::wire::format_number(s.preview.localization(), value, format.as_deref()))
}

#[wasm_bindgen]
pub fn og_ui_preview_format_compact(value: f64, decimals: Option<u32>) -> String {
    with(|s| og_ui_next::wire::format_compact(s.preview.localization(), value, decimals))
}

#[wasm_bindgen]
pub fn og_ui_preview_format_currency(amount: f64, currency: &str) -> String {
    with(|s| og_ui_next::wire::format_currency(s.preview.localization(), amount, currency))
}

#[wasm_bindgen]
pub fn og_ui_preview_format_date(time_ms: f64, format: Option<Vec<u8>>) -> String {
    with(|s| og_ui_next::wire::format_date(s.preview.localization(), time_ms, format.as_deref()))
}

#[wasm_bindgen]
pub fn og_ui_preview_format_time(time_ms: f64, format: Option<Vec<u8>>) -> String {
    with(|s| og_ui_next::wire::format_time(s.preview.localization(), time_ms, format.as_deref()))
}

#[wasm_bindgen]
pub fn og_ui_preview_format_duration(seconds: f64, style: Option<String>) -> String {
    with(|s| og_ui_next::wire::format_duration(s.preview.localization(), seconds, style.as_deref()))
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
        s.preview.frame(seconds);
        s.preview.paint_mut().time = seconds as f32;
        match &mut s.canvas {
            Some(c) => draw(c, &s.preview),
            None => Ok(()),
        }
    }))
}

/// The last paint drawn on the canvas: its upload, its groups' layers, then
/// the main list over a clear frame.
fn draw(c: &mut Canvas, preview: &Preview) -> Result<(), String> {
    let frame = match c.surface.get_current_texture() {
        wgpu::CurrentSurfaceTexture::Success(t) | wgpu::CurrentSurfaceTexture::Suboptimal(t) => t,
        // No frame to draw this time: the page draws the next one.
        wgpu::CurrentSurfaceTexture::Timeout | wgpu::CurrentSurfaceTexture::Occluded => {
            return Ok(());
        }
        other => {
            c.surface.configure(&c.device, &c.config);
            return Err(format!("the canvas gave no frame: {other:?}"));
        }
    };
    let paint = preview.paint();
    {
        let atlas = preview.atlas();
        let glyphs = atlas.lock().unwrap_or_else(|e| e.into_inner());
        // No textures: an image waits (the page has none to give yet).
        c.paint.upload(
            &c.device,
            &c.queue,
            paint,
            &glyphs,
            |_| false,
            0,
            (c.config.width, c.config.height),
        );
    }
    let view = frame.texture.create_view(&Default::default());
    let mut encoder = c
        .device
        .create_command_encoder(&wgpu::CommandEncoderDescriptor {
            label: Some("ui preview"),
        });
    let white = &c.white;
    let group1 = |_: PaintBind| white;
    let cx = GroupCx {
        device: &c.device,
        queue: &c.queue,
        group1: &group1,
        layout: &c.sprite_layout,
        sampler: &c.sampler,
        materials: &[],
        time: paint.time,
    };
    let clear = wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT);
    if c.paint.drawn() && !paint.is_empty() {
        c.paint.record_groups(&mut encoder, &cx);
        // A canvas frame is not readable: a backdrop outside a group reads nothing.
        c.paint
            .record_main(&mut encoder, &cx, &view, clear, Under::None);
    } else {
        encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("ui preview clear"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: &view,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: clear,
                    store: wgpu::StoreOp::Store,
                },
            })],
            depth_stencil_attachment: None,
            timestamp_writes: None,
            occlusion_query_set: None,
            multiview_mask: None,
        });
    }
    c.queue.submit(Some(encoder.finish()));
    c.queue.present(frame);
    Ok(())
}
