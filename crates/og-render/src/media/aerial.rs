//! The physical sky's air between the eye and the scene (aerial
//! perspective): the same scattering the sky is drawn with, along each
//! view ray to what it meets, so far land fades towards the sky's horizon
//! behind it, reddened and dimmed by the sun the sky has (Hillaire, "A
//! Scalable and Production Ready Sky and Atmosphere Rendering Technique",
//! EGSR 2020, §5.5). Only under the procedural sky: a colour or an
//! environment map holds no air to put in front of the scene, and og.Fog is
//! the haze a game adds there. An orthographic view and the underwater view
//! see none.
//!
//! aerial.wgsl marches it (`air_to`: sky_scatter.wgsl's `air_path` at the
//! sky's lights, under the clouds' cover as the sky is) and media.wgsl puts
//! it under the fog: a surface's colour times what the air lets through,
//! plus the light it scatters, then the fog in front. Every lit surface
//! takes it at the end of its shading, through no binding of its own.
//!
//! The main camera's opaque surfaces take it from a volume instead where the
//! device has compute and the frame a depth prepass (which the air asks
//! for): `AIR_ACROSS`² columns through the frustum by
//! [`RenderQuality::air_slices`] slices, quadratically deeper to
//! aerial.wgsl's `AIR_RANGE` (128 km, where a ray's march stops), each the air from the eye to its far edge
//! (aerial_volume.wgsl `fill`, a compute pass before the main pass,
//! `FramePass::Aerial`). The main pass blends it over the opaque surfaces and
//! the water by the view depth (`fs_aerial`, with the fog over it) before
//! the clouds in front of them and the lit fog, so the lit pipelines spend
//! no texture slot on it (WebGPU's compatibility mode has sixteen, all
//! taken). Those surfaces then leave both to it (`frame.aerial.x` 2); the
//! blended ones drawn after it march their own. A single-sample planar
//! reflection alongside that pass marches once at its final opaque depth
//! (`fs_mirror_air`), never sampling the main camera's volume. Other mirrors,
//! probe faces, views and tiers without the volume march per surface
//! ([`RenderQuality::air_steps`] samples at most).
//!
//! What the volume holds per texel is the same march at the column's
//! direction and the slice's distance; it is filled every frame (the camera
//! and the sun move it), at about a thousandth of the frame's pixels. With
//! the eye under a roof the air round it takes as much light as the
//! irradiance field sees of the sky there (roof.rs), in the volume and in a
//! surface's own march alike.
//!
//! The sun lights the air as the clouds over it let it through (their
//! shadow, frame.wgsl `cloud_shadow`, at each sample of the march), so the
//! clouds cast shafts through it: in front of the scene in the march, and
//! against the sky in the sky pass (aerial.wgsl `air_shafts`, a march of the
//! air under the clouds in [`shaft_steps`] samples, by the sky's quality).
//! They are every tier's: the mini-game and GL tiers take them in their
//! surfaces' own marches and in the sky as the others do.

use crate::frame::quality::{QualityPreset, RenderQuality};
use crate::scene::{Background, RenderScene};

/// The volume's columns across and down the frustum.
pub(crate) const AIR_ACROSS: u32 = 32;

/// The volume's format: the air's light, and what it lets through.
const AIR_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba16Float;

/// Whether the scene's view has the sky's air: the procedural background,
/// in a frame that draws no diagnostic view.
pub(crate) fn wanted(scene: &RenderScene) -> bool {
    scene.lighting.background() == Background::Procedural
        && scene.frame.debug == crate::DebugView::None
}

/// The frame uniform's row (frame.wgsl `aerial`) for a view whose surfaces
/// take the air themselves: x 1 with the air, y the most samples a march
/// takes, z the samples of the sky's shafts. The main camera's copy sets x 2
/// when the volume's pass runs.
pub(crate) fn frame_row(on: bool, quality: &RenderQuality) -> [f32; 4] {
    [
        f32::from(u8::from(on)),
        quality.air_steps() as f32,
        shaft_steps(quality.sky) as f32,
        0.0,
    ]
}

/// The samples the sky's shafts take along a pixel's ray under the clouds
/// (aerial.wgsl `air_shafts`) at the sky's quality: none at low.
pub(crate) fn shaft_steps(sky: QualityPreset) -> u32 {
    match sky {
        QualityPreset::Low => 0,
        QualityPreset::Medium => 6,
        QualityPreset::High => 10,
    }
}

/// The module of the volume's fill and apply: the frame group's text, then
/// aerial_volume.wgsl.
pub(crate) fn source() -> String {
    format!("{}{}", crate::FRAME_WGSL, wgsl!("aerial_volume.wgsl"))
}

/// The volume, its passes and their bindings.
pub(crate) struct Aerial {
    /// What a roof hides of the sky from each view's eye.
    pub(crate) roof: super::roof::Roof,
    /// The fill's group 0 (the frame uniform, the irradiance field and the
    /// clouds' shadow, as the compute stage sees them) and group 1 (the
    /// volume it writes).
    fill_frame_layout: wgpu::BindGroupLayout,
    fill_layout: wgpu::BindGroupLayout,
    apply_layout: wgpu::BindGroupLayout,
    sampler: wgpu::Sampler,
    module: Option<wgpu::ShaderModule>,
    fill: Option<crate::deferred::Deferred<wgpu::ComputePipeline>>,
    mirror: Option<super::volumetric::Apply>,
    pub(crate) mirror_active: bool,
    /// The apply pipeline (plain and reactive-attached twin) and the base sample
    /// count it is made for.
    apply: Option<(
        u32,
        super::volumetric::Apply,
        Option<super::volumetric::Apply>,
    )>,
    volume: Option<Volume>,
    /// The fill's group 0, made again when the clouds' shadow or the field is.
    fill_frame_cache: crate::gpu::bind_cache::SingleBindCache<FillKey>,
    /// The camera and each mirror keep their own depth binding.
    apply_cache: std::cell::RefCell<crate::gpu::bind_cache::BindCache<wgpu::TextureView>>,
}

/// The clouds' shadow and the irradiance field's moments, its buffer and the
/// sampler its moments are read with.
type FillKey = ([wgpu::TextureView; 2], wgpu::Buffer, wgpu::Sampler);

struct Volume {
    view: wgpu::TextureView,
    size: [u32; 3],
    fill_group: wgpu::BindGroup,
}

impl Aerial {
    pub(crate) fn new(device: &wgpu::Device, frame_layout: &wgpu::BindGroupLayout) -> Aerial {
        let compute = wgpu::ShaderStages::COMPUTE;
        let fill_frame_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("aerial fill frame"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: compute,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                },
                // The irradiance field (gi_probes.wgsl).
                crate::field_moments::layout_entry(4, compute),
                wgpu::BindGroupLayoutEntry {
                    binding: 6,
                    visibility: compute,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 8,
                    visibility: compute,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Storage { read_only: true },
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                },
                // The clouds' shadow (frame.wgsl `cloud_shadow`).
                crate::clouds::CloudShadow::layout_entry(12, compute),
            ],
        });
        let fill_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("aerial fill"),
            entries: &[wgpu::BindGroupLayoutEntry {
                binding: 3,
                visibility: compute,
                ty: wgpu::BindingType::StorageTexture {
                    access: wgpu::StorageTextureAccess::WriteOnly,
                    format: AIR_FORMAT,
                    view_dimension: wgpu::TextureViewDimension::D3,
                },
                count: None,
            }],
        });
        let fragment = wgpu::ShaderStages::FRAGMENT;
        let apply_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("aerial apply"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: fragment,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D3,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: fragment,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 2,
                    visibility: fragment,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: false },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
            ],
        });
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("aerial"),
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });
        Aerial {
            roof: super::roof::Roof::new(device, frame_layout),
            fill_frame_layout,
            fill_layout,
            apply_layout,
            sampler,
            module: None,
            fill: None,
            mirror: None,
            mirror_active: false,
            apply: None,
            volume: None,
            fill_frame_cache: Default::default(),
            apply_cache: crate::gpu::bind_cache::BindCache::new(1).into(),
        }
    }

    /// GPU bytes of the volume, when made.
    pub(crate) fn bytes(&self) -> u64 {
        self.volume
            .as_ref()
            .map_or(0, |v| crate::gpu::texture::view_bytes(&v.view))
    }

    pub(crate) fn fill_pipeline(
        &mut self,
        device: &wgpu::Device,
    ) -> &crate::deferred::Deferred<wgpu::ComputePipeline> {
        let module = self.module.get_or_insert_with(|| {
            crate::gpu::shader_module(
                device,
                wgpu::ShaderModuleDescriptor {
                    label: Some("aerial volume"),
                    source: wgpu::ShaderSource::Wgsl(source().into()),
                },
            )
        });
        self.fill.get_or_insert_with(|| {
            let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some("aerial fill"),
                bind_group_layouts: &[Some(&self.fill_frame_layout), Some(&self.fill_layout)],
                immediate_size: 0,
            });
            crate::deferred::Deferred::from_compute_desc(
                device,
                crate::deferred::OwnedComputePipelineDesc {
                    label: "aerial fill".into(),
                    layout: Some(layout),
                    module: module.clone(),
                    entry_point: "fill".into(),
                    overrides: Vec::new(),
                },
            )
        })
    }

    /// Makes the apply pipelines for `samples` and the volume of `quality`'s
    /// slices, filled from the main camera's frame uniform `frame` under the
    /// clouds' shadow `cloud_shadow`, with the irradiance field `ambient`.
    pub(crate) fn prepare(
        &mut self,
        device: &wgpu::Device,
        frame_layout: &wgpu::BindGroupLayout,
        (frame, cloud_shadow, ambient): (
            &wgpu::Buffer,
            &wgpu::TextureView,
            super::volumetric::FroxelAmbient<'_>,
        ),
        quality: &RenderQuality,
        samples: u32,
    ) {
        crate::deferred::Start::start(self.fill_pipeline(device));
        let module = self.module.as_ref().expect("made with fill");
        let want_marked = samples & crate::post::reactive::MARKED != 0;
        let base_samples = samples & !crate::post::reactive::MARKED;
        let need_rebuild = match &self.apply {
            None => true,
            Some((s, _, marked)) => *s != base_samples || (want_marked && marked.is_none()),
        };
        if need_rebuild {
            let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some("aerial apply"),
                bind_group_layouts: &[Some(frame_layout), Some(&self.apply_layout)],
                immediate_size: 0,
            });
            let make = |samples| {
                super::volumetric::apply_pipeline(
                    device,
                    module,
                    &layout,
                    ("aerial apply", "vs_aerial", "fs_aerial"),
                    &[],
                    Some(samples),
                )
            };
            let plain = match self.apply.take() {
                Some((samples, plain, _)) if samples == base_samples => plain,
                _ => make(base_samples),
            };
            let marked = want_marked.then(|| make(1 | crate::post::reactive::MARKED));
            self.apply = Some((base_samples, plain, marked));
        }
        self.apply_cache.get_mut().begin_frame();
        let size = [AIR_ACROSS, AIR_ACROSS, quality.air_slices()];
        if self.volume.as_ref().is_none_or(|v| v.size != size) {
            let texture = device.create_texture(&wgpu::TextureDescriptor {
                label: Some("aerial volume"),
                size: wgpu::Extent3d {
                    width: size[0],
                    height: size[1],
                    depth_or_array_layers: size[2],
                },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D3,
                format: AIR_FORMAT,
                usage: wgpu::TextureUsages::STORAGE_BINDING | wgpu::TextureUsages::TEXTURE_BINDING,
                view_formats: &[],
                texture_binding_view_dimension: None,
            });
            let view = texture.create_view(&Default::default());
            let fill_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("aerial fill"),
                layout: &self.fill_layout,
                entries: &[wgpu::BindGroupEntry {
                    binding: 3,
                    resource: wgpu::BindingResource::TextureView(&view),
                }],
            });
            self.apply_cache.get_mut().clear();
            self.volume = Some(Volume {
                view,
                size,
                fill_group,
            });
        }
        let layout = &self.fill_frame_layout;
        let key = (
            [cloud_shadow, ambient.moments].map(Clone::clone),
            ambient.probes.clone(),
            ambient.sampler.clone(),
        );
        self.fill_frame_cache.get_or_insert_with(key, || {
            device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("aerial fill frame"),
                layout,
                entries: &[
                    wgpu::BindGroupEntry {
                        binding: 0,
                        resource: frame.as_entire_binding(),
                    },
                    wgpu::BindGroupEntry {
                        binding: 4,
                        resource: wgpu::BindingResource::TextureView(ambient.moments),
                    },
                    wgpu::BindGroupEntry {
                        binding: 6,
                        resource: wgpu::BindingResource::Sampler(ambient.sampler),
                    },
                    wgpu::BindGroupEntry {
                        binding: 8,
                        resource: ambient.probes.as_entire_binding(),
                    },
                    wgpu::BindGroupEntry {
                        binding: 12,
                        resource: wgpu::BindingResource::TextureView(cloud_shadow),
                    },
                ],
            })
        });
    }

    // Decide before writing the mirror's frame uniform, even if the pipeline
    // becomes ready between upload and draw.
    pub(crate) fn prepare_mirror(
        &mut self,
        device: &wgpu::Device,
        frame: &wgpu::BindGroupLayout,
        on: bool,
    ) {
        self.mirror_active = on
            && self
                .mirror
                .get_or_insert_with(|| {
                    let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                        label: Some("mirror air"),
                        bind_group_layouts: &[Some(frame), Some(&self.apply_layout)],
                        immediate_size: 0,
                    });
                    super::volumetric::apply_pipeline(
                        device,
                        self.module.as_ref().expect("air prepared"),
                        &layout,
                        ("mirror air", "vs_aerial", "fs_mirror_air"),
                        &[],
                        None,
                    )
                })
                .ready()
                .is_some();
    }

    /// Fills the volume from the frame uniform as it is this frame.
    pub(crate) fn encode_fill(&self, encoder: &mut crate::Encoder) {
        let (Some(fill), Some(v), Some(frame_group)) =
            (&self.fill, &self.volume, self.fill_frame_cache.get())
        else {
            return;
        };
        let mut pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
            label: Some("aerial fill"),
            timestamp_writes: None,
        });
        pass.set_pipeline(fill.wait());
        pass.set_bind_group(0, frame_group, &[]);
        pass.set_bind_group(1, &v.fill_group, &[]);
        pass.dispatch_workgroups(
            v.size[0].div_ceil(4),
            v.size[1].div_ceil(4),
            v.size[2].div_ceil(4),
        );
    }

    /// Blends the air (and the fog over it) over the open main pass's HDR
    /// target at the depths of `depth` (the prepass's view depth, which
    /// holds the water's surfaces), the frame group bound as group 0.
    pub(crate) fn draw_apply(
        &self,
        device: &wgpu::Device,
        pass: &mut wgpu::RenderPass<'_>,
        frame_group: &wgpu::BindGroup,
        depth: &wgpu::TextureView,
        marked: bool,
    ) -> u32 {
        let (Some((_, plain, marked_pipe)), Some(v)) = (&self.apply, &self.volume) else {
            return 0;
        };
        let pipeline = if marked {
            let Some(p) = marked_pipe.as_ref() else {
                return 0;
            };
            p
        } else {
            plain
        };
        let Some(pipeline) = pipeline.ready() else {
            return 0;
        };
        self.blend(device, pass, frame_group, depth, pipeline, v);
        1
    }

    pub(crate) fn draw_mirror(
        &self,
        device: &wgpu::Device,
        encoder: &mut crate::Encoder,
        frame: &wgpu::BindGroup,
        view: &wgpu::TextureView,
        depth: &wgpu::TextureView,
    ) {
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("mirror air"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Load,
                    store: wgpu::StoreOp::Store,
                },
            })],
            ..Default::default()
        });
        self.blend(
            device,
            &mut pass,
            frame,
            depth,
            self.mirror.as_ref().expect("active mirror").wait(),
            self.volume.as_ref().expect("air prepared"),
        );
    }

    fn blend(
        &self,
        device: &wgpu::Device,
        pass: &mut wgpu::RenderPass<'_>,
        frame_group: &wgpu::BindGroup,
        depth: &wgpu::TextureView,
        pipeline: &wgpu::RenderPipeline,
        v: &Volume,
    ) {
        let mut cache = self.apply_cache.borrow_mut();
        let group = cache.get_or_insert_with(depth.clone(), || {
            device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("aerial apply"),
                layout: &self.apply_layout,
                entries: &[
                    wgpu::BindGroupEntry {
                        binding: 0,
                        resource: wgpu::BindingResource::TextureView(&v.view),
                    },
                    wgpu::BindGroupEntry {
                        binding: 1,
                        resource: wgpu::BindingResource::Sampler(&self.sampler),
                    },
                    wgpu::BindGroupEntry {
                        binding: 2,
                        resource: wgpu::BindingResource::TextureView(depth),
                    },
                ],
            })
        });
        pass.set_pipeline(pipeline);
        pass.set_bind_group(0, frame_group, &[]);
        pass.set_bind_group(1, group, &[]);
        pass.draw(0..3, 0..1);
    }
}
