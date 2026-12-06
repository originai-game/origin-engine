//! Normal-mapped 2D receivers (R11): a texture with a normal map
//! ([`crate::RenderScene::set_texture_normal`]) is drawn, in a lit 2D
//! layer, through the sprite module's `fs_normal` entry points (sprite.wgsl;
//! `fs_mesh_normal` for the 2D rig meshes), which light it by how its
//! normal faces the lights: the light map's light, scaled by the normal
//! against the lights' mean direction (light2d.wgsl `fs_dir`, the frame's
//! `lightdir` target, kept only while a texture has a normal map). Their
//! group 1 is the sprite group with the normal map at binding 3, one per
//! texture. Every other texture, and every frame without 2D lighting,
//! draws through the sprite pipelines as before, unchanged. Made on the
//! first frame that draws one, so a renderer that never does pays nothing.

use crate::effects::SpriteBlend;

/// The pipelines, the layout of their texture groups and the groups.
pub(crate) struct SpriteNormals {
    pub layout: wgpu::BindGroupLayout,
    /// Alpha, additive and untonemapped sprites (lazy: 3 shadow filters × 3 blends × 2 reactive × 2 cleanEdge).
    sprite: [[crate::deferred::Deferred<wgpu::RenderPipeline>; 12]; 3],
    /// Alpha and additive meshes across 3 shadow filters.
    mesh: [[crate::post::reactive::Twin; 2]; 3],
    /// Per texture index: its group and what it was made from.
    pub groups: Vec<Option<(wgpu::BindGroup, GroupKey)>>,
}

/// What a texture's group reads: its revision, its normal map's index and
/// revision, and whether it samples nearest and through cleanEdge.
pub(crate) type GroupKey = (u64, usize, u64, bool, bool);

impl SpriteNormals {
    /// `layouts`: the sprite pipelines' frame and light-map groups (0, 2).
    pub fn new(
        device: &wgpu::Device,
        layouts: [&wgpu::BindGroupLayout; 2],
        samples: u32,
    ) -> SpriteNormals {
        let tex = |binding| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: wgpu::ShaderStages::FRAGMENT,
            ty: wgpu::BindingType::Texture {
                sample_type: wgpu::TextureSampleType::Float { filterable: true },
                view_dimension: wgpu::TextureViewDimension::D2,
                multisampled: false,
            },
            count: None,
        };
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("sprite (normal map)"),
            entries: &[
                tex(0),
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
                tex(3),
            ],
        });
        let pl = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("sprite (normal map)"),
            bind_group_layouts: &[Some(layouts[0]), Some(&layout), Some(layouts[1])],
            immediate_size: 0,
        });
        // The mesh module holds the sprite module whole.
        let module = crate::gpu::shader_module(
            device,
            wgpu::ShaderModuleDescriptor {
                label: Some("sprite (normal map)"),
                source: wgpu::ShaderSource::Wgsl(crate::sprite_mesh::source().into()),
            },
        );
        let mesh_pipeline =
            |label: &'static str, fs: &'static str, blend, filter: (&'static str, f64)| {
                let (device, pl, module) = (device.clone(), pl.clone(), module.clone());
                crate::post::reactive::Twin::new(samples, move |samples| {
                    crate::hdr_pipeline_with(
                        &device,
                        &[filter],
                        crate::HdrPipeline {
                            alpha_to_coverage: false,
                            label,
                            layout: &pl,
                            module: &module,
                            vs: "vs_mesh",
                            fs,
                            buffers: &[Some(crate::sprite_mesh::MESH_LAYOUT)],
                            cull: None,
                            depth_write: false,
                            depth_compare: wgpu::CompareFunction::GreaterEqual,
                            blend: Some(blend),
                            samples,
                        },
                    )
                })
            };
        let additive = wgpu::BlendState {
            color: wgpu::BlendComponent {
                src_factor: wgpu::BlendFactor::SrcAlpha,
                dst_factor: wgpu::BlendFactor::One,
                operation: wgpu::BlendOperation::Add,
            },
            alpha: wgpu::BlendComponent {
                src_factor: wgpu::BlendFactor::Zero,
                dst_factor: wgpu::BlendFactor::One,
                operation: wgpu::BlendOperation::Add,
            },
        };
        let alpha = wgpu::BlendState::ALPHA_BLENDING;
        let specs: [(&'static str, &'static str, wgpu::BlendState, bool); 3] = [
            ("sprite (normal map)", "fs_normal", alpha, true),
            ("sprite additive (normal map)", "fs_normal", additive, true),
            (
                "sprite untonemapped (normal map)",
                "fs_normal_untonemapped",
                crate::UNTONEMAPPED_BLEND,
                false,
            ),
        ];
        let sprite: [[crate::deferred::Deferred<wgpu::RenderPipeline>; 12]; 3] =
            std::array::from_fn(|filter_idx| {
                let filter = ("OG_SHADOW_FILTER", filter_idx as f64);
                std::array::from_fn(|slot| {
                    let (label, fs, blend, uses_shadow_filter) = specs[slot / 4];
                    let marked = (slot / 2) % 2 == 1;
                    let clean_edge = slot % 2 == 1;
                    let slot_samples = if marked {
                        1 | crate::post::reactive::MARKED
                    } else {
                        samples
                    };
                    let (device, pl, module) = (device.clone(), pl.clone(), module.clone());
                    crate::deferred::Deferred::anywhere(move || {
                        let clean_edge_const =
                            ("OG_SPRITE_CLEAN_EDGE", f64::from(u8::from(clean_edge)));
                        let with_filter = [filter, clean_edge_const];
                        let without_filter = [clean_edge_const];
                        let constants: &[(&str, f64)] = if uses_shadow_filter {
                            &with_filter
                        } else {
                            &without_filter
                        };
                        crate::hdr_pipeline_with(
                            &device,
                            constants,
                            crate::HdrPipeline {
                                alpha_to_coverage: false,
                                label,
                                layout: &pl,
                                module: &module,
                                vs: "vs",
                                fs,
                                buffers: crate::SPRITE_BUFFERS,
                                cull: None,
                                depth_write: false,
                                depth_compare: wgpu::CompareFunction::GreaterEqual,
                                blend: Some(blend),
                                samples: slot_samples,
                            },
                        )
                    })
                })
            });
        let mesh: [[crate::post::reactive::Twin; 2]; 3] = std::array::from_fn(|filter_idx| {
            let filter = ("OG_SHADOW_FILTER", filter_idx as f64);
            [
                mesh_pipeline("sprite mesh (normal map)", "fs_mesh_normal", alpha, filter),
                mesh_pipeline(
                    "sprite mesh additive (normal map)",
                    "fs_mesh_normal",
                    additive,
                    filter,
                ),
            ]
        });
        SpriteNormals {
            sprite,
            mesh,
            layout,
            groups: Vec::new(),
        }
    }

    /// Texture `index`'s group, if it has one this frame.
    pub fn group(&self, index: usize) -> Option<&wgpu::BindGroup> {
        self.groups.get(index)?.as_ref().map(|(g, _)| g)
    }

    /// The sprite pipeline for `blend`, tone mapped or not, with the
    /// reactive target (`marked`, post/reactive.rs) or without, and with
    /// `clean_edge` sampling enabled or specialized out.
    pub fn sprite(
        &self,
        blend: SpriteBlend,
        tone_mapped: bool,
        marked: bool,
        clean_edge: bool,
        filter_idx: usize,
    ) -> Option<&wgpu::RenderPipeline> {
        let blend_slot = match (blend, tone_mapped) {
            (SpriteBlend::Alpha, true) => 0,
            (SpriteBlend::Additive, _) => 1,
            (SpriteBlend::Alpha, false) => 2,
        };
        let slot = blend_slot * 4 + usize::from(marked) * 2 + usize::from(clean_edge);
        self.sprite[filter_idx.min(2)][slot].get()
    }

    /// The mesh pipeline for `blend`, `marked` as [`Self::sprite`].
    pub fn mesh(
        &self,
        blend: SpriteBlend,
        marked: bool,
        filter_idx: usize,
    ) -> Option<&wgpu::RenderPipeline> {
        let bucket = &self.mesh[filter_idx.min(2)];
        match blend {
            SpriteBlend::Alpha => &bucket[0],
            SpriteBlend::Additive => &bucket[1],
        }
        .get(marked)
    }
}
