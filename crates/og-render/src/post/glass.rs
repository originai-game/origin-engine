//! The glass source: the finished frame routed through a texture of its
//! own on its way to the output. Only when something reads what is under
//! the UI (the paint pass's backdrops, [`crate::ui::paint::PaintRenderer::reads_target`])
//! or the whole frame (the colour vision filter): the tonemap writes into
//! `source` instead of the output, the overlay and the paint draw over it
//! there, and once they are done a blit copies it to the output
//! unchanged, or through the colour filter. A frame without pays nothing.

use crate::post::fullscreen_pass;

pub(crate) struct GlassPasses {
    layout: wgpu::BindGroupLayout,
    blit: crate::deferred::Deferred<wgpu::RenderPipeline>,
    /// The colour vision filter's blit (crate::color_vision).
    filter: crate::deferred::Deferred<wgpu::RenderPipeline>,
    /// `FilterParams` (color_filter.wgsl).
    filter_params: wgpu::Buffer,
    sampler: wgpu::Sampler,
    /// Zeros: the blit's.
    off: wgpu::Buffer,
}

/// The textures of one output size.
pub(crate) struct GlassTargets {
    pub size: (u32, u32),
    pub source_view: wgpu::TextureView,
    /// `source` through the overlay's sRGB view format, when the output
    /// blends through one (the overlay draws into `source` when the frame
    /// is routed through it).
    pub source_linear_view: Option<wgpu::TextureView>,
    /// `source` through its plain view format, when the output is sRGB:
    /// where the paint pass blends when the overlay draws into `source`.
    pub source_encoded_view: Option<wgpu::TextureView>,
    source: wgpu::Texture,
    blit_group: wgpu::BindGroup,
    /// `source` through the colour filter's params.
    filter_group: wgpu::BindGroup,
}

impl GlassTargets {
    /// The texture the frame is routed through.
    pub(crate) fn source(&self) -> &wgpu::Texture {
        &self.source
    }

    /// GPU bytes of its source.
    pub(crate) fn bytes(&self) -> u64 {
        crate::gpu::texture::texture_bytes(&self.source)
    }
}

impl GlassPasses {
    /// Makes one of its pipelines no frame used yet (Renderer::warm).
    pub(crate) fn warm(&self) -> bool {
        crate::deferred::warm_one(&[&self.blit, &self.filter])
    }

    pub fn new(device: &wgpu::Device, output_format: wgpu::TextureFormat) -> GlassPasses {
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("glass"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 2,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                },
            ],
        });
        let pl = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("glass"),
            bind_group_layouts: &[Some(&layout)],
            immediate_size: 0,
        });
        let module = crate::deferred::module(device, "glass", GLASS_WGSL.into());
        let blit = crate::post::deferred_fullscreen(
            device,
            "glass blit",
            &module,
            "fs_blit",
            &pl,
            output_format,
            None,
        );
        let filter_module = crate::deferred::module(
            device,
            "color filter",
            crate::color_vision::COLOR_FILTER_WGSL.into(),
        );
        let filter = crate::post::deferred_fullscreen(
            device,
            "color filter",
            &filter_module,
            "fs_filter",
            &pl,
            output_format,
            None,
        );
        let filter_params = crate::traffic::create_buffer(
            device,
            &wgpu::BufferDescriptor {
                label: Some("color filter"),
                size: 112,
                usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            },
        );
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("glass"),
            address_mode_u: wgpu::AddressMode::ClampToEdge,
            address_mode_v: wgpu::AddressMode::ClampToEdge,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            mipmap_filter: wgpu::MipmapFilterMode::Linear,
            ..Default::default()
        });
        let off = crate::traffic::create_buffer(
            device,
            &wgpu::BufferDescriptor {
                label: Some("glass linear"),
                size: 16,
                usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            },
        );
        GlassPasses {
            layout,
            blit,
            filter,
            filter_params,
            sampler,
            off,
        }
    }

    /// The textures for an output of `width`×`height` in `format` (with a
    /// `twin` view format: the sRGB one the overlay blends through, or the
    /// plain one the paint pass blends through).
    pub fn targets(
        &self,
        device: &wgpu::Device,
        format: wgpu::TextureFormat,
        twin: Option<wgpu::TextureFormat>,
        width: u32,
        height: u32,
    ) -> GlassTargets {
        let view_formats: Vec<wgpu::TextureFormat> = twin.into_iter().collect();
        let source = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("glass source"),
            size: wgpu::Extent3d {
                width,
                height,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT
                | wgpu::TextureUsages::TEXTURE_BINDING
                | wgpu::TextureUsages::COPY_SRC,
            view_formats: &view_formats,
            texture_binding_view_dimension: None,
        });
        let source_view = source.create_view(&Default::default());
        let view_as = |f| {
            source.create_view(&wgpu::TextureViewDescriptor {
                label: Some("glass source (twin view)"),
                format: Some(f),
                ..Default::default()
            })
        };
        let source_linear_view = twin.filter(|f| f.has_srgb_suffix()).map(view_as);
        let source_encoded_view = twin.filter(|f| !f.has_srgb_suffix()).map(view_as);
        let blit_group = self.group(device, &source_view, &self.off);
        // Decode the stored bytes with the CPU filter's transfer curve.
        // Hardware sRGB decode approximations are amplified by correction
        // matrices when a corrected channel is close to black.
        let filter_group = self.group(
            device,
            source_encoded_view.as_ref().unwrap_or(&source_view),
            &self.filter_params,
        );
        GlassTargets {
            size: (width, height),
            source_view,
            source_linear_view,
            source_encoded_view,
            source,
            blit_group,
            filter_group,
        }
    }

    fn group(
        &self,
        device: &wgpu::Device,
        view: &wgpu::TextureView,
        params: &wgpu::Buffer,
    ) -> wgpu::BindGroup {
        device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("glass"),
            layout: &self.layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::TextureView(view),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::Sampler(&self.sampler),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: params.as_entire_binding(),
                },
            ],
        })
    }

    /// Asks for what [`Self::copy`] draws with.
    pub fn start_copy(&self) {
        crate::deferred::Start::start(&self.blit);
    }

    /// Whether [`Self::copy`] can be drawn now.
    pub fn copies(&self) -> bool {
        self.blit.get().is_some()
    }

    /// Copies `from`, of the output's size and format, to the output.
    pub fn copy(
        &self,
        device: &wgpu::Device,
        encoder: &mut crate::Encoder,
        from: &wgpu::TextureView,
        output: &wgpu::TextureView,
    ) {
        fullscreen_pass(
            encoder,
            "cover copy",
            output,
            wgpu::LoadOp::Clear(wgpu::Color::BLACK),
            self.blit.get(),
            &self.group(device, from, &self.off),
        );
    }

    /// Copies the source to the output, unchanged.
    pub fn blit(
        &self,
        encoder: &mut crate::Encoder,
        targets: &GlassTargets,
        output: &wgpu::TextureView,
    ) -> u32 {
        fullscreen_pass(
            encoder,
            "glass blit",
            output,
            wgpu::LoadOp::Clear(wgpu::Color::BLACK),
            self.blit.get(),
            &targets.blit_group,
        );
        1
    }

    /// Copies the source to the output through colour filter `filter`
    /// (`decode`: the source holds sRGB-encoded values).
    pub fn filter(
        &self,
        queue: &wgpu::Queue,
        encoder: &mut crate::Encoder,
        targets: &GlassTargets,
        output: &wgpu::TextureView,
        filter: &crate::ColorFilter,
        decode: bool,
    ) -> u32 {
        crate::traffic::write_buffer(
            queue,
            &self.filter_params,
            0,
            bytemuck::cast_slice(
                &filter.params(decode || targets.source_encoded_view.is_some(), decode),
            ),
        );
        fullscreen_pass(
            encoder,
            "color filter",
            output,
            wgpu::LoadOp::Clear(wgpu::Color::BLACK),
            self.filter.get(),
            &targets.filter_group,
        );
        1
    }
}

/// The blit's module (`crate::shaders` validates it).
pub(crate) const GLASS_WGSL: &str = wgsl_library!("fullscreen.wgsl", "glass.wgsl");
