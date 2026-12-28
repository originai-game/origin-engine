//! The terrain's far albedo (`terrain_far.wgsl` reads it,
//! `terrain_far_bake.wgsl` bakes it): per drawn terrain, an RGBA8 array
//! beside its data's tile slots, each slot's texels its layers blended at
//! the tile's samples (sRGB-encoded albedo, roughness in alpha), every
//! mip baked over its own footprint. A slot is baked again when another
//! tile takes it or what its blend reads changes (the layers' look, the
//! height blend, `RenderQuality::terrain`, the data's revision): in the
//! frame it is first drawn, before any pass reads it.

use super::*;

/// The far albedo's storage format (sRGB encoded in the bake, decoded on
/// read: an sRGB format cannot be a storage texture).
pub(crate) const FAR_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8Unorm;

/// The bake's uniform slots: one per mip, each at its own offset.
const PARAMS_STRIDE: u64 = 256;
const MAX_MIPS: u32 = 16;

/// The bake's pipeline and the layouts it binds: group 0 (the mip written,
/// its uniform, the tiles), group 1 the terrain's own without the far
/// albedo (the texture it writes).
pub(crate) struct FarBaker {
    out_layout: wgpu::BindGroupLayout,
    terrain_layout: wgpu::BindGroupLayout,
    pub(super) pipeline: Deferred<wgpu::ComputePipeline>,
}

/// One drawn terrain's far albedo over its data's slots.
pub(crate) struct FarAlbedo {
    /// The data it was made for: (index, generation).
    of: (usize, u64),
    /// Every mip, as the lit passes sample it.
    pub(super) view: wgpu::TextureView,
    side: u32,
    /// Per mip, the group writing it.
    out: Vec<wgpu::BindGroup>,
    params: wgpu::Buffer,
    jobs: wgpu::Buffer,
    /// Per slot, what it was baked from (0: not baked).
    baked: Vec<u64>,
    /// The terrain group without the far albedo, and what it was made from.
    group: Option<(GroupKey, wgpu::BindGroup)>,
}

impl FarAlbedo {
    /// Bakes every slot again when it is next drawn.
    pub(super) fn forget(&mut self) {
        self.baked.fill(0);
    }
}

/// What [`encode_far`] bakes for one terrain this frame.
pub(crate) struct FarBake {
    out: Vec<(wgpu::BindGroup, u32)>,
    group: wgpu::BindGroup,
    jobs: u32,
}

impl FarBaker {
    pub(super) fn new(
        device: &wgpu::Device,
        terrain_entries: &[wgpu::BindGroupLayoutEntry],
    ) -> FarBaker {
        let compute = wgpu::ShaderStages::COMPUTE;
        let out_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("terrain far bake"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: compute,
                    ty: wgpu::BindingType::StorageTexture {
                        access: wgpu::StorageTextureAccess::WriteOnly,
                        format: FAR_FORMAT,
                        view_dimension: wgpu::TextureViewDimension::D2Array,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: compute,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: true,
                        min_binding_size: None,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 2,
                    visibility: compute,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Storage { read_only: true },
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                },
            ],
        });
        let terrain_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("terrain far bake ground"),
            entries: terrain_entries,
        });
        let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("terrain far bake"),
            bind_group_layouts: &[Some(&out_layout), Some(&terrain_layout)],
            immediate_size: 0,
        });
        let module = crate::deferred::module(device, "terrain far bake", terrain_far_bake_source());
        let pipeline = {
            let device = device.clone();
            Deferred::anywhere(move || {
                crate::traffic::create_compute_pipeline(
                    &device,
                    &wgpu::ComputePipelineDescriptor {
                        label: Some("terrain far bake"),
                        layout: Some(&layout),
                        module: module.module(),
                        entry_point: Some("bake_far"),
                        compilation_options: Default::default(),
                        cache: crate::pipeline_cache::of(&device).as_ref(),
                    },
                )
            })
        };
        FarBaker {
            out_layout,
            terrain_layout,
            pipeline,
        }
    }

    /// Whether the bake can run this frame (its pipeline compiled): a
    /// terrain is drawn only once its far albedo can be baked.
    pub(super) fn ready(&self) -> bool {
        self.pipeline.ready().is_some()
    }

    /// The far albedo for data `di` of `data`, made again when the data's
    /// arrays were.
    pub(super) fn albedo(
        &self,
        device: &wgpu::Device,
        di: usize,
        data: &GpuData,
        have: &mut Option<FarAlbedo>,
    ) {
        if have.as_ref().is_some_and(|f| f.of == (di, data.generation)) {
            return;
        }
        let side = data.layout.normals_side();
        let mips = crate::mips::mip_count(side, side).min(MAX_MIPS);
        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("terrain far albedo"),
            size: wgpu::Extent3d {
                width: side,
                height: side,
                depth_or_array_layers: data.capacity,
            },
            mip_level_count: mips,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: FAR_FORMAT,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::STORAGE_BINDING,
            view_formats: &[],
            texture_binding_view_dimension: Some(wgpu::TextureViewDimension::D2Array),
        });
        let view = texture.create_view(&wgpu::TextureViewDescriptor {
            dimension: Some(wgpu::TextureViewDimension::D2Array),
            ..Default::default()
        });
        let params = crate::traffic::create_buffer(
            device,
            &wgpu::BufferDescriptor {
                label: Some("terrain far bake"),
                size: PARAMS_STRIDE * u64::from(mips),
                usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            },
        );
        let jobs = crate::traffic::create_buffer(
            device,
            &wgpu::BufferDescriptor {
                label: Some("terrain far bake jobs"),
                size: u64::from(data.capacity.max(1)) * 16,
                usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            },
        );
        let out = (0..mips)
            .map(|mip| {
                let mip_view = texture.create_view(&wgpu::TextureViewDescriptor {
                    dimension: Some(wgpu::TextureViewDimension::D2Array),
                    base_mip_level: mip,
                    mip_level_count: Some(1),
                    ..Default::default()
                });
                device.create_bind_group(&wgpu::BindGroupDescriptor {
                    label: Some("terrain far bake"),
                    layout: &self.out_layout,
                    entries: &[
                        wgpu::BindGroupEntry {
                            binding: 0,
                            resource: wgpu::BindingResource::TextureView(&mip_view),
                        },
                        wgpu::BindGroupEntry {
                            binding: 1,
                            resource: wgpu::BindingResource::Buffer(wgpu::BufferBinding {
                                buffer: &params,
                                offset: 0,
                                size: wgpu::BufferSize::new(16),
                            }),
                        },
                        wgpu::BindGroupEntry {
                            binding: 2,
                            resource: jobs.as_entire_binding(),
                        },
                    ],
                })
            })
            .collect();
        *have = Some(FarAlbedo {
            of: (di, data.generation),
            view,
            side,
            out,
            params,
            jobs,
            baked: vec![0; data.capacity as usize],
            group: None,
        });
    }

    /// This frame's bake of `far` for terrain data `data`: the slots whose
    /// tile, or `look` (a hash of what the blend reads beyond the tile),
    /// changed since they were baked; `entries` the terrain group's
    /// bindings without the far albedo, `key` what they are made from.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn bake(
        &self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        data: &GpuData,
        far: &mut FarAlbedo,
        look: u64,
        origin: Vec3,
        key: GroupKey,
        entries: &[wgpu::BindGroupEntry<'_>],
    ) -> Option<FarBake> {
        let mut jobs: Vec<[u32; 4]> = Vec::new();
        for (s, slot) in data.slots.iter().enumerate() {
            let Some(st) = slot else { continue };
            let from = hash_bytes(&[bytemuck::bytes_of(&[
                look,
                u64::from(st.tile),
                st.data.ground() as u64,
                data.revision,
            ])])
            .max(1);
            if far.baked[s] == from {
                continue;
            }
            let Some((level, x, z)) = data.layout.locate(st.tile) else {
                continue;
            };
            far.baked[s] = from;
            jobs.push([s as u32, level, x, z]);
        }
        if jobs.is_empty() {
            return None;
        }
        if far.group.as_ref().is_none_or(|(k, _)| *k != key) {
            let group = device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("terrain far bake ground"),
                layout: &self.terrain_layout,
                entries,
            });
            far.group = Some((key, group));
        }
        crate::traffic::write_buffer(queue, &far.jobs, 0, bytemuck::cast_slice(&jobs));
        let mut params = vec![0u8; PARAMS_STRIDE as usize * far.out.len()];
        for mip in 0..far.out.len() {
            let row = [origin.x, origin.y, origin.z, mip as f32];
            let at = mip * PARAMS_STRIDE as usize;
            params[at..at + 16].copy_from_slice(bytemuck::bytes_of(&row));
        }
        crate::traffic::write_buffer(queue, &far.params, 0, &params);
        Some(FarBake {
            out: far
                .out
                .iter()
                .enumerate()
                .map(|(mip, g)| (g.clone(), (far.side >> mip).max(1)))
                .collect(),
            group: far.group.as_ref().expect("made above").1.clone(),
            jobs: jobs.len() as u32,
        })
    }
}

/// Bakes the far albedo of the slots each terrain's [`FarBake`] names,
/// every mip, before any pass reads it (with the corner cache's pass).
pub(crate) fn encode_far(
    pass: &mut wgpu::ComputePass<'_>,
    draws: &[TerrainDraw],
    pipeline: &Deferred<wgpu::ComputePipeline>,
) {
    for b in draws.iter().filter_map(|d| d.far_bake.as_ref()) {
        pass.set_pipeline(pipeline.wait());
        pass.set_bind_group(1, &b.group, &[0]);
        for (mip, (group, side)) in b.out.iter().enumerate() {
            pass.set_bind_group(0, group, &[(mip as u64 * PARAMS_STRIDE) as u32]);
            pass.dispatch_workgroups(side.div_ceil(8), side.div_ceil(8), b.jobs);
        }
    }
}
