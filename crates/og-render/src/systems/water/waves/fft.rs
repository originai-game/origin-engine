//! A wave field's cascades on the GPU: each frame its spectrum evolved to
//! the waves' clock and inverse-transformed in workgroup memory, rows then
//! columns (`shaders/water_fft.wgsl`), then the whole mip chain of every
//! layer (`shaders/water_fft_mips.wgsl`).

use super::spectrum::FieldSpectrum;

const FFT_WGSL: &str = wgsl_library!("fft.wgsl", "water_fft.wgsl");
pub(super) const MIPS_WGSL: &str = wgsl!("water_fft_mips.wgsl");

/// The transform's module for cascades of `texels` across: its size
/// prepended to the library, fft.wgsl and water_fft.wgsl.
pub(super) fn fft_source(texels: u32) -> String {
    format!(
        "const N: u32 = {texels}u;\nconst LOGN: u32 = {}u;\nconst HALF: u32 = {}u;\n{FFT_WGSL}",
        texels.trailing_zeros(),
        texels / 2
    )
}

/// `FftParams` in water_fft.wgsl.
#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct FftGpu {
    tiles: [u32; 4],
    time: [f32; 4],
    dk: [f32; 4],
}

fn storage(binding: u32, read_only: bool) -> wgpu::BindGroupLayoutEntry {
    wgpu::BindGroupLayoutEntry {
        binding,
        visibility: wgpu::ShaderStages::COMPUTE,
        ty: wgpu::BindingType::Buffer {
            ty: wgpu::BufferBindingType::Storage { read_only },
            has_dynamic_offset: false,
            min_binding_size: None,
        },
        count: None,
    }
}

fn storage_texture(binding: u32) -> wgpu::BindGroupLayoutEntry {
    wgpu::BindGroupLayoutEntry {
        binding,
        visibility: wgpu::ShaderStages::COMPUTE,
        ty: wgpu::BindingType::StorageTexture {
            access: wgpu::StorageTextureAccess::WriteOnly,
            format: wgpu::TextureFormat::Rgba16Float,
            view_dimension: wgpu::TextureViewDimension::D2Array,
        },
        count: None,
    }
}

fn pipeline(
    device: &wgpu::Device,
    label: &'static str,
    layout: &wgpu::BindGroupLayout,
    source: &str,
    entry: &'static str,
) -> wgpu::ComputePipeline {
    let module = crate::gpu::shader_module(
        device,
        wgpu::ShaderModuleDescriptor {
            label: Some(label),
            source: wgpu::ShaderSource::Wgsl(source.into()),
        },
    );
    let pl = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
        label: Some(label),
        bind_group_layouts: &[Some(layout)],
        immediate_size: 0,
    });
    crate::traffic::create_compute_pipeline(
        device,
        &wgpu::ComputePipelineDescriptor {
            label: Some(label),
            layout: Some(&pl),
            module: &module,
            entry_point: Some(entry),
            compilation_options: Default::default(),
            cache: crate::pipeline_cache::of(device).as_ref(),
        },
    )
}

/// The transform's pipelines for cascades of one size.
pub(super) struct FftPasses {
    texels: u32,
    rows: wgpu::ComputePipeline,
    columns: wgpu::ComputePipeline,
    mips: wgpu::ComputePipeline,
    rows_layout: wgpu::BindGroupLayout,
    columns_layout: wgpu::BindGroupLayout,
    mips_layout: wgpu::BindGroupLayout,
}

impl FftPasses {
    pub fn new(device: &wgpu::Device, texels: u32) -> FftPasses {
        let uniform = wgpu::BindGroupLayoutEntry {
            binding: 0,
            visibility: wgpu::ShaderStages::COMPUTE,
            ty: wgpu::BindingType::Buffer {
                ty: wgpu::BufferBindingType::Uniform,
                has_dynamic_offset: false,
                min_binding_size: wgpu::BufferSize::new(std::mem::size_of::<FftGpu>() as u64),
            },
            count: None,
        };
        let rows_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("water fft rows"),
            entries: &[uniform, storage(1, true), storage(2, false)],
        });
        let columns_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("water fft columns"),
            entries: &[uniform, storage(3, true), storage_texture(4)],
        });
        let mips_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("water fft mips"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::COMPUTE,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: false },
                        view_dimension: wgpu::TextureViewDimension::D2Array,
                        multisampled: false,
                    },
                    count: None,
                },
                storage_texture(1),
            ],
        });
        let source = fft_source(texels);
        FftPasses {
            texels,
            rows: pipeline(device, "water fft rows", &rows_layout, &source, "rows"),
            columns: pipeline(
                device,
                "water fft columns",
                &columns_layout,
                &source,
                "columns",
            ),
            mips: pipeline(device, "water fft mips", &mips_layout, MIPS_WGSL, "halve"),
            rows_layout,
            columns_layout,
            mips_layout,
        }
    }

    pub fn texels(&self) -> u32 {
        self.texels
    }
}

/// One field's buffers and bind groups for [`FftPasses`].
pub(super) struct FftField {
    cascades: u32,
    layers: u32,
    uniform: wgpu::Buffer,
    rows_group: wgpu::BindGroup,
    columns_group: wgpu::BindGroup,
    mip_groups: Vec<wgpu::BindGroup>,
    dk: [f32; 4],
    lambda: f32,
}

impl FftField {
    /// The passes of `spectrum` into `texture` (its cascades' three layers
    /// each, every mip), its amplitudes uploaded.
    pub fn new(
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        passes: &FftPasses,
        texture: &wgpu::Texture,
        spectrum: &FieldSpectrum,
    ) -> FftField {
        let n = passes.texels;
        let cascades = spectrum.cascades.len() as u32;
        let texels = u64::from(n * n * cascades.max(1));
        let buffer = |label, size: u64, usage| {
            crate::traffic::create_buffer(
                device,
                &wgpu::BufferDescriptor {
                    label: Some(label),
                    size,
                    usage,
                    mapped_at_creation: false,
                },
            )
        };
        let uniform = buffer(
            "water fft",
            std::mem::size_of::<FftGpu>() as u64,
            wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
        );
        let amplitudes = buffer(
            "water fft spectrum",
            texels * 16,
            wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST,
        );
        let rows = buffer("water fft rows", texels * 32, wgpu::BufferUsages::STORAGE);
        let mut dk = [0.0; 4];
        for (i, c) in spectrum.cascades.iter().enumerate() {
            crate::traffic::write_buffer(
                queue,
                &amplitudes,
                (i as u64) * u64::from(n * n) * 16,
                bytemuck::cast_slice(&c.amplitudes),
            );
            dk[i] = (std::f64::consts::TAU / c.tile) as f32;
        }
        let level = |mip: u32| {
            texture.create_view(&wgpu::TextureViewDescriptor {
                label: Some("water field level"),
                dimension: Some(wgpu::TextureViewDimension::D2Array),
                base_mip_level: mip,
                mip_level_count: Some(1),
                ..Default::default()
            })
        };
        let entry = |binding, resource| wgpu::BindGroupEntry { binding, resource };
        let rows_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("water fft rows"),
            layout: &passes.rows_layout,
            entries: &[
                entry(0, uniform.as_entire_binding()),
                entry(1, amplitudes.as_entire_binding()),
                entry(2, rows.as_entire_binding()),
            ],
        });
        let top = level(0);
        let columns_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("water fft columns"),
            layout: &passes.columns_layout,
            entries: &[
                entry(0, uniform.as_entire_binding()),
                entry(3, rows.as_entire_binding()),
                entry(4, wgpu::BindingResource::TextureView(&top)),
            ],
        });
        let mip_groups = (1..texture.mip_level_count())
            .map(|m| {
                let (src, dst) = (level(m - 1), level(m));
                device.create_bind_group(&wgpu::BindGroupDescriptor {
                    label: Some("water fft mips"),
                    layout: &passes.mips_layout,
                    entries: &[
                        wgpu::BindGroupEntry {
                            binding: 0,
                            resource: wgpu::BindingResource::TextureView(&src),
                        },
                        wgpu::BindGroupEntry {
                            binding: 1,
                            resource: wgpu::BindingResource::TextureView(&dst),
                        },
                    ],
                })
            })
            .collect();
        FftField {
            cascades,
            layers: texture.depth_or_array_layers(),
            uniform,
            rows_group,
            columns_group,
            mip_groups,
            dk,
            lambda: spectrum.lambda as f32,
        }
    }

    /// Writes the waves' clock as its `phase` in the fold (0 to 1).
    pub fn set_phase(&self, queue: &wgpu::Queue, phase: f64) {
        let u = FftGpu {
            tiles: [self.cascades, 0, 0, 0],
            time: [phase as f32, self.lambda, 0.0, 0.0],
            dk: self.dk,
        };
        crate::traffic::write_buffer(queue, &self.uniform, 0, bytemuck::bytes_of(&u));
    }

    /// Records the transform and the mips.
    pub fn encode(&self, passes: &FftPasses, encoder: &mut crate::Encoder) {
        let n = passes.texels;
        let mut pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
            label: Some("water fft"),
            timestamp_writes: None,
        });
        if self.cascades > 0 {
            pass.set_pipeline(&passes.rows);
            pass.set_bind_group(0, &self.rows_group, &[]);
            pass.dispatch_workgroups(n, 1, self.cascades);
            pass.set_pipeline(&passes.columns);
            pass.set_bind_group(0, &self.columns_group, &[]);
            pass.dispatch_workgroups(n, 1, self.cascades);
        }
        pass.set_pipeline(&passes.mips);
        for (m, group) in self.mip_groups.iter().enumerate() {
            let size = (n >> (m + 1)).max(1);
            pass.set_bind_group(0, group, &[]);
            pass.dispatch_workgroups(size.div_ceil(8), size.div_ceil(8), self.layers);
        }
    }
}
