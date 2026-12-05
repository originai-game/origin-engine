//! The meshlet path's pipelines and bind groups, made when first drawn.

use super::*;

impl MeshletGpu {
    /// Drops lit and visibility-buffer resolve pipelines so they rebuild at a
    /// new MSAA sample count (`Renderer::set_samples`).
    pub(crate) fn clear_lit_pipelines(&mut self) {
        self.lit.clear();
        self.vis_buffer.clear_pipelines();
    }

    /// The lit and prepass pipelines for the frame's clustered batches;
    /// `off`: the lit features the renderer is made without
    /// (pipeline_features.rs), out of the lit module.
    #[allow(clippy::too_many_arguments)]
    pub fn ensure_pipelines(
        &mut self,
        device: &wgpu::Device,
        layouts: [&wgpu::BindGroupLayout; 3],
        planar: bool,
        off: crate::pipeline_features::Features,
        batches: &[Batch],
        prepass: bool,
        samples: u32,
        filter: (&'static str, f64),
    ) {
        if self.lit_module.as_ref().is_none_or(|(p, _)| *p != planar) {
            self.lit.clear();
            self.prepass.clear();
            self.vis_buffer.clear_pipelines();
            self.lit_module = Some((
                planar,
                crate::gpu::shader_module(
                    device,
                    wgpu::ShaderModuleDescriptor {
                        label: Some("pbr meshlet"),
                        source: wgpu::ShaderSource::Wgsl(off.leave_out(lit_source(planar)).into()),
                    },
                ),
            ));
        }
        let module = &self.lit_module.as_ref().expect("made above").1;
        let soft: Vec<bool> = self
            .frame
            .iter()
            .filter(|d| d.soft)
            .map(|d| batches[d.batch as usize].effects)
            .collect();
        if !soft.is_empty() {
            self.vis_buffer
                .ensure_pipelines(device, layouts, module, soft, prepass, samples, filter);
        }
        let camera = || self.frame.iter().filter(|d| d.lit);
        let missing = camera().any(|d| {
            let b = &batches[d.batch as usize];
            !self.lit.contains_key(&(b.faces, b.effects, b.dissolve))
                || (prepass && !self.prepass.contains_key(&(b.faces, b.dissolve)))
        });
        if !missing {
            return;
        }
        let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("pbr meshlet"),
            bind_group_layouts: &[
                Some(layouts[0]),
                Some(layouts[1]),
                Some(layouts[2]),
                Some(&self.draw_layout),
            ],
            immediate_size: 0,
        });
        for d in self.frame.iter().filter(|d| d.lit) {
            let b = &batches[d.batch as usize];
            let lit_key = (b.faces, b.effects, b.dissolve);
            self.lit.entry(lit_key).or_insert_with(|| {
                crate::hdr_pipeline_facing(
                    device,
                    &[
                        ("EFFECTS", b.effects as u32 as f64),
                        ("DISCARD", b.dissolve as u32 as f64),
                        filter,
                    ],
                    b.faces.front(),
                    crate::HdrPipeline {
                        alpha_to_coverage: b.dissolve,
                        label: if b.dissolve {
                            "pbr meshlet cutout"
                        } else {
                            "pbr meshlet opaque"
                        },
                        layout: &layout,
                        module,
                        vs: "vs_meshlet",
                        fs: "fs",
                        buffers: &[],
                        cull: b.faces.cull(),
                        depth_write: true,
                        depth_compare: crate::LIT_DEPTH_COMPARE,
                        blend: None,
                        samples,
                    },
                )
            });
            if prepass {
                self.prepass
                    .entry((b.faces, b.dissolve))
                    .or_insert_with(|| {
                        crate::prepass_pipeline(
                            device,
                            (&layout, &layout),
                            module,
                            b.faces,
                            false,
                            b.dissolve,
                            None,
                            Some(("vs_prepass_meshlet", "fs_prepass", false)),
                            &[],
                        )
                    });
            }
        }
    }

    /// The shadow casters' pipelines for the frame's shadow views: groups
    /// 0 the shadow pass's slot, 1 the material (alpha-tested and
    /// dissolving casters), 3 the meshlet draw group.
    pub fn ensure_shadow_pipelines(
        &mut self,
        device: &wgpu::Device,
        (pass, material): (&wgpu::BindGroupLayout, &wgpu::BindGroupLayout),
        batches: &[Batch],
    ) {
        let key = |d: &MeshletDraw| {
            let b = &batches[d.batch as usize];
            (b.faces, b.dissolve)
        };
        let shadows = || self.frame.iter().filter(|d| !d.lit);
        if shadows().all(|d| self.shadow.contains_key(&key(d))) {
            return;
        }
        let module = self.shadow_module.get_or_insert_with(|| {
            crate::gpu::shader_module(
                device,
                wgpu::ShaderModuleDescriptor {
                    label: Some("shadow meshlet"),
                    source: wgpu::ShaderSource::Wgsl(shadow_source().into()),
                },
            )
        });
        let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("shadow meshlet"),
            bind_group_layouts: &[Some(pass), Some(material), None, Some(&self.draw_layout)],
            immediate_size: 0,
        });
        let keys: Vec<(Faces, bool)> = self.frame.iter().filter(|d| !d.lit).map(key).collect();
        for k in keys {
            self.shadow.entry(k).or_insert_with(|| {
                crate::meshlet_shadow_pipeline(device, &layout, module, k.0, k.1)
            });
        }
    }

    /// The early phase's depth pipeline for `faces` at `samples`.
    pub(super) fn depth_pipeline(
        &self,
        device: &wgpu::Device,
        faces: Faces,
        samples: u32,
    ) -> wgpu::RenderPipeline {
        crate::traffic::create_render_pipeline(
            device,
            &wgpu::RenderPipelineDescriptor {
                label: Some("meshlet early depth"),
                layout: Some(&self.depth_pipeline_layout),
                vertex: wgpu::VertexState {
                    module: &self.depth_module,
                    entry_point: Some("vs_depth"),
                    compilation_options: Default::default(),
                    buffers: &[],
                },
                primitive: faces.primitive(faces.cull()),
                depth_stencil: Some(wgpu::DepthStencilState {
                    format: crate::DEPTH_FORMAT,
                    depth_write_enabled: Some(true),
                    depth_compare: Some(wgpu::CompareFunction::Greater),
                    stencil: Default::default(),
                    bias: Default::default(),
                }),
                multisample: wgpu::MultisampleState {
                    count: samples,
                    ..Default::default()
                },
                fragment: None,
                multiview_mask: None,
                cache: crate::pipeline_cache::of(device).as_ref(),
            },
        )
    }

    /// Makes the draw groups of the frame's meshes: `instances` the
    /// sorted instances, `previous` their previous transforms at the same
    /// slots, `vertices(mesh)` a mesh's f32 vertex buffer.
    pub(super) fn ensure_groups<'a>(
        &mut self,
        device: &wgpu::Device,
        batches: &[Batch],
        (instances, previous): (&wgpu::Buffer, &wgpu::Buffer),
        vertices: impl Fn(usize) -> wgpu::BufferBinding<'a>,
    ) {
        let Some(pools) = self.pools.as_ref() else {
            return;
        };
        for d in &self.frame {
            let mesh = batches[d.batch as usize].mesh;
            let v = vertices(mesh);
            let bound = vec![
                instances.clone(),
                self.items.clone(),
                pools.clusters.clone(),
                pools.indices.clone(),
                v.buffer.clone(),
                previous.clone(),
                pools.vertices.clone(),
            ];
            let bound = (bound, (self.window, v.offset));
            if self
                .mesh_groups
                .get(&mesh)
                .is_some_and(|(b, _)| *b == bound)
            {
                continue;
            }
            let group = device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("meshlet draw"),
                layout: &self.draw_layout,
                entries: &[
                    entry(8, &self.draw_params),
                    entry(9, instances),
                    wgpu::BindGroupEntry {
                        binding: 10,
                        // A window from the batch's first item (the
                        // dynamic offset), within the buffer for every one.
                        resource: wgpu::BindingResource::Buffer(wgpu::BufferBinding {
                            buffer: &self.items,
                            offset: 0,
                            size: wgpu::BufferSize::new(self.window),
                        }),
                    },
                    entry(11, &pools.clusters),
                    entry(12, &pools.indices),
                    wgpu::BindGroupEntry {
                        binding: 13,
                        resource: wgpu::BindingResource::Buffer(v),
                    },
                    entry(14, previous),
                    entry(17, &pools.vertices),
                    wgpu::BindGroupEntry {
                        binding: 18,
                        resource: wgpu::BindingResource::TextureView(&self.wind_field),
                    },
                ],
            });
            self.mesh_groups.insert(mesh, (bound, group));
        }
    }
}
