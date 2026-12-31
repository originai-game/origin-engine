//! The offscreen renderer `og run` and the executors draw with.

// napi registers the exports outside `cfg(test)` only.
#![cfg_attr(test, allow(dead_code))]

use crate::resident;
use crate::wire::EnvScope;
use napi::Env;
use napi::bindgen_prelude::Buffer;
use napi_derive::napi;
use og_runtime::RenderBackend;
use std::cell::RefCell;
use std::io::Write as _;

struct OffscreenBackend {
    engine: u32,
    renderer: resident::Lease,
    tier: String,
    /// What the last frame submitted.
    stats: og_render::FrameStats,
    /// Devices lost and the renderer made again on a new one.
    losses: u32,
    /// Why the last capture or frame read failed (`RenderBackend::capture_error`).
    capture_error: Option<String>,
    /// The window drawing this engine's frames, when the process was told
    /// one (`ORIGIN_FRAMES_SOCKET`, og-render's `shared_frames`).
    #[cfg(any(target_os = "macos", target_os = "linux", windows))]
    frames: Option<og_render::shared_frames::FrameLink>,
    /// Channel returning `frames` from the `"og-render"` worker after a
    /// pipelined frame's `shared_frames` export finishes (or fails).
    #[cfg(any(target_os = "macos", target_os = "linux", windows))]
    frames_back: Option<std::sync::mpsc::Receiver<og_render::shared_frames::FrameLink>>,
    #[cfg(any(target_os = "macos", target_os = "linux", windows))]
    accessibility: (Option<u64>, og_runtime::ui_a11y_client::Tree),
    /// The cursor last handed to the window (its keyword and image id).
    #[cfg(any(target_os = "macos", target_os = "linux", windows))]
    cursor: Option<(&'static str, u64)>,
}

/// Ensures `FrameLink` is always sent back to `OffscreenBackend` even when
/// `PipelinedRenderer` skips `post` on a render error or unwind.
#[cfg(any(target_os = "macos", target_os = "linux", windows))]
struct ReturnFrames {
    frames: Option<og_render::shared_frames::FrameLink>,
    tx: std::sync::mpsc::SyncSender<og_render::shared_frames::FrameLink>,
}

#[cfg(any(target_os = "macos", target_os = "linux", windows))]
impl Drop for ReturnFrames {
    fn drop(&mut self) {
        if let Some(frames) = self.frames.take() {
            let _ = self.tx.send(frames);
        }
    }
}

impl OffscreenBackend {
    /// `draw` on the renderer. A lost device (a driver reset, out of
    /// memory, `lose_device`) is replaced first: a renderer on a new device
    /// from the same description, which uploads the scene again on this
    /// frame, so the game goes on. One lost while drawing is replaced and
    /// the frame drawn again, once, since the probe or a recording reads it.
    fn on_a_device<T>(
        &mut self,
        mut draw: impl FnMut(&mut og_render::Renderer) -> Result<T, og_render::RenderError>,
    ) -> Result<T, String> {
        self.recreate()?;
        let mut drawn = draw(&mut self.renderer);
        if matches!(drawn, Err(og_render::RenderError::DeviceLost(_))) {
            self.recreate()?;
            drawn = draw(&mut self.renderer);
        }
        drawn.map_err(|e| e.to_string())
    }

    /// The frame drawn offscreen, where the probe reads it.
    fn draw(&mut self, scene: &og_render::RenderScene) -> Result<(), String> {
        self.stats = self.on_a_device(|r| r.render(scene, &og_render::RenderTarget::Offscreen))?;
        Ok(())
    }

    /// A lost device replaced by a renderer on a new one from the same
    /// description (`RenderBackend::recover`, and `draw` for the frames a
    /// probe captures between two of the loop's).
    fn recreate(&mut self) -> Result<(), String> {
        let Some(why) = self.renderer.lost() else {
            return Ok(());
        };
        // Lost, not a panic, when stderr is full (`EngineLog`).
        let _ = writeln!(
            std::io::stderr(),
            "og-host-node: the GPU device was {why}; making the renderer again"
        );
        let renderer = self
            .renderer
            .recreate_blocking()
            .map_err(|e| format!("the GPU device was {why}, and a new one failed: {e}"))?;
        let device = renderer.device().clone();
        self.renderer = renderer.into();
        self.losses += 1;
        DEVICES.with(|d| d.borrow_mut().insert(self.engine, device));
        Ok(())
    }
}

impl Drop for OffscreenBackend {
    fn drop(&mut self) {
        let _ = DEVICES.try_with(|d| d.borrow_mut().remove(&self.engine));
        let _ = LOADING.try_with(|l| l.borrow_mut().remove(&self.engine));
    }
}

impl RenderBackend for OffscreenBackend {
    fn texture_uploaded(
        &self,
        scene: &og_render::RenderScene,
        texture: og_render::TextureHandle,
    ) -> bool {
        self.renderer.texture_uploaded(scene, texture)
    }
    fn tier(&self) -> String {
        self.tier.clone()
    }
    fn texture_formats(&self) -> Option<og_render::TextureFormats> {
        Some(self.renderer.info().texture_formats.clone())
    }
    fn size(&self) -> (u32, u32) {
        self.renderer.size()
    }
    #[cfg(any(target_os = "macos", target_os = "linux", windows))]
    fn presents(&self) -> bool {
        // Only a window with a live set of shared textures is a display.
        // A socket path on its own can also name a disconnected consumer.
        self.frames.as_ref().is_some_and(|link| link.connected())
    }
    fn vsync(&self) -> bool {
        // The consumer owns the swapchain. FrameLink does not wait for vblank.
        false
    }
    fn set_render_scale(&mut self, scale: f32) {
        self.renderer.set_render_scale(scale);
    }
    fn scene_size(&self) -> (u32, u32) {
        self.renderer.scene_size_drawn()
    }
    fn antialias(&self) -> String {
        og_runtime::antialias_name(self.renderer.info().antialias).into()
    }
    fn history(&self) -> Option<(u64, u64)> {
        Some(self.renderer.history())
    }
    fn info(&self) -> Option<og_render::RenderInfo> {
        Some(self.renderer.info().clone())
    }
    fn compute(&self) -> Option<(og_render::wgpu::Device, og_render::wgpu::Queue)> {
        self.renderer.compute()
    }
    #[cfg(any(target_os = "macos", target_os = "linux", windows))]
    fn waiting(&mut self) {
        if LOADING.with(|l| l.borrow().contains_key(&self.engine)) {
            self.renderer
                .loading_on(&mut self.frames, og_render::Renderer::keep_loading);
        }
    }
    /// The loop's frame: at the size the window asked for since the last
    /// one (as the web host takes its canvas's), drawn offscreen, then
    /// shown in the window when one draws this engine's frames.
    fn warm(&mut self, full: bool) -> bool {
        self.renderer.warm(full)
    }
    fn render(&mut self, scene: &og_render::RenderScene) -> Result<(), String> {
        #[cfg(any(target_os = "macos", target_os = "linux", windows))]
        if let Some((w, h)) = self.frames.as_mut().and_then(|f| f.take_resize()) {
            self.renderer.resize(w, h);
        }
        let loading = LOADING.with(|l| l.borrow().get(&self.engine).copied());
        if loading.is_some() && self.renderer.history().0 == 0 {
            self.renderer.retry_first(|| ());
        }
        #[cfg(any(target_os = "macos", target_os = "linux", windows))]
        if let Some(done) = loading {
            let mut frames = self.frames.take();
            let drawn = self.on_a_device(|r| {
                r.loading_on(&mut frames, |r| {
                    let stats = r.render(scene, &og_render::RenderTarget::Offscreen)?;
                    // The window says no scale: a CSS px is a pixel.
                    r.present_loading(done, 1.0)?;
                    Ok(stats)
                })
            });
            self.frames = frames;
            self.stats = drawn?;
            return Ok(());
        }
        self.draw(scene)?;
        #[cfg(any(target_os = "macos", target_os = "linux", windows))]
        if let Some(frames) = self.frames.as_mut()
            && self.renderer.history().0 != 0
        {
            let presented = frames.present(&self.renderer);
            let actions = frames.take_accessibility_actions();
            let session = frames.accessibility_session();
            if self.accessibility.0 != session {
                self.accessibility = (session, Default::default());
            }
            if session.is_some() {
                for request in actions {
                    og_runtime::ui_a11y_action(self.engine, request);
                }
                if let og_render::shared_frames::Presented::Slot {
                    generation, seq, ..
                } = presented
                    && let Some(update) = og_runtime::ui_a11y(
                        self.engine,
                        &mut self.accessibility.1,
                        self.renderer.size().0,
                    )
                {
                    frames.accessibility_update(generation, seq, update);
                }
            }
        }
        Ok(())
    }
    fn submitted_frame(&self) -> Option<og_render::SubmittedFrame<'_>> {
        self.renderer.pipelined().submitted_frame()
    }
    fn supports_pipelined(&self) -> bool {
        true
    }
    fn start_render(
        &mut self,
        scene: og_render::RenderScene,
    ) -> Result<Option<og_render::RenderScene>, Box<(og_render::RenderScene, String)>> {
        if let Err(e) = self.recreate() {
            return Err(Box::new((scene, e)));
        }
        #[cfg(any(target_os = "macos", target_os = "linux", windows))]
        {
            if let Some((w, h)) = self.frames.as_mut().and_then(|f| f.take_resize()) {
                self.renderer.resize(w, h);
            }
            if let Some(frames) = self.frames.as_ref()
                && (self.accessibility.0.is_some() || frames.accessibility_session().is_some())
            {
                return match self.render(&scene) {
                    Ok(()) => Ok(Some(scene)),
                    Err(e) => Err(Box::new((scene, e))),
                };
            }
            let post = self.frames.take().map(|frames| {
                let (tx, rx) = std::sync::mpsc::sync_channel(1);
                self.frames_back = Some(rx);
                let mut guard = ReturnFrames {
                    frames: Some(frames),
                    tx,
                };
                Box::new(move |renderer: &mut og_render::Renderer| {
                    if renderer.history().0 != 0
                        && let Some(frames) = guard.frames.as_mut()
                    {
                        let _ = frames.present(renderer);
                    }
                }) as Box<dyn FnOnce(&mut og_render::Renderer) + Send>
            });
            self.renderer.pipelined_mut().start_render_with_post(
                scene,
                og_render::PipelinedTarget::Offscreen,
                post,
            );
        }
        #[cfg(not(any(target_os = "macos", target_os = "linux", windows)))]
        {
            self.renderer
                .pipelined_mut()
                .start_render(scene, og_render::PipelinedTarget::Offscreen);
        }
        Ok(None)
    }
    fn finish_render(&mut self) -> (og_render::RenderScene, Result<(), String>) {
        let (scene, res) = self
            .renderer
            .pipelined_mut()
            .finish_render()
            .expect("finish_render called with an in-flight pipelined render");
        #[cfg(any(target_os = "macos", target_os = "linux", windows))]
        if let Some(rx) = self.frames_back.take() {
            self.frames = rx.recv().ok();
            if let Some(frames) = self.frames.as_mut() {
                let session = frames.accessibility_session();
                if self.accessibility.0 != session {
                    self.accessibility = (session, Default::default());
                }
            }
        }
        let outcome = match res {
            Ok(s) => {
                self.stats = s;
                Ok(())
            }
            // The next frame is drawn on a new one (`recover`).
            Err(og_render::RenderError::DeviceLost(_)) => Ok(()),
            Err(e) => Err(e.to_string()),
        };
        (scene, outcome)
    }
    fn set_clock(&mut self, clock: Option<fn() -> f64>) {
        self.renderer.set_clock(clock);
    }
    /// The pointer's shape over the frame (CSS `cursor`), handed to the
    /// window when it changes; the window sets the OS cursor.
    fn cursor(&mut self, shape: &og_runtime::ui_cursor::CursorShape) {
        #[cfg(any(target_os = "macos", target_os = "linux", windows))]
        if let Some(frames) = self.frames.as_mut()
            && self.cursor != Some(shape.id())
        {
            self.cursor = Some(shape.id());
            let image = shape
                .image
                .as_ref()
                .map(|i| og_render::shared_frames::CursorImage {
                    width: i.width,
                    height: i.height,
                    rgba: og_core::base64::encode(&i.rgba),
                    hotspot: i.hotspot,
                });
            frames.set_cursor(shape.keyword, image);
        }
        #[cfg(not(any(target_os = "macos", target_os = "linux", windows)))]
        let _ = shape;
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
        self.renderer.gpu_timing_absent()
    }
    fn visibility_buffer_refused(&self) -> Option<String> {
        self.renderer.visibility_buffer_refused().map(str::to_owned)
    }
    fn cull_record(&mut self) -> Option<og_render::CullRecord> {
        self.renderer.cull_record().cloned()
    }
    fn cull_asked(&self) -> Option<u64> {
        self.renderer.cull_asked()
    }
    fn read_counts(&mut self) {
        self.renderer.finish_stats(&mut self.stats);
    }
    fn count_frames(&mut self) {
        self.renderer.request_culling_counts();
    }
    fn frame_stats(&self) -> og_render::FrameStats {
        self.stats
    }
    fn read_reflection_probe(&self, id: u64) -> Option<Result<og_render::ProbeCapture, String>> {
        self.renderer.read_reflection_probe(id)
    }
    fn room_renderer(&self) -> Option<&og_render::Renderer> {
        Some(&self.renderer)
    }
    fn probe_cache_dir(&self) -> Option<std::path::PathBuf> {
        og_runtime::probe_cache_dir()
    }
    fn post_errors(&self, scene: &og_render::RenderScene) -> Vec<(u32, String)> {
        self.renderer
            .post_errors(scene)
            .into_iter()
            .map(|(h, e)| (h.0, e))
            .collect()
    }
    fn sprite_shader_errors(&self) -> Vec<(usize, String)> {
        self.renderer.sprite_shader_errors()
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
    fn capture(
        &mut self,
        scene: &og_render::RenderScene,
        width: u32,
        height: u32,
    ) -> Option<og_render::RgbaImage> {
        // og-render's `capture_frame`, waited for.
        let image = self.on_a_device(|r| {
            let (stats, req) = r.capture_frame(scene, width, height)?;
            Ok((stats, req.wait(r, og_render::capture_timeouts().0)?))
        });
        self.capture_error = image.as_ref().err().cloned();
        let (stats, image) = image.ok()?;
        self.stats = stats;
        Some(image)
    }
    fn capture_error(&self) -> Option<String> {
        self.capture_error.clone()
    }
    fn read_frame(&mut self) -> Option<og_render::RgbaImage> {
        let image = self.renderer.read_offscreen().map_err(|e| e.to_string());
        self.capture_error = image.as_ref().err().cloned();
        image.ok()
    }
    fn gpu_memory(&self) -> Option<og_render::GpuMemory> {
        Some(self.renderer.gpu_memory())
    }
    fn recover(&mut self) -> Result<bool, String> {
        self.recreate().map(|()| false)
    }
    fn device_losses(&self) -> u32 {
        self.losses
    }
    fn lose_device(&mut self) -> bool {
        self.renderer.lose_device();
        true
    }
    fn save_state(&mut self) -> u64 {
        self.renderer.save_state().id()
    }
    fn restore_state(&mut self, state: u64) {
        self.renderer
            .restore_state(og_render::RendererState::from_id(state));
    }
}

/// Give an engine a headless renderer of `width`×`height` (Metal or Vulkan),
/// created with the game's RenderOptions. A Result of the tier.
///
/// Without a renderer (no usable adapter, or `OG_RENDERER=none`) the answer
/// is a refusal naming why, and the play surface is still `width`×`height`
/// (the viewport a renderer of that size would give, so the UI lays out and
/// the simulation runs exactly as with one). Headless offscreen runs
/// (without `ORIGIN_FRAMES_SOCKET`) permit software Vulkan fallback under
/// `OG_RENDERER=auto` or `software`, while `OG_RENDERER=hardware` strictly
/// requires a hardware GPU and `OG_RENDERER=none` skips rendering completely.
#[napi(js_name = "og_node_attach_offscreen")]
pub fn og_node_attach_offscreen(env: Env, engine: u32, width: u32, height: u32) -> Buffer {
    let _env = EnvScope::enter(&env);
    // A window that draws this process's frames (Origin Desktop's
    // Preview): the renderer outputs the format its slots copy from and
    // requires a hardware GPU.
    #[cfg(any(target_os = "macos", target_os = "linux", windows))]
    let frames_socket =
        std::env::var_os(og_render::shared_frames::SOCKET_ENV).filter(|p| !p.is_empty());
    #[cfg(any(target_os = "macos", target_os = "linux", windows))]
    let allow_software = frames_socket.is_none();
    #[cfg(not(any(target_os = "macos", target_os = "linux", windows)))]
    let allow_software = true;
    let desc = og_runtime::render_desc(
        engine,
        og_render::RenderDesc {
            width: width.max(1),
            height: height.max(1),
            allow_software,
            // OG_GFX_CULLING=cpu culls on the CPU, as og-gfx does: lanes.test.ts
            // needs the CPU cull, which GPU culling skips.
            without_downlevel: if std::env::var("OG_GFX_CULLING").is_ok_and(|v| v == "cpu") {
                og_render::wgpu::DownlevelFlags::INDIRECT_EXECUTION
            } else {
                og_render::wgpu::DownlevelFlags::empty()
            },
            ..og_render::RenderDesc::default()
        },
    );
    // OG_GPU_SERIAL=N: every Nth frame each render-graph pass waits for
    // the one before it, for each pass's cost in isolation (1, `og run
    // --gpu-serial`: every frame; `og run --perf` samples one frame in
    // 30, set by the record, which this leaves alone). Not in a
    // published game's build.
    #[cfg(not(feature = "publish"))]
    if let Some(every) = std::env::var("OG_GPU_SERIAL")
        .ok()
        .and_then(|v| v.parse().ok())
    {
        og_render::Renderer::set_gpu_serial(every);
    }
    // Compiled pipelines kept across runs where the backend can (Vulkan):
    // OG_PIPELINE_CACHE names the directory, `off` keeps none; by default
    // ~/.cache/origin-engine/pipelines.
    og_render::set_pipeline_cache_dir(match std::env::var("OG_PIPELINE_CACHE") {
        Ok(v) if v == "off" => None,
        Ok(v) if !v.is_empty() => Some(v.into()),
        _ => std::env::var_os("HOME")
            .map(|h| std::path::PathBuf::from(h).join(".cache/origin-engine/pipelines")),
    });
    #[cfg(any(target_os = "macos", target_os = "linux", windows))]
    let desc = og_render::RenderDesc {
        output_format: match frames_socket {
            Some(_) => Some(og_render::shared_frames::OUTPUT_FORMAT),
            None => desc.output_format,
        },
        ..desc
    };
    let answer = resident::Lease::new(&desc)
        .map_err(|e| e.to_string())
        .and_then(|renderer| {
            let tier = renderer.info().backend_tier();
            let device = renderer.device().clone();
            #[cfg(any(target_os = "macos", target_os = "linux", windows))]
            let frames = frames_socket
                .map(|path| og_render::shared_frames::FrameLink::connect(path, &renderer));
            og_runtime::set_render_backend(
                engine,
                Some(Box::new(OffscreenBackend {
                    engine,
                    renderer,
                    tier: tier.clone(),
                    stats: Default::default(),
                    losses: 0,
                    capture_error: None,
                    #[cfg(any(target_os = "macos", target_os = "linux", windows))]
                    frames,
                    #[cfg(any(target_os = "macos", target_os = "linux", windows))]
                    frames_back: None,
                    #[cfg(any(target_os = "macos", target_os = "linux", windows))]
                    accessibility: Default::default(),
                    #[cfg(any(target_os = "macos", target_os = "linux", windows))]
                    cursor: None,
                })),
            )?;
            DEVICES.with(|d| d.borrow_mut().insert(engine, device));
            Ok(tier)
        });
    match answer {
        Ok(tier) => og_api::wire::encode_result(Ok(tier)).into(),
        Err(e) => {
            // The surface a renderer would have sized: rendering never
            // feeds back into simulation, so neither may its absence.
            let surface = og_api::wire::Viewport {
                width: width.max(1) as f32,
                height: height.max(1) as f32,
                ..Default::default()
            };
            let e = match og_runtime::set_viewport(engine, surface) {
                Ok(()) => e,
                Err(v) => format!("{e}; and the play surface: {v}"),
            };
            og_api::wire::encode_result::<String>(Err(e)).into()
        }
    }
}

thread_local! {
    /// How far each engine's loading screen is (0 to 1), while it stands.
    static LOADING: RefCell<std::collections::BTreeMap<u32, f32>> =
        const { RefCell::new(std::collections::BTreeMap::new()) };
    /// Each offscreen renderer's device, for og_node_wait_gpu.
    pub(crate) static DEVICES: RefCell<std::collections::BTreeMap<u32, og_render::wgpu::Device>> =
        const { RefCell::new(std::collections::BTreeMap::new()) };
}

/// The loading screen, `done` of 1 ready: the window that draws this engine's
/// frames shows it in their place, from the first call until `done` is
/// negative. Behind it the first frame waits for no pipeline.
#[napi(js_name = "og_node_loading")]
pub fn og_node_loading(engine: u32, done: f64) {
    LOADING.with(|l| {
        let mut l = l.borrow_mut();
        match done >= 0.0 {
            true => l.insert(engine, done as f32),
            false => l.remove(&engine),
        };
    });
}

/// Block until the GPU has finished everything an engine's offscreen
/// renderer submitted, so a frame's time includes its GPU work (benches).
/// A Result of null; refused for an engine without og_node_attach_offscreen.
#[napi(js_name = "og_node_wait_gpu")]
pub fn og_node_wait_gpu(engine: u32) -> Buffer {
    og_api::wire::encode_result(wait_gpu(engine)).into()
}

fn wait_gpu(engine: u32) -> Result<(), String> {
    let device = DEVICES.with(|d| d.borrow().get(&engine).cloned());
    match device {
        None => Err(format!(
            "engine {engine} has no offscreen renderer; call og_node_attach_offscreen first"
        )),
        Some(device) => device
            .poll(og_render::wgpu::PollType::wait_indefinitely())
            .map(|_| ())
            .map_err(|e| e.to_string()),
    }
}

/// Local room peers share an adapter. A timestamp pair includes time the driver
/// gave another process, so take turns outside the frame's CPU clock and drain
/// the submission before letting the next peer start. Closing releases the lock.
#[napi(js_name = "og_node_room_frame")]
pub fn og_node_room_frame<'a>(
    engine: u32,
    path: String,
    frame: napi::bindgen_prelude::Function<'a, ()>,
) -> napi::Result<napi::Unknown<'a>> {
    let file = std::fs::File::options()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .open(path)?;
    file.lock()?;
    let answer = frame.call(())?;
    wait_gpu(engine).map_err(napi::Error::from_reason)?;
    Ok(answer)
}

/// The kind of frame the host steps from now on (og-runtime's
/// `FrameKind`): `scripted` for `og run` without `--realtime` (drawn at the
/// configured quality, no sample of automatic quality, never waiting),
/// `recorded` for `og render` (each frame written out settles the work due
/// by its tick), `display` otherwise. Throws on another name.
#[napi(js_name = "og_node_frame_kind")]
pub fn og_node_frame_kind(engine: u32, kind: String) -> napi::Result<()> {
    let kind = og_runtime::FrameKind::parse(&kind).map_err(napi::Error::from_reason)?;
    og_runtime::set_frame_kind(engine, kind);
    Ok(())
}

/// `og run --capture-only`: the script's screenshots and frame checks are
/// probe captures, and between them only the frames those need are drawn
/// (og-runtime's `set_capture_only`).
#[napi(js_name = "og_node_capture_only")]
pub fn og_node_capture_only(engine: u32, on: bool) {
    og_runtime::set_capture_only(engine, on);
}
