//! Post pipeline construction, uniforms and exposure state.

use super::*;

mod exposure;
mod uniforms;

impl PostPasses {
    pub(crate) fn start_adapt(&self) {
        crate::deferred::Start::start(&self.adapt);
    }

    /// The motion blur's passes (post/graph/motion.rs).
    pub(crate) fn start_motion(&self) {
        for entry in [
            "fs_motion_tile_x",
            "fs_motion_tile_y",
            "fs_motion_neighbor",
            "fs_motion_blur",
        ] {
            crate::deferred::Start::start(&self.fx[entry]);
        }
    }

    /// The view depth TAA resolves for the passes after it.
    pub(crate) fn start_resolved_depth(&self) {
        if let Some(p) = &self.taa_depth {
            crate::deferred::Start::start(p);
        }
    }

    /// Starts compiling the passes every frame of a camera draws, the
    /// tonemap and TAA with its sharpening, on worker threads before the
    /// scene's passes are encoded (deferred.rs).
    pub(crate) fn start(&self, history_valid: bool) {
        use crate::deferred::Start;
        self.tonemap.start();
        let taa = if history_valid {
            &self.taa
        } else {
            &self.taa_fresh
        };
        if let Some(p) = taa {
            p.start();
        }
    }

    /// Makes one of its pipelines no frame used yet: the tonemap, the
    /// exposure meter and bloom first, then TAA and the effect passes
    /// (Renderer::warm).
    pub(crate) fn warm(&self) -> bool {
        let mut items: Vec<&dyn crate::deferred::Warm> = vec![
            &self.tonemap,
            &self.meter,
            &self.reduce[0],
            &self.reduce[1],
            &self.adapt,
            &self.prefilter,
            &self.down,
            &self.up,
        ];
        items.extend(
            self.taa_fresh
                .iter()
                .map(|p| p as &dyn crate::deferred::Warm),
        );
        items.extend(self.taa.iter().map(|p| p as &dyn crate::deferred::Warm));
        items.extend(
            self.taa_moving
                .iter()
                .flatten()
                .map(|p| p as &dyn crate::deferred::Warm),
        );
        for entry in FX_PASSES.iter().map(|(e, _)| e).chain([&AO_BLUR_GATHER]) {
            if let Some(p) = self.fx.get(entry) {
                items.push(p);
            }
        }
        items.extend([
            &self.flare.occlusion as &dyn crate::deferred::Warm,
            &self.flare.flare,
            &self.flare.blur_x,
            &self.flare.blur_y,
        ]);
        items.extend(self.lens_rain.warm());
        items.extend(self.contact.warm());
        crate::deferred::warm_one(&items)
    }

    #[allow(clippy::too_many_arguments)]
    pub fn new(
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        output_format: wgpu::TextureFormat,
        rgb_hdr_format: wgpu::TextureFormat,
        rg32_storage: bool,
        antialias: Antialias,
        aa: AaOptions,
        hdr: [f32; 4],
    ) -> PostPasses {
        let sampler_ty = wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering);
        let source_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("post source"),
            entries: &[
                layout_entry(0, float_texture(true)),
                layout_entry(1, sampler_ty),
            ],
        });
        let post_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("post"),
            entries: &[
                layout_entry(0, float_texture(true)),
                layout_entry(1, sampler_ty),
                layout_entry(2, UNIFORM),
                layout_entry(3, float_texture(false)),
                layout_entry(4, float_texture(true)),
                layout_entry(
                    5,
                    wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D3,
                        multisampled: false,
                    },
                ),
                // The lens flare (`flare.rs`), black without one.
                layout_entry(6, float_texture(true)),
                // The light about the frame's bright parts (glare.wgsl).
                layout_entry(7, float_texture(true)),
            ],
        });
        let fx_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("fx post"),
            entries: &[
                layout_entry(0, UNIFORM),
                layout_entry(1, sampler_ty),
                layout_entry(2, float_texture(true)),
                layout_entry(3, float_texture(false)),
                layout_entry(4, float_texture(false)),
                layout_entry(5, float_texture(true)),
                // Nearest, for the gathers of the unfilterable
                // view depth (fxpost_gather.wgsl).
                layout_entry(
                    6,
                    wgpu::BindingType::Sampler(wgpu::SamplerBindingType::NonFiltering),
                ),
                // The irradiance field's buffer (the frame group's binding
                // 8): the screen GI takes from it what its rays replace
                // (ssgi.wgsl), testing the live probes' visibility in the
                // field's moments (binding 9).
                layout_entry(
                    7,
                    wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Storage { read_only: true },
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                ),
                // Half..sixteenth filtered depth pyramid (depth_mips.wgsl);
                // 1x1 far_depth placeholder when unused.
                layout_entry(8, float_texture(false)),
                layout_entry(
                    9,
                    wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2Array,
                        multisampled: false,
                    },
                ),
                // The incident meter's cells (light_leap.wgsl).
                layout_entry(10, float_texture(false)),
            ],
        });
        let taa_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("taa"),
            entries: &[
                // The lit image, sampled bilinearly as TAAU's first frame.
                layout_entry(0, float_texture(true)),
                layout_entry(1, float_texture(true)),
                // The depth buffer as an unfilterable float texture: every
                // backend reads the same depth this way.
                layout_entry(2, float_texture(false)),
                layout_entry(3, sampler_ty),
                layout_entry(4, UNIFORM),
                // The depth's own nearest sampler, read at the pixel's
                // centre (taa.wgsl, `depth_sampler`).
                layout_entry(
                    5,
                    wgpu::BindingType::Sampler(wgpu::SamplerBindingType::NonFiltering),
                ),
                // The prepass's gbuffer (velocity) and view depth
                // (placeholders without a prepass).
                layout_entry(6, float_texture(false)),
                layout_entry(7, float_texture(false)),
                // The reactive target (reactive.rs; black, no history
                // distrusted, without it).
                layout_entry(8, float_texture(false)),
                layout_entry(9, float_texture(false)),
                layout_entry(10, float_texture(false)),
                // The frame's pre-exposure (taa.wgsl `history_now`).
                layout_entry(11, float_texture(false)),
                // TAAU's moving tiles (black without them).
                layout_entry(12, float_texture(false)),
            ],
        });
        // TAAU's moving tiles (taa.wgsl `fs_moving_tiles`, `fs_moving_near`):
        // the depth, the uniform and the depth's sampler, the velocity and
        // the view depth, and the tiles the second pass reads.
        let taa_moving_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("taa moving"),
            entries: &[
                layout_entry(2, float_texture(false)),
                layout_entry(4, UNIFORM),
                layout_entry(
                    5,
                    wgpu::BindingType::Sampler(wgpu::SamplerBindingType::NonFiltering),
                ),
                layout_entry(6, float_texture(false)),
                layout_entry(7, float_texture(false)),
                layout_entry(12, float_texture(false)),
            ],
        });
        // The view depth's resolve (taa.wgsl `fs_resolve_depth`): the
        // uniform, the velocity, the visible surface's view depth and the
        // last frame's resolve.
        let taa_depth_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("taa depth"),
            entries: &[
                layout_entry(4, UNIFORM),
                layout_entry(6, float_texture(false)),
                layout_entry(7, float_texture(false)),
                layout_entry(13, float_texture(false)),
            ],
        });
        let module = |label: &'static str, body: &str| {
            crate::deferred::module(device, label, fullscreen_source(body))
        };
        let post_shader = module("post", POST_WGSL);
        let luminance_shader = module("luminance", LUMINANCE_WGSL);
        let pipeline_layout = |label: &str, layout: &wgpu::BindGroupLayout| {
            device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some(label),
                bind_group_layouts: &[Some(layout)],
                immediate_size: 0,
            })
        };
        let source_pl = pipeline_layout("post source", &source_layout);
        let post_pl = pipeline_layout("post", &post_layout);
        // The stylisation passes (stylise.wgsl): the source, its sampler,
        // the parameters, the palette, the canvas and its repeating sampler,
        // the blue-noise tile, the prepass's view depth and normals (ink on
        // depth edges; placeholders without a prepass) and the object
        // pass's positions (object space; a zero texel without one) and
        // the outline target's object ids (the paint pass's object edges;
        // black without a prepass), then the conformed colours' hash table
        // (stylise::conformed_table) and the scene before the stylise
        // passes (the quantize pass's conformed test; the source again in
        // the others).
        let stylise_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("stylise"),
            entries: &[
                layout_entry(0, float_texture(true)),
                layout_entry(1, sampler_ty),
                layout_entry(2, UNIFORM),
                layout_entry(3, float_texture(true)),
                layout_entry(4, float_texture(true)),
                layout_entry(5, sampler_ty),
                layout_entry(6, float_texture(true)),
                layout_entry(7, float_texture(false)),
                layout_entry(8, float_texture(false)),
                layout_entry(
                    9,
                    wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Uint,
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                ),
                layout_entry(10, float_texture(false)),
                layout_entry(
                    11,
                    wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Uint,
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                ),
                layout_entry(12, float_texture(false)),
            ],
        });
        let stylise_pl = pipeline_layout("stylise", &stylise_layout);
        // Vertex scatter and fragment reductions use the same bindings.
        let meter_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("meter"),
            entries: &[
                layout_entry(0, float_texture(false)),
                layout_entry(1, UNIFORM),
            ]
            .map(|e| wgpu::BindGroupLayoutEntry {
                visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
                ..e
            }),
        });
        let meter_pl = pipeline_layout("meter", &meter_layout);
        let meter_pipeline = |label: &'static str, entry: &'static str, format| {
            deferred_fullscreen(
                device,
                label,
                &luminance_shader,
                entry,
                &meter_pl,
                format,
                None,
            )
        };
        let meter = exposure_hist::raster_pipeline(device, &luminance_shader, &meter_pl);
        let reduce = [
            meter_pipeline("meter bins", "fs_meter_bins", wgpu::TextureFormat::R32Float),
            meter_pipeline("meter window", "fs_meter_window", HDR_FORMAT),
        ];
        let adapt_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("exposure adapt"),
            entries: &[
                layout_entry(0, float_texture(false)),
                layout_entry(1, float_texture(false)),
                layout_entry(2, UNIFORM),
                layout_entry(3, float_texture(false)),
                layout_entry(4, float_texture(false)),
                layout_entry(5, float_texture(false)),
            ],
        });
        let adapt = deferred_fullscreen(
            device,
            "exposure adapt",
            &module("exposure", EXPOSURE_WGSL),
            "fs_adapt",
            &pipeline_layout("exposure adapt", &adapt_layout),
            EXPOSURE_FORMAT,
            None,
        );
        let exposure_texture = |label: &str, width: u32| {
            device.create_texture(&wgpu::TextureDescriptor {
                label: Some(label),
                size: wgpu::Extent3d {
                    width,
                    height: 1,
                    depth_or_array_layers: 1,
                },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: EXPOSURE_FORMAT,
                usage: wgpu::TextureUsages::RENDER_ATTACHMENT
                    | wgpu::TextureUsages::TEXTURE_BINDING
                    | wgpu::TextureUsages::COPY_SRC
                    | wgpu::TextureUsages::COPY_DST,
                view_formats: &[],
                texture_binding_view_dimension: None,
            })
        };
        let textures = [
            exposure_texture("adapted exposure", EXPOSURE_TEXELS),
            exposure_texture("adapted exposure", EXPOSURE_TEXELS),
        ];
        let views = [
            textures[0].create_view(&Default::default()),
            textures[1].create_view(&Default::default()),
        ];
        let incident = super::incident::IncidentMeter::new(device);
        let outside = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("day over a roof"),
            size: wgpu::Extent3d::default(),
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: crate::media::roof::FORMAT,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
            texture_binding_view_dimension: None,
        });
        let exposure = ExposureState {
            outside_view: outside.create_view(&Default::default()),
            outside,
            pre: super::pre_exposure::PreExposure::new(device, &views, &incident.view),
            views,
            textures,
            saves: exposure_texture("adapted exposure saves", EXPOSURE_SAVES * EXPOSURE_TEXELS),
            ring: vec![None; EXPOSURE_SAVES as usize],
            next_id: 1,
            last: None,
            drawn: None,
            incident,
        };
        let glare =
            [("glare", "fs_glare"), ("glare spread", "fs_glare_spread")].map(|(label, entry)| {
                let format = super::GLARE_FORMAT;
                deferred_fullscreen(device, label, &post_shader, entry, &post_pl, format, None)
            });
        let prefilter = deferred_fullscreen(
            device,
            "bloom prefilter",
            &post_shader,
            "fs_bloom_prefilter",
            &post_pl,
            rgb_hdr_format,
            None,
        );
        let down = deferred_fullscreen(
            device,
            "bloom down",
            &post_shader,
            "fs_bloom_down",
            &post_pl,
            rgb_hdr_format,
            None,
        );
        let additive = wgpu::BlendState {
            color: wgpu::BlendComponent {
                src_factor: wgpu::BlendFactor::One,
                dst_factor: wgpu::BlendFactor::One,
                operation: wgpu::BlendOperation::Add,
            },
            alpha: wgpu::BlendComponent::REPLACE,
        };
        let up = deferred_fullscreen(
            device,
            "bloom up",
            &post_shader,
            "fs_bloom_up",
            &post_pl,
            rgb_hdr_format,
            Some(additive),
        );
        // Into the output: an 8-bit one dithered by a step (sRGB-encoded in
        // the shader where the hardware does not encode it), a float one
        // (HDR_FORMAT, the display pass after it) as it is.
        let tonemap = {
            let (module, layout) = (post_shader.clone(), post_pl.clone());
            let encode = OutputEncode::of(output_format);
            Deferred::from_render_desc_lazy(device, move || {
                output_pipeline_desc(
                    "tonemap",
                    module.module(),
                    "fs",
                    &layout,
                    output_format,
                    encode,
                )
            })
        };
        // SMAA T2x resolves with TAA where the scene is drawn smaller than
        // the output (`TemporalResolve::of`).
        let taa_shader = antialias.temporal().then(|| module("taa", TAA_WGSL));
        let taa_pl = pipeline_layout("taa", &taa_layout);
        let taa = taa_shader.as_ref().map(|taa_shader| {
            deferred_fullscreen(device, "taa", taa_shader, "fs", &taa_pl, HDR_FORMAT, None)
        });
        let taa_fresh = taa_shader.as_ref().map(|taa_shader| {
            deferred_fullscreen(
                device,
                "taa fresh",
                taa_shader,
                "fs_fresh",
                &taa_pl,
                HDR_FORMAT,
                None,
            )
        });
        let taa_moving = taa_shader.as_ref().map(|taa_shader| {
            let pl = pipeline_layout("taa moving", &taa_moving_layout);
            [
                (
                    "taa moving tiles",
                    "fs_moving_tiles",
                    wgpu::TextureFormat::R16Float,
                ),
                (
                    "taa moving near",
                    "fs_moving_near",
                    wgpu::TextureFormat::R8Unorm,
                ),
            ]
            .map(|(label, entry, format)| {
                deferred_fullscreen(device, label, taa_shader, entry, &pl, format, None)
            })
        });
        let taa_depth = taa_shader.as_ref().map(|taa_shader| {
            let pl = pipeline_layout("taa depth", &taa_depth_layout);
            deferred_fullscreen(
                device,
                "taa depth",
                taa_shader,
                "fs_resolve_depth",
                &pl,
                LINDEPTH_FORMAT,
                None,
            )
        });
        let taa_sharpen = if antialias == Antialias::Taa {
            aa.taa_sharpen.clamp(0.0, 1.0)
        } else {
            0.0
        };
        let repeat_sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("stylise canvas"),
            address_mode_u: wgpu::AddressMode::Repeat,
            address_mode_v: wgpu::AddressMode::Repeat,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("post"),
            address_mode_u: wgpu::AddressMode::ClampToEdge,
            address_mode_v: wgpu::AddressMode::ClampToEdge,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });
        let nearest_sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("post nearest"),
            address_mode_u: wgpu::AddressMode::ClampToEdge,
            address_mode_v: wgpu::AddressMode::ClampToEdge,
            ..Default::default()
        });
        let black_texture = target_texture(
            device,
            "black",
            1,
            1,
            HDR_FORMAT,
            wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        );
        crate::traffic::write_texture(
            queue,
            black_texture.as_image_copy(),
            &[0u8; 8],
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(8),
                rows_per_image: Some(1),
            },
            wgpu::Extent3d {
                width: 1,
                height: 1,
                depth_or_array_layers: 1,
            },
        );
        let uniform = |label: &str, size: usize| {
            crate::traffic::create_buffer(
                device,
                &wgpu::BufferDescriptor {
                    label: Some(label),
                    size: size as u64,
                    usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                    mapped_at_creation: false,
                },
            )
        };
        let fx_shader = module("fx post", &fx_source());
        let fx_pl = pipeline_layout("fx post", &fx_layout);
        let mut fx: HashMap<&'static str, Deferred<wgpu::RenderPipeline>> = FX_PASSES
            .iter()
            .map(|&(entry, format)| {
                (
                    entry,
                    deferred_fullscreen(device, entry, &fx_shader, entry, &fx_pl, format, None),
                )
            })
            .collect();
        fx.insert(
            AO_BLUR_GATHER,
            deferred_fullscreen(
                device,
                AO_BLUR_GATHER,
                &fx_shader,
                AO_BLUR_GATHER,
                &fx_pl,
                AO_FORMAT,
                None,
            ),
        );
        let identity_lut = lut_texture(device, queue, &crate::ColorLut::identity());
        let far_depth = one_texel(
            device,
            queue,
            LINDEPTH_FORMAT,
            bytemuck::bytes_of(&[FAR_DEPTH, 0.0]),
        );
        let white = one_texel(device, queue, wgpu::TextureFormat::R8Unorm, &[255]);
        use wgpu::util::DeviceExt;
        let white_ao = device
            .create_texture_with_data(
                queue,
                &wgpu::TextureDescriptor {
                    label: Some("neutral screen effects"),
                    size: wgpu::Extent3d {
                        width: 1,
                        height: 1,
                        depth_or_array_layers: 2,
                    },
                    mip_level_count: 1,
                    sample_count: 1,
                    dimension: wgpu::TextureDimension::D2,
                    format: wgpu::TextureFormat::Rgba8Unorm,
                    usage: wgpu::TextureUsages::TEXTURE_BINDING,
                    view_formats: &[],
                    texture_binding_view_dimension: Some(wgpu::TextureViewDimension::D2Array),
                },
                wgpu::util::TextureDataOrder::LayerMajor,
                &[255; 8],
            )
            .create_view(&Default::default());
        let no_object = one_texel(device, queue, crate::post::OBJECT_FORMAT, &[0; 16]);
        let blue_noise = texture_with_data(
            device,
            queue,
            crate::blue_noise::BLUE_NOISE_SIZE,
            wgpu::TextureFormat::R8Unorm,
            crate::blue_noise::BLUE_NOISE,
        );
        let exact_chain_format = if hdr[0] > 0.0 { HDR_FORMAT } else { LDR_FORMAT };
        let smaa = matches!(antialias, Antialias::Smaa | Antialias::SmaaT2x).then(|| {
            smaa::Smaa::new(
                device,
                queue,
                &source_pl,
                &taa_layout,
                antialias == Antialias::SmaaT2x,
            )
        });
        PostPasses {
            blue_noise,
            identity_lut,
            adjusted_lut: None,
            far_depth,
            white,
            white_ao,
            oit_reactive: reactive::OitStamp::new(device),
            no_object,
            fx_layout,
            fx_buffer: uniform("fx post", std::mem::size_of::<FxPostUniform>()),
            fx_after_buffer: uniform("fx post after taa", std::mem::size_of::<FxPostUniform>()),
            fx,
            flare: FlarePasses::new(device),
            lens_rain: lens_rain::LensRainPasses::new(device),
            fsr: fsr::FsrPasses::new(device),
            contact: contact::ContactPasses::new(device),
            probe_light: probe_light::ProbeLightPass::new(device, probe_light::Surfaces::Opaque),
            water_light: probe_light::ProbeLightPass::new(device, probe_light::Surfaces::Water),
            depth_mips: depth_mips::DepthMipsPass::new(device),
            color_mips: depth_mips::ColorMipsPass::new(device),
            gi_denoise: gi_denoise::GiDenoisePasses::new(device, queue, rg32_storage),
            exposure_hist: exposure_hist::ExposureHistPass::new(device),
            bloom_spd: bloom_spd::BloomSpdPass::new(device),
            source_layout,
            post_layout,
            taa_layout,
            meter,
            meter_layout,
            reduce,
            adapt_layout,
            adapt,
            adapt_buffer: uniform("exposure adapt", std::mem::size_of::<AdaptUniform>()),
            exposure,
            glare,
            prefilter,
            down,
            up,
            tonemap,
            taa,
            taa_fresh,
            taa_moving_layout,
            taa_moving,
            taa_depth_layout,
            taa_depth,
            taa_sharpen,
            tonemap_ldr: [None, None],
            chain: HashMap::new(),
            chain_exact: false,
            stylise_layout,
            stylise_pl,
            smaa,
            source_pl,
            post_pl,
            post_shader,
            stylise_shader: None,
            fxaa_shader: None,
            output_format,
            exact_chain_format,
            rgb_hdr_format,
            stylise_buffer: uniform("stylise", std::mem::size_of::<StyliseUniform>()),
            repeat_sampler,
            sampler,
            nearest_sampler,
            black: black_texture.create_view(&Default::default()),
            sight: sight::SightTexture::new(device),
            line_colors: line_colors::LineColors::new(device),
            post_buffer: uniform("post", std::mem::size_of::<PostUniform>()),
            taa_buffer: uniform("taa", std::mem::size_of::<TaaUniform>()),
        }
    }

    /// The format of this frame's chain targets ([`Self::ensure_chain`]):
    /// under a look that keeps exact colours, the output's 8 bits (as it
    /// stores them, so its pixel art and palette pass through unchanged);
    /// otherwise float, so nothing is rounded to 8 bits before the chain's
    /// last pass writes the output, dithered.
    pub fn chain_format(&self) -> wgpu::TextureFormat {
        if self.chain_exact {
            self.exact_chain_format
        } else {
            HDR_FORMAT
        }
    }

    /// Makes the pipelines of the passes after the tonemap that `passes`
    /// holds and this renderer lacks ([`chain_passes`]) for a look that
    /// keeps exact colours or not (`exact`: pixel art, a palette or a retro
    /// look, or no tone curve; [`Self::chain_format`]): the tonemap into the
    /// chain's first target, and each pass into the next target and into
    /// the output (fullscreen.wgsl `to_output`: dithered at 8 bits unless
    /// the look is exact).
    pub fn ensure_chain(&mut self, device: &wgpu::Device, passes: &[FramePass], exact: bool) {
        self.chain_exact = exact;
        let chain = chain_passes(passes);
        if chain.is_empty() {
            return;
        }
        let format = self.chain_format();
        let tonemap = &mut self.tonemap_ldr[usize::from(exact)];
        if tonemap.is_none() {
            // Linear and undithered: the passes after it read it.
            *tonemap = Some(fullscreen_pipeline(
                device,
                "tonemap (chain)",
                &self.post_shader,
                "fs",
                &self.post_pl,
                format,
                None,
            ));
        }
        let encode = OutputEncode {
            dither: !exact && OutputEncode::of(self.output_format).dither,
            ..OutputEncode::of(self.output_format)
        };
        for pass in chain {
            if self.chain.contains_key(&(pass, exact)) {
                continue;
            }
            let entry: &str = match pass {
                FramePass::Fxaa | FramePass::SmaaBlend => "fs",
                FramePass::SmaaResolve => "fs_smaa",
                FramePass::Paint => "fs_paint",
                FramePass::Watercolor => "fs_watercolor",
                FramePass::PrintToneX => "fs_print_tone_x",
                FramePass::PrintToneY => "fs_print_tone_y",
                FramePass::Lines => "fs_lines",
                FramePass::Lens => "fs_lens",
                FramePass::Quantize => "fs_quantize",
                FramePass::Upscale => "fs_upscale",
                _ => unreachable!("not a pass after the tonemap"),
            };
            let (shader, layout) = if pass == FramePass::Fxaa {
                let shader = self.fxaa_shader.get_or_insert_with(|| {
                    crate::gpu::shader_module(
                        device,
                        wgpu::ShaderModuleDescriptor {
                            label: Some("fxaa"),
                            source: wgpu::ShaderSource::Wgsl(fullscreen_source(FXAA_WGSL).into()),
                        },
                    )
                });
                (&*shader, &self.source_pl)
            } else if pass == FramePass::SmaaBlend {
                let smaa = self.smaa.as_ref().expect("SMAA renderer");
                (&smaa.blend_shader, &smaa.blend_pl)
            } else if pass == FramePass::SmaaResolve {
                let temporal = self
                    .smaa
                    .as_ref()
                    .and_then(|s| s.temporal.as_ref())
                    .expect("T2x renderer");
                (&temporal.shader, &temporal.layout)
            } else {
                let shader = self.stylise_shader.get_or_insert_with(|| {
                    crate::unbounded_shader(device, "stylise", fullscreen_source(STYLISE_WGSL))
                });
                (&*shader, &self.stylise_pl)
            };
            let label = pass.name();
            let to_chain = fullscreen_pipeline(
                device,
                &format!("{label} (chain)"),
                shader,
                entry,
                layout,
                format,
                None,
            );
            let to_output = output_pipeline(
                device,
                &label,
                shader,
                entry,
                layout,
                self.output_format,
                encode,
            );
            self.chain.insert((pass, exact), (to_chain, to_output));
        }
    }
}
