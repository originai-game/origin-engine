//! The renderer as the runtime sees it.

use super::*;

/// [`RenderBackend::waiting`] of the renderer attached, if one is.
pub(crate) fn waiting(backend: &mut Option<Box<dyn RenderBackend>>) {
    if let Some(b) = backend {
        b.waiting();
    }
}

/// A renderer the host attached to an engine (an OffscreenCanvas surface on
/// the web, an offscreen target on native).
pub trait RenderBackend {
    /// The IDL `RenderBackend` (`webgpu`, `metal`, `vulkan`, `vulkan-cpu`,
    /// `dx12`), og-render's `tier_name`, which also names the
    /// reference frames.
    fn tier(&self) -> String;
    /// The render target in device pixels.
    fn size(&self) -> (u32, u32);
    /// A window known to be hidden can skip extraction as well as drawing.
    fn skip_display(&mut self) -> bool {
        false
    }
    /// A previously visible UI uncovered a scene that cannot yet be shown.
    /// Redraw it without running simulation ahead of the player.
    fn waiting_for_scene(&self) -> bool {
        false
    }
    /// What `RenderOptions.antialias` resolved to: `off`, `msaa4`, `taa`
    /// or `fxaa` ([`antialias_name`]).
    fn antialias(&self) -> String {
        "off".into()
    }
    /// The pointer's shape the UI resolved this frame ([`crate::host::ui_cursor`]),
    /// given every frame: a backend that shows the frames in a window (the
    /// native host's shared frame) hands it on when it changes.
    fn cursor(&mut self, shape: &crate::host::ui_cursor::CursorShape) {
        let _ = shape;
    }
    /// The UI's focused text field this frame, given every frame: the
    /// frame answer's `text` (`TextTarget`'s JSON, `Value::Null` when none),
    /// and `copy`, text a copy or cut took. A backend that owns a window
    /// (the native host's) asks its platform for an input method at the
    /// caret while a field is focused and puts the copy on the clipboard;
    /// the web shell reads both from the frame answer instead.
    fn text_entry(&mut self, target: &serde_json::Value, copy: Option<&str>) {
        let _ = (target, copy);
    }
    /// The frames drawn so far and the frames TAA's history holds
    /// (og-render's `Renderer::history`); `None` for a backend without one.
    fn history(&self) -> Option<(u64, u64)> {
        None
    }
    /// What the renderer runs on and resolved its options to (the
    /// capabilities' shadow limits); `None` for a backend without one.
    fn info(&self) -> Option<og_render::RenderInfo> {
        None
    }
    /// The texture encodings the device takes (og-render's
    /// `RenderInfo::texture_formats`): loads transcode to them. `None`: RGBA8.
    fn texture_formats(&self) -> Option<og_render::TextureFormats> {
        None
    }
    /// The renderer's device and queue, for compute that runs beside the
    /// frames; `None` for a backend without a GPU.
    /// After a lost device is replaced ([`RenderBackend::recover`]) this
    /// answers the new one.
    fn compute(&self) -> Option<(og_render::wgpu::Device, og_render::wgpu::Queue)> {
        None
    }
    /// Draw one frame of the scene to the display target.
    fn render(&mut self, scene: &RenderScene) -> Result<(), String>;
    /// Whether this backend can run `render` asynchronously on a worker thread
    /// while the main thread advances the next tick (`start_render` / `finish_render`).
    fn supports_pipelined(&self) -> bool {
        false
    }
    /// CPU-only view of the immutable inputs currently on the render
    /// worker. This is safe during an in-flight frame. Backends without
    /// this view keep the usual join before the next tick needs the scene.
    fn submitted_frame(&self) -> Option<og_render::SubmittedFrame<'_>> {
        None
    }
    /// Starts rendering `scene`. Returns `Ok(None)` when the render was
    /// dispatched to a background worker (caller must later call
    /// [`finish_render`](Self::finish_render) to reclaim `scene`), `Ok(Some(scene))`
    /// when the render completed synchronously, or `Err((scene, msg))` on failure
    /// (returning `scene` intact so its retained identity is never lost).
    fn start_render(
        &mut self,
        scene: RenderScene,
    ) -> Result<Option<RenderScene>, Box<(RenderScene, String)>> {
        match self.render(&scene) {
            Ok(()) => Ok(Some(scene)),
            Err(e) => Err(Box::new((scene, e))),
        }
    }
    /// Waits for an in-flight `start_render` to finish and returns `(scene, result)`.
    /// Only called after `start_render` returned `Ok(None)`.
    fn finish_render(&mut self) -> (RenderScene, Result<(), String>) {
        unreachable!("finish_render called on a backend without an in-flight pipelined render")
    }
    /// Waits up to `limit` for an in-flight `start_render`, which
    /// `finish_render` then answers at once. False when it is still drawn.
    /// A host asks before it closes ([`crate::finish_frame`]).
    fn drawn_within(&mut self, _limit: std::time::Duration) -> bool {
        true
    }
    /// Acknowledges the current texture revision reached the GPU (not an
    /// upload-budget stand-in). Only then may its recoverable CPU copy go.
    fn texture_uploaded(&self, _scene: &RenderScene, _texture: og_render::TextureHandle) -> bool {
        false
    }
    /// The textures the next display frame may draw from stand-ins
    /// (og-render's `Renderer::textures_awaited`), for the models that
    /// sample them to wait unseen (`crate::present::reveal`). `None`: models
    /// do not wait here, the default.
    fn textures_awaited(
        &self,
        _scene: &RenderScene,
    ) -> Option<std::collections::HashSet<og_render::TextureHandle>> {
        None
    }
    /// Times each render-graph pass's encoding with `clock` (og-render's
    /// `Renderer::set_clock`); a backend without passes ignores it.
    fn set_clock(&mut self, _clock: Option<fn() -> f64>) {}
    /// The last frame's passes in execution order, each with the start
    /// and length of its CPU encoding (og-render's
    /// `Renderer::pass_timings`); empty without a clock.
    fn pass_timings(&self) -> Vec<og_render::PassTiming> {
        Vec::new()
    }
    /// CPU stages with their measured starts, including work outside the graph.
    fn stage_timings(&self) -> &[og_render::PassTiming] {
        &[]
    }
    /// The frames timed on the GPU read back since the last call, oldest
    /// first (og-render's `Renderer::gpu_timings`; `wait` waits for those
    /// in flight, natively); empty without a clock or timestamp queries.
    fn gpu_timings(&mut self, _wait: bool) -> Vec<og_render::GpuFrame> {
        Vec::new()
    }
    /// Why passes are not timed on the GPU here (og-render's
    /// `Renderer::gpu_timing_absent`), or `None` when they are.
    fn gpu_timing_absent(&self) -> Option<&'static str> {
        Some("this backend has no GPU passes")
    }
    /// What the device said when it refused the visibility buffer's
    /// resolve (og-render's `Renderer::visibility_buffer_refused`), or
    /// `None`: `RenderCapabilities.visibilityBuffer`.
    fn visibility_buffer_refused(&self) -> Option<String> {
        None
    }
    /// What the last frame submitted (og-render's `FrameStats`): its
    /// triangles are `ProbeTimings.triangles`, the rest the render dump's.
    fn frame_stats(&self) -> og_render::FrameStats {
        og_render::FrameStats::default()
    }
    /// Reads the GPU's counts of the last frame (culling and scatter,
    /// og-render's `Renderer::finish_stats`) into [`Self::frame_stats`] and
    /// [`Self::scatter_counts`], for a probe call that reads them. They
    /// stay on the GPU otherwise. Native hosts read them at once
    /// (blocking, between ticks); the web host asks for the next frame's,
    /// which a later call reads (null before).
    fn read_counts(&mut self) {}
    /// Reads the next frame's GPU counts back without waiting
    /// (og-render's `Renderer::request_culling_counts`): its
    /// [`Self::frame_stats`] then carry the newest landed frame's
    /// triangles and culls, a frame or two late. For the perf record,
    /// which keeps every frame's and must not stall one.
    fn count_frames(&mut self) {}
    /// Requests a one-shot 1,044-byte exposure histogram + pixel-health readback
    /// on the next rendered frame (Seam 5, dev builds only).
    #[cfg(not(feature = "publish"))]
    fn request_frame_telemetry(&mut self) {}
    /// Reads the canonical [`og_render::FrameTelemetry`] snapshot combining the
    /// GPU exposure histogram with [`og_render::FrameStats`] (Seam 5, dev builds only).
    #[cfg(not(feature = "publish"))]
    fn frame_telemetry(
        &mut self,
        _tick: u64,
        _stats: &og_render::FrameStats,
        _exposure_ev100: f32,
        _include_passes: bool,
    ) -> Option<og_render::FrameTelemetry> {
        None
    }
    /// What the main camera's cull made of each drawable of the last frame
    /// drawn (og-render's `Renderer::cull_record`); `None` for a backend
    /// without a renderer, or in a publish build.
    fn cull_record(&mut self) -> Option<og_render::CullRecord> {
        None
    }
    /// The last frame drawn, when its cull record answers on a later call
    /// (og-render's `Renderer::cull_asked`: the web's readback).
    fn cull_asked(&self) -> Option<u64> {
        None
    }
    /// Reflection probe `id`'s capture read back (og-render's
    /// `Renderer::read_reflection_probe`): native hosts, for `og bake probes`.
    fn read_reflection_probe(&self, _id: u64) -> Option<Result<og_render::ProbeCapture, String>> {
        None
    }
    /// The engine is at something long (a first tick waiting for its ground, a
    /// frame's stages), asked once a frame's time or between two stages: a
    /// window behind its loading screen answers its player. The world may be in
    /// the middle of a tick, so nothing is to reach it.
    fn waiting(&mut self) {}
    /// The renderer owns the readiness of its rooms, including GPU-only images.
    fn room_renderer(&self) -> Option<&og_render::Renderer> {
        None
    }
    /// A native host with probe readback can keep loading-screen captures.
    fn probe_cache_dir(&self) -> Option<std::path::PathBuf> {
        None
    }
    /// The custom post passes of `scene` the device failed to compile, by
    /// post index, with its message (og-render's `Renderer::post_errors`).
    fn post_errors(&self, _scene: &RenderScene) -> Vec<(u32, String)> {
        Vec::new()
    }
    /// The material shaders whose sprite pipelines failed to compile, by
    /// shader index, with the message (og-render's
    /// `Renderer::sprite_shader_errors`).
    fn sprite_shader_errors(&self) -> Vec<(usize, String)> {
        Vec::new()
    }
    /// The covers of the last frame the renderer's bounds left out of
    /// something (og-render's `Renderer::cover_limits`).
    fn cover_limits(&self) -> Vec<og_render::CoverLimit> {
        Vec::new()
    }
    /// The main camera's scattered copies by og.GroundCover entity, as
    /// the GPU cull counted them a frame or two ago (og-render's
    /// `Renderer::scatter_counts`); `None` without the GPU cull.
    fn scatter_counts(&self) -> Option<og_render::ScatterCounts> {
        None
    }
    /// The last frame's particle systems (og-render's
    /// `Renderer::particle_counts`); empty without a renderer.
    fn particle_counts(&self) -> Vec<og_render::particles::ParticleCount> {
        Vec::new()
    }
    /// The probe's capture: og-render's `Renderer::capture_frame` of the scene at
    /// `width`×`height` (0×0: the target's size), read back. Native hosts
    /// block on the readback; the web host answers a frame it requested
    /// earlier (request on tick N, answer on N + 1) and `None` while the
    /// copy is in flight. The runtime made a lost device again before
    /// (`RenderBackend::recover`) and decides whether it is a reference
    /// (`SceneFrame::reference`); the host only draws and reads.
    fn capture(
        &mut self,
        scene: &RenderScene,
        width: u32,
        height: u32,
    ) -> Option<og_render::RgbaImage>;
    /// Whether `capture` answers on a later call (the web host): a probe
    /// waits for the frame instead of failing on the first `None`.
    fn deferred(&self) -> bool {
        false
    }
    /// Why the last `capture` answered `None` (a readback that timed out,
    /// a lost device), for the probe's message; `None` when it gave a frame
    /// or does not say.
    fn capture_error(&self) -> Option<String> {
        None
    }
    /// og-render's `Renderer::save_state` (the adapted exposure) as its
    /// number, for a probe snapshot; 0 keeps nothing.
    fn save_state(&mut self) -> u64 {
        0
    }
    /// og-render's `Renderer::restore_state` of what `save_state` answered.
    fn restore_state(&mut self, state: u64) {
        let _ = state;
    }
    /// Whether this host compiles few pipelines at once (a browser): what a
    /// loading game waits for then leaves out the lit variants with every
    /// feature.
    fn compiles_few(&self) -> bool {
        false
    }
    /// og-render's `Renderer::warm`: make one pipeline no frame has used
    /// yet, in the host's idle time; false when there is none left. Without
    /// `full`, none of the lit variants with every feature.
    fn warm(&mut self, scene: &RenderScene, full: bool) -> bool {
        let _ = (scene, full);
        false
    }
    /// The last frame `render` drew, read back without drawing it again
    /// (`og render`'s every-frame capture); `None` when nothing was drawn,
    /// or on the web until that frame's readback has landed (the canvas's
    /// frames are kept offscreen once a reader asked; ask again before the
    /// next frame).
    fn read_frame(&mut self) -> Option<og_render::RgbaImage> {
        None
    }
    /// Whether this backend currently presents to a display. Only then are
    /// render scale and automatic quality applied (`crate::present::display`).
    /// Headless draws use scale 1.
    fn presents(&self) -> bool {
        false
    }
    /// Whether this host synchronizes presentation with the display refresh.
    /// A shared-frame producer can present without controlling the swapchain.
    fn vsync(&self) -> bool {
        self.presents()
    }
    /// og-render's `Renderer::set_render_scale`, from the next frame.
    fn set_render_scale(&mut self, _scale: f32) {}
    /// The size the 3D scene was drawn at last (og-render's
    /// `Renderer::scene_size_drawn`).
    fn scene_size(&self) -> (u32, u32) {
        self.size()
    }
    /// The GPU memory the renderer holds (og-render's `Renderer::gpu_memory`).
    fn gpu_memory(&self) -> Option<og_render::GpuMemory> {
        None
    }
    /// Before a frame: when the device was lost, make the renderer again
    /// on a new one (natively at once; the web host asks for one and
    /// draws nothing until it lands). `Ok(true)` while there is no device
    /// to draw on. The runtime calls it before it extracts the frame, so
    /// textures the new device takes in other encodings are decoded again
    /// first (`crate::world::assets::retranscode`); `render` recovers too.
    fn recover(&mut self) -> Result<bool, String> {
        Ok(false)
    }
    /// How many times the device was lost and the renderer made again on
    /// a new one (each backend recovers in its own `render`).
    fn device_losses(&self) -> u32 {
        0
    }
    /// A test hook: destroy the device (og-render's `Renderer::lose_device`);
    /// false where there is none.
    fn lose_device(&mut self) -> bool {
        false
    }
    /// The frames drawn that the GPU has not finished, where the host
    /// cannot wait on the device (the web, og-render's
    /// `Renderer::frames_in_flight`); 0 where `render` waits itself.
    fn frames_in_flight(&mut self) -> u32 {
        0
    }
}
