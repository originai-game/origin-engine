//! Renderer sizing, quality and sample settings.

use super::*;

impl Renderer {
    pub fn info(&self) -> &RenderInfo {
        &self.info
    }

    /// The frames drawn so far, and how many of them TAA has accumulated
    /// into its history since it was last reset (the last one included;
    /// 0 when the last frame drew without TAA). What a capture's temporal
    /// noise was resolved over (`dump_render`).
    pub fn history(&self) -> (u64, u64) {
        (
            self.temporal.frame_index,
            self.temporal.history.taa_history_frames,
        )
    }

    pub fn size(&self) -> (u32, u32) {
        (self.out_width, self.out_height)
    }

    pub fn output_format(&self) -> wgpu::TextureFormat {
        self.output_format
    }

    pub fn device(&self) -> &wgpu::Device {
        &self.device
    }

    pub fn queue(&self) -> &wgpu::Queue {
        &self.queue
    }

    /// Dev builds only: the instances and batches the last frame culled on
    /// the GPU (None until one did), and GPU culling's buffers by name
    /// ([`Self::debug_cull_buffers`]): a debug readback that finds the
    /// first stage of the cull that differs between two backends or
    /// browsers (og-tests-web's `og_gfx_cull_buffer`).
    #[cfg(not(feature = "publish"))]
    pub fn debug_cull_counts(&self) -> Option<(u32, u32)> {
        self.rw
            .visibility
            .gpu_cull
            .as_ref()
            .filter(|c| c.n > 0)
            .map(|c| (c.n, c.b))
    }

    /// Dev builds only, a profile's knob (`og run --gpu-serial`, and
    /// `og run --perf`'s sample): every `every`th frame (0: none, 1: every
    /// frame) each render-graph pass waits for the one before it, for every
    /// renderer in the process. That frame's command buffer is cut after
    /// each pass, submitted and waited for, so no two passes are in flight
    /// at once and each pass's time alone on the GPU (`GpuPass::ms`) is
    /// its cost in isolation; the frame is slower and its span no longer
    /// the real frame's ([`FrameStats::serial`] names it). What is drawn
    /// does not change. Not in a `publish` build: nothing can turn it on
    /// there.
    #[cfg(not(feature = "publish"))]
    pub fn set_gpu_serial(every: u32) {
        GPU_SERIAL.store(every, std::sync::atomic::Ordering::Relaxed);
    }

    /// Dev builds only, a bisect's knob: whether GPU culling's command
    /// buffers go in a submit of their own before the frame's (rather than
    /// in the frame's submit), for every renderer in the process.
    #[cfg(not(feature = "publish"))]
    pub fn debug_cull_apart(apart: bool) {
        DEBUG_CULL_APART.store(apart, std::sync::atomic::Ordering::Relaxed);
    }

    /// Dev builds only, a bisect's knob: whether the lit passes draw GPU
    /// culling's batches with `draw_indexed` over their whole culled
    /// region instead of the cull's indirect args (the same buffers; only
    /// right while nothing is culled), for every renderer in the process.
    #[cfg(not(feature = "publish"))]
    pub fn debug_cull_direct(direct: bool) {
        DEBUG_CULL_DIRECT.store(direct, std::sync::atomic::Ordering::Relaxed);
    }

    /// Dev builds only: GPU culling's buffers by name (empty before a frame
    /// culled on the GPU).
    #[cfg(not(feature = "publish"))]
    pub fn debug_cull_buffers(&self) -> Vec<(&'static str, &wgpu::Buffer)> {
        self.rw
            .visibility
            .gpu_cull
            .as_ref()
            .filter(|c| c.n > 0)
            .map(|c| c.debug_buffers().to_vec())
            .unwrap_or_default()
    }

    /// The render graph the last frame was recorded from: its passes in
    /// execution order and its transient textures.
    pub fn frame_graph(&self) -> Option<&GraphPlan> {
        self.graph.plan()
    }

    /// Resizes every size-dependent target (and the surface, if any). TAA
    /// history restarts. Each side is clamped to 1 ..= the device's largest
    /// 2D texture.
    pub fn resize(&mut self, width: u32, height: u32) {
        let max = self.device.limits().max_texture_dimension_2d;
        let (width, height) = (width.clamp(1, max), height.clamp(1, max));
        if (width, height) == (self.out_width, self.out_height) {
            return;
        }
        self.out_width = width;
        self.out_height = height;
        // The scene follows the output until the next frame's stylisation
        // sets its own grid (`scene_size`).
        self.width = width;
        self.height = height;
        self.taau = false;
        self.temporal.persistent = post::Persistent::new(
            &self.device,
            width,
            height,
            self.output_format,
            self.offscreen_linear.or(self.offscreen_encoded),
            self.temporal(),
        );
        self.graph.invalidate();
        self.reset_history();
        if let Some((surface, config)) = &mut self.surface {
            self.pending_surface = None;
            config.width = width;
            config.height = height;
            surface.configure(&self.device, config);
            self.surface_suboptimal = false;
        }
    }

    /// The host's word on the display's dynamic range, changed since
    /// [`RenderDesc::display_high_dynamic_range`]: the surface takes the range
    /// it would have been made with. Nothing is compiled and no target made
    /// again, as the frame composes alike for either range; a surface of plain
    /// sRGB, which the game asked for or the display has alone, stays.
    pub fn set_high_dynamic_range(&mut self, high: bool) {
        self.desc.display_high_dynamic_range = Some(high);
        let (Some((surface, config)), Some(output)) = (&mut self.surface, &mut self.display) else {
            return;
        };
        let info = display::display_info(surface.display_hdr_info(&self.adapter), Some(high));
        let headroom = display::display_headroom(&info);
        let caps = surface.get_capabilities(&self.adapter);
        let Some((format, space)) = display::choose(&caps, self.desc.output, headroom) else {
            return;
        };
        if format != config.format || space == config.color_space {
            return;
        }
        config.color_space = space;
        surface.configure(&self.device, config);
        self.surface_suboptimal = false;
        let headroom = display::headroom(&self.desc, space, headroom);
        output.set_space(&self.queue, space, headroom);
        self.info.hdr = space.is_hdr();
        self.info.wide_gamut = display::wide(space);
    }

    /// Brings the shadow maps and the samples per pixel to the frame's
    /// quality ([`RenderScene::quality`]): another
    /// [`RenderQuality::shadow_map_scale`] makes the shadow maps again at
    /// their new sides, another [`RenderQuality::msaa_samples`] switches
    /// MSAA and FXAA; the same quality changes nothing.
    pub(crate) fn apply_quality(&mut self, q: &RenderQuality) {
        let max = self.device.limits().max_texture_dimension_2d;
        let cascade = q.shadow_side(
            self.shadows.full_shadow_size,
            max.min(self.shadows.full_shadow_size.max(4096)),
        );
        if cascade != self.info.shadow_map_size {
            self.info.shadow_map_size = cascade;
            // The atlas keeps its layers at the new side (its local tiles a
            // quarter of it).
            self.shadows.atlas = self.shadows.atlas.resized(&self.device, cascade);
            self.forget_shadow_atlas();
        }
        // The device's samples cap the quality's (RenderInfo::msaa_samples):
        // where it resolved no MSAA, one sample whatever the quality asks.
        if self.info.msaa_samples > 1 {
            let samples = if q.multisample() {
                self.info.msaa_samples
            } else {
                1
            };
            if samples != self.samples {
                self.set_samples(samples);
            }
        }
    }

    /// Draws the scene at `samples` per pixel from now on: MSAA at
    /// [`MSAA_SAMPLES`], else one sample and FXAA ([`RenderInfo::antialias`]
    /// says which). Every pipeline that draws into the scene's target is
    /// made again at the count as it is next used (each kept at both
    /// counts where it is a [`Sampled`]), and the frame's targets with it.
    /// Natively the frame that changes it waits for the pipelines it draws
    /// with (draw_frame.rs), so no draw is left out while they compile.
    pub(crate) fn set_samples(&mut self, samples: u32) {
        self.samples = samples;
        self.info.antialias = if samples > 1 {
            Antialias::Msaa4
        } else {
            Antialias::Fxaa
        };
        self.graph.invalidate();
        // Made at a count, told the new one.
        for p in [
            &self.sky.sky_pipeline,
            &self.sky.sky_look_pipeline,
            &self.sky.clouds_low.sky,
            &self.sky.clouds_low.over_opaque,
            &self.sky.ground.pipeline,
            &self.sprite.sprite_pipeline,
            &self.sprite.sprite_additive_pipeline,
            &self.sprite.sprite_untonemapped_pipeline,
            &self.sprite.sprite_cover_pipeline,
            &self.sprite.plate_pipeline,
            &self.sprite.plate_over_pipeline,
            &self.sprite.msdf_pipeline,
        ]
        .into_iter()
        .chain(&self.sprite.sprite_clean_edge_pipelines)
        .chain(&self.strips.ribbon_pipelines)
        .chain(self.strips.gpu_trails.iter().flat_map(|g| &g.pipelines))
        {
            p.set_samples(samples);
        }
        // The 3D world's renderers made so far (one made later is made at
        // the count, world_prepare.rs make_world).
        if let Some(w) = self.world.water.get() {
            w.set_samples(samples);
        }
        self.world.metaballs.set_samples(samples);
        if let Some(f) = self.world.fluid3d.get() {
            f.set_samples(samples);
        }
        self.lines.set_samples(samples);
        self.particles.gpu.half_res.set_samples(samples);
        if let Some(t) = self.world.terrain.get_mut() {
            t.set_samples(samples);
        }
        if let Some(s) = self.world.scatter.get_mut() {
            s.set_samples(samples);
        }
        if let Some(g) = self.world.grass.get_mut() {
            g.set_samples(samples);
        }
        if let Some(a) = &self.sprite.sprite_arrays {
            a.set_samples(samples);
        }
        // Made as batches need them: made again at the new count.
        self.forget_lit_pipelines();
        self.sprite.sprite_meshes = None;
        self.sprite.sprite_normals = None;
        self.sprite.sprite_hooks = None;
        self.sprite.tiles_gpu = None;
    }

    /// Forgets the lit pipelines, which batches make again as they need
    /// them, at the current samples.
    fn forget_lit_pipelines(&mut self) {
        self.lit.pbr_pipelines.clear();
        self.lit.lean_pipelines.clear();
        self.rw.cache.hook_pipelines.clear();
        self.rw.cache.physical_hook_pipelines.clear();
        self.rw.cache.hook_shadow_pipelines.clear();
        self.rw.cache.hook_prepass_pipelines.clear();
        self.strips.clear_hooked();
        self.particles.gpu.clear_hooked();
        self.oit.clear_hooked();
        if let Some(s) = self.world.scatter.get_mut() {
            s.clear_hooked();
        }
        if let Some(a) = &mut self.lit.array_maps {
            a.lit.clear();
        }
        if let Some(b) = &mut self.lit.bindless {
            b.clear_pipelines();
        }
        if let Some(p) = &mut self.lit.physical {
            p.pipelines.clear();
        }
        if let Some(m) = &mut self.rw.visibility.meshlet {
            m.clear_lit_pipelines();
        }
        self.lights.lightmaps.forget_pipelines();
    }

    /// The scene resolution and, for pixel art only, its nearest-filtered destination.
    pub(crate) fn pixel_grid(
        &self,
        pixel: Option<PixelScale>,
    ) -> ((u32, u32), Option<crate::PixelFit>) {
        let out = (self.out_width, self.out_height);
        let Some(p) = pixel.filter(|p| p.height > 0) else {
            let scaled = render_scaled(out, self.render_scale, self.info.max_texture_size);
            return (scaled, None);
        };
        let f = p.fit(out);
        ((f.width, f.height), Some(f))
    }

    /// Draws the scene at `width` × `height` from now on (the output keeps
    /// its size): the graph, the TAA history and the glass targets follow.
    /// `taau`: TAA resolves it to the output's size (the render scale's
    /// frame under a temporal antialiasing, smaller than the output: SMAA
    /// T2x's resolves as TAA's then, [`Renderer::temporal`]), where its
    /// history then lives.
    pub(crate) fn scene_size(&mut self, width: u32, height: u32, taau: bool) {
        let taau = taau && self.info.antialias.temporal();
        if (width, height) == (self.width, self.height) && taau == self.taau {
            return;
        }
        let (history, resolve) = (self.history_size(), self.temporal());
        self.width = width;
        self.height = height;
        self.taau = taau;
        // The history keeps its size (the output's under TAAU, and the
        // scene's at the output's size without it: a render scale between
        // 1 and below it): it is kept, and the frames, GI and reflections
        // reproject from it as across any other frame. The graph's
        // transients follow the new size (post/graph.rs).
        if self.history_size() == history && self.temporal() == resolve {
            self.graph.invalidate_plan();
            return;
        }
        self.graph.invalidate();
        let (hw, hh) = self.history_size();
        self.temporal
            .persistent
            .resize_history(&self.device, hw, hh, self.temporal());
        self.reset_history();
    }

    /// The temporal resolve this frame's antialiasing runs at the size the
    /// scene is drawn ([`TemporalResolve::of`]).
    pub(crate) fn temporal(&self) -> TemporalResolve {
        TemporalResolve::of(self.info.antialias, self.taau)
    }

    /// The size of TAA's history and of the frame after it: the output's
    /// under TAAU, else the scene's.
    pub(crate) fn history_size(&self) -> (u32, u32) {
        if self.taau {
            (self.out_width, self.out_height)
        } else {
            (self.width, self.height)
        }
    }
}

/// The output's size at render scale `scale`, each side within 1 and `max`.
fn render_scaled(out: (u32, u32), scale: f32, max: u32) -> (u32, u32) {
    if scale == 1.0 {
        return out;
    }
    let side = |n: u32| ((n as f32 * scale).round() as u32).clamp(1, max.max(1));
    (side(out.0), side(out.1))
}

/// [`Renderer::set_gpu_serial`]'s setting.
#[cfg(not(feature = "publish"))]
static GPU_SERIAL: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);

/// Whether frame `frame` has every render-graph pass wait for the one
/// before it ([`Renderer::set_gpu_serial`]); never in a `publish` build.
pub(super) fn gpu_serial(frame: u64) -> bool {
    #[cfg(not(feature = "publish"))]
    return match GPU_SERIAL.load(std::sync::atomic::Ordering::Relaxed) {
        0 => false,
        // From the every-th frame on, never the first: a run's first
        // frame (its load) stays a real one.
        every => (frame + 1).is_multiple_of(u64::from(every)),
    };
    #[cfg(feature = "publish")]
    {
        let _ = frame;
        false
    }
}

/// [`Renderer::debug_cull_apart`]'s setting.
#[cfg(not(feature = "publish"))]
pub(super) static DEBUG_CULL_APART: std::sync::atomic::AtomicBool =
    std::sync::atomic::AtomicBool::new(false);

/// [`Renderer::debug_cull_direct`]'s setting.
#[cfg(not(feature = "publish"))]
pub(super) static DEBUG_CULL_DIRECT: std::sync::atomic::AtomicBool =
    std::sync::atomic::AtomicBool::new(false);
