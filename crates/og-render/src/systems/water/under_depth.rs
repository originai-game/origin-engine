//! The view depth under the bodies of water in a frame without a depth
//! prepass (the mini-game and GL tiers, which have no multiple render
//! targets): where the main pass splits before the water, a full-screen
//! triangle reads the depth it drew the opaque scene and the sky into
//! and writes each pixel's view depth into `under-depth`
//! (`shaders/water_under_depth.wgsl`), as the water's prepass copies the
//! prepass's. So the surface sees what lies under it there too: the floor
//! of a shallow body through its water, the contact with what stands in
//! it.

use std::sync::{Mutex, OnceLock};

/// The pass's layout (the frame's group, the scene's depth) and its
/// pipelines over a single-sampled and a multisampled depth, each made
/// the first time a frame draws with it.
pub(crate) struct UnderDepth {
    layouts: [(wgpu::BindGroupLayout, wgpu::PipelineLayout); 2],
    pipelines: [OnceLock<wgpu::RenderPipeline>; 2],
    groups: [Mutex<Option<(wgpu::TextureView, wgpu::BindGroup)>>; 2],
}

/// The pass's module: the frame group, the scene's depth read as an
/// unfilterable float texture (compatibility mode and GLSL load no
/// `texture_depth_2d`), its nearest sample when multisampled.
fn source(msaa: bool) -> String {
    let read = if msaa {
        "@group(1) @binding(0) var scene_depth: texture_multisampled_2d<f32>;
         fn scene_depth_at(px: vec2<i32>) -> f32 {
           var z = 0.0;
           for (var i = 0u; i < textureNumSamples(scene_depth); i++) {
             z = max(z, textureLoad(scene_depth, px, i32(i)).r);
           }
           return z;
         }"
    } else {
        "@group(1) @binding(0) var scene_depth: texture_2d<f32>;
         fn scene_depth_at(px: vec2<i32>) -> f32 {
           return textureLoad(scene_depth, px, 0).r;
         }"
    };
    [crate::FRAME_WGSL, read, wgsl!("water_under_depth.wgsl")].concat()
}

/// The pass's modules for [`crate::shader_sources`].
pub(super) fn shader_sources(add: &mut dyn FnMut(&str, String)) {
    add("water under depth", source(false));
    add("water under depth (msaa)", source(true));
}

impl UnderDepth {
    pub(crate) fn new(device: &wgpu::Device, frame_layout: &wgpu::BindGroupLayout) -> UnderDepth {
        let layouts = [false, true].map(|multisampled| {
            let group = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some("water under depth"),
                entries: &[wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: false },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled,
                    },
                    count: None,
                }],
            });
            let pipeline = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some("water under depth"),
                bind_group_layouts: &[Some(frame_layout), Some(&group)],
                immediate_size: 0,
            });
            (group, pipeline)
        });
        UnderDepth {
            layouts,
            pipelines: [OnceLock::new(), OnceLock::new()],
            groups: [Mutex::new(None), Mutex::new(None)],
        }
    }

    fn pipeline(&self, device: &wgpu::Device, msaa: bool) -> &wgpu::RenderPipeline {
        let k = usize::from(msaa);
        self.pipelines[k].get_or_init(|| {
            let module = crate::shader(device, "water under depth", source(msaa));
            crate::traffic::create_render_pipeline(
                device,
                &wgpu::RenderPipelineDescriptor {
                    label: Some("water under depth"),
                    layout: Some(&self.layouts[k].1),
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
                            format: crate::post::VIEW_DEPTH_FORMAT,
                            blend: None,
                            write_mask: wgpu::ColorWrites::ALL,
                        })],
                    }),
                    multiview_mask: None,
                    cache: crate::pipeline_cache::of(device).as_ref(),
                },
            )
        })
    }

    /// Writes the view depth of `depth` (the main pass's, `samples` per
    /// pixel, holding what it drew before the water) into `target`.
    pub(crate) fn encode(
        &self,
        device: &wgpu::Device,
        encoder: &mut crate::Encoder,
        frame: &wgpu::BindGroup,
        depth: &wgpu::TextureView,
        samples: u32,
        target: &wgpu::TextureView,
    ) {
        let msaa = samples > 1;
        let k = usize::from(msaa);
        let pipeline = self.pipeline(device, msaa);
        let group = {
            let mut slot = self.groups[k].lock().unwrap_or_else(|e| e.into_inner());
            if slot.as_ref().is_none_or(|(v, _)| v != depth) {
                let bg = device.create_bind_group(&wgpu::BindGroupDescriptor {
                    label: Some("water under depth"),
                    layout: &self.layouts[k].0,
                    entries: &[wgpu::BindGroupEntry {
                        binding: 0,
                        resource: wgpu::BindingResource::TextureView(depth),
                    }],
                });
                *slot = Some((depth.clone(), bg));
            }
            slot.as_ref().expect("populated above").1.clone()
        };
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("water under depth"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: target,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT),
                    store: wgpu::StoreOp::Store,
                },
            })],
            depth_stencil_attachment: None,
            timestamp_writes: None,
            occlusion_query_set: None,
            multiview_mask: None,
        });
        pass.set_pipeline(pipeline);
        pass.set_bind_group(0, frame, &[]);
        pass.set_bind_group(1, &group, &[]);
        pass.draw(0..3, 0..1);
    }
}
