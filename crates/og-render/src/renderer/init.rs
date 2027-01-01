//! Renderer creation and adapter initialization.

use super::*;

mod sprite_pipelines;
use sprite_pipelines::{SpritePipelinesInputs, SpritePipelinesOutputs};
mod layouts;
use layouts::{LayoutsInputs, LayoutsOutputs};
mod samplers;
pub(crate) use samplers::material_sampler;
use samplers::{SamplersAndShadowMapsInputs, SamplersAndShadowMapsOutputs};
mod uniforms;
use uniforms::{UniformBuffersInputs, UniformBuffersOutputs};
mod sky;
use sky::{SkyResourcesInputs, SkyResourcesOutputs};
mod strips;
use strips::{StripPipelinesInputs, StripPipelinesOutputs};
mod adapter;
use adapter::{AdapterPlanInputs, AdapterPlanOutputs};
mod world_sims;
use world_sims::{WorldSimsInputs, WorldSimsOutputs};
mod world_ground;
use world_ground::{WorldGroundInputs, WorldGroundOutputs};
mod shaders;

mod state;
use shaders::{ShadersAndLayoutsInputs, ShadersAndLayoutsOutputs};
/// Cold browser GPU processes can initially report no adapter. Keep the
/// retry here so the player and offscreen renderers use the same policy.
pub async fn request_adapter(
    instance: &wgpu::Instance,
    desc: &RenderDesc,
    surface: Option<&wgpu::Surface<'_>>,
) -> Result<wgpu::Adapter, RenderError> {
    #[cfg(not(target_arch = "wasm32"))]
    let mode = renderer_mode();
    let force_fallback = {
        #[cfg(not(target_arch = "wasm32"))]
        {
            mode == RendererMode::Software && surface.is_none()
        }
        #[cfg(target_arch = "wasm32")]
        {
            false
        }
    };
    let options = wgpu::RequestAdapterOptions {
        power_preference: power_preference(desc),
        force_fallback_adapter: force_fallback,
        compatible_surface: surface,
        ..Default::default()
    };
    #[cfg(not(target_arch = "wasm32"))]
    {
        match instance.request_adapter(&options).await {
            Ok(adapter) => Ok(adapter),
            Err(first_err) => {
                if !force_fallback
                    && surface.is_none()
                    && mode == RendererMode::Auto
                    && desc.allow_software
                {
                    let fallback_options = wgpu::RequestAdapterOptions {
                        force_fallback_adapter: true,
                        ..options
                    };
                    if let Ok(adapter) = instance.request_adapter(&fallback_options).await {
                        return Ok(adapter);
                    }
                }
                Err(RenderError::NoAdapter(format!(
                    "{:?}: {first_err}",
                    desc.backend
                )))
            }
        }
    }

    #[cfg(target_arch = "wasm32")]
    {
        use std::{future::Future, task::Poll};
        use wasm_bindgen::{JsCast, JsValue};

        let deadline = js_sys::Date::now() + 30_000.0;
        let mut reason = "the adapter request did not finish".to_owned();
        loop {
            let mut request = std::pin::pin!(instance.request_adapter(&options));
            loop {
                let timer = js_sys::Promise::new(&mut |resolve, _| {
                    if let Ok(val) = js_sys::Reflect::get(&js_sys::global(), &"setTimeout".into())
                        && let Ok(timeout) = val.dyn_into::<js_sys::Function>()
                    {
                        let _ = timeout.call2(&JsValue::NULL, &resolve, &100.into());
                    } else {
                        let _ = resolve.call0(&JsValue::NULL);
                    }
                });
                let mut timer = std::pin::pin!(wasm_bindgen_futures::JsFuture::from(timer));
                let answer = std::future::poll_fn(|cx| {
                    if let Poll::Ready(answer) = request.as_mut().poll(cx) {
                        return Poll::Ready(Some(answer));
                    }
                    timer.as_mut().poll(cx).map(|_| None)
                })
                .await;
                match answer {
                    Some(Ok(adapter)) => return Ok(adapter),
                    Some(Err(error)) => {
                        reason = error.to_string();
                        // Do not spin when requestAdapter resolves null immediately.
                        let _ = timer.await;
                        break;
                    }
                    None if js_sys::Date::now() < deadline => continue,
                    None => break,
                }
            }
            if js_sys::Date::now() >= deadline {
                return Err(RenderError::NoAdapter(format!(
                    "{:?}: no WebGPU adapter after 30000 ms: {reason}",
                    desc.backend
                )));
            }
        }
    }
}

struct BuildOnDeviceInputs<'a> {
    adapter: wgpu::Adapter,
    surface: Option<(wgpu::Surface<'static>, wgpu::SurfaceConfiguration)>,
    output_format: wgpu::TextureFormat,
    desc: &'a RenderDesc,
    device: wgpu::Device,
    queue: wgpu::Queue,
    pipeline_disk: Option<pipeline_cache::DiskCache>,
    adapter_info: wgpu::AdapterInfo,
    caps: Caps,
    flags: wgpu::DownlevelFlags,
    indirect: bool,
    antialias: Antialias,
    samples: u32,
    shadow_size: u32,
    cascades: u32,
    crowd_indirect: bool,
    info: RenderInfo,
}

impl Renderer {
    /// Times each render-graph pass's CPU encoding with `clock` (ms) and,
    /// where the device has timestamp queries, its GPU time
    /// ([`Renderer::gpu_timings`]); `None` stops timing. Measurement only:
    /// nothing drawn depends on it.
    pub fn set_clock(&mut self, clock: Option<fn() -> f64>) {
        self.set_pass_clock(clock, true);
    }

    /// Sets the CPU pass clock and whether to collect GPU pass timestamps.
    pub fn set_pass_clock(&mut self, clock: Option<fn() -> f64>, gpu: bool) {
        self.timing.clock = clock;
        self.gpu_pass_timing = gpu;
        // The host arms the clock before each attempt. A pending browser
        // readback can skip the renderer altogether, leaving no new timings.
        self.timing.pass_ms.clear();
        self.timing.stage_ms.clear();
        if clock.is_none() || !gpu {
            self.timing.gpu_timer = None;
        } else if self.timing.gpu_timer.is_none() && self.info.caps.contains(Caps::TIMESTAMPS) {
            self.timing.gpu_timer = timing::GpuTimer::new(&self.device, &self.queue);
        }
    }

    /// The last frame's render-graph passes in execution order, each with
    /// the clock's reading when its encoding began and the milliseconds it
    /// took; empty without a clock.
    pub fn pass_timings(&self) -> &[PassTiming] {
        &self.timing.pass_ms
    }

    /// The last frame's `render` call as its CPU stages in order (the
    /// crowds' tables, the skinned palette, the uploads, the graph's
    /// encoding, the submit), each with the clock's reading when it began
    /// and the milliseconds it took; together they cover the whole call.
    /// Empty without a clock.
    pub fn stage_timings(&self) -> &[PassTiming] {
        &self.timing.stage_ms
    }

    /// What this device said when it refused the visibility buffer's
    /// resolve pipelines, or `None` (it made them, or no clustered mesh
    /// has asked for them yet). Once refused, the camera's small clusters
    /// draw on the hardware meshlet path, as with
    /// `RenderScene::visibility_buffer` off. On a tier without the
    /// meshlet path's capabilities (compute, indirect draws and storage in
    /// the vertex stage) clustered meshes draw as the others do, and this
    /// says so.
    pub fn visibility_buffer_refused(&self) -> Option<&str> {
        if !self
            .info
            .caps
            .contains(Caps::COMPUTE | Caps::INDIRECT | Caps::VERTEX_STORAGE)
        {
            return Some(
                "this tier has no meshlet path (compute, indirect draws and vertex-stage storage)",
            );
        }
        self.rw
            .visibility
            .meshlet
            .as_ref()?
            .visibility_buffer_refused()
    }

    /// Why this device times no pass on the GPU (no timestamp queries), or
    /// `None` when it does once a clock is set.
    pub fn gpu_timing_absent(&self) -> Option<&'static str> {
        gpu_timing_absent(self.device.features())
    }

    /// The GPU time per pass of the frames whose timestamps were read back
    /// since the last call, oldest first: a frame's arrive a frame or two
    /// after it was rendered. With `wait` (native), every frame in flight
    /// is waited for. Empty without a clock or timestamp queries.
    pub fn gpu_timings(&mut self, wait: bool) -> Vec<GpuFrame> {
        match self.timing.gpu_timer.as_mut() {
            Some(t) => t.take(&self.device, &self.queue, wait),
            None => Vec::new(),
        }
    }

    /// The custom post passes of `scene` that failed to compile on this
    /// device, with the device's message: they are skipped
    /// (`post_custom.rs`).
    pub fn post_errors(&self, scene: &RenderScene) -> Vec<(PostHandle, String)> {
        self.custom_posts.errors(scene.id())
    }

    /// The covers of the last frame's scene that the renderer's bounds
    /// left out of something, and of what: past the covers a terrain's far
    /// field weighs or the density maps it reads, past the rules one
    /// placement holds, or on ground its terrain has no room to hold.
    pub fn cover_limits(&self) -> Vec<crate::CoverLimit> {
        let mut out = self.world.cover_field.limits().to_vec();
        out.extend(
            self.world
                .scatter
                .get()
                .iter()
                .flat_map(|s| s.unheld.clone()),
        );
        out.extend(self.world.grass.get().iter().flat_map(|g| g.unheld.clone()));
        out
    }

    /// The material shaders whose sprite pipelines failed to compile on
    /// this device, by shader index, with the device's message: their
    /// sprites draw plain (`sprite_hooks.rs`).
    pub fn sprite_shader_errors(&self) -> Vec<(usize, String)> {
        self.sprite
            .sprite_hooks
            .as_ref()
            .map_or_else(Vec::new, |h| h.errors())
    }

    /// A headless renderer (draws to [`RenderTarget::Offscreen`] or caller views).
    pub async fn new(desc: &RenderDesc) -> Result<Renderer, RenderError> {
        if renderer_disabled() {
            return Err(disabled_error());
        }
        let instance = desc.backend.instance();
        let adapter = request_adapter(&instance, desc, None).await?;
        Self::on_adapter(desc, adapter, None).await
    }

    /// A fresh offscreen run. Mutable resources are
    /// constructed again; only the device and compatible pipelines survive.
    /// A changed description or lost device takes the ordinary cold path.
    pub async fn restart(self, desc: &RenderDesc) -> Result<Renderer, RenderError> {
        if renderer_disabled() {
            return Err(disabled_error());
        }
        let force_software_switch = {
            #[cfg(not(target_arch = "wasm32"))]
            {
                renderer_mode() == RendererMode::Software && !self.info.software()
            }
            #[cfg(target_arch = "wasm32")]
            {
                false
            }
        };
        if self.lost().is_some() || self.desc != *desc || force_software_switch {
            return Self::new(desc).await;
        }
        let mut fresh = Self::from_adapter(
            self.adapter.clone(),
            None,
            self.output_format,
            &self.desc,
            Some((
                self.device.clone(),
                self.queue.clone(),
                self.shared.pipeline_disk,
            )),
        )
        .await?;
        if self.samples == fresh.samples {
            fresh.lit.pbr_pipelines = self.lit.pbr_pipelines;
            fresh.shadows.shadow_pipelines = self.shadows.shadow_pipelines;
            fresh.prepass.prepass_pipelines = self.prepass.prepass_pipelines;
            fresh.lit.lean_pipelines = self.lit.lean_pipelines;
            fresh.prepass.lean_prepass_pipelines = self.prepass.lean_prepass_pipelines;
            fresh.shadows.compact_shadow_pipelines = self.shadows.compact_shadow_pipelines;
            fresh.sky.sky_pipeline = self.sky.sky_pipeline;
            fresh.sky.sky_look_pipeline = self.sky.sky_look_pipeline;
            fresh.sky.clouds_low = self.sky.clouds_low;
            fresh.sky.ground = self.sky.ground;
            fresh.sprite.sprite_pipeline = self.sprite.sprite_pipeline;
            fresh.sprite.sprite_additive_pipeline = self.sprite.sprite_additive_pipeline;
            fresh.sprite.sprite_untonemapped_pipeline = self.sprite.sprite_untonemapped_pipeline;
            fresh.sprite.sprite_clean_edge_pipelines = self.sprite.sprite_clean_edge_pipelines;
            fresh.sprite.sprite_cover_pipeline = self.sprite.sprite_cover_pipeline;
            fresh.sprite.plate_pipeline = self.sprite.plate_pipeline;
            fresh.sprite.plate_over_pipeline = self.sprite.plate_over_pipeline;
            fresh.sprite.sprite_glow_pipeline = self.sprite.sprite_glow_pipeline;
            fresh.sprite.msdf_pipeline = self.sprite.msdf_pipeline;
            fresh.strips.ribbon_pipelines = self.strips.ribbon_pipelines;
        }
        Ok(fresh)
    }

    /// A renderer that presents to `surface` ([`RenderTarget::Surface`]); `instance`
    /// must be the one the surface was created from (see [`Backend::instance`]).
    pub async fn with_surface(
        desc: &RenderDesc,
        instance: &wgpu::Instance,
        surface: wgpu::Surface<'static>,
    ) -> Result<Renderer, RenderError> {
        if renderer_disabled() {
            return Err(disabled_error());
        }
        let adapter = request_adapter(instance, desc, Some(&surface)).await?;
        Self::on_adapter(desc, adapter, Some(surface)).await
    }

    /// Creates the renderer on the host's selected adapter. A web host must
    /// choose its presentation transport before binding a canvas context:
    /// fallback adapters cannot share swap images with Chrome's compositor.
    pub async fn on_adapter(
        desc: &RenderDesc,
        adapter: wgpu::Adapter,
        surface: Option<wgpu::Surface<'static>>,
    ) -> Result<Renderer, RenderError> {
        if renderer_disabled() {
            return Err(disabled_error());
        }
        let Some(surface) = surface else {
            let format = desc.output_format.unwrap_or(DEFAULT_OUTPUT_FORMAT);
            return Self::from_adapter(adapter, None, format, desc, None).await;
        };
        let caps = surface.get_capabilities(&adapter);
        // The widest output the surface and display offer (a caller's own
        // format keeps sRGB): the frame composes in float and the display
        // pass writes it in that space (post/display.rs).
        let wide = desc
            .output_format
            .is_none()
            .then(|| {
                let info = display::display_info(
                    surface.display_hdr_info(&adapter),
                    desc.display_high_dynamic_range,
                );
                let headroom = display::display_headroom(&info);
                display::choose(&caps, desc.output, headroom)
            })
            .flatten();
        // An sRGB surface where one is offered (native windows): the
        // hardware encodes and blends in linear light, as offscreen. A
        // WebGPU canvas offers none; its sRGB view (below) does the same.
        let eight_bit = |f: &wgpu::TextureFormat, srgb: bool| {
            f.has_srgb_suffix() == srgb
                && matches!(
                    f.remove_srgb_suffix(),
                    wgpu::TextureFormat::Bgra8Unorm | wgpu::TextureFormat::Rgba8Unorm
                )
        };
        let format = match wide.map(|(f, _)| f).or(desc.output_format) {
            Some(f) => f,
            None => caps
                .formats
                .iter()
                .copied()
                .find(|f| eight_bit(f, true))
                .or_else(|| caps.formats.iter().copied().find(|f| eight_bit(f, false)))
                .ok_or_else(|| {
                    RenderError::Surface(format!(
                        "no 8-bit RGBA surface format in {:?}",
                        caps.formats
                    ))
                })?,
        };
        // A surface frame can be copied out where the device allows it
        // (frame capture on the web host: `set_keep_frame`). A WebGPU
        // canvas always allows COPY_SRC (GPUCanvasConfiguration.usage), but
        // wgpu 30's web backend reports RENDER_ATTACHMENT alone and passes
        // the configured usage through unchecked, so the web asks for it.
        let copy = cfg!(target_arch = "wasm32")
            || surface
                .get_capabilities(&adapter)
                .usages
                .contains(wgpu::TextureUsages::COPY_SRC);
        let config = wgpu::SurfaceConfiguration {
            usage: if copy {
                wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC
            } else {
                wgpu::TextureUsages::RENDER_ATTACHMENT
            },
            format,
            color_space: wide.map_or(wgpu::SurfaceColorSpace::Srgb, |(_, s)| s),
            width: desc.width.max(1),
            height: desc.height.max(1),
            present_mode: wgpu::PresentMode::Fifo,
            alpha_mode: wgpu::CompositeAlphaMode::Opaque,
            // The display pass writes the surface; nothing blends on it.
            view_formats: linear_view_format(&adapter, desc.tier, format, true)
                .or(encoded_view_format(&adapter, desc.tier, format, true))
                .filter(|_| wide.is_none())
                .into_iter()
                .collect(),
            desired_maximum_frame_latency: 2,
        };
        let composed = if wide.is_some() {
            wgpu::TextureFormat::Rgba16Float
        } else {
            format
        };
        Self::from_adapter(adapter, Some((surface, config)), composed, desc, None).await
    }

    async fn from_adapter(
        adapter: wgpu::Adapter,
        surface: Option<(wgpu::Surface<'static>, wgpu::SurfaceConfiguration)>,
        output_format: wgpu::TextureFormat,
        desc: &RenderDesc,
        shared: Option<(wgpu::Device, wgpu::Queue, Option<pipeline_cache::DiskCache>)>,
    ) -> Result<Renderer, RenderError> {
        #[cfg(not(target_arch = "wasm32"))]
        {
            let info = adapter.get_info();
            if is_software_adapter(info.device_type, &info.name)
                && !software_adapter_allowed(
                    renderer_mode(),
                    desc.allow_software,
                    surface.is_some(),
                    info.backend,
                )
            {
                return Err(RenderError::NoAdapter(format!(
                    "no hardware GPU: only the software adapter '{}' is available. Run on a machine with a GPU, set {RENDERER_SWITCH}=software for CPU rendering, or set {RENDERER_SWITCH}=none for simulation only",
                    info.name
                )));
            }
        }
        // The adapter's capabilities and the device's plan (init/adapter.rs).
        let AdapterPlanOutputs {
            adapter_info,
            caps,
            flags,
            indirect,
            antialias,
            samples,
            limits,
            shadow_size,
            cascades,
            cache_dir,
            crowd_indirect,
            info,
            features,
        } = Self::adapter_plan(AdapterPlanInputs {
            adapter: &adapter,
            desc,
            surface: surface.as_ref(),
        });
        let (device, queue, pipeline_disk) = match shared {
            Some(pair) => pair,
            None => {
                let (device, queue) = adapter
                    .request_device(&wgpu::DeviceDescriptor {
                        label: Some("og-render"),
                        required_features: features,
                        required_limits: limits,
                        ..Default::default()
                    })
                    .await
                    .map_err(|e| RenderError::NoDevice(e.to_string()))?;
                let disk = cache_dir
                    .and_then(|dir| pipeline_cache::DiskCache::open(&device, &adapter_info, dir));
                (device, queue, disk)
            }
        };
        Self::build_on_device(BuildOnDeviceInputs {
            adapter,
            surface,
            output_format,
            desc,
            device,
            queue,
            pipeline_disk,
            adapter_info,
            caps,
            flags,
            indirect,
            antialias,
            samples,
            shadow_size,
            cascades,
            crowd_indirect,
            info,
        })
    }

    /// Synchronous post-device initialization kept out of `from_adapter`'s
    /// async state machine so its locals do not bloat the WASM shadow stack.
    #[inline(never)]
    #[allow(clippy::too_many_lines)]
    fn build_on_device(
        BuildOnDeviceInputs {
            adapter,
            mut surface,
            output_format,
            desc,
            device,
            queue,
            pipeline_disk,
            adapter_info,
            mut caps,
            flags,
            indirect,
            antialias,
            samples,
            shadow_size,
            cascades,
            crowd_indirect,
            mut info,
        }: BuildOnDeviceInputs<'_>,
    ) -> Result<Renderer, RenderError> {
        // Before any pipeline is made: every one is made with the cache.
        info.pipeline_cache = pipeline_disk.is_some();
        // Timestamps only where the device was made with them (not asked
        // for in a publish build, or a shared device without them).
        if !device.features().contains(wgpu::Features::TIMESTAMP_QUERY) {
            caps = caps.without(Caps::TIMESTAMPS);
        }
        info.caps = caps;
        // Note: `wgpu-flash` strips wgpu-core's RenderPass and BindGroup
        // validation and per-resource state tracking across all builds for
        // zero-overhead submission (see root Cargo.toml). Remaining native
        // validation errors still panic via wgpu-core's default handler
        // (LostFlag::watch keeps that until device loss), while full driver
        // and synchronization validation is opted into via `OG_GPU_VALIDATION=1`
        // in `Backend::new_instance` (Vulkan Validation + Sync Validation /
        // Metal API Validation / DX12 Debug Layer). The browser's WebGPU
        // reports validation errors to its own console.
        if super::config::gpu_validation_enabled() {
            log::info!("og-render: OG_GPU_VALIDATION=1 active (driver validation flags enabled)");
        }
        let max = device.limits().max_texture_dimension_2d;
        if let Some((surface, config)) = &mut surface {
            config.width = config.width.clamp(1, max);
            config.height = config.height.clamp(1, max);
            surface.configure(&device, config);
        }
        let (width, height) = (desc.width.clamp(1, max), desc.height.clamp(1, max));

        // The bind group layouts (init/layouts.rs).
        let LayoutsOutputs {
            frame_layout,
            oit,
            sky_layout,
            material_layout,
            planar,
            fx_layout,
            fx_lean_layout,
            sprite_fx_layout,
            palette_layout,
            sprite_layout,
            shadow_bind_layout,
        } = Self::layouts(LayoutsInputs {
            device: &device,
            desc,
            flags,
            info: &info,
        });
        // What the OIT state could make (oit.rs), read by the frame.
        info.transparency = oit.mode;
        // Samplers and shadow maps (init/samplers.rs).
        let material_anisotropy =
            crate::RenderQuality::default().anisotropy(info.sprite_anisotropy);
        let SamplersAndShadowMapsOutputs {
            material_sampler,
            sprite_sampler,
            trilinear_sampler,
            sprite_sampler_nearest,
            shadow_atlas,
        } = Self::samplers_and_shadow_maps(SamplersAndShadowMapsInputs {
            device: &device,
            info: &info,
            material_anisotropy,
            shadow_size,
            cascades,
        });
        let worn = og_gpu::data_texture::DataTexture::new(
            &device,
            "worn things",
            wgpu::TextureFormat::Rgba32Float,
            1,
            wgpu::TextureUsages::COPY_DST,
        );
        // Uniform buffers (init/uniforms.rs).
        let UniformBuffersOutputs {
            frame_buffer,
            light_tables,
            ltc,
            caustic_grid,
            reflection_light_tables,
            reflection_buffer,
            reflection_clusters,
            reflection_fx_buffer,
            shadow_buffer,
            shadow_bind_group,
        } = Self::uniform_buffers(UniformBuffersInputs {
            device: &device,
            queue: &queue,
            info: &info,
            shadow_bind_layout: &shadow_bind_layout,
        });
        // Shader modules and shared pipeline layouts (init/shaders.rs).
        let ShadersAndLayoutsOutputs {
            off,
            pbr_shader,
            sky_shader,
            sprite_shader,
            ribbon_shader,
            shadow_shader,
            pbr_layout,
            lightmaps,
            pbr_skinned_layout,
            sky_pl,
            sprite_pl,
            effects,
            ribbon_pl,
            shadow_layouts,
        } = Self::shaders_and_layouts(ShadersAndLayoutsInputs {
            device: &device,
            queue: &queue,
            info: &info,
            planar,
            frame_layout: &frame_layout,
            material_layout: &material_layout,
            fx_layout: &fx_layout,
            palette_layout: &palette_layout,
            sky_layout: &sky_layout,
            sprite_layout: &sprite_layout,
            sprite_fx_layout: &sprite_fx_layout,
            shadow_bind_layout: &shadow_bind_layout,
        });
        // The sky's pipelines and resources (init/sky.rs).
        let SkyResourcesOutputs {
            sky_pipeline,
            sky_look_pipeline,
            clouds_low,
            ground: ground_catcher,
            ibl,
            cloud_noise,
            cloud_shadow,
            sky_params,
            aurora_map,
            sky_lut,
        } = Self::sky_resources(SkyResourcesInputs {
            frame_layout: &frame_layout,
            sky_layout: &sky_layout,
            device: &device,
            queue: &queue,
            sky_pl: &sky_pl,
            sky_shader: &sky_shader,
            samples,
            mrt: caps.contains(Caps::MRT),
            cloud_depth: clouds::cloud_depth_format(caps),
        });
        // The world's simulations, water and fluids (init/world_sims.rs).
        let sims = Self::world_sims(WorldSimsInputs {
            device: &device,
            queue: &queue,
            flags,
            frame_layout: &frame_layout,
            off,
            samples,
            pcss: info.tier == Tier::Full && !info.software(),
        });
        let volumetric = volumetric::Volumetric::new(
            &device,
            info.volumetric,
            info.without.features(),
            sims.wind_field.lean_view.clone(),
        );
        // Dual-slot video / camera plate bind group layout and uniforms (plate.wgsl).
        let plate_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("plate"),
            entries: &[
                tex2d(0),
                tex2d(1),
                sampler_entry(2, wgpu::SamplerBindingType::Filtering),
                uniform_entry(3, wgpu::ShaderStages::FRAGMENT),
            ],
        });
        let plate_uniform = |label| {
            crate::traffic::create_buffer(
                &device,
                &wgpu::BufferDescriptor {
                    label: Some(label),
                    size: std::mem::size_of::<PlateUniform>() as u64,
                    usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                    mapped_at_creation: false,
                },
            )
        };
        let plate_under_uniform = plate_uniform("plate under");
        let plate_over_uniform = plate_uniform("plate over");
        // The sprites' pipelines (init/sprite_pipelines.rs).
        let sprite_pipelines = Self::sprite_pipelines(SpritePipelinesInputs {
            device: &device,
            sprite_pl: &sprite_pl,
            plate_pl: &device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some("plate"),
                bind_group_layouts: &[Some(&frame_layout), Some(&plate_layout)],
                immediate_size: 0,
            }),
            sprite_shader: &sprite_shader,
            samples,
        });
        // The strips' pipelines (init/strips.rs).
        let strip_pipelines = Self::strip_pipelines(StripPipelinesInputs {
            device: &device,
            ribbon_pl: &ribbon_pl,
            ribbon_shader: &ribbon_shader,
            samples,
            flags,
            frame_layout: &frame_layout,
            sprite_layout: &sprite_layout,
            effects_layout: &effects.layout,
            white: &effects.white,
        });
        let particles = Particles::new(
            &device,
            effects,
            &frame_layout,
            &sprite_layout,
            &particles_gpu::frame_source(
                &off.leave_out(fluid_shared_source()),
                caps.contains(Caps::VERTEX_STORAGE),
            ),
            if caps.contains(Caps::COMPUTE) {
                desc.particles
            } else {
                ParticleSimulation::Cpu
            },
            samples,
        );
        let lights_2d =
            light2d::Light2dRenderer::new(&device, caps.contains(Caps::RG32_RENDERABLE));
        let ribbon_sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("ribbon"),
            address_mode_u: wgpu::AddressMode::Repeat,
            address_mode_v: wgpu::AddressMode::ClampToEdge,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            mipmap_filter: wgpu::MipmapFilterMode::Linear,
            ..Default::default()
        });
        let uniform_buffer = |label: &str, size: usize| {
            crate::traffic::create_buffer(
                &device,
                &wgpu::BufferDescriptor {
                    label: Some(label),
                    size: size as u64,
                    usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                    mapped_at_creation: false,
                },
            )
        };
        let fx_buffer = uniform_buffer("fx", std::mem::size_of::<fx::FxUniform>());
        let decal_buffers = crate::decals::DecalBuffers::new(&device);
        let sprite_fx_buffer = uniform_buffer("sprite fx", 32);

        let display = surface
            .as_ref()
            .filter(|(_, c)| c.color_space != wgpu::SurfaceColorSpace::Srgb)
            .map(|(s, c)| {
                let headroom = display::headroom(
                    desc,
                    c.color_space,
                    display::display_headroom(&s.display_hdr_info(&adapter)),
                );
                display::Output::new(
                    &device,
                    &queue,
                    desc,
                    (c.format, c.color_space),
                    headroom,
                    adapter_info.backend,
                )
            });
        let rgb_hdr_format = if caps.contains(Caps::RG11B10_RENDERABLE) {
            wgpu::TextureFormat::Rg11b10Ufloat
        } else {
            HDR_FORMAT
        };
        let post = post::PostPasses::new(
            &device,
            &queue,
            output_format,
            rgb_hdr_format,
            caps.contains(Caps::RG32_STORAGE),
            antialias,
            post::AaOptions {
                taa_sharpen: desc.taa_sharpen.clamp(0.0, 1.0),
            },
            display.as_ref().map_or([0.0; 4], |d| d.curve),
        );
        let mips = mips::MipGenerator::new(&device);
        let default_white = solid_texture(&device, &queue, [255; 4]);
        let conformed = {
            let (size, bytes) = crate::stylise::conformed_table(&[]);
            (
                0,
                crate::post::texture_with_data(
                    &device,
                    &queue,
                    size,
                    wgpu::TextureFormat::R32Uint,
                    &bytes,
                ),
            )
        };
        let default_normal = solid_texture(&device, &queue, [128, 128, 255, 255]);
        // The terrain, scatter and grass (init/world_ground.rs).
        let ground = Self::world_ground(WorldGroundInputs {
            device: &device,
            queue: &queue,
            frame_layout: &frame_layout,
            shadow_bind_layout: &shadow_bind_layout,
            material_layout: &material_layout,
            fx_layout: &fx_layout,
            off,
            samples,
            vegetation_compute: sims.vegetation_compute,
            info: &info,
            wind_field: &sims.wind_field,
            trample: &sims.trample,
        });
        let instances = InstanceRecords::new(&device);
        let vertex_buffer = |label: &str, size: u64| {
            crate::traffic::create_buffer(
                &device,
                &wgpu::BufferDescriptor {
                    label: Some(label),
                    size,
                    usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
                    mapped_at_creation: false,
                },
            )
        };
        let ribbon_buffer = vertex_buffer("strips", 48 * 1024);
        let sprite_buffer = vertex_buffer("sprites", SPRITE_STRIDE * 1024);
        let white_sprite_group = sprite_bind_group(
            &device,
            &queue,
            &sprite_layout,
            &default_white,
            &sprite_sampler,
            [0.0; 4],
        );
        let offscreen_linear = linear_view_format(&adapter, desc.tier, output_format, false);
        let offscreen_encoded = encoded_view_format(&adapter, desc.tier, output_format, false);
        let persistent = post::Persistent::new(
            &device,
            width,
            height,
            output_format,
            offscreen_linear.or(offscreen_encoded),
            TemporalResolve::of(antialias, false),
        );
        let surface_linear = surface
            .as_ref()
            .and_then(|(_, config)| config.view_formats.first().copied())
            .filter(|f| f.has_srgb_suffix());
        let overlay = overlay::OverlayRenderer::new(
            &device,
            output_format,
            offscreen_linear.or(surface_linear),
            &sprite_layout,
        );
        let paint = ui::paint::PaintRenderer::new(&device, output_format, &sprite_layout);
        let glass = glass::GlassPasses::new(&device, output_format);
        let lines = lines::LineRenderer::new(
            &device,
            &material_layout,
            samples,
            output_format,
            offscreen_linear.or(surface_linear),
        );

        let lost = LostFlag::watch(&device);
        let ssr = ssr::SsrRenderer::new(&device, caps.contains(Caps::RG32_STORAGE));
        let aerial = aerial::Aerial::new(&device, &frame_layout);
        let shadows = Shadows::new(
            (&device, &queue),
            shadow_atlas,
            shadow_size,
            (shadow_buffer, shadow_bind_group),
            shadow_layouts,
            shadow_shader,
        );
        // The default quality's reflection atlas: the first frame fits it
        // to its own (frame_resources.rs `fit_reflection_atlas`). On a
        // software adapter start minimal so 2D/lightweight scenes avoid large
        // upfront cubemap allocations.
        let reflections = {
            let (probes, size) = if info.software() {
                (1, reflection_atlas::MIN_SIZE)
            } else {
                reflection_atlas::ReflectionAtlas::fit(&crate::RenderQuality::default(), &info)
            };
            reflection_atlas::ReflectionAtlas::new(&device, probes, size)
        };
        let field = field::Field::new(&device, &queue, info.caps.contains(Caps::COMPUTE));
        Ok(Renderer {
            adapter: adapter.clone(),
            device,
            queue,
            info,
            desc: *desc,
            render_scale: 1.0,
            taau: false,
            lost,
            width,
            height,
            out_width: width,
            out_height: height,
            output_format,
            offscreen_linear,
            offscreen_encoded,
            pending_surface: None,
            surface,
            surface_suboptimal: false,
            gpu_pass_timing: true,
            display,
            keep_frame: false,
            capture_spare: Default::default(),
            #[cfg(not(target_arch = "wasm32"))]
            offscreen_submissions: Default::default(),
            #[cfg(target_arch = "wasm32")]
            submitted: Default::default(),
            #[cfg(target_arch = "wasm32")]
            upload_slices: Default::default(),
            samples,
            rw: Box::new(world::RenderWorld {
                cache: SceneCache::default(),
                instances,
                phases: Default::default(),
                visibility: Visibility::new(indirect),
                bundles: crate::gpu::bundle::Bundles::new(!webkit()),
                conformed,
                canvas_stats: (None, [0.0; 2]),
                loaded: Default::default(),
            }),
            temporal: Box::new(history::TemporalState {
                persistent,
                history: history::FrameHistory::new(),
                saves: Default::default(),
                gi_history: None,
                stylise_chain: None,
                sky: None,
                ao_shown: None,
                frame_index: 0,
                phase_base: 0,
            }),
            shared: Box::new(SharedResources {
                trilinear_sampler,
                material_sampler,
                material_anisotropy,
                frame_layout,
                material_layout,
                shadow_bind_layout,
                fx_layout,
                fx_lean_layout,
                palette_layout,
                default_white,
                default_normal,
                stand_ins: [None, None, None],
                pipeline_disk,
                shader_modules: Default::default(),
            }),
            timing: Box::new(FrameTiming {
                clock: None,
                surface_wait_ms: std::cell::Cell::new(0.0),
                pass_ms: Vec::new(),
                stage_ms: Vec::new(),
                gpu_timer: None,
            }),
            graph: Box::new(post::FrameGraph::default()),
            shadows: Box::new(shadows),
            probes: Box::new(probes::Probes::default()),
            views: Box::new(views::Views::default()),
            custom_posts: post_custom::CustomPosts::default(),
            post: Box::new(post),
            sprite: Box::new(SpriteState::new(
                sprite_pipelines,
                (sprite_sampler, sprite_sampler_nearest),
                (sprite_layout, sprite_fx_layout, plate_layout),
                (
                    sprite_fx_buffer,
                    sprite_buffer,
                    plate_under_uniform,
                    plate_over_uniform,
                ),
                white_sprite_group,
                flags,
                sprite_shader,
            )),
            view_depth: Default::default(),
            sky: Box::new(SkyState::new(
                sky_layout,
                (sky_pipeline, sky_look_pipeline),
                (clouds_low, ground_catcher),
                (cloud_noise, cloud_shadow),
                sky_params,
                (aurora_map, sky_lut),
            )),
            lights: Box::new(Lights::new(
                (frame_buffer, light_tables),
                (ltc, caustic_grid),
                worn,
                (lightmaps, field),
                (ibl, reflections),
                (fx_buffer, decal_buffers),
                off,
            )),
            volumetric: Box::new(volumetric),
            aerial: Box::new(aerial),
            reflections: Box::new(ReflectionTargets::new(
                reflection_buffer,
                reflection_fx_buffer,
                reflection_light_tables,
                reflection_clusters,
            )),
            lit: Box::new(LitPipelines::new(
                pbr_layout,
                pbr_skinned_layout,
                pbr_shader,
            )),
            frame_features: crate::pipeline_features::Features::ALL,
            marking: crate::post::reactive::Marking::None,
            capturing: false,
            uploads_whole: false,
            after_refusal: false,
            restoring_slots: 0,
            restoring_mesh_slots: 0,
            prepass: Box::new(PrepassState::new()),
            world: Box::new(WorldRenderers::new(sims, ground, crowd_indirect)),
            gi_probes: None,
            strips: Box::new(StripState::new(
                strip_pipelines,
                ribbon_pl,
                ribbon_buffer,
                ribbon_sampler,
                ribbon_shader,
            )),
            lines: Box::new(lines),
            particles: Box::new(particles),
            lights_2d: Box::new(lights_2d),
            mips,
            transmission: None,
            transmission_volume: None,
            overlay: Box::new(overlay),
            paint: Box::new(paint),
            glass: Box::new(glass),
            glass_targets: None,
            awaiting_display: cfg!(target_arch = "wasm32"),
            rain_asked: None,
            planned_display: false,
            #[cfg(not(target_arch = "wasm32"))]
            opening: None,
            #[cfg(not(target_arch = "wasm32"))]
            cover_drawn: false,
            #[cfg(not(target_arch = "wasm32"))]
            opening_look: Default::default(),
            #[cfg(not(target_arch = "wasm32"))]
            loading_shown: None,
            #[cfg(any(target_os = "macos", target_os = "linux", windows))]
            loading_link: None,
            #[cfg(not(target_arch = "wasm32"))]
            loading_events: None,
            ssr: Box::new(ssr),
            oit: Box::new(oit),
            reach: Default::default(),
        })
    }
}

/// The adapter's power preference for `desc` ([`RenderDesc::low_power`]).
fn power_preference(desc: &RenderDesc) -> wgpu::PowerPreference {
    if desc.low_power {
        wgpu::PowerPreference::LowPower
    } else {
        wgpu::PowerPreference::HighPerformance
    }
}

/// Whether the renderer runs in WebKit (`navigator.userAgent`, in a Worker
/// or a page): its indirect draws need buffers of their own
/// ([`RenderInfo::indirect_per_draw`]).
#[cfg(target_arch = "wasm32")]
fn webkit() -> bool {
    let get = |o: &wasm_bindgen::JsValue, k: &str| js_sys::Reflect::get(o, &k.into()).ok();
    get(&js_sys::global().into(), "navigator")
        .and_then(|n| get(&n, "userAgent"))
        .and_then(|u| u.as_string())
        .is_some_and(|u| is_webkit(&u))
}

#[cfg(not(target_arch = "wasm32"))]
fn webkit() -> bool {
    false
}

/// Whether a user agent string is WebKit's (Safari, and every browser on
/// iOS): `AppleWebKit/` without Blink's `Chrome/`, which Chromium's
/// desktop and Android agents carry beside it.
#[cfg(target_arch = "wasm32")]
fn is_webkit(user_agent: &str) -> bool {
    user_agent.contains("AppleWebKit/")
        && !user_agent.contains("Chrome/")
        && !user_agent.contains("Chromium/")
}
