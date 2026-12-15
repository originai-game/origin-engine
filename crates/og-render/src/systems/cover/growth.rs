//! One growth pipeline per renderer. Each producer lends it its own scratch
//! between placing sites and consuming their chances, within a compute pass.
use std::sync::{Arc, OnceLock};

pub(super) fn source() -> String {
    [
        crate::LIBRARY_WGSL,
        crate::ground::TERRAIN_WGSL,
        &og_cover::gpu::wgsl::rules_source(0, 0, super::ground::WGSL),
        wgsl!("cover_growth.wgsl"),
    ]
    .concat()
}

#[derive(Clone, Default)]
pub(crate) struct Growth(Arc<Kernel>);

#[derive(Default)]
struct Kernel {
    layout: OnceLock<wgpu::BindGroupLayout>,
    pipeline: OnceLock<wgpu::ComputePipeline>,
}

impl Growth {
    fn layout(&self, device: &wgpu::Device) -> &wgpu::BindGroupLayout {
        self.0.layout.get_or_init(|| {
            let entry = |binding, read_only| wgpu::BindGroupLayoutEntry {
                binding,
                visibility: wgpu::ShaderStages::COMPUTE,
                count: None,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Storage { read_only },
                    has_dynamic_offset: binding == 0,
                    min_binding_size: None,
                },
            };
            device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some("cover growth"),
                entries: &[entry(0, true), entry(1, false)],
            })
        })
    }

    pub(super) fn pipeline(
        &self,
        device: &wgpu::Device,
        terrain: &wgpu::BindGroupLayout,
    ) -> wgpu::ComputePipeline {
        self.0
            .pipeline
            .get_or_init(|| {
                let pl = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                    label: Some("cover growth"),
                    bind_group_layouts: &[Some(self.layout(device)), Some(terrain)],
                    immediate_size: 0,
                });
                let module = crate::gpu::shader_module(
                    device,
                    wgpu::ShaderModuleDescriptor {
                        label: Some("cover growth"),
                        source: wgpu::ShaderSource::Wgsl(source().into()),
                    },
                );
                crate::traffic::create_compute_pipeline(
                    device,
                    &wgpu::ComputePipelineDescriptor {
                        label: Some("cover growth"),
                        layout: Some(&pl),
                        module: &module,
                        entry_point: Some("cover_growth"),
                        compilation_options: Default::default(),
                        cache: crate::pipeline_cache::of(device).as_ref(),
                    },
                )
            })
            .clone()
    }

    pub(super) fn group(
        &self,
        device: &wgpu::Device,
        job: &wgpu::Buffer,
        bytes: u64,
        sites: &wgpu::Buffer,
    ) -> wgpu::BindGroup {
        device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("cover growth"),
            layout: self.layout(device),
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::Buffer(wgpu::BufferBinding {
                        buffer: job,
                        offset: 0,
                        size: wgpu::BufferSize::new(bytes),
                    }),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: sites.as_entire_binding(),
                },
            ],
        })
    }
}
