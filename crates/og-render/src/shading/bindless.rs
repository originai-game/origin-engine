//! Native `Tier::Full` bindless material table (`Caps::BINDLESS_TEXTURES |
//! Caps::VERTEX_STORAGE`, `shaders/pbr_bindless.wgsl`):
//! stores all standard opaque material uniforms + texture slot indices in one
//! storage buffer paired with a `binding_array<texture_2d<f32>, 1024>`, and a
//! per-instance `u32` material ID table read in `vs_bindless`. Standard opaque
//! batches bind ONE shared Group 1 across the entire pass and coalesce
//! multi-material draw runs through `multi_draw_indexed_indirect`.

use crate::deferred::Deferred;
use crate::material::MaterialUniform;
use crate::pipeline_features::{Features, Variants};
use crate::{Batch, Faces, GpuTexture};
use std::collections::HashMap;
use std::num::NonZeroU32;

/// Fixed capacity of `bindless_textures` in `pbr_bindless.wgsl` (slots 0 and 1
/// are `default_white` and `default_normal`; slots `2..1024` mirror
/// `cache.textures[0..1022]`).
pub(crate) const MAX_BINDLESS_TEXTURES: u32 = 1024;

const PBR_BINDLESS_WGSL: &str = wgsl!("pbr_bindless.wgsl");

/// GPU record matching `struct BindlessMaterial` in `bindless_lit_source`.
#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
pub(crate) struct BindlessMaterialGpu {
    pub factors: MaterialUniform,
    /// `[base, metalness, roughness, normal]` texture array indices.
    pub tex0: [u32; 4],
    /// `[emissive, ao, gradient, dissolve]` texture array indices.
    pub tex1: [u32; 4],
}

/// Composes the native `Tier::Full` bindless material variant
/// (`Caps::BINDLESS_TEXTURES | Caps::VERTEX_STORAGE`) from the standard lit
/// module via [`og_gpu::shader_composer`], preserving bit-identical PBR
/// shading via `lit_fragment` with zero fragile `.replace()` surgery.
pub(crate) fn bindless_lit_source(
    standard: &str,
    pcss: bool,
    without: crate::pipeline_features::Features,
) -> String {
    use og_gpu::shader_composer::{ShaderComposeRequest, ShaderDefines, compose};
    let material_bindings = format!(
        "struct BindlessMaterial {{\n\
           factors: MaterialFactors,\n\
           tex0: vec4<u32>,\n\
           tex1: vec4<u32>,\n\
         }};\n\
         @group(1) @binding(0) var<storage, read> bindless_materials: array<BindlessMaterial>;\n\
         @group(1) @binding(1) var bindless_textures: binding_array<texture_2d<f32>, {MAX_BINDLESS_TEXTURES}>;\n\
         @group(1) @binding(2) var material_sampler: sampler;\n\
         @group(1) @binding(3) var<storage, read> bindless_instance_materials: array<u32>;\n\
         var<private> material: MaterialFactors;\n\
         var<private> bindless_tex0: vec4<u32>;\n\
         var<private> bindless_tex1: vec4<u32>;"
    );
    let hooks: [(&'static str, &str); 15] = [
        ("bindless_material_bindings", &material_bindings),
        (
            "bindless_prepass_inputs",
            "  bindless_inputs(in.uv, in.world_pos, in.local_pos, in.normal, in.mat_id);",
        ),
        (
            "bindless_stochastic_var",
            "var<private> stochastic_lookup: StochasticLookup;",
        ),
        (
            "bindless_vertex_out",
            "  @location(7) @interpolate(flat, either) mat_id: u32,",
        ),
        (
            "bindless_material_samplers",
            "fn sample_metalness_map(uv: vec2<f32>) -> vec4<f32> { return bindless_sample(bindless_tex0.y, UV_METALNESS, uv); }\n\
             fn sample_roughness_map(uv: vec2<f32>) -> vec4<f32> { return bindless_sample(bindless_tex0.z, UV_METALNESS, uv); }\n\
             fn sample_emissive_map(uv: vec2<f32>) -> vec4<f32> { return bindless_sample(bindless_tex1.x, UV_EMISSIVE, uv); }\n\
             fn sample_ao_map(uv: vec2<f32>) -> vec4<f32> { return bindless_sample(bindless_tex1.y, UV_AO, uv); }\n\
             fn sample_ao_mean() -> vec4<f32> { return textureSampleLevel(bindless_textures[bindless_tex1.y], material_sampler, vec2<f32>(0.5), 16.0); }",
        ),
        ("bindless_normal_dx", "  return analytic_dnx;"),
        ("bindless_normal_dy", "  return analytic_dny;"),
        (
            "bindless_toon_edges",
            "    let l_dir = normalize(frame.light_dir.xyz);\n\
             let dndl = abs(dot(analytic_dnx, l_dir)) + abs(dot(analytic_dny, l_dir));\n\
             toon_aa = clamp(dndl, 1e-4, 0.25) * px;",
        ),
        ("bindless_world_dx", "  return analytic_dx;"),
        ("bindless_world_dy", "  return analytic_dy;"),
        (
            "bindless_base_sample_fallback",
            "      base_sample = vec4<f32>(1.0);",
        ),
        ("bindless_a2c_fallback", "      coverage = 1.0;"),
        (
            "bindless_normal_sample_fallback",
            "      normal_sample = vec4<f32>(0.5, 0.5, 1.0, 1.0);",
        ),
        (
            "bindless_coarse_sample_fallback",
            "          coarse_sample = base_sample;",
        ),
        ("bindless_footprint_fallback", "        footprint = 0.0;"),
    ];
    let mut all_hooks = hooks.to_vec();
    all_hooks.push(("bindless_dh_fallback", "        dh = vec2<f32>(0.0);"));
    all_hooks.push(("bindless_weather_fallback", "    weathered = Weathered();"));
    all_hooks.push(("weather_surface_stub", crate::WEATHER_SURFACE_STUB));
    if pcss {
        all_hooks.extend_from_slice(crate::pipeline_features::SHADOW_PCSS_HOOKS);
    }
    let disabled = without.disabled_override_names();
    let body = compose(&ShaderComposeRequest {
        source: standard,
        defines: ShaderDefines::BINDLESS
            .with(ShaderDefines::SHADOW_PCSS, pcss)
            .with(
                ShaderDefines::WEATHER_EXCLUDED,
                without.contains(crate::pipeline_features::Features::WEATHER),
            ),
        disabled_overrides: &disabled,
        hooks: &all_hooks,
        ident_rewrites: &[
            ("base_color_tex", "bindless_textures[bindless_tex0.x]"),
            ("normal_tex", "bindless_textures[bindless_tex0.w]"),
            ("gradient_tex", "bindless_textures[bindless_tex1.z]"),
            ("dissolve_tex", "bindless_textures[bindless_tex1.w]"),
        ],
        ..ShaderComposeRequest::new(standard)
    })
    .expect("valid bindless lit WGSL composition");
    format!("enable wgpu_binding_array;\n{body}{PBR_BINDLESS_WGSL}")
}

#[derive(Clone, Copy, Hash, PartialEq, Eq)]
enum Pass {
    Lit { effects: bool },
    Prepass,
}

/// Shared bindless material table, texture binding array, instance material ID
/// buffer, and lazily built `(Faces, effects)` opaque lit pipelines.
pub(crate) struct BindlessTable {
    layout: wgpu::BindGroupLayout,
    pipeline_layout: wgpu::PipelineLayout,
    module: crate::deferred::Module,
    pipelines: HashMap<(Faces, Pass), Variants<Deferred<wgpu::RenderPipeline>>>,
    materials_buf: wgpu::Buffer,
    materials_upload: crate::gpu::buffers::RetainedUpload,
    materials_scratch: Vec<BindlessMaterialGpu>,
    instance_mats_buf: wgpu::Buffer,
    instance_mats_scratch: Vec<u32>,
    instance_mats_key: Option<(u64, usize)>,
    bind_group: Option<wgpu::BindGroup>,
    dirty_group: bool,
}

impl BindlessTable {
    pub fn new(
        device: &wgpu::Device,
        frame_layout: &wgpu::BindGroupLayout,
        fx_layout: &wgpu::BindGroupLayout,
        bindless_wgsl: String,
    ) -> BindlessTable {
        let storage_ro =
            |binding: u32, visibility: wgpu::ShaderStages| wgpu::BindGroupLayoutEntry {
                binding,
                visibility,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Storage { read_only: true },
                    has_dynamic_offset: false,
                    min_binding_size: None,
                },
                count: None,
            };
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("pbr bindless"),
            entries: &[
                storage_ro(0, wgpu::ShaderStages::FRAGMENT),
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: NonZeroU32::new(MAX_BINDLESS_TEXTURES),
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 2,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
                storage_ro(3, wgpu::ShaderStages::VERTEX),
            ],
        });
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("pbr bindless"),
            bind_group_layouts: &[Some(frame_layout), Some(&layout), Some(fx_layout)],
            immediate_size: 0,
        });
        let module = crate::deferred::module(device, "pbr bindless", bindless_wgsl);
        let make_buf = |label: &str, size: u64| {
            crate::traffic::create_buffer(
                device,
                &wgpu::BufferDescriptor {
                    label: Some(label),
                    size: size.max(16),
                    usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST,
                    mapped_at_creation: false,
                },
            )
        };
        BindlessTable {
            layout,
            pipeline_layout,
            module,
            pipelines: HashMap::new(),
            materials_buf: make_buf(
                "bindless materials",
                std::mem::size_of::<BindlessMaterialGpu>() as u64,
            ),
            materials_upload: Default::default(),
            materials_scratch: Vec::new(),
            instance_mats_buf: make_buf("bindless instance materials", 64),
            instance_mats_scratch: Vec::new(),
            instance_mats_key: None,
            bind_group: None,
            dirty_group: true,
        }
    }

    pub fn clear_pipelines(&mut self) {
        self.pipelines.clear();
    }

    pub fn settle(&mut self) {
        for v in self.pipelines.values_mut() {
            v.settle();
        }
    }

    /// Bitmask of `(Faces, effects)` lit pipelines currently ready for `features`.
    pub(crate) fn lit_ready_mask(&self, features: Features) -> u16 {
        let mut mask = 0u16;
        let sides = [crate::Side::Front, crate::Side::Back, crate::Side::Double];
        let mut bit = 0u16;
        for side in sides {
            for mirrored in [false, true] {
                for effects in [false, true] {
                    let faces = Faces {
                        side,
                        mirrored,
                        shape: false,
                    };
                    if self.pipeline(faces, effects, features).is_some() {
                        mask |= 1u16 << bit;
                    }
                    bit += 1;
                }
            }
        }
        mask
    }

    pub fn compiling(&self, features: Features) -> bool {
        self.pipelines.values().any(|v| v.compiling(features))
    }

    pub fn warm_full(&self, features: Features) -> bool {
        use crate::deferred::Warm;
        self.pipelines.values().any(|v| v.full_for(features).warm())
    }

    pub fn mark_dirty(&mut self) {
        self.dirty_group = true;
    }

    pub fn reset_scene(&mut self) {
        self.bind_group = None;
        self.dirty_group = true;
        self.instance_mats_key = None;
    }

    pub fn bind_group(&self) -> Option<&wgpu::BindGroup> {
        self.bind_group.as_ref()
    }

    pub fn pipeline(
        &self,
        faces: Faces,
        effects: bool,
        features: Features,
    ) -> Option<&wgpu::RenderPipeline> {
        let waits = crate::deferred::waits();
        self.pipelines
            .get(&(faces, Pass::Lit { effects }))
            .and_then(|v| {
                if waits {
                    v.get(features)
                } else {
                    v.poll(features)
                }
            })
    }

    pub fn prepass(&self, faces: Faces, features: Features) -> Option<&wgpu::RenderPipeline> {
        let waits = crate::deferred::waits();
        self.pipelines.get(&(faces, Pass::Prepass)).and_then(|v| {
            if waits {
                v.get(features)
            } else {
                v.poll(features)
            }
        })
    }

    /// Uploads changed records of the flat `BindlessMaterialGpu` table, reusing
    /// internal scratch storage.
    pub fn sync_materials_from(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        materials: &[crate::GpuMaterial],
    ) {
        if materials.is_empty() {
            return;
        }
        self.materials_scratch.clear();
        self.materials_scratch
            .extend(materials.iter().map(|m| m.bindless_record));
        let replaced = self.materials_upload.write(
            device,
            queue,
            &mut self.materials_buf,
            "bindless materials",
            &self.materials_scratch,
        );
        if replaced {
            self.dirty_group = true;
        }
    }

    /// Updates the per-sorted-instance material ID table (`bindless_instance_materials`).
    pub fn sync_instances(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        serial: u64,
        instance_count: usize,
        batches: &[Batch],
    ) {
        let key = (serial, instance_count);
        if self.instance_mats_key == Some(key) {
            return;
        }
        self.instance_mats_scratch.clear();
        self.instance_mats_scratch.resize(instance_count.max(1), 0);
        for b in batches {
            let start = b.first as usize;
            let end = (start + b.count as usize).min(self.instance_mats_scratch.len());
            if start < end {
                self.instance_mats_scratch[start..end].fill(b.material as u32);
            }
        }
        let bytes = (self.instance_mats_scratch.len() * 4) as u64;
        if bytes > self.instance_mats_buf.size() {
            self.instance_mats_buf = crate::traffic::create_buffer(
                device,
                &wgpu::BufferDescriptor {
                    label: Some("bindless instance materials"),
                    size: bytes.next_power_of_two().max(bytes),
                    usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST,
                    mapped_at_creation: false,
                },
            );
            self.dirty_group = true;
        }
        crate::traffic::write_buffer(
            queue,
            &self.instance_mats_buf,
            0,
            bytemuck::cast_slice(&self.instance_mats_scratch),
        );
        self.instance_mats_key = Some(key);
    }

    /// Rebuilds the shared Group 1 texture binding array when textures or buffers changed.
    pub fn ensure_bind_group(
        &mut self,
        device: &wgpu::Device,
        default_white: &wgpu::TextureView,
        default_normal: &wgpu::TextureView,
        textures: &[GpuTexture],
        sampler: &wgpu::Sampler,
    ) {
        if !self.dirty_group && self.bind_group.is_some() {
            return;
        }
        let cap = MAX_BINDLESS_TEXTURES as usize;
        let mut views: Vec<&wgpu::TextureView> = Vec::with_capacity(cap);
        views.push(default_white);
        views.push(default_normal);
        for t in textures.iter().take(cap - 2) {
            views.push(&t.view);
        }
        views.resize(cap, default_white);
        self.bind_group = Some(device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("pbr bindless"),
            layout: &self.layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: self.materials_buf.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::TextureViewArray(&views),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: wgpu::BindingResource::Sampler(sampler),
                },
                wgpu::BindGroupEntry {
                    binding: 3,
                    resource: self.instance_mats_buf.as_entire_binding(),
                },
            ],
        }));
        self.dirty_group = false;
    }

    /// Lazily schedules async bindless opaque lit pipelines for the
    /// `(faces, effects)` seen in `batches` through the shared [`Variants`] /
    /// [`Deferred`] pipeline pool. While compiling in display frames, callers
    /// fall back seamlessly to standard PBR pipelines.
    pub fn ensure_pipelines(
        &mut self,
        device: &wgpu::Device,
        batches: &[Batch],
        materials: &[crate::GpuMaterial],
        samples: u32,
        (features, gathers): (Features, bool),
        mdi_prepass: bool,
    ) {
        let declared = self.module.declared & !Features::EFFECTS;
        for b in batches {
            if b.physical
                || !materials
                    .get(b.material)
                    .is_some_and(|m| b.takes_bindless(m))
            {
                continue;
            }
            let effects = b.effects;
            for pass in [
                Some(Pass::Lit { effects }),
                mdi_prepass.then_some(Pass::Prepass),
            ]
            .into_iter()
            .flatten()
            {
                let key = (b.faces, pass);
                let features = match pass {
                    Pass::Prepass => b.prepass_features(false, features),
                    Pass::Lit { .. } => b.camera_features(false, features),
                };
                if let Some(v) = self.pipelines.get(&key) {
                    v.start(features);
                    if gathers {
                        v.start(features | Features::GI_OWN);
                    }
                    continue;
                }
                let faces = b.faces;
                let device = device.clone();
                let layout = self.pipeline_layout.clone();
                let module = self.module.clone();
                let declared = match pass {
                    Pass::Prepass => declared.prepass(),
                    Pass::Lit { .. } => declared.lit(),
                };
                let v = Variants::new(declared, move |f: Features| {
                    let device = device.clone();
                    let layout = layout.clone();
                    let module = module.clone();
                    Deferred::anywhere(move || {
                        let mut constants = f.constants(declared);
                        let Pass::Lit { effects } = pass else {
                            constants.push(("ANALYTIC", 1.0));
                            let mut desc = crate::prepass_pipeline_desc(
                                (&layout, &layout),
                                module.get(),
                                faces,
                                false,
                                false,
                                None,
                                None,
                                &constants,
                            );
                            desc.vertex_entry = "vs_bindless_prepass".into();
                            return desc.compile_sync(&device);
                        };
                        constants.push(("EFFECTS", effects as u32 as f64));
                        constants.push(("ANALYTIC", 1.0));
                        constants.push(("DISCARD", 0.0));
                        let buffers = [Some(crate::VERTEX_LAYOUT), Some(crate::INSTANCE_LAYOUT)];
                        crate::hdr_pipeline_facing(
                            &device,
                            &constants,
                            faces.front(),
                            crate::HdrPipeline {
                                alpha_to_coverage: false,
                                label: "pbr bindless",
                                layout: &layout,
                                module: module.get(),
                                vs: "vs_bindless",
                                fs: "fs_bindless",
                                buffers: &buffers,
                                cull: faces.cull(),
                                depth_write: true,
                                depth_compare: crate::LIT_DEPTH_COMPARE,
                                blend: None,
                                samples,
                            },
                        )
                    })
                });
                v.start(features);
                if gathers {
                    v.start(features | Features::GI_OWN);
                }
                self.pipelines.insert(key, v);
            }
        }
    }
}
