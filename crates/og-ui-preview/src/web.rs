//! High-fidelity UI preview v2 wasm-bindgen module (`packages/engine/src/ui/preview.ts`).
//!
//! Renders `og-ui` frames on an `OffscreenCanvas` via `og-ui-paint` with
//! cooked icon atlases, nine-slice/image textures, custom UI materials, `<Effect>`
//! blobs, and Web IME composition state.

use crate::{Preview, Settings};
use og_api::wire;
use og_ui_paint::{GroupCx, PaintBind, PaintRenderer, Under};
use std::cell::RefCell;
use std::collections::BTreeMap;
use wasm_bindgen::prelude::*;

/// Uploaded GPU texture bound to a 1-based preview texture slot.
struct UploadedTexture {
    _texture: wgpu::Texture,
    view: wgpu::TextureView,
    bind_group: wgpu::BindGroup,
    revision: u64,
}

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
    /// Uploaded preview textures keyed by 1-based slot.
    textures: BTreeMap<u32, UploadedTexture>,
    texture_rev_counter: u64,
}

struct State {
    preview: Preview,
    canvas: Option<Canvas>,
    /// Textures queued before `og_ui_preview_attach` creates the WebGPU device.
    pending_textures: Vec<(u32, u32, u32, Vec<u8>)>,
}

thread_local! {
    static STATE: RefCell<Option<State>> = const { RefCell::new(None) };
}

fn with<T>(f: impl FnOnce(&mut State) -> T) -> T {
    STATE.with(|s| {
        f(s.borrow_mut().get_or_insert_with(|| State {
            preview: Preview::new(),
            canvas: None,
            pending_textures: Vec::new(),
        }))
    })
}

fn upload_gpu_texture(c: &mut Canvas, slot: u32, width: u32, height: u32, rgba: &[u8]) {
    let w = width.max(1);
    let h = height.max(1);
    let expected = (w * h * 4) as usize;
    let tex = og_gpu::target_texture(
        &c.device,
        "ui preview texture",
        w,
        h,
        wgpu::TextureFormat::Rgba8UnormSrgb,
        wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
    );
    if rgba.len() >= expected {
        c.queue.write_texture(
            tex.as_image_copy(),
            &rgba[..expected],
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(w * 4),
                rows_per_image: Some(h),
            },
            wgpu::Extent3d {
                width: w,
                height: h,
                depth_or_array_layers: 1,
            },
        );
    }
    let view = tex.create_view(&Default::default());
    let bind_group = og_gpu::sprite_bind_group(
        &c.device,
        &c.queue,
        &c.sprite_layout,
        &view,
        &c.sampler,
        [0.0; 4],
    );
    c.texture_rev_counter += 1;
    c.textures.insert(
        slot,
        UploadedTexture {
            _texture: tex,
            view,
            bind_group,
            revision: c.texture_rev_counter,
        },
    );
}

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
        let mut c = Canvas {
            device,
            queue,
            surface,
            config,
            paint,
            sprite_layout,
            sampler,
            white,
            textures: BTreeMap::new(),
            texture_rev_counter: 0,
        };
        for (slot, w, h, rgba) in s.pending_textures.drain(..) {
            upload_gpu_texture(&mut c, slot, w, h, &rgba);
        }
        s.canvas = Some(c);
    });
    Ok(())
}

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

#[wasm_bindgen]
pub fn og_ui_preview_settings(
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
            text_scale: if text_scale > 0.0 { text_scale } else { 1.0 },
            rtl,
            language,
        });
    });
}

#[wasm_bindgen]
pub fn og_ui_preview_pack(bytes: Option<Vec<u8>>) -> Vec<u8> {
    wire::encode_result(with(|s| s.preview.set_pack(bytes.as_deref())))
}

#[wasm_bindgen]
pub fn og_ui_preview_font(bytes: Vec<u8>) -> Vec<u8> {
    wire::encode_result(with(|s| s.preview.add_font(bytes)))
}

/// Loads a cooked icon atlas (`font_bytes` + `cells_bin`) into the preview.
#[wasm_bindgen]
pub fn og_ui_preview_icon_atlas(font_bytes: Vec<u8>, cells_bin: Vec<u8>) -> Vec<u8> {
    wire::encode_result(with(|s| s.preview.set_icon_atlas(&font_bytes, &cells_bin)))
}

/// Uploads an RGBA8 texture to `PaintRenderer` for `<Image src={handle}>` and `nine-*` frames.
#[wasm_bindgen]
pub fn og_ui_preview_texture(
    name: String,
    handle: u64,
    width: u32,
    height: u32,
    rgba: Vec<u8>,
) -> Vec<u8> {
    wire::encode_result(with(|s| {
        let slot = s.preview.add_texture(name, handle, width, height);
        if let Some(c) = &mut s.canvas {
            upload_gpu_texture(c, slot, width, height, &rgba);
        } else {
            s.pending_textures.push((slot, width, height, rgba));
        }
        Ok::<(), String>(())
    }))
}

/// Registers a custom `UiMaterialShader` for `material-*` and `<View material={...}>`.
#[wasm_bindgen]
pub fn og_ui_preview_material(name: String, wgsl: String, params_bin: Vec<u8>) -> Vec<u8> {
    wire::encode_result(with(|s| {
        s.preview.add_material(name, wgsl, &params_bin).map(|_| ())
    }))
}

/// Registers a cooked VFX blob for `<Effect>` preview rendering.
#[wasm_bindgen]
pub fn og_ui_preview_effect(name: String, vfx_bytes: Vec<u8>) -> Vec<u8> {
    wire::encode_result(with(|s| s.preview.add_effect(name, vfx_bytes).map(|_| ())))
}

/// Delivers Web IME `compositionupdate` / `compositionend` preedit state.
#[wasm_bindgen]
pub fn og_ui_preview_composition(preedit: Option<String>) {
    with(|s| s.preview.set_composition(preedit));
}

#[wasm_bindgen]
pub fn og_ui_preview_patch(bytes: &[u8]) -> Vec<u8> {
    with(|s| s.preview.patch(bytes))
}

#[wasm_bindgen]
pub fn og_ui_preview_viewport() -> Vec<u8> {
    with(|s| s.preview.viewport_wire())
}

#[wasm_bindgen]
pub fn og_ui_preview_layout() -> Vec<u8> {
    with(|s| s.preview.layout_wire())
}

#[wasm_bindgen]
pub fn og_ui_preview_pointer(x: f32, y: f32, inside: bool, pressed: bool, released: bool) {
    with(|s| s.preview.pointer(x, y, inside, pressed, released));
}

#[wasm_bindgen]
pub fn og_ui_preview_wheel(dx: f32, dy: f32) {
    with(|s| s.preview.wheel(dx, dy));
}

#[wasm_bindgen]
pub fn og_ui_preview_key(code: String, shift: bool, ctrl: bool, alt: bool, meta: bool) {
    with(|s| s.preview.key(code, shift, ctrl, alt, meta));
}

#[wasm_bindgen]
pub fn og_ui_preview_text(text: &str) {
    with(|s| s.preview.text(text));
}

#[wasm_bindgen]
pub fn og_ui_preview_bundle(manifest: &[u8]) -> Vec<u8> {
    wire::encode_result(with(|s| s.preview.set_bundle(manifest)))
}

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
    with(|s| og_ui::wire::format_number(s.preview.localization(), value, format.as_deref()))
}

#[wasm_bindgen]
pub fn og_ui_preview_format_compact(value: f64, decimals: Option<u32>) -> String {
    with(|s| og_ui::wire::format_compact(s.preview.localization(), value, decimals))
}

#[wasm_bindgen]
pub fn og_ui_preview_format_currency(amount: f64, currency: &str) -> String {
    with(|s| og_ui::wire::format_currency(s.preview.localization(), amount, currency))
}

#[wasm_bindgen]
pub fn og_ui_preview_format_date(time_ms: f64, format: Option<Vec<u8>>) -> String {
    with(|s| og_ui::wire::format_date(s.preview.localization(), time_ms, format.as_deref()))
}

#[wasm_bindgen]
pub fn og_ui_preview_format_time(time_ms: f64, format: Option<Vec<u8>>) -> String {
    with(|s| og_ui::wire::format_time(s.preview.localization(), time_ms, format.as_deref()))
}

#[wasm_bindgen]
pub fn og_ui_preview_format_duration(seconds: f64, style: Option<String>) -> String {
    with(|s| og_ui::wire::format_duration(s.preview.localization(), seconds, style.as_deref()))
}

#[wasm_bindgen]
pub fn og_ui_preview_locale() -> Vec<u8> {
    with(|s| s.preview.locale_wire())
}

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

fn draw(c: &mut Canvas, preview: &Preview) -> Result<(), String> {
    let frame = match c.surface.get_current_texture() {
        wgpu::CurrentSurfaceTexture::Success(t) | wgpu::CurrentSurfaceTexture::Suboptimal(t) => t,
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
        let textures = &c.textures;
        c.paint.upload(
            &c.device,
            &c.queue,
            paint,
            &glyphs,
            |h| textures.contains_key(&(h.index() as u32 + 1)),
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
    let textures = &c.textures;
    let group1 = |bind: PaintBind| match bind {
        PaintBind::Texture(h) => textures
            .get(&(h.index() as u32 + 1))
            .map_or(white, |t| &t.bind_group),
        _ => white,
    };
    let texture_revision =
        |h: og_draw::TextureHandle| textures.get(&(h.index() as u32 + 1)).map(|t| t.revision);
    let texture_view = |h: og_draw::TextureHandle| {
        textures
            .get(&(h.index() as u32 + 1))
            .map(|t| t.view.clone())
    };
    let cx = GroupCx {
        device: &c.device,
        queue: &c.queue,
        group1: &group1,
        layout: &c.sprite_layout,
        sampler: &c.sampler,
        materials: preview.material_shaders(),
        time: paint.time,
        texture_revision: &texture_revision,
        texture_view: &texture_view,
    };
    let clear = wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT);
    if c.paint.drawn() && !paint.is_empty() {
        c.paint.record_groups(&mut encoder, &cx);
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
