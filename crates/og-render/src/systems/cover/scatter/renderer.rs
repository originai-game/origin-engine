use super::*;

impl ScatterRenderer {
    pub(crate) fn placement_bytes(&self) -> u64 {
        self.place.as_ref().map_or(0, |p| p.bytes())
            + 4 * self.counting.load(std::sync::atomic::Ordering::Relaxed) as u64
    }

    /// After the frame's submit: maps the counts the cull copied.
    pub(crate) fn after_submit(&mut self) {
        if let Some(cull) = &mut self.cull {
            cull.after_submit();
        }
    }

    /// Reads the cull's counts that have landed (each frame, before its
    /// stats).
    pub(crate) fn poll_counts(&mut self) {
        if let Some(cull) = &mut self.cull {
            cull.poll_counts();
        }
    }

    /// Natively: the last frame culled's counts, read now (blocking).
    #[cfg(not(target_arch = "wasm32"))]
    pub(crate) fn finish_counts(&mut self, device: &wgpu::Device, queue: &wgpu::Queue) {
        if let Some(cull) = &mut self.cull {
            cull.finish(device, queue);
        }
    }

    /// The GPU cull's newest counts ([`crate::ScatterCounts`]).
    pub(crate) fn counts(&self) -> Option<&crate::ScatterCounts> {
        self.cull.as_ref()?.counts.latest.as_ref()
    }

    /// Draw the lit pass into a target of `samples` per pixel from now on:
    /// its pipelines are made again as they are next used.
    pub(crate) fn set_samples(&mut self, samples: u32) {
        if self.samples != samples {
            self.samples = samples;
            self.pipelines.clear();
            self.hooked.clear();
        }
    }

    pub(crate) fn clear_hooked(&mut self) {
        self.hooked.clear();
    }

    /// Makes the full variant of one of its lit or prepass pipelines that
    /// is not made yet (Renderer::warm).
    pub(crate) fn warm(&self) -> bool {
        self.pipelines.values().any(|v| v.warm_used(self.features))
    }

    // Made in the 3D world's engine module through its OnDemand closure
    // (renderer/resources.rs), never inlined into it.
    #[inline(never)]
    pub(crate) fn new(
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        p: ScatterPipelines,
    ) -> ScatterRenderer {
        let uniform_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("scatter"),
            entries: &uniform_entries(),
        });
        // The main camera's scatter group where it goes on in the prepass's
        // own depth (single-sampled, with compute): the uniform group's
        // bindings and the prepass's view depth, which the cards' lit stage
        // reads (impostor_kept.wgsl `imp_view_depth`; a storage texture, as the
        // fragment stage has no sampled texture left), where the device
        // binds rg32float storage.
        let card_depth_layout = (p.compute && p.samples == 1 && p.kept_depth).then(|| {
            let mut entries = uniform_entries().to_vec();
            entries.push(wgpu::BindGroupLayoutEntry {
                binding: 5,
                visibility: wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::StorageTexture {
                    access: wgpu::StorageTextureAccess::ReadOnly,
                    format: crate::post::LINDEPTH_FORMAT,
                    view_dimension: wgpu::TextureViewDimension::D2,
                },
                count: None,
            });
            device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some("scatter (prepass depth)"),
                entries: &entries,
            })
        });
        let pl = |label, layouts: &[&wgpu::BindGroupLayout]| {
            let layouts: Vec<_> = layouts.iter().map(|l| Some(*l)).collect();
            device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some(label),
                bind_group_layouts: &layouts,
                immediate_size: 0,
            })
        };
        let lit_fx_layout = pl(
            "scatter lit",
            &[
                p.frame_layout,
                p.material_layout,
                &uniform_layout,
                p.fx_layout,
            ],
        );
        let card_depth = card_depth_layout.map(|g| {
            let l = pl(
                "scatter lit (prepass depth)",
                &[p.frame_layout, p.material_layout, &g, p.fx_layout],
            );
            (g, l)
        });
        let shadow_layout = pl(
            "scatter shadow",
            &[p.shadow_layout, p.material_layout, &uniform_layout],
        );
        let lit_source = (p.lit_wgsl)(&crate::hooks::default_hooks());
        let declared = Features::declared(&lit_source);
        let lit_module = crate::gpu::shader_module(
            device,
            wgpu::ShaderModuleDescriptor {
                label: Some("scatter"),
                source: wgpu::ShaderSource::Wgsl(lit_source.into()),
            },
        );
        let shadow_module = crate::gpu::shader_module(
            device,
            wgpu::ShaderModuleDescriptor {
                label: Some("scatter shadow"),
                source: wgpu::ShaderSource::Wgsl(
                    scatter_shadow_source(&crate::hooks::default_hooks()).into(),
                ),
            },
        );
        let (uniform, group) = Self::slots(device, &uniform_layout, [&p.wind_field, &p.trample], 4);
        ScatterRenderer {
            lit_fx_layout,
            card_depth,
            card_depth_cache: std::cell::RefCell::new(crate::gpu::bind_cache::BindCache::new(16)),
            shadow_layout,
            lit_module,
            declared,
            features: Features::ALL,
            shadow_module,
            hooked: HashMap::new(),
            lit_wgsl: p.lit_wgsl,
            samples: p.samples,
            pipelines: HashMap::new(),
            shadow_pipelines: HashMap::new(),
            uniform_layout,
            uniform,
            uniform_bytes: Vec::new(),
            slots: 4,
            group,
            chunks: Default::default(),
            instance_buckets: HashMap::new(),
            shared: Vec::new(),
            footprints: Vec::new(),
            cull_items: Vec::new(),
            revisions: Vec::new(),
            stood: Vec::new(),
            drawn: Default::default(),
            cards_shown: true,
            crowd_cards_shown: true,
            frame: 0,
            built: 0,
            placement_pending: false,
            unheld: Vec::new(),
            arrivals: Default::default(),
            planted: false,
            uprooted: Default::default(),
            wind_field: p.wind_field,
            trample: p.trample,
            impostor_instances: None,
            card_quad: crate::buffer_init(
                device,
                queue,
                &wgpu::util::BufferInitDescriptor {
                    label: Some("crowd card quad"),
                    contents: bytemuck::cast_slice(&[0u32, 1, 2, 3, 4, 5]),
                    usage: wgpu::BufferUsages::INDEX,
                },
            ),
            card_instances: None,
            cull: p
                .compute
                .then(|| crate::scatter_cull::ScatterCull::new(device, queue, p.indirect_per_draw)),
            place: p
                .compute
                .then(|| crate::cover_place::CoverPlace::new(device, p.growth)),
            placed_chunks: Vec::new(),
            counting: Default::default(),
        }
    }
}

/// The scatter group's entries (scatter_common.wgsl group 2).
fn uniform_entries() -> [wgpu::BindGroupLayoutEntry; 3] {
    [
        wgpu::BindGroupLayoutEntry {
            binding: 0,
            visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
            ty: wgpu::BindingType::Buffer {
                ty: wgpu::BufferBindingType::Uniform,
                has_dynamic_offset: true,
                min_binding_size: wgpu::BufferSize::new(std::mem::size_of::<ScatterGpu>() as u64),
            },
            count: None,
        },
        wgpu::BindGroupLayoutEntry {
            binding: 3,
            visibility: wgpu::ShaderStages::VERTEX,
            ty: wgpu::BindingType::Texture {
                sample_type: wgpu::TextureSampleType::Float { filterable: false },
                view_dimension: wgpu::TextureViewDimension::D2,
                multisampled: false,
            },
            count: None,
        },
        wgpu::BindGroupLayoutEntry {
            binding: 4,
            visibility: wgpu::ShaderStages::VERTEX,
            ty: wgpu::BindingType::Texture {
                sample_type: wgpu::TextureSampleType::Float { filterable: false },
                view_dimension: wgpu::TextureViewDimension::D2,
                multisampled: false,
            },
            count: None,
        },
    ]
}
