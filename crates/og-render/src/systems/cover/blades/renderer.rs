//! The grass renderer: its pipelines and the buffers of each field.

use super::*;

/// What a blade takes of the shared shading: the weather, the effect
/// group at group 2 with the screen AO, and the decals.
const SHADING: crate::Shading = crate::Shading::lit().weather().effects(2).decals();

const BLADE_BUF_DECL: &str = "@group(1) @binding(1) var<storage, read> grass_blades: array<vec4<u32>>;\nfn grass_blade_word(i: u32) -> vec4<u32> { return grass_blades[i]; }";

const LIST_BUF_DECL: &str =
    "@group(1) @binding(7) var<storage, read> grass_list: array<GrassPose>;";

const SHOW_BLADE_BUF_DECL: &str = "@group(0) @binding(1) var<storage, read> grass_blades: array<vec4<u32>>;\nfn grass_blade_word(i: u32) -> vec4<u32> { return grass_blades[i]; }";

const SHOW_LIST_BUF_DECL: &str =
    "@group(0) @binding(8) var<storage, read_write> grass_list: array<GrassPose>;";

const FILL_BUF_DECL: &str = "@group(0) @binding(5) var<storage, read_write> pool: array<vec4<u32>>;\nfn grass_store_blade(i: u32, words: vec4<u32>) { pool[i] = words; }";

fn grass_blade_wgsl(vertex_storage: bool) -> String {
    use og_gpu::shader_composer::{ShaderComposeRequest, ShaderDefines, compose};
    let base = concat!(
        wgsl!("cover_blades_view.wgsl"),
        wgsl!("cover_blades_pose.wgsl"),
        wgsl!("cover_blades_vertex.wgsl")
    );
    compose(&ShaderComposeRequest {
        source: base,
        defines: ShaderDefines::NONE.with(ShaderDefines::VERTEX_STORAGE, vertex_storage),
        hooks: &[
            ("grass_blades_read", BLADE_BUF_DECL),
            ("grass_list_read", LIST_BUF_DECL),
        ],
        ..ShaderComposeRequest::new(base)
    })
    .expect("valid cover_blades_vertex WGSL composition")
}

/// The grass lit module: the frame, the shared shading, then the blades.
pub(crate) fn lit_source(vertex_storage: bool) -> String {
    let blade = grass_blade_wgsl(vertex_storage);
    crate::assemble(
        &[
            crate::FRAME_WGSL,
            &SHADING.text(),
            crate::wind::WIND_COMMON_WGSL,
            crate::wind::WIND_LEAN_WGSL,
            crate::trample::READ_WGSL,
            crate::foliage::WGSL,
            crate::ground::GRASS_COMMON_WGSL,
            &blade,
            wgsl!("cover_blades.wgsl"),
        ],
        &crate::Capability::OPAQUE_SURFACE,
    )
}

/// The grass shadow module.
pub(crate) fn shadow_source(vertex_storage: bool) -> String {
    let blade = grass_blade_wgsl(vertex_storage);
    [
        crate::LIBRARY_WGSL,
        crate::SHADOW_PASS_WGSL,
        crate::wind::WIND_COMMON_WGSL,
        crate::wind::WIND_LEAN_WGSL,
        crate::trample::READ_WGSL,
        crate::foliage::WGSL,
        crate::ground::GRASS_COMMON_WGSL,
        &blade,
        wgsl!("cover_blades_shadow.wgsl"),
    ]
    .concat()
}

/// The light grid's module over a terrain's group.
pub(crate) fn light_source() -> String {
    [
        crate::LIBRARY_WGSL,
        crate::wind::WIND_COMMON_WGSL,
        crate::ground::GRASS_COMMON_WGSL,
        crate::ground::TERRAIN_WGSL,
        wgsl!("cover_blades_view.wgsl"),
        wgsl!("gi_common.wgsl"),
        wgsl!("gi_sample.wgsl"),
        wgsl!("cover_blades_light.wgsl"),
    ]
    .concat()
}

/// The chunks' fill module over a terrain's group (`vertex_storage`: the
/// pool a linear storage buffer instead of a 2D `rgba32uint` DataTexture).
pub(crate) fn fill_source(vertex_storage: bool) -> String {
    use og_gpu::shader_composer::{ShaderComposeRequest, ShaderDefines, compose};
    let base = wgsl!("cover_blades_fill.wgsl");
    let fill = compose(&ShaderComposeRequest {
        source: base,
        defines: ShaderDefines::NONE.with(ShaderDefines::VERTEX_STORAGE, vertex_storage),
        hooks: &[("grass_blades_write", FILL_BUF_DECL)],
        ..ShaderComposeRequest::new(base)
    })
    .expect("valid cover_blades_fill WGSL composition");
    [
        crate::LIBRARY_WGSL,
        crate::wind::WIND_COMMON_WGSL,
        crate::ground::GRASS_COMMON_WGSL,
        crate::ground::TERRAIN_WGSL,
        &og_cover::gpu::wgsl::rules_source(0, 6, crate::systems::cover::ground::WGSL),
        &fill,
    ]
    .concat()
}

/// The shown blades' module: the frame's list of them and the draws'
/// arguments (`vertex_storage`: the pool and the list linear storage
/// buffers instead of data textures).
pub(crate) fn show_source(vertex_storage: bool) -> String {
    use og_gpu::shader_composer::{ShaderComposeRequest, ShaderDefines, compose};
    let base = wgsl!("cover_blades_show.wgsl");
    let show = compose(&ShaderComposeRequest {
        source: base,
        defines: ShaderDefines::NONE.with(ShaderDefines::VERTEX_STORAGE, vertex_storage),
        hooks: &[
            ("grass_blades_read", SHOW_BLADE_BUF_DECL),
            ("grass_list_write", SHOW_LIST_BUF_DECL),
        ],
        ..ShaderComposeRequest::new(base)
    })
    .expect("valid cover_blades_show WGSL composition");
    [
        crate::LIBRARY_WGSL,
        crate::wind::WIND_COMMON_WGSL,
        crate::wind::WIND_LEAN_WGSL,
        crate::trample::READ_WGSL,
        crate::foliage::WGSL,
        crate::ground::GRASS_COMMON_WGSL,
        wgsl!("cover_blades_view.wgsl"),
        wgsl!("cover_blades_pose.wgsl"),
        &show,
    ]
    .concat()
}

/// Uncrossed (indices 0..42) and crossed (indices 42..126) 7-row quad strips:
/// a prefix of `6 * r` (uncrossed) or `12 * r` (crossed) indices draws a strip
/// of `r` rows (1..=7). Plane 1 uses local vertices offset by 32
/// (`cover_blades_common.wgsl` `GRASS_PLANE_STRIDE`).
pub(super) fn lod_indices() -> Vec<u32> {
    const PLANE_STRIDE: u32 = 32;
    let max_rows = LOD_ROWS[0];
    let mut out = Vec::with_capacity((max_rows * 18) as usize);
    for r in 0..max_rows {
        let (l, rt) = (2 * r, 2 * r + 1);
        out.extend_from_slice(&[l, rt, l + 2, rt, rt + 2, l + 2]);
    }
    for r in 0..max_rows {
        let (l, rt) = (2 * r, 2 * r + 1);
        out.extend_from_slice(&[l, rt, l + 2, rt, rt + 2, l + 2]);
        let (l2, rt2) = (PLANE_STRIDE + l, PLANE_STRIDE + rt);
        out.extend_from_slice(&[l2, rt2, l2 + 2, rt2, rt2 + 2, l2 + 2]);
    }
    out
}

impl GrassRenderer {
    // Made in the 3D world's engine module through its OnDemand closure
    // (renderer/resources.rs), never inlined into it.
    #[inline(never)]
    pub(crate) fn new(
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        p: GrassPipelines,
    ) -> GrassRenderer {
        use wgpu::util::DeviceExt;
        let entry = |binding, visibility, ty| wgpu::BindGroupLayoutEntry {
            binding,
            visibility,
            ty,
            count: None,
        };
        let buffer = |ty| wgpu::BindingType::Buffer {
            ty,
            has_dynamic_offset: false,
            min_binding_size: None,
        };
        let cs = wgpu::ShaderStages::COMPUTE;
        let rw = wgpu::BufferBindingType::Storage { read_only: false };
        let ro = wgpu::BufferBindingType::Storage { read_only: true };
        let uniform = wgpu::BufferBindingType::Uniform;
        let pool_write = if p.vertex_storage {
            buffer(rw)
        } else {
            wgpu::BindingType::StorageTexture {
                access: wgpu::StorageTextureAccess::WriteOnly,
                format: wgpu::TextureFormat::Rgba32Uint,
                view_dimension: wgpu::TextureViewDimension::D2,
            }
        };
        let fill_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("grass fill"),
            entries: &[
                entry(0, cs, buffer(uniform)),
                entry(1, cs, buffer(uniform)),
                entry(2, cs, buffer(ro)),
                entry(3, cs, buffer(rw)),
                entry(4, cs, buffer(rw)),
                entry(5, cs, pool_write),
                entry(6, cs, buffer(ro)),
            ],
        });
        // The pool read and the list written: buffers, or data textures.
        let (show_pool, show_list) = if p.vertex_storage {
            (buffer(ro), buffer(rw))
        } else {
            (
                crate::gpu::data_texture::data_entry(1, cs, true).ty,
                wgpu::BindingType::StorageTexture {
                    access: wgpu::StorageTextureAccess::WriteOnly,
                    format: wgpu::TextureFormat::R32Uint,
                    view_dimension: wgpu::TextureViewDimension::D2,
                },
            )
        };
        let lean = wgpu::BindingType::Texture {
            sample_type: wgpu::TextureSampleType::Float { filterable: false },
            view_dimension: wgpu::TextureViewDimension::D2,
            multisampled: false,
        };
        let show_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("grass show"),
            entries: &[
                entry(0, cs, buffer(uniform)),
                entry(1, cs, show_pool),
                entry(2, cs, buffer(uniform)),
                entry(3, cs, buffer(uniform)),
                entry(4, cs, buffer(ro)),
                entry(5, cs, buffer(rw)),
                entry(6, cs, buffer(rw)),
                entry(7, cs, buffer(rw)),
                entry(8, cs, show_list),
                entry(9, cs, lean),
                entry(10, cs, lean),
            ],
        });
        let light_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("grass light"),
            entries: &[
                entry(0, cs, buffer(uniform)),
                entry(1, cs, buffer(ro)),
                entry(
                    2,
                    cs,
                    wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2Array,
                        multisampled: false,
                    },
                ),
                entry(
                    3,
                    cs,
                    wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                ),
                entry(
                    4,
                    cs,
                    wgpu::BindingType::StorageTexture {
                        access: wgpu::StorageTextureAccess::WriteOnly,
                        format: wgpu::TextureFormat::Rgba32Float,
                        view_dimension: wgpu::TextureViewDimension::D2,
                    },
                ),
            ],
        });
        let map = wgpu::BindingType::Texture {
            sample_type: wgpu::TextureSampleType::Float { filterable: true },
            view_dimension: wgpu::TextureViewDimension::D2,
            multisampled: false,
        };
        let maps_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("grass maps"),
            entries: &[
                entry(0, cs, map),
                entry(1, cs, map),
                entry(
                    2,
                    cs,
                    wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                ),
            ],
        });
        let white = device
            .create_texture_with_data(
                queue,
                &wgpu::TextureDescriptor {
                    label: Some("grass no map"),
                    size: wgpu::Extent3d {
                        width: 1,
                        height: 1,
                        depth_or_array_layers: 1,
                    },
                    mip_level_count: 1,
                    sample_count: 1,
                    dimension: wgpu::TextureDimension::D2,
                    format: wgpu::TextureFormat::Rgba8Unorm,
                    usage: wgpu::TextureUsages::TEXTURE_BINDING,
                    view_formats: &[],
                    texture_binding_view_dimension: None,
                },
                wgpu::util::TextureDataOrder::LayerMajor,
                &[255; 4],
            )
            .create_view(&Default::default());
        let map_sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("grass maps"),
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            mipmap_filter: wgpu::MipmapFilterMode::Linear,
            ..Default::default()
        });
        let vs = wgpu::ShaderStages::VERTEX;
        let fs = wgpu::ShaderStages::FRAGMENT;
        let (pool_read, list_read) = if p.vertex_storage {
            (entry(1, vs, buffer(ro)), entry(7, vs, buffer(ro)))
        } else {
            (
                crate::gpu::data_texture::data_entry(1, vs, true),
                crate::gpu::data_texture::data_entry(7, vs, true),
            )
        };
        let draw_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("grass"),
            entries: &[
                entry(0, wgpu::ShaderStages::VERTEX_FRAGMENT, buffer(uniform)),
                pool_read,
                entry(2, vs, buffer(uniform)),
                entry(3, vs, lean),
                entry(4, vs, lean),
                entry(5, fs, map),
                entry(
                    6,
                    fs,
                    wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                ),
                list_read,
                entry(8, vs, buffer(uniform)),
                entry(9, fs, lean),
            ],
        });
        let pl = |label, layouts: &[&wgpu::BindGroupLayout]| {
            let layouts: Vec<_> = layouts.iter().map(|l| Some(*l)).collect();
            device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some(label),
                bind_group_layouts: &layouts,
                immediate_size: 0,
            })
        };
        let tile: Vec<[f32; 2]> = blue_noise_tile().iter().map(|p| p.to_array()).collect();
        GrassRenderer {
            lit_layout: pl("grass lit", &[p.frame_layout, &draw_layout, p.fx_layout]),
            prepass_layout: pl(
                "grass prepass",
                &[p.frame_layout, &draw_layout, p.fx_layout],
            ),
            shadow_layout: pl("grass shadow", &[p.shadow_layout, &draw_layout]),
            fill_layout,
            show_layout,
            light_layout,
            maps_layout,
            white,
            map_sampler,
            draw_layout,
            wind_field: p.wind_field,
            trample: p.trample,
            samples: p.samples,
            filter: crate::pipeline_features::Features::NONE,
            off: p.off,
            vertex_storage: p.vertex_storage,
            pcss: p.pcss,
            pipelines: None,
            fill: None,
            tile: crate::buffer_init(
                device,
                queue,
                &wgpu::util::BufferInitDescriptor {
                    label: Some("grass tile"),
                    contents: bytemuck::cast_slice(&tile),
                    usage: wgpu::BufferUsages::UNIFORM,
                },
            ),
            indices: crate::buffer_init(
                device,
                queue,
                &wgpu::util::BufferInitDescriptor {
                    label: Some("grass indices"),
                    contents: bytemuck::cast_slice(&lod_indices()),
                    usage: wgpu::BufferUsages::INDEX,
                },
            ),
            fields: Vec::new(),
        }
    }

    /// Draw the lit pass into a target of `samples` per pixel from now on.
    pub(crate) fn set_samples(&mut self, samples: u32) {
        if self.samples != samples {
            self.samples = samples;
            self.pipelines = None;
        }
    }

    pub(crate) fn set_filter(&mut self, features: crate::pipeline_features::Features) {
        let filter = features & crate::pipeline_features::Features::FILTERS;
        if self.filter != filter {
            self.filter = filter;
            self.pipelines = None;
        }
    }

    /// The lit, prepass and shadow pipelines, asked for when a field is in
    /// the scene (gpu/deferred.rs).
    pub(super) fn make_pipelines(
        &self,
        device: &wgpu::Device,
    ) -> crate::deferred::Deferred<[wgpu::RenderPipeline; 4]> {
        let device = device.clone();
        let (off, samples, vertex_storage, pcss) =
            (self.off, self.samples, self.vertex_storage, self.pcss);
        let filter = self.filter.filter_constant();
        let (lit_layout, prepass_layout, shadow_layout) = (
            self.lit_layout.clone(),
            self.prepass_layout.clone(),
            self.shadow_layout.clone(),
        );
        let pipelines = crate::deferred::Deferred::anywhere(move || {
            let device = &device;
            let module = |label, src: String| {
                crate::gpu::shader_module(
                    device,
                    wgpu::ShaderModuleDescriptor {
                        label: Some(label),
                        source: wgpu::ShaderSource::Wgsl(src.into()),
                    },
                )
            };
            let lit_module = module("grass", off.compose_lit(lit_source(vertex_storage), pcss));
            let shadow_module = module("grass shadow", shadow_source(vertex_storage));
            // `over`: over the depth the prepass laid for the blades
            // (post::shares_prepass_depth), which the pass tests for
            // equality and leaves as it is. With the write on, a stage
            // that discards (a blade's cut) is depth tested after it has
            // run, so every blade behind another is shaded first.
            let lit_as = |label, over: bool| {
                crate::hdr_pipeline_with(
                    device,
                    &[filter],
                    crate::HdrPipeline {
                        alpha_to_coverage: samples > 1,
                        label,
                        layout: &lit_layout,
                        module: &lit_module,
                        vs: "vs",
                        fs: if over { "fs_equal" } else { "fs" },
                        buffers: &[],
                        cull: None,
                        depth_write: !over,
                        depth_compare: if over {
                            wgpu::CompareFunction::Equal
                        } else {
                            crate::LIT_DEPTH_COMPARE
                        },
                        blend: None,
                        samples,
                    },
                )
            };
            let lit = lit_as("grass", false);
            let lit_over = lit_as("grass over prepass", true);
            let depth = Some(wgpu::DepthStencilState {
                format: crate::DEPTH_FORMAT,
                depth_write_enabled: Some(true),
                depth_compare: Some(wgpu::CompareFunction::Greater),
                stencil: Default::default(),
                bias: Default::default(),
            });
            let target = |format| {
                Some(wgpu::ColorTargetState {
                    format,
                    blend: None,
                    write_mask: wgpu::ColorWrites::ALL,
                })
            };
            let raster = |label,
                          layout,
                          module,
                          vs,
                          fs: Option<&str>,
                          depth_stencil: Option<wgpu::DepthStencilState>,
                          unclipped_depth: bool,
                          targets: &[Option<wgpu::ColorTargetState>]| {
                crate::traffic::create_render_pipeline(
                    device,
                    &wgpu::RenderPipelineDescriptor {
                        label: Some(label),
                        layout: Some(layout),
                        vertex: wgpu::VertexState {
                            module,
                            entry_point: Some(vs),
                            compilation_options: Default::default(),
                            buffers: &[],
                        },
                        primitive: wgpu::PrimitiveState {
                            unclipped_depth,
                            ..Default::default()
                        },
                        depth_stencil,
                        multisample: Default::default(),
                        fragment: fs.map(|fs| wgpu::FragmentState {
                            module,
                            entry_point: Some(fs),
                            compilation_options: Default::default(),
                            targets,
                        }),
                        multiview_mask: None,
                        cache: crate::pipeline_cache::of(device).as_ref(),
                    },
                )
            };
            let prepass = raster(
                "grass prepass",
                &prepass_layout,
                &lit_module,
                "vs_prepass",
                Some("fs_prepass"),
                depth,
                false,
                &[
                    target(crate::post::GBUFFER_FORMAT),
                    target(crate::post::LINDEPTH_FORMAT),
                    target(crate::post::OUTLINE_FORMAT),
                    target(crate::post::MOTION_DEPTH_FORMAT),
                ],
            );
            let unclipped = device
                .features()
                .contains(wgpu::Features::DEPTH_CLIP_CONTROL);
            let shadow = raster(
                "grass shadow",
                &shadow_layout,
                &shadow_module,
                "vs_shadow",
                Some("fs_shadow"),
                Some(crate::caster_depth()),
                unclipped,
                &[],
            );
            [lit, prepass, shadow, lit_over]
        });
        crate::deferred::Start::start(&pipelines);
        pipelines
    }

    /// The fill pipelines (evaluate, scan, compact) over the terrain's
    /// layout, the shown blades' (mark, place, list) and the light grid's.
    pub(super) fn make_fill(
        &self,
        device: &wgpu::Device,
        terrain_layout: &wgpu::BindGroupLayout,
    ) -> crate::deferred::Deferred<[wgpu::ComputePipeline; 7]> {
        let module = |label, src: String| {
            crate::gpu::shader_module(
                device,
                wgpu::ShaderModuleDescriptor {
                    label: Some(label),
                    source: wgpu::ShaderSource::Wgsl(src.into()),
                },
            )
        };
        let fill_module = module("grass fill", fill_source(self.vertex_storage));
        let show_module = module("grass show", show_source(self.vertex_storage));
        let light_module = module("grass light", light_source());
        let layout = |label, layouts: &[&wgpu::BindGroupLayout]| {
            let layouts: Vec<_> = layouts.iter().map(|l| Some(*l)).collect();
            device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some(label),
                bind_group_layouts: &layouts,
                immediate_size: 0,
            })
        };
        let fill_layout = layout(
            "grass fill",
            &[&self.fill_layout, terrain_layout, &self.maps_layout],
        );
        let show_layout = layout("grass show", &[&self.show_layout]);
        let light_layout = layout("grass light", &[&self.light_layout, terrain_layout]);
        let device = device.clone();
        let fill = crate::deferred::Deferred::anywhere(move || {
            let device = &device;
            let pipeline = |layout, module, entry| {
                crate::traffic::create_compute_pipeline(
                    device,
                    &wgpu::ComputePipelineDescriptor {
                        label: Some("grass"),
                        layout: Some(layout),
                        module,
                        entry_point: Some(entry),
                        compilation_options: Default::default(),
                        cache: crate::pipeline_cache::of(device).as_ref(),
                    },
                )
            };
            [
                pipeline(&fill_layout, &fill_module, "evaluate"),
                pipeline(&fill_layout, &fill_module, "scan"),
                pipeline(&fill_layout, &fill_module, "compact"),
                pipeline(&show_layout, &show_module, "mark"),
                pipeline(&show_layout, &show_module, "place"),
                pipeline(&show_layout, &show_module, "list"),
                pipeline(&light_layout, &light_module, "light"),
            ]
        });
        crate::deferred::Start::start(&fill);
        fill
    }
}
