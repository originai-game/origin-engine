//! The web renderer, presenting to a canvas or an offscreen WebGPU texture.

use og_render::{Backend, RenderDesc, RenderScene, RenderTarget, Renderer, RgbaImage};
use og_runtime::{RenderBackend, set_render_backend};
use wasm_bindgen::prelude::*;

struct CanvasBackend {
    engine: u32,
    renderer: Box<Renderer>,
    /// Fallback adapters render with WebGPU but cannot share swap images
    /// with Chrome's compositor. Only their presentation crosses the CPU.
    readback: Option<ReadbackCanvas>,
    tier: String,
    cpu_pass_timing_only: bool,
    /// Captures in flight: one per size, at most [`MAX_CAPTURES`],
    /// oldest first.
    pending: Vec<Pending>,
    /// Why the last capture failed, exposed through the probe instead of
    /// silently starting a different frame's readback.
    capture_error: Option<String>,
    /// What the last frame submitted.
    stats: og_render::FrameStats,
    /// Display frames drawn so far.
    drawn: u64,
    /// The readback of the last display frame (`og render`'s
    /// every-frame capture, `Capture::frame`): started by the frame
    /// once a reader has asked (the renderer keeps each presented frame
    /// offscreen from then on), answered once it lands.
    kept: Option<Kept>,
    /// The presentation surface, absent for a headless WebGPU host.
    canvas: Option<web_sys::OffscreenCanvas>,
    /// Devices lost and the renderer made again on a new one.
    losses: u32,
    /// An acquired WebGPU surface can appear on the page even if the
    /// Worker refuses the frame. Warm the replacement offscreen first.
    warming_surface: bool,
    /// The last visible cover went away before the world finished warming.
    waiting_for_scene: bool,
    /// When the scene was last drawn behind the loading screen (ms).
    behind_at: f64,
    /// When a software GPU last drew the loading screen (ms).
    cover_at: f64,
    /// The scene was drawn there since the screen only waits for the player's press.
    rests: bool,
    /// A display frame drew the whole scene with nothing left to upload,
    /// which is when the page shows its first (`run.ts` `relay`). Before it
    /// no model waits for its textures: the page does.
    shown_whole: bool,
    /// Owned by this backend so a late result cannot reach another engine.
    recovering: Option<Recovery>,
    /// While the device is lost: when the loss was found and when the
    /// next attempt at a new renderer may start (ms, `Date.now`).
    lost_at: Option<(f64, f64)>,
    /// Last time a transient `RenderError::Surface` warning was logged (ms).
    surface_warned_at: Option<f64>,
}

/// How long a lost device is asked again for, and how often: right after
/// a loss the browser can answer no adapter for a while (Chrome's
/// SwiftShader and a restarting GPU process answer null, then one 250 ms
/// later), so one refusal is not the end.
const RECOVERY_MS: f64 = 10_000.0;
const RETRY_MS: f64 = 250.0;

/// How often the scene is drawn behind the loading screen for what still comes
/// in while its pipelines compile, in ms.
const BEHIND_MS: f64 = 50.0;
/// The same on a software GPU, which draws and compiles on the CPU.
const BEHIND_SOFTWARE_MS: f64 = 1000.0;
/// How often it draws the loading screen itself, in ms: each is read back, and
/// every compile would wait for it.
const COVER_SOFTWARE_MS: f64 = 200.0;

// A request already accepted by the browser can be queued behind the
// previous device's pipeline compiles. Bound it separately from retries.
const REQUEST_MS: f64 = 60_000.0;
type Recovery = std::rc::Rc<std::cell::Cell<Option<Result<Box<Renderer>, String>>>>;

thread_local! {
    // Like og-render's frame_skipped, describes the last display attempt.
    static PRESENT_PENDING: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    /// The last display attempt drew the scene and left nothing of it out.
    static SCENE_WHOLE: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    /// The canvas shows a UI of the game's, so the page can take its own down.
    static COVER_SHOWN: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    /// Canvases lost with their GPU device, by engine: `None` until the page gives another.
    static CANVASES: std::cell::RefCell<og_core::IdMap<u32, Option<web_sys::OffscreenCanvas>>> = const { std::cell::RefCell::new(og_core::IdMap::new()) };
}

pub(super) fn present_pending() -> bool {
    PRESENT_PENDING.with(|p| p.get())
}

/// Whether the last display frame drew the whole scene, so a capture now
/// draws with pipelines that are made. A frame that only presents an opaque
/// UI draws none of it.
#[wasm_bindgen]
pub fn og_web_scene_whole() -> bool {
    SCENE_WHOLE.with(|w| w.get())
}

/// Whether the canvas shows the game's loading screen, or a frame of the game.
#[wasm_bindgen]
pub fn og_web_cover_shown() -> bool {
    COVER_SHOWN.with(|c| c.get())
}

/// The browser lost the engine's canvas with its GPU device: no renderer is
/// made again until the next call gives the page's new `canvas`.
#[wasm_bindgen]
pub fn og_web_replace_canvas(engine: u32, canvas: Option<web_sys::OffscreenCanvas>) {
    CANVASES.with(|c| c.borrow_mut().insert(engine, canvas));
}

/// The canvas to make the renderer again on, when the engine's was lost:
/// `Some(None)` while the page has not given it, taken once it has.
fn take_canvas(engine: u32) -> Option<Option<web_sys::OffscreenCanvas>> {
    CANVASES.with(|c| {
        let mut canvases = c.borrow_mut();
        if canvases.get(&engine)?.is_none() {
            return Some(None);
        }
        canvases.remove(&engine)
    })
}

pub(super) fn forget_canvas(engine: u32) {
    CANVASES.with(|c| c.borrow_mut().remove(&engine));
}

struct ReadbackCanvas {
    context: web_sys::OffscreenCanvasRenderingContext2d,
    // ImageData rejects views of the lanes build's shared Wasm memory.
    #[cfg(target_feature = "atomics")]
    pixels: js_sys::Uint8ClampedArray,
    pending: Option<(og_render::CaptureRequest, bool)>,
    failed: Option<String>,
    shown: bool,
}

impl CanvasBackend {
    /// The screen moves on every frame. The scene behind it is not drawn while
    /// the last one's pipelines compile, on a thread its commands would take,
    /// but every `apart` ms for what of it still comes in; and once more when
    /// only the player's press is waited for, for the pipelines play needs.
    fn rests_behind(&mut self, scene: &RenderScene, apart: f64) -> bool {
        let now = js_sys::Date::now();
        self.rests &= scene.frame.waiting;
        if self.rests
            || og_render::frame_pipelines_pending() > 0
                && self.behind_at > 0.0
                && !(scene.frame.arriving && now - self.behind_at >= apart)
        {
            return true;
        }
        self.rests = scene.frame.waiting;
        self.behind_at = now;
        false
    }

    fn present_cover(&mut self, scene: &RenderScene) -> Result<bool, String> {
        match self.renderer.render_cover(scene) {
            Ok(None) => return Ok(false),
            Ok(Some(stats)) => {
                self.stats = stats;
                if og_render::frame_skipped() == 0 {
                    self.drawn += 1;
                    if self.readback.is_none() {
                        PRESENT_PENDING.with(|p| p.set(false));
                        COVER_SHOWN.with(|c| c.set(true));
                    }
                }
            }
            Err(
                og_render::RenderError::DeviceLost(_) | og_render::RenderError::SurfaceOccluded,
            ) => (),
            Err(e) => return Err(e.to_string()),
        }
        Ok(true)
    }

    /// Recovery from a lost device (iOS Safari after the page was in
    /// the background or under memory pressure, a GPU reset, the test
    /// hook): true while there is no device to draw on. The first frame
    /// that finds the device lost asks for a new one on the same canvas
    /// (asynchronously: the browser's adapter and device are promises);
    /// the frames until it lands draw nothing while the simulation goes
    /// on, and the first frame after it draws the world as it is then,
    /// every mesh and texture uploaded again from the scene. An attempt
    /// that fails is made again every [`RETRY_MS`] for [`RECOVERY_MS`]
    /// from the loss; after that every frame is refused.
    fn recover_device(&mut self) -> Result<bool, String> {
        if self.recovering.is_none() && self.lost_at.is_none() && self.renderer.lost().is_none() {
            return Ok(false);
        }
        let now = js_sys::Date::now();
        if let Some(made) = self.recovering.as_ref().and_then(|slot| slot.take()) {
            self.recovering = None;
            let renderer = match made {
                Ok(r) => r,
                Err(e) => {
                    let (since, _) = self.lost_at.get_or_insert((now, now));
                    if now - *since > RECOVERY_MS {
                        return Err(format!(
                            "the GPU device was lost and a new one could not be made: {e}"
                        ));
                    }
                    self.lost_at = Some((*since, now + RETRY_MS));
                    return Ok(true);
                }
            };
            let tier = renderer.info().backend_tier();
            let formats = renderer.info().texture_formats.clone();
            let device = renderer.device();
            let gpu = super::gpu_report(
                &device.limits(),
                renderer.info().adapter_features,
                renderer.info().device_type == og_render::wgpu::DeviceType::Cpu,
            );
            super::FORMATS.with(|f| f.borrow_mut().insert(self.engine, formats));
            super::GPUS.with(|g| g.borrow_mut().insert(self.engine, gpu));
            self.tier = tier;
            self.renderer = renderer;
            // Old `Renderer::drop` has now cancelled stale `PipelineTicket`s;
            // reset the web pipeline scheduler for the replacement device.
            og_render::reset_pipeline_pool();
            // Creation is not recovery: a device can die at its first
            // presentation. Keep the episode's deadline until it survives.
            self.lost_at = self.lost_at.map(|(since, _)| (since, now + RETRY_MS));
            self.losses += 1;
            self.warming_surface = self.canvas.is_some() && self.readback.is_none();
            self.kept = None;
            if let Some(readback) = &mut self.readback {
                readback.pending = None;
                readback.failed = None;
                readback.shown = false;
            }
        }
        let Some(why) = self.renderer.lost() else {
            if self
                .lost_at
                .is_some_and(|(_, next)| now - next > RECOVERY_MS)
            {
                self.lost_at = None;
            }
            return Ok(false);
        };
        let (since, next) = *self.lost_at.get_or_insert((now, now));
        let limit = if self.recovering.is_some() {
            REQUEST_MS
        } else {
            RECOVERY_MS
        };
        if now - since > limit {
            return Err(format!(
                "the GPU device was {why} and no new one was made in {} s",
                limit / 1000.0
            ));
        }
        if self.recovering.is_none() && now >= next {
            match take_canvas(self.engine) {
                Some(None) => return Ok(true),
                Some(Some(canvas)) => {
                    if let Some(readback) = &mut self.readback {
                        readback.context = context_2d(&canvas)?;
                    }
                    self.canvas = Some(canvas);
                }
                None => (),
            }
            let slot = Recovery::default();
            self.recovering = Some(slot.clone());
            if since == next {
                super::console_warn(&format!(
                    "origin-engine: the GPU device was {why}; making the renderer again"
                ));
            }
            let successor = self.renderer.successor();
            let canvas = self.canvas.clone();
            let readback = self.readback.is_some();
            wasm_bindgen_futures::spawn_local(async move {
                let instance = Backend::WebGpu.instance();
                let made = if let Some(canvas) = canvas.filter(|_| !readback) {
                    match instance.create_surface(wgpu::SurfaceTarget::OffscreenCanvas(canvas)) {
                        Ok(surface) => Box::pin(successor.make(Some((&instance, surface))))
                            .await
                            .map(Box::new)
                            .map_err(|e| e.to_string()),
                        Err(e) => Err(format!("surface: {e}")),
                    }
                } else {
                    Box::pin(successor.make(None))
                        .await
                        .map(Box::new)
                        .map_err(|e| e.to_string())
                };
                slot.set(Some(made));
            });
        }
        Ok(true)
    }
}

struct Kept {
    /// The display frame it reads.
    drawn: u64,
    req: Option<og_render::CaptureRequest>,
    image: Option<RgbaImage>,
}

struct Pending {
    req: og_render::CaptureRequest,
    /// The size it was asked at.
    size: (u32, u32),
    tick: u64,
    camera: og_render::Camera,
    reference: bool,
    losses: u32,
}

/// The most captures of different sizes in flight at once. Refuse a new
/// request at the limit; never cancel a different caller's readback.
const MAX_CAPTURES: usize = 4;

impl RenderBackend for CanvasBackend {
    fn waiting_for_scene(&self) -> bool {
        self.waiting_for_scene
    }

    fn tier(&self) -> String {
        self.tier.clone()
    }
    fn texture_uploaded(
        &self,
        scene: &og_render::RenderScene,
        texture: og_render::TextureHandle,
    ) -> bool {
        self.renderer.texture_uploaded(scene, texture)
    }
    fn textures_awaited(
        &self,
        scene: &og_render::RenderScene,
    ) -> Option<std::collections::HashSet<og_render::TextureHandle>> {
        self.shown_whole
            .then(|| self.renderer.textures_awaited(scene))
    }
    fn texture_formats(&self) -> Option<og_render::TextureFormats> {
        Some(self.renderer.info().texture_formats.clone())
    }
    fn size(&self) -> (u32, u32) {
        self.renderer.size()
    }
    fn antialias(&self) -> String {
        og_runtime::antialias_name(self.renderer.info().antialias).into()
    }
    fn history(&self) -> Option<(u64, u64)> {
        Some(self.renderer.history())
    }
    fn room_renderer(&self) -> Option<&og_render::Renderer> {
        Some(&self.renderer)
    }
    fn info(&self) -> Option<og_render::RenderInfo> {
        Some(self.renderer.info().clone())
    }
    fn compute(&self) -> Option<(og_render::wgpu::Device, og_render::wgpu::Queue)> {
        self.renderer.compute()
    }
    fn render(&mut self, scene: &RenderScene) -> Result<(), String> {
        PRESENT_PENDING.with(|p| p.set(true));
        SCENE_WHOLE.with(|w| w.set(false));
        if self.recover_device()? {
            return Ok(());
        }
        if let Some((w, h)) = super::take_resize(self.engine) {
            self.renderer.resize(w, h);
            if let Some(readback) = &mut self.readback {
                readback.pending = None;
                if let Some(canvas) = &self.canvas {
                    canvas.set_width(w);
                    canvas.set_height(h);
                }
            }
        }
        self.renderer.poll();
        if let Some(readback) = &mut self.readback {
            if let Some(error) = readback.failed.take() {
                return Err(error);
            }
            if let Some((request, complete)) = &mut readback.pending {
                let image = match request.try_finish(&self.renderer) {
                    Ok(image) => image,
                    Err(error) => {
                        // Buffer invalidation can precede device.lost's
                        // callback. Give it one event-loop turn to arrive
                        // so recovery, not a presentation error, owns loss.
                        readback.failed = Some(error.to_string());
                        readback.pending = None;
                        return Ok(());
                    }
                };
                if let Some(image) = image {
                    if !*complete && !readback.shown {
                        // The scene it drew behind the screen took till now.
                        self.behind_at = js_sys::Date::now();
                        readback.pending = None;
                        return Ok(());
                    }
                    #[cfg(target_feature = "atomics")]
                    let data = {
                        let len = image.pixels.len() as u32;
                        if readback.pixels.length() != len {
                            readback.pixels = js_sys::Uint8ClampedArray::new_with_length(len);
                        }
                        readback.pixels.copy_from(&image.pixels);
                        web_sys::ImageData::new_with_js_u8_clamped_array_and_sh(
                            &readback.pixels,
                            image.width,
                            image.height,
                        )
                    };
                    #[cfg(not(target_feature = "atomics"))]
                    let data = web_sys::ImageData::new_with_u8_clamped_array_and_sh(
                        wasm_bindgen::Clamped(&image.pixels),
                        image.width,
                        image.height,
                    );
                    let data = data.map_err(|e| format!("canvas image: {e:?}"))?;
                    readback
                        .context
                        .put_image_data(&data, 0.0, 0.0)
                        .map_err(|e| format!("canvas presentation: {e:?}"))?;
                    readback.shown |= *complete;
                    COVER_SHOWN.with(|c| c.set(readback.shown));
                    readback.pending = None;
                }
            }
            PRESENT_PENDING.with(|p| p.set(!readback.shown));
            // One readback in flight. A slow software GPU skips display
            // work, never simulation ticks or an unbounded queue of copies.
            // A frame that readies a capture copies nothing: behind a loading
            // screen that moves, one is always in flight.
            if readback.pending.is_some() && !scene.frame.prepare_scripted {
                return Ok(());
            }
        }
        // (A frame that readies a capture is the scene's alone.)
        let covers = scene.frame.cover.is_some() && !scene.frame.prepare_scripted;
        if covers && self.readback.is_some() {
            let now = js_sys::Date::now();
            if now - self.cover_at < COVER_SOFTWARE_MS {
                return Ok(());
            }
            self.cover_at = now;
        }
        // Handed to the canvas as it is, before the scene is drawn over it.
        if covers && self.readback.is_some() && self.present_cover(scene)? {
            if og_render::frame_skipped() == 0 {
                let request = self.renderer.begin_capture().map_err(|e| e.to_string())?;
                if let Some(readback) = &mut self.readback {
                    readback.pending = Some((request, true));
                }
            }
            // (A whole frame takes it seconds, which the player's press would wait for.)
            if scene.frame.waiting || self.rests_behind(scene, BEHIND_SOFTWARE_MS) {
                return Ok(());
            }
        }
        if (self.drawn == 0 || covers)
            && self.canvas.is_some()
            && self.readback.is_none()
            && self.present_cover(scene)?
        {
            self.warming_surface = true;
            if !covers || self.rests_behind(scene, BEHIND_MS) {
                return Ok(());
            }
        }
        let target = if self.warming_surface || self.readback.is_some() || self.canvas.is_none() {
            RenderTarget::Offscreen
        } else {
            RenderTarget::Surface
        };
        // A canvas configured anew is blank until it is drawn on: this frame
        // does, before the browser shows it.
        if matches!(target, RenderTarget::Surface)
            && let Some(high) = super::take_range(self.engine)
        {
            self.renderer.set_high_dynamic_range(high);
        }
        let previous = self.renderer.history().0;
        match self.renderer.render(scene, &target) {
            Ok(s) => {
                self.stats = s;
            }
            // Neither case submitted a frame: recover or wait for visibility.
            Err(og_render::RenderError::DeviceLost(_))
            | Err(og_render::RenderError::SurfaceOccluded) => return Ok(()),
            // Transient swapchain error (outdated/lost/reconfigured): skip this
            // frame instead of crashing the Worker, with a throttled warning.
            Err(og_render::RenderError::Surface(why)) => {
                let now = js_sys::Date::now();
                if self
                    .surface_warned_at
                    .is_none_or(|prev| now - prev >= 2000.0)
                {
                    self.surface_warned_at = Some(now);
                    super::console_warn(&format!(
                        "origin-engine: transient WebGPU surface error ({why}); skipping frame"
                    ));
                }
                return Ok(());
            }
            Err(e) => return Err(e.to_string()),
        }
        let whole = self.renderer.history().0 != previous && og_render::frame_skipped() == 0;
        SCENE_WHOLE.with(|w| w.set(whole));
        self.shown_whole |=
            whole && og_render::textures_deferred() == 0 && og_render::meshes_deferred() == 0;
        if self.warming_surface {
            let (pending, snow) = (self.stats.placement_pending, self.stats.snow_pending);
            let ground_made = self.stats.ground_made;
            self.warming_surface =
                self.renderer.history().0 == previous || og_render::frame_skipped() != 0 || pending;
            if self.drawn != 0 && self.losses == 0 && !covers {
                self.waiting_for_scene = !self.present_cover(scene)?;
                // The overlay has its own stats, but idle tracks the world underneath.
                self.stats.placement_pending = pending;
                self.stats.snow_pending = snow;
                self.stats.ground_made = ground_made;
            }
            return Ok(());
        }
        // A pipeline or upload warmup did not produce an image to read back.
        if self.renderer.history().0 == previous {
            return Ok(());
        }
        self.waiting_for_scene = false;
        self.drawn += 1;
        if let Some(readback) = &mut self.readback {
            if readback.pending.is_some() {
                return Ok(());
            }
            // Bound incomplete warmup frames too: otherwise the software
            // GPU's queue grows while its first pipelines compile. Only a
            // complete frame counts as the first presentation.
            readback.pending = Some((
                self.renderer.begin_capture().map_err(|e| e.to_string())?,
                og_render::frame_skipped() == 0,
            ));
        } else {
            PRESENT_PENDING.with(|p| p.set(false));
            COVER_SHOWN.with(|c| c.set(true));
        }
        // A reader of every frame: this one's readback starts now (the
        // renderer copied it offscreen before presenting it).
        if self.renderer.keeps_frame() {
            self.kept = Some(Kept {
                drawn: self.drawn,
                req: self.renderer.begin_capture().ok(),
                image: None,
            });
        }
        Ok(())
    }
    /// The display frame drawn last, once its readback has landed: the
    /// first call turns keeping on (and answers none: that frame was
    /// not kept), each later frame starts its own readback, and a call
    /// before it lands answers none (the reader asks again before the
    /// next frame, as a deferred capture does).
    fn read_frame(&mut self) -> Option<RgbaImage> {
        if !self.renderer.keeps_frame() {
            let _ = self.renderer.set_keep_frame(true);
            return None;
        }
        let k = self.kept.as_mut().filter(|k| k.drawn == self.drawn)?;
        if let Some(image) = &k.image {
            return Some(image.clone());
        }
        let image = k.req.as_mut()?.try_finish(&self.renderer).ok()??;
        k.req = None;
        k.image = Some(image.clone());
        Some(image)
    }
    fn set_clock(&mut self, clock: Option<fn() -> f64>) {
        self.renderer
            .set_pass_clock(clock, !self.cpu_pass_timing_only);
    }
    fn pass_timings(&self) -> Vec<og_render::PassTiming> {
        self.renderer.pass_timings().to_vec()
    }
    fn stage_timings(&self) -> &[og_render::PassTiming] {
        self.renderer.stage_timings()
    }
    fn gpu_timings(&mut self, wait: bool) -> Vec<og_render::GpuFrame> {
        self.renderer.gpu_timings(wait)
    }
    fn gpu_timing_absent(&self) -> Option<&'static str> {
        self.renderer.gpu_timing_absent().or(self
            .cpu_pass_timing_only
            .then_some("WebKit's GPU pass timestamp readbacks block the engine Worker"))
    }
    fn visibility_buffer_refused(&self) -> Option<String> {
        self.renderer.visibility_buffer_refused().map(str::to_owned)
    }
    fn frame_stats(&self) -> og_render::FrameStats {
        self.stats
    }
    #[cfg(not(feature = "publish"))]
    fn request_frame_telemetry(&mut self) {
        self.renderer.request_frame_telemetry();
    }
    #[cfg(not(feature = "publish"))]
    fn frame_telemetry(
        &mut self,
        tick: u64,
        stats: &og_render::FrameStats,
        exposure_ev100: f32,
        include_passes: bool,
    ) -> Option<og_render::FrameTelemetry> {
        self.renderer
            .frame_telemetry(tick, stats, exposure_ev100, include_passes)
    }
    fn post_errors(&self, scene: &RenderScene) -> Vec<(u32, String)> {
        self.renderer
            .post_errors(scene)
            .into_iter()
            .map(|(h, e)| (h.0, e))
            .collect()
    }
    fn sprite_shader_errors(&self) -> Vec<(usize, String)> {
        self.renderer.sprite_shader_errors()
    }
    fn cull_record(&mut self) -> Option<og_render::CullRecord> {
        self.renderer.cull_record().cloned()
    }
    fn cull_asked(&self) -> Option<u64> {
        self.renderer.cull_asked()
    }
    fn read_counts(&mut self) {
        self.renderer.request_culling_counts();
    }
    fn cover_limits(&self) -> Vec<og_render::CoverLimit> {
        self.renderer.cover_limits()
    }
    fn scatter_counts(&self) -> Option<og_render::ScatterCounts> {
        self.renderer.scatter_counts().cloned()
    }
    fn particle_counts(&self) -> Vec<og_render::particles::ParticleCount> {
        self.renderer.particle_counts()
    }
    /// Request on one call, answer on a later one: the first call draws
    /// offscreen and starts the readback; a later call at the same size
    /// answers the frame once the copy has landed (the scene as it was
    /// at the request). Captures of different sizes wait side by side.
    fn capture(&mut self, scene: &RenderScene, width: u32, height: u32) -> Option<RgbaImage> {
        self.capture_error = None;
        let target = self.renderer.size();
        let size = if width == 0 || height == 0 {
            target
        } else {
            (width, height)
        };
        if let Some(i) = self.pending.iter().position(|p| p.size == size) {
            let mut p = self.pending.remove(i);
            if p.tick != scene.frame.tick {
                self.capture_error = Some(format!(
                    "capture readback belongs to tick {}, not tick {}",
                    p.tick, scene.frame.tick
                ));
                return None;
            }
            if p.camera != scene.frame.camera || p.reference != scene.frame.reference {
                self.capture_error =
                    Some("capture view changed while its readback was pending".into());
                return None;
            }
            if p.losses != self.losses {
                self.capture_error = Some("capture invalidated by GPU device recovery".into());
                return None;
            }
            match p.req.try_finish(&self.renderer) {
                Ok(Some(image)) => return Some(image),
                Ok(None) => {
                    self.pending.push(p);
                    return None;
                }
                Err(error) => {
                    self.capture_error = Some(error.to_string());
                    return None;
                }
            }
        }
        if self.pending.len() >= MAX_CAPTURES {
            self.capture_error =
                Some("capture readback capacity exhausted (4 pending captures)".into());
            return None;
        }
        // og-render's `capture_frame`; the runtime made a lost device again
        // before asking.
        match self.renderer.capture_frame(scene, size.0, size.1) {
            Ok((_, req)) => {
                self.pending.push(Pending {
                    req,
                    size,
                    tick: scene.frame.tick,
                    camera: scene.frame.camera,
                    reference: scene.frame.reference,
                    losses: self.losses,
                });
            }
            Err(error) => self.capture_error = Some(error.to_string()),
        }
        None
    }
    fn capture_error(&self) -> Option<String> {
        self.capture_error.clone()
    }
    fn deferred(&self) -> bool {
        true
    }
    fn save_state(&mut self) -> u64 {
        self.renderer.save_state().id()
    }
    fn restore_state(&mut self, state: u64) {
        self.renderer
            .restore_state(og_render::RendererState::from_id(state));
    }
    fn compiles_few(&self) -> bool {
        true
    }
    /// Asynchronous under `prewarm` too, and behind what a frame needs: the
    /// first frame is shown once the pipelines it asked for are made.
    fn warm(&mut self, scene: &RenderScene, full: bool) -> bool {
        // (What only play draws with, behind the page's gate: no frame waits for it.)
        og_render::warming(|| {
            full && self.renderer.ask_rain(scene, false) || self.renderer.warm(full)
        })
    }
    fn presents(&self) -> bool {
        true
    }
    fn set_render_scale(&mut self, scale: f32) {
        self.renderer.set_render_scale(scale);
    }
    fn scene_size(&self) -> (u32, u32) {
        self.renderer.scene_size_drawn()
    }
    fn gpu_memory(&self) -> Option<og_render::GpuMemory> {
        Some(self.renderer.gpu_memory())
    }
    fn recover(&mut self) -> Result<bool, String> {
        self.capture_error = None;
        let lost = self.renderer.lost();
        let recovered = self.recover_device();
        if let Some(why) = lost
            && !self.pending.is_empty()
        {
            let why = format!("capture readback lost its GPU device: {why}");
            self.capture_error = Some(why.clone());
            return Err(why);
        }
        if let Err(why) = &recovered {
            self.capture_error = Some(why.clone());
        }
        recovered
    }
    fn device_losses(&self) -> u32 {
        self.losses
    }
    fn lose_device(&mut self) -> bool {
        self.renderer.lose_device();
        true
    }
    fn frames_in_flight(&mut self) -> u32 {
        self.renderer.frames_in_flight() as u32
    }
}

/// Put the renderer on an OffscreenCanvas transferred to this Worker,
/// on WebGPU (the engine has no other web backend), its adapter asked
/// for the low-power GPU with `low_power` (the player's power
/// preference, kept by the shell from the last load) and its display
/// at standard range where `high_dynamic_range` (the page's
/// `(dynamic-range: high)`) is false. `cpu_pass_timing_only` disables
/// GPU pass profiling without changing the device's features. `render_tier`
/// `"compat"` (a harness's) makes it for `Tier::Compat` whatever the adapter
/// is. Resolves to OGWire Result<String> containing the
/// tier (`webgpu`), or a refusal: no WebGPU adapter in
/// this browser, or the canvas or device refused.
#[wasm_bindgen]
pub async fn og_web_attach_canvas(
    engine: u32,
    canvas: web_sys::OffscreenCanvas,
    low_power: bool,
    high_dynamic_range: Option<bool>,
    cpu_pass_timing_only: Option<bool>,
    render_tier: Option<String>,
) -> Vec<u8> {
    let desc = RenderDesc {
        width: canvas.width().max(1),
        height: canvas.height().max(1),
        backend: Backend::WebGpu,
        low_power,
        display_high_dynamic_range: high_dynamic_range,
        ..RenderDesc::default()
    };
    let result = attach(
        engine,
        Some(canvas),
        desc,
        cpu_pass_timing_only.unwrap_or(false),
        render_tier,
    )
    .await
    .map_err(|e| e.as_string().unwrap_or_else(|| format!("{e:?}")));
    og_api::wire::encode_result(result)
}

/// The same renderer without a presentation surface (Node with Dawn).
/// Frames, captures, pipelines and device recovery use the canvas backend;
/// only the final output target is an offscreen WebGPU texture.
#[wasm_bindgen]
pub async fn og_web_attach_offscreen(
    engine: u32,
    width: u32,
    height: u32,
    render_tier: Option<String>,
) -> Vec<u8> {
    let desc = RenderDesc {
        width: width.max(1),
        height: height.max(1),
        backend: Backend::WebGpu,
        display_high_dynamic_range: Some(false),
        ..RenderDesc::default()
    };
    let result = attach(engine, None, desc, false, render_tier)
        .await
        .map_err(|e| e.as_string().unwrap_or_else(|| format!("{e:?}")));
    og_api::wire::encode_result(result)
}

fn context_2d(
    canvas: &web_sys::OffscreenCanvas,
) -> Result<web_sys::OffscreenCanvasRenderingContext2d, String> {
    use wasm_bindgen::JsCast;
    canvas
        .get_context("2d")
        .ok()
        .flatten()
        .and_then(|c| c.dyn_into().ok())
        .ok_or_else(|| "no 2D canvas context for fallback presentation".into())
}

async fn attach(
    engine: u32,
    canvas: Option<web_sys::OffscreenCanvas>,
    desc: RenderDesc,
    cpu_pass_timing_only: bool,
    render_tier: Option<String>,
) -> Result<String, JsValue> {
    let has_gpu = js_sys::Reflect::get(&js_sys::global(), &"navigator".into())
        .ok()
        .and_then(|nav| js_sys::Reflect::get(&nav, &"gpu".into()).ok())
        .is_some_and(|gpu| !gpu.is_undefined() && !gpu.is_null());
    if !has_gpu {
        return Err(JsValue::from_str(
            "no WebGPU adapter: this host offers no WebGPU (navigator.gpu), which the engine needs",
        ));
    }
    let backend = Backend::WebGpu;
    let mut desc = og_runtime::render_desc(engine, desc);
    // A harness's ask (the shell's `renderTier`): the same renderer made for
    // the compatibility tier on any adapter, so its frames are judged where
    // the browser offers no compatibility device that presents.
    if render_tier.as_deref() == Some("compat") {
        desc.tier = og_render::Tier::Compat;
    }
    let instance = backend.instance();
    let canvas_kept = canvas.clone();
    // Select before binding the canvas: its context type cannot change.
    // Chrome 157's fallback adapter accepts configure(), but allocating
    // the first swap image fails (8-bit and float) and destroys the device.
    let adapter = og_render::request_adapter(&instance, &desc, None)
        .await
        .map_err(|e| JsValue::from_str(&e.to_string()))?;
    let software = adapter.get_info().device_type == wgpu::DeviceType::Cpu;
    let (surface, readback) = if let Some(canvas) = canvas {
        if software {
            let context = context_2d(&canvas).map_err(|e| JsValue::from_str(&e))?;
            super::console_warn(
                "origin-engine: fallback WebGPU adapter; presenting through bounded CPU readback",
            );
            (
                None,
                Some(ReadbackCanvas {
                    context,
                    #[cfg(target_feature = "atomics")]
                    pixels: js_sys::Uint8ClampedArray::new_with_length(0),
                    pending: None,
                    failed: None,
                    shown: false,
                }),
            )
        } else {
            let surface = instance
                .create_surface(wgpu::SurfaceTarget::OffscreenCanvas(canvas))
                .map_err(|e| JsValue::from_str(&format!("surface: {e}")))?;
            (Some(surface), None)
        }
    } else {
        (None, None)
    };
    let renderer = Box::pin(Renderer::on_adapter(&desc, adapter, surface))
        .await
        .map(Box::new)
        .map_err(|e| JsValue::from_str(&e.to_string()))?;
    let tier = renderer.info().backend_tier();
    let formats = renderer.info().texture_formats.clone();
    super::FORMATS.with(|f| f.borrow_mut().insert(engine, formats));
    let device = renderer.device();
    let gpu = super::gpu_report(
        &device.limits(),
        renderer.info().adapter_features,
        renderer.info().device_type == og_render::wgpu::DeviceType::Cpu,
    );
    super::GPUS.with(|g| g.borrow_mut().insert(engine, gpu));
    set_render_backend(
        engine,
        Some(Box::new(CanvasBackend {
            engine,
            renderer,
            readback,
            tier: tier.clone(),
            cpu_pass_timing_only,
            pending: Vec::new(),
            capture_error: None,
            drawn: 0,
            kept: None,
            stats: Default::default(),
            canvas: canvas_kept,
            losses: 0,
            warming_surface: false,
            waiting_for_scene: false,
            behind_at: 0.0,
            cover_at: 0.0,
            rests: false,
            shown_whole: false,
            recovering: None,
            lost_at: None,
            surface_warned_at: None,
        })),
    )
    .map_err(|e| JsValue::from_str(&e))?;
    og_runtime::set_power_preference(engine, desc.low_power);
    Ok(tier)
}
