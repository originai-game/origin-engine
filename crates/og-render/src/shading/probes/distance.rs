//! What a probe's capture is told of how far it sees: a pass over each
//! drawn face that writes one over the distance into its alpha
//! (probe_distance.wgsl), from the depth the face was drawn with.

use crate::{DEPTH_FORMAT, HDR_FORMAT};

/// The pass, made with the first probe that draws its own capture.
pub(crate) struct FaceDistance {
    layout: wgpu::BindGroupLayout,
    pipeline: wgpu::RenderPipeline,
}

/// The pass's module, for a depth of one sample or of several (its first
/// is read).
pub(crate) fn source(msaa: bool) -> String {
    // An unfilterable float texture: compatibility mode loads no
    // texture_depth_2d.
    let kind = if msaa {
        "texture_multisampled_2d"
    } else {
        "texture_2d"
    };
    format!(
        "{}@group(0) @binding(0) var face_depth: {kind}<f32>;\n{}",
        crate::LIBRARY_WGSL,
        wgsl!("probe_distance.wgsl")
    )
}

impl FaceDistance {
    pub fn new(device: &wgpu::Device, samples: u32) -> FaceDistance {
        let label = Some("probe face distance");
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label,
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: false },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: samples > 1,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: wgpu::BufferSize::new(16),
                    },
                    count: None,
                },
            ],
        });
        let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label,
            source: wgpu::ShaderSource::Wgsl(source(samples > 1).into()),
        });
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label,
            bind_group_layouts: &[Some(&layout)],
            immediate_size: 0,
        });
        let pipeline = crate::traffic::create_render_pipeline(
            device,
            &wgpu::RenderPipelineDescriptor {
                label,
                layout: Some(&pipeline_layout),
                vertex: wgpu::VertexState {
                    module: &module,
                    entry_point: Some("vs"),
                    compilation_options: Default::default(),
                    buffers: &[],
                },
                primitive: Default::default(),
                depth_stencil: None,
                multisample: Default::default(),
                fragment: Some(wgpu::FragmentState {
                    module: &module,
                    entry_point: Some("fs"),
                    compilation_options: Default::default(),
                    targets: &[Some(wgpu::ColorTargetState {
                        format: HDR_FORMAT,
                        blend: None,
                        write_mask: wgpu::ColorWrites::ALPHA,
                    })],
                }),
                multiview_mask: None,
                cache: crate::pipeline_cache::of(device).as_ref(),
            },
        );
        FaceDistance { layout, pipeline }
    }

    /// Writes the distances of `depth` (a face's, [`DEPTH_FORMAT`]) into
    /// the alpha of `face`; `range` holds the face cameras' planes.
    pub fn encode(
        &self,
        device: &wgpu::Device,
        encoder: &mut crate::Encoder,
        depth: &wgpu::TextureView,
        range: &wgpu::Buffer,
        face: &wgpu::TextureView,
    ) {
        debug_assert_eq!(depth.texture().format(), DEPTH_FORMAT);
        let group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("probe face distance"),
            layout: &self.layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::TextureView(depth),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: range.as_entire_binding(),
                },
            ],
        });
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("probe face distance"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: face,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Load,
                    store: wgpu::StoreOp::Store,
                },
            })],
            ..Default::default()
        });
        pass.set_pipeline(&self.pipeline);
        pass.set_bind_group(0, &group, &[]);
        pass.draw(0..3, 0..1);
    }
}
