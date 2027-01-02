//! Origin Engine web host: the binding symbols
//! of `crates/og-api/api/<module>.rs` as a wasm-bindgen module (`origin-engine.wasm`)
//! over an `og_ecs::World` and the renderer. It runs inside a dedicated
//! Worker; the main thread transfers it an OffscreenCanvas and pumps input
//! (`packages/engine/src/web/`).
//!
//! - `src/generated/glue.rs` (`og api gen`) exports every symbol and calls
//!   the `og_api::host` trait method of the same name; `src/host.rs`
//!   states the web wire types and expands the traits' shared
//!   implementation (`og_runtime::host_impl`), so a member missing there is
//!   a build error.
//! - Column views are byte offsets into the module's memory; the Worker
//!   loader makes typed arrays over `memory.buffer` at them, so a system
//!   reads and writes engine memory without a copy.
//! - The dispatcher is a JavaScript function installed once; the engine calls
//!   it for every system, command and facts call.
//! - `og_web_attach_canvas` puts the renderer on an OffscreenCanvas
//!   (WebGPU, the only web backend); `og_engine_frame` then ticks and
//!   renders.
//! - og-probe is mounted by the runtime; the Worker hands each frame of the
//!   shell's request ring to `og_engine_call`. A capture renders offscreen
//!   and starts the readback; the frame is answered by the next call once the
//!   copy has landed (requested on tick N, answered on N + 1), so the ring's
//!   `capture` is retried by the Worker until it answers.
//! - Cooked files reach the runtime through `og_web_put_file` (the Worker
//!   fetches the game's bundle before creating the engine). Textures are
//!   pulled, as natively: the texture hook hands each Basis texture the
//!   runtime asks for, from whichever bundle or pack it read it, to the
//!   Worker's transcoder (`og_web_set_transcoder`, a pool of Workers running
//!   Binomial's Basis transcoder, `src/web/basis.ts`) with the encoding the
//!   renderer takes for its kind, and answers Pending until it comes back
//!   with `og_web_put_texture` (RGBA8 level 0) or
//!   `og_web_put_texture_encoded` (every level of a block format). The
//!   boot's cache fill (`og_web_prepare_textures`) asks for the game's
//!   bundle's textures the same way before the game starts.

#![cfg_attr(target_arch = "wasm32", feature(alloc_error_hook))]

/// The exports, one per binding symbol (`og api gen`).
#[doc(hidden)]
#[rustfmt::skip]
#[path = "generated/glue.rs"]
pub mod glue;
mod assets;
mod audio;
mod hooks;
mod host;

pub(crate) use hooks::{WebHooks, clock_ms, epoch_ms};
use og_api::wire;
use og_core::IdMap;

/// The engine's heap, counted for the probe's `memory` (og-core's `alloc`).
#[cfg(target_arch = "wasm32")]
#[global_allocator]
static HEAP: og_runtime::CountingAlloc<std::alloc::System> =
    og_runtime::CountingAlloc(std::alloc::System);
use std::cell::RefCell;
use std::collections::BTreeMap;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use wasm_bindgen::prelude::*;

/// Registers the compiled identity before the loader checks it or binds an ABI.
#[wasm_bindgen(start)]
fn init_build_identity() {
    og_build_id::init();
}

/// The web host: a unit type, since the engines live in the runtime's
/// thread-local tables.
pub struct WebHost;

/// A fetched cooked file with the optional SRI integrity pin it was verified against.
type CachedFile = (Option<String>, Result<Vec<u8>, String>);

thread_local! {
    /// Cooked files the Worker fetched, by path, with the SRI integrity pin
    /// they were verified against (`None` if fetched unpinned). A streaming
    /// group's pack stays only until the engine reads it (or lets go of it).
    static FILES: RefCell<BTreeMap<String, CachedFile>> = const { RefCell::new(BTreeMap::new()) };
    /// Textures the Worker's transcoders prepared, by [`assets::TextureKey`]
    /// (the native cache's key: og-bundle's `CookedTexture::prepared_key`).
    static TEXTURES: RefCell<BTreeMap<assets::TextureKey, og_render::TextureSource>> = const { RefCell::new(BTreeMap::new()) };
    /// ETC1S normal-mode textures whose RGBA fallback needs XYZ restored.
    static NORMAL_XYRA: RefCell<std::collections::BTreeSet<assets::TextureKey>> = const { RefCell::new(std::collections::BTreeSet::new()) };
    /// The encodings each engine's attached renderer takes.
    static FORMATS: RefCell<IdMap<u32, og_render::TextureFormats>> = const { RefCell::new(IdMap::new()) };
    /// The device each engine's attached renderer runs on, as `og_web_gpu` answers it.
    static GPUS: RefCell<IdMap<u32, wire::WebGpuReport>> = const { RefCell::new(IdMap::new()) };
    /// Bytes received and expected of each file the Worker is fetching
    /// (`og_web_file_progress`), for og.stream's and og.load's progress;
    /// dropped when the file lands.
    static PROGRESS: RefCell<BTreeMap<String, (f64, f64)>> = const { RefCell::new(BTreeMap::new()) };
    /// The Worker's loading screen (`og_web_set_loading`): its
    /// `report(engine, stage, fraction, label)` and `idle(engine)`.
    static LOADING: RefCell<Option<(js_sys::Function, js_sys::Function)>> = const { RefCell::new(None) };
    /// Paths handed to the fetcher and not answered yet, with the requested SRI pin,
    /// so each is asked for once at a time.
    static REQUESTED: RefCell<BTreeMap<String, Option<String>>> = const { RefCell::new(BTreeMap::new()) };
    /// Packs let go of while they were fetched, with their group's texture
    /// ids: dropped, textures and all, when they land.
    static ORPHANED: RefCell<BTreeMap<String, Vec<String>>> = const { RefCell::new(BTreeMap::new()) };
    /// Render-target sizes the shell asked for, by engine, applied before the next frame.
    static RESIZES: RefCell<IdMap<u32, (u32, u32)>> = const { RefCell::new(IdMap::new()) };
    /// The page's dynamic range where it changed, by engine, applied before the next frame.
    static RANGES: RefCell<IdMap<u32, bool>> = const { RefCell::new(IdMap::new()) };
    /// The Worker's `fetch(path)` for files nobody fetched yet.
    static FETCHER: RefCell<Option<js_sys::Function>> = const { RefCell::new(None) };
    /// The Worker's `transcode(key, ktx2, target)`, the only way a Basis
    /// texture reaches the engine on the web: the texture hook asks it for
    /// each texture the runtime asks for and has not had prepared, and it
    /// answers with `og_web_put_texture*` or `og_web_fail_texture`.
    static TRANSCODER: RefCell<Option<js_sys::Function>> = const { RefCell::new(None) };
    /// Textures handed to the transcoder and not answered yet, and those
    /// it failed, with the reason.
    static TRANSCODING: RefCell<std::collections::BTreeSet<assets::TextureKey>> = const { RefCell::new(std::collections::BTreeSet::new()) };
    static UNTRANSCODED: RefCell<BTreeMap<assets::TextureKey, String>> = const { RefCell::new(BTreeMap::new()) };
    /// The Worker's streamed-video decoders (`og_web_install_video`): its
    /// `stream(index)` with the IDL's OGWire `WebVideoStreamIndex`,
    /// `frame(stream, player, frame, looped)` and `chunk(stream, n, data)`,
    /// and the decoder it chose.
    static VIDEO: RefCell<Option<crate::assets::VideoHost>> = const { RefCell::new(None) };
    /// The Worker's `inflate(key, bytes)` (DecompressionStream), and what it answered by key.
    static INFLATER: RefCell<Option<js_sys::Function>> = const { RefCell::new(None) };
    static INFLATED: RefCell<IdMap<u64, Result<Vec<u8>, String>>> = const { RefCell::new(IdMap::new()) };
    /// The Worker's `decodeImage(key, bytes)` (createImageBitmap), and what it answered by key.
    static IMAGE_DECODER: RefCell<Option<js_sys::Function>> = const { RefCell::new(None) };
    static DECODED_IMAGES: RefCell<IdMap<u64, Result<og_runtime::Decoded, String>>> = const { RefCell::new(IdMap::new()) };
    /// `performance`, its `now` method, and its cached `timeOrigin`, where the global has them.
    static PERFORMANCE: Option<(JsValue, js_sys::Function, f64)> = {
        let performance = js_sys::Reflect::get(&js_sys::global(), &JsValue::from_str("performance")).ok();
        performance.and_then(|p| {
            let now = js_sys::Reflect::get(&p, &JsValue::from_str("now")).ok()?;
            let origin = js_sys::Reflect::get(&p, &JsValue::from_str("timeOrigin"))
                .ok()
                .and_then(|v| v.as_f64())
                .unwrap_or(0.0);
            Some((p, now.dyn_into::<js_sys::Function>().ok()?, origin))
        })
    };
}

/// The play surface the UI lays out in: `{ width, height, dpr, safeArea?,
/// smallWidth?, smallHeight?, largeWidth?, largeHeight?, coarsePointer?, reducedMotion?, highContrast?, reducedTransparency?,
/// macKeys? }` in CSS pixels (reducedMotion, highContrast and
/// reducedTransparency the page's `prefers-reduced-motion`,
/// `prefers-contrast` and `prefers-reduced-transparency`; macKeys an Apple
/// platform's editing keys in text controls).
/// Takes the IDL's Viewport as OGWire and answers an OGWire Result<void>.
#[wasm_bindgen]
pub fn og_web_set_viewport(engine: u32, viewport: &[u8]) -> Vec<u8> {
    let parsed = og_api::wire::decode(Some(viewport), "viewport");
    og_api::wire::encode_result(parsed.and_then(|v| og_runtime::set_viewport(engine, v)))
}

/// Resize an engine's display target to `width`×`height` device pixels (the
/// shell's canvas after a resize or an orientation change). Applied before
/// the next rendered frame, never during one; a size of 0 is taken as 1.
#[wasm_bindgen]
pub fn og_web_resize(engine: u32, width: u32, height: u32) {
    RESIZES.with(|r| r.borrow_mut().insert(engine, (width.max(1), height.max(1))));
}

/// The size `og_web_resize` asked for since the last frame, taken once.
#[cfg_attr(not(target_arch = "wasm32"), allow(dead_code))]
fn take_resize(engine: u32) -> Option<(u32, u32)> {
    RESIZES.with(|r| r.borrow_mut().remove(&engine))
}

/// The page's `(dynamic-range: high)` changed: a display that reported it
/// late, turned it on or off, or a window moved to another. The canvas follows
/// with its next frame ([`og_render::Renderer::set_high_dynamic_range`]).
#[wasm_bindgen]
pub fn og_web_set_dynamic_range(engine: u32, high: bool) {
    RANGES.with(|r| r.borrow_mut().insert(engine, high));
}

/// The range `og_web_set_dynamic_range` told since the last frame, taken once.
#[cfg_attr(not(target_arch = "wasm32"), allow(dead_code))]
fn take_range(engine: u32) -> Option<bool> {
    RANGES.with(|r| r.borrow_mut().remove(&engine))
}

/// The engine is destroyed: what its attached renderer recorded, and a
/// resize or a canvas it never drew, are dropped.
pub(crate) fn forget_engine(engine: u32) {
    FORMATS.with(|f| f.borrow_mut().remove(&engine));
    GPUS.with(|g| g.borrow_mut().remove(&engine));
    RESIZES.with(|r| r.borrow_mut().remove(&engine));
    RANGES.with(|r| r.borrow_mut().remove(&engine));
    #[cfg(target_arch = "wasm32")]
    canvas::forget_canvas(engine);
}

/// What the engine holds (og-runtime's `memory_report`, the probe's
/// `memory`: the wasm linear memory, the counted heap, the world, the
/// streaming budget, the audio), as OGWire Result<Option<ProbeMemory>>: the engine Worker's `memory` call,
/// which a publish page answers without the probe's dev members.
#[wasm_bindgen]
pub fn og_web_memory(engine: u32) -> Vec<u8> {
    wire::encode_result(Ok::<_, String>(og_runtime::memory_report_typed(engine)))
}

/// A development build's live edit (the UI gallery, `__runtime_probe__.devFiles`):
/// the re-cooked files the Worker put applied in place, without a hot
/// reload (og_runtime::dev_refresh). OGWire Result<HostDevRefresh>.
#[cfg(not(feature = "publish"))]
#[wasm_bindgen]
pub fn og_web_dev_refresh(engine: u32) -> Vec<u8> {
    wire::encode_result(og_runtime::dev_refresh(engine))
}

/// The WebGPU limits a crash report and a boot sample carry (field telemetry,
/// `shell/telemetry.ts` GPU_LIMITS), each with
/// the device's value.
const GPU_LIMITS: [&str; 14] = [
    "maxTextureDimension2D",
    "maxTextureArrayLayers",
    "maxBindGroups",
    "maxSampledTexturesPerShaderStage",
    "maxStorageBuffersPerShaderStage",
    "maxStorageTexturesPerShaderStage",
    "maxUniformBufferBindingSize",
    "maxStorageBufferBindingSize",
    "maxBufferSize",
    "maxVertexBuffers",
    "maxColorAttachments",
    "maxColorAttachmentBytesPerSample",
    "maxComputeWorkgroupStorageSize",
    "maxComputeInvocationsPerWorkgroup",
];

/// The device the renderer runs on, for field telemetry: its limits by their
/// WebGPU names (GPU_LIMITS), the WebGPU features it was created with, and
/// whether its adapter is a fallback (software) one. The vendor and
/// architecture are the Worker's to add (wgpu does not carry them on the web).
#[cfg_attr(not(target_arch = "wasm32"), allow(dead_code))]
fn gpu_report(
    limits: &og_render::wgpu::Limits,
    features: og_render::wgpu::Features,
    fallback: bool,
) -> wire::WebGpuReport {
    let l = limits;
    let values: [u64; 14] = [
        l.max_texture_dimension_2d.into(),
        l.max_texture_array_layers.into(),
        l.max_bind_groups.into(),
        l.max_sampled_textures_per_shader_stage.into(),
        l.max_storage_buffers_per_shader_stage.into(),
        l.max_storage_textures_per_shader_stage.into(),
        l.max_uniform_buffer_binding_size,
        l.max_storage_buffer_binding_size,
        l.max_buffer_size,
        l.max_vertex_buffers.into(),
        l.max_color_attachments.into(),
        l.max_color_attachment_bytes_per_sample.into(),
        l.max_compute_workgroup_storage_size.into(),
        l.max_compute_invocations_per_workgroup.into(),
    ];
    let named = [
        (
            "texture-compression-bc",
            og_render::wgpu::Features::TEXTURE_COMPRESSION_BC,
        ),
        (
            "texture-compression-astc",
            og_render::wgpu::Features::TEXTURE_COMPRESSION_ASTC,
        ),
        (
            "texture-compression-etc2",
            og_render::wgpu::Features::TEXTURE_COMPRESSION_ETC2,
        ),
        ("shader-f16", og_render::wgpu::Features::SHADER_F16),
        (
            "timestamp-query",
            og_render::wgpu::Features::TIMESTAMP_QUERY,
        ),
        (
            "float32-filterable",
            og_render::wgpu::Features::FLOAT32_FILTERABLE,
        ),
        (
            "rg11b10ufloat-renderable",
            og_render::wgpu::Features::RG11B10UFLOAT_RENDERABLE,
        ),
        (
            "indirect-first-instance",
            og_render::wgpu::Features::INDIRECT_FIRST_INSTANCE,
        ),
        (
            "depth-clip-control",
            og_render::wgpu::Features::DEPTH_CLIP_CONTROL,
        ),
        ("subgroups", og_render::wgpu::Features::SUBGROUP),
    ];
    wire::WebGpuReport {
        fallback,
        limits: GPU_LIMITS
            .iter()
            .zip(values)
            .map(|(k, v)| (k.to_string(), v as f64))
            .collect(),
        features: named
            .iter()
            .filter(|(_, f)| features.contains(*f))
            .map(|(n, _)| n.to_string())
            .collect(),
    }
}

/// The device the engine's renderer runs on (`gpu_report`), as OGWire Option<WebGpuReport>, or
/// `null` before a canvas is attached: the Worker reads it after attaching
/// and sends it with `ready` when the page counts field telemetry.
#[wasm_bindgen]
pub fn og_web_gpu(engine: u32) -> Vec<u8> {
    wire::encode_value(&GPUS.with(|g| g.borrow().get(&engine).cloned()))
}

/// Brackets the probe's `frame` (a harness stepping one tick and one
/// render) with `scripted` and `display` (og-runtime's `FrameKind`): a
/// scripted frame draws at the configured quality, never waits and is no
/// sample of automatic quality.
#[wasm_bindgen]
pub fn og_web_frame_kind(engine: u32, kind: &str) -> Vec<u8> {
    let kind = match kind {
        "prepare" => Ok(og_runtime::FrameKind::Prepare),
        _ => og_runtime::FrameKind::parse(kind),
    };
    wire::encode_result(kind.map(|kind| {
        og_runtime::set_frame_kind(engine, kind);
    }))
}

/// What the browser granted the pointer lock: raw movement now (`active`),
/// and whether it refused unadjustedMovement (`unsupported`): og.input.mouse.
#[wasm_bindgen]
pub fn og_web_mouse_report(engine: u32, active: bool, unsupported: bool) {
    og_runtime::set_mouse_report(engine, active, unsupported);
}

/// Decodes a packed batch of 64-byte input-ring slots directly in Rust and
/// injects them into the engine in a single FFI crossing.
#[wasm_bindgen]
pub fn og_web_pump_input_ring(
    engine: u32,
    slots: &[u8],
    now_epoch_ms: f64,
    ahead_ms: f64,
    tick_ms: f64,
) -> u32 {
    og_runtime::pump_input_ring(engine, slots, now_epoch_ms, ahead_ms, tick_ms)
}

/// A test hook: destroy the engine's GPU device, as iOS Safari does to a
/// page left in the background; the next frame finds it lost and the
/// renderer is made again on a new device, the game going on. The engine
/// Worker's `loseDevice` call (the browser check of device loss). False
/// without a renderer. Development only (`capture.ts` runs dev wasm).
#[cfg(not(feature = "publish"))]
#[wasm_bindgen]
pub fn og_web_lose_device(engine: u32) -> bool {
    og_runtime::lose_device(engine)
}

/// The frames the engine's renderer drew that the GPU has not finished
/// (og-render's `Renderer::frames_in_flight`): the engine Worker's harness
/// `frame` answers once one is left, the bound a native offscreen draw
/// keeps, so its frames never run ahead of the GPU.
#[wasm_bindgen]
pub fn og_web_frames_in_flight(engine: u32) -> u32 {
    og_runtime::frames_in_flight(engine)
}

/// Make one pipeline the engine's renderer has not used yet (og-render's
/// `Renderer::warm`): the engine Worker calls it in idle time behind the
/// play gate, until it answers false, so the pipelines of the passes the
/// first frame did not draw compile before play rather than in a frame of
/// it.
#[wasm_bindgen]
pub fn og_web_warm(engine: u32) -> bool {
    og_runtime::warm_renderer(engine)
}

/// The work a played tick first reaches, done without a tick
/// (og_runtime::warm_tick): the engine Worker calls it once behind the play
/// gate, after the first frame, so the first played frame does not build
/// the UI's documents or the height fields' chunk shapes (nor compile
/// their code) for the first time.
#[wasm_bindgen]
pub fn og_web_warm_tick(engine: u32) {
    og_runtime::warm_tick(engine)
}

/// How the renderer's pipeline cache makes its pipelines (og-render
/// `set_pipeline_mode`): `"async"` with the browser's createRenderPipelineAsync,
/// `"prewarm"` only for those
/// warmed behind the play gate (`og_web_warm`), else (`"sync"`)
/// each at once. The engine's wasm only.
#[cfg(target_arch = "wasm32")]
#[wasm_bindgen]
pub fn og_web_pipeline_mode(mode: String) {
    og_render::set_pipeline_mode(match mode.as_str() {
        "async" => og_render::PipelineMode::Async,
        "prewarm" => og_render::PipelineMode::Prewarm,
        _ => og_render::PipelineMode::Sync,
    });
}

/// The pipelines the cache made each way so far (og-render
/// `pipeline_stats`), as OGWire WebPipelineStats:
/// `requested - settled` compile now.
#[cfg(target_arch = "wasm32")]
#[wasm_bindgen]
pub fn og_web_pipeline_stats() -> Vec<u8> {
    let s = og_render::pipeline_stats();
    wire::encode_value(&wire::WebPipelineStats {
        requested: s.requested,
        settled: s.settled,
        frame_pending: og_render::frame_pipelines_pending(),
        sync: s.sync,
        waited: s.waited,
        asks: s.asks,
    })
}

/// Every pipeline asked for asynchronously so far (og-render
/// `pipeline_compiles`), as OGWire List<WebPipelineCompile>: perf's
/// report lists the UI's and the overlay's.
#[cfg(target_arch = "wasm32")]
#[wasm_bindgen]
pub fn og_web_pipeline_compiles() -> Vec<u8> {
    let all: Vec<_> = og_render::pipeline_compiles()
        .into_iter()
        .map(|c| wire::WebPipelineCompile {
            label: c.label,
            asked: c.asked,
            dispatched: c.dispatched,
            made: c.made,
            how: c.how.map(str::to_string),
        })
        .collect();
    wire::encode_value(&all)
}

/// The draws the last frame skipped and the work it left for a later frame,
/// including a fallback canvas's pending first presentation. The Worker
/// draws the first frame again until it is 0.
#[wasm_bindgen]
pub fn og_web_frame_skipped() -> u32 {
    let skipped = og_render::frame_skipped();
    #[cfg(target_arch = "wasm32")]
    return skipped + u32::from(canvas::present_pending());
    #[cfg(not(target_arch = "wasm32"))]
    skipped
}

/// the bytes a display frame uploads at most (0: no limit;
/// og-render's `set_upload_budget`); a texture past it is drawn from a
/// stand-in and uploaded by a later frame.
#[wasm_bindgen]
pub fn og_web_upload_budget(bytes: f64) {
    og_render::set_upload_budget(bytes as u64);
}

/// the textures still drawn from their stand-ins after the last
/// frame (the Worker draws the first frame again until none is left).
#[wasm_bindgen]
pub fn og_web_textures_deferred() -> u32 {
    og_render::textures_deferred()
}

/// the meshes still waiting for a later frame's upload (the Worker draws the
/// first frame again until none is left).
#[wasm_bindgen]
pub fn og_web_meshes_deferred() -> u32 {
    og_render::meshes_deferred()
}

/// Font-pack faces the locale's chain still waits for:
/// the Worker draws the first frame again until none is left.
#[wasm_bindgen]
pub fn og_web_fonts_pending() -> u32 {
    og_runtime::fonts_pending()
}

/// The page opens the game: its own bar stands at `from`, and its gate takes
/// the player's first press before the loading screen comes off. Without
/// `from` a harness opens it, which has neither.
#[wasm_bindgen]
pub fn og_web_gate(engine: u32, from: Option<f32>) {
    og_runtime::set_loading_gate(engine, from);
}

/// The gate had its press.
#[wasm_bindgen]
pub fn og_web_pressed(engine: u32) {
    og_runtime::loading_pressed(engine);
}

/// `og render`'s every-frame capture on the web, as the native host's
/// `og_node_render_frame` (development only): the display frame drawn last
/// as RGBA8 rows at the canvas's size, read back without drawing it again
/// (the probe's `Capture::frame`). Empty until its readback lands: the
/// first call turns the keeping of presented frames on, and a later one
/// answers once that frame's copy has landed, so the Worker asks again
/// before it draws the next frame.
#[cfg(not(feature = "publish"))]
#[wasm_bindgen]
pub fn og_web_render_frame(engine: u32) -> Vec<u8> {
    og_runtime::render_frame(engine)
        .map(|f| f.pixels)
        .unwrap_or_default()
}

/// The lanes the module got and what `engine` ran on them, as OGWire
/// WebLanesReport (og-lanes: on, threads, pool, why, parallelCalls,
/// parallelItems, sites): the engine Worker's `lanes` call, so a publish
/// page without the probe's commands can see them.
#[wasm_bindgen]
pub fn og_web_lanes(engine: u32) -> Vec<u8> {
    let r = og_runtime::in_lanes_of(engine, og_lanes::report);
    wire::encode_value(&wire::WebLanesReport {
        on: r.on,
        threads: r.threads,
        pool: r.pool.into(),
        why: r.why.into(),
        parallel_calls: r.parallel_calls as f64,
        parallel_items: r.parallel_items as f64,
        sites: og_lanes::Site::ALL
            .iter()
            .map(|&s| {
                let c = r.sites[s as usize];
                (
                    s.name().into(),
                    wire::WebLaneCount {
                        calls: c.calls as f64,
                        items: c.items as f64,
                    },
                )
            })
            .collect(),
    })
}

/// A test hook: the next item `engine` runs at lanes site `site` (`anim`,
/// `extract`, `cull`, `physics`) panics, inside a lane when the call splits
/// across the pool and on the engine's thread when it runs serially
/// (og_lanes::inject_fault). False for an unknown site. The browser test of
/// a lane's panic (`packages/engine/tests/web/lane-panic.ts`) calls it
/// through the engine Worker's `fault` call.
#[wasm_bindgen]
pub fn og_web_lanes_fault(engine: u32, site: &str) -> bool {
    match og_lanes::Site::from_name(site) {
        Some(s) => {
            og_runtime::in_lanes_of(engine, || og_lanes::inject_fault(s));
            true
        }
        None => false,
    }
}

/// The first Rust panic recorded in `engine`'s ticks and lanes, else outside
/// any engine, as OGWire Option<WebPanicReport> (og-runtime's
/// `panic_report`: kind, message, location, tick, and lane, the lane's site
/// or null on the engine's thread), or `null`. The engine Worker reads it
/// after a trap, so the crash it reports names the panic, its tick and its
/// lane instead of `unreachable`.
#[wasm_bindgen]
pub fn og_web_panic(engine: u32) -> Vec<u8> {
    let report = og_runtime::in_lanes_of(engine, og_lanes::panic_report);
    wire::encode_value(&report.map(|p| wire::WebPanicReport {
        kind: "panic".into(),
        message: p.message,
        location: p.location,
        tick: p.tick as f64,
        lane: p.lane.map(|s| s.name().into()),
    }))
}

/// The bytes of the allocation Rust aborted on, 0 before it does.
static ABORTED_ON: AtomicUsize = AtomicUsize::new(0);
/// Whether Rust panicked before it aborted on an allocation, if it did.
static PANICKED: AtomicBool = AtomicBool::new(false);

/// The bytes of the failed allocation that explains a trap, or 0 when a
/// panic explains it or none failed. The engine Worker asks after a trap:
/// Rust aborts on a failed allocation without a panic. An allocation whose
/// caller went on without it counts only while nothing has panicked:
/// wasm-bindgen aborts on its own without telling the error hook. It
/// allocates nothing itself.
#[wasm_bindgen]
pub fn og_web_refused_allocation() -> u32 {
    let bytes = match ABORTED_ON.load(Ordering::Relaxed) {
        0 if PANICKED.load(Ordering::Relaxed) => 0,
        0 => og_core::alloc::refused().unwrap_or(0),
        bytes => bytes,
    };
    bytes as u32
}

/// `console.warn(message)` on this thread.
#[cfg_attr(not(target_arch = "wasm32"), allow(dead_code))]
fn console_warn(message: &str) {
    let console = js_sys::Reflect::get(&js_sys::global(), &JsValue::from_str("console"));
    if let Ok(console) = console
        && let Ok(warn) = js_sys::Reflect::get(&console, &JsValue::from_str("warn"))
        && let Some(f) = warn.dyn_ref::<js_sys::Function>()
    {
        let _ = f.call1(&console, &JsValue::from_str(message));
    }
}

/// Routes Rust panics to the console instead of an opaque `unreachable`,
/// after recording them for `og_web_panic` (on any thread: a lane's panic
/// on a pool Worker wakes the engine thread waiting for it, og-lanes).
#[wasm_bindgen]
pub fn og_web_init() {
    std::panic::set_hook(Box::new(|info| {
        og_runtime::record_panic(info);
        // The abort let go of no borrow, so what panics after it may only follow from it.
        let after = match ABORTED_ON.load(Ordering::Relaxed) {
            0 => {
                PANICKED.store(true, Ordering::Relaxed);
                String::new()
            }
            bytes => format!(" after an allocation of {bytes} bytes failed"),
        };
        let message = format!("origin-engine panicked{after}: {info}");
        let console = js_sys::Reflect::get(&js_sys::global(), &JsValue::from_str("console"));
        if let Ok(console) = console
            && let Ok(error) = js_sys::Reflect::get(&console, &JsValue::from_str("error"))
            && let Some(f) = error.dyn_ref::<js_sys::Function>()
        {
            let _ = f.call1(&console, &JsValue::from_str(&message));
        }
    }));
    // A lane out of memory aborts its pool Worker: recorded as a panic is, it
    // ends the engine thread's wait for it. Once, as the record allocates too.
    #[cfg(target_arch = "wasm32")]
    std::alloc::set_alloc_error_hook(|layout| {
        let bytes = layout.size();
        let first = ABORTED_ON.compare_exchange(0, bytes, Ordering::Relaxed, Ordering::Relaxed);
        if first.is_ok() {
            og_runtime::record_abort(&format!(
                "out of memory: an allocation of {bytes} bytes failed"
            ));
        }
    });
}

#[cfg(target_arch = "wasm32")]
mod canvas;
