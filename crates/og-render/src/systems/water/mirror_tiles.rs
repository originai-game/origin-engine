//! Which tiles of a planar reflection the water in view reads, so its pass
//! shades no others: a river across a valley covers a few hundredths of the
//! screen, its mirror all of it. After the water's prepass each of its
//! pixels marks the tiles its taps fall in (`water_mirror_tiles.wgsl`), by
//! the rule the surface reads them by (`water_planar.wgsl`); the mirror's
//! depth then starts at the near plane everywhere else
//! (`water_mirror_cut.wgsl`). What the water shows is the same.
//!
//! Cost: a compute dispatch over the frame, which leaves dry pixels at
//! once, and a depth-only triangle over the mirror.

use crate::DEPTH_FORMAT;
use crate::post::fsr::{B, binding_type};
use std::sync::{Mutex, OnceLock};

/// A tile's side (mirror pixels), as the shaders hold it.
const TILE: u32 = 8;
/// The buffer's bytes before its tiles, a word each.
const HEAD: u64 = 16;

pub(crate) struct MirrorTiles {
    mark: (wgpu::BindGroupLayout, wgpu::ComputePipeline),
    cut: (wgpu::BindGroupLayout, wgpu::PipelineLayout),
    cut_pipeline: OnceLock<wgpu::RenderPipeline>,
    /// The tiles of a mirror of this size.
    tiles: Mutex<Option<(wgpu::Extent3d, wgpu::Buffer)>>,
}

/// What marks the tiles: the effect passes' uniform, the prepass's view
/// depth with the water and the one under it, and its normals.
pub(crate) struct MirrorTilesInputs<'a> {
    pub fx: &'a wgpu::Buffer,
    pub depth: &'a wgpu::TextureView,
    pub under: &'a wgpu::TextureView,
    pub gbuffer: &'a wgpu::TextureView,
}

fn mark_source() -> String {
    wgsl_library!(
        "fxpost_uniform.wgsl",
        "water_planar.wgsl",
        "water_mirror_tiles.wgsl"
    )
    .to_string()
}

/// The passes' modules for [`crate::shader_sources`].
pub(super) fn shader_sources(add: &mut dyn FnMut(&str, String)) {
    add("water mirror tiles", mark_source());
    add("water mirror cut", wgsl!("water_mirror_cut.wgsl").into());
}

impl MirrorTiles {
    pub(crate) fn new(device: &wgpu::Device) -> MirrorTiles {
        let layout = |label, visibility, kinds: &[B]| {
            let entries: Vec<_> = (0..)
                .zip(kinds)
                .map(|(binding, kind)| wgpu::BindGroupLayoutEntry {
                    binding,
                    visibility,
                    ty: binding_type(*kind),
                    count: None,
                })
                .collect();
            let group = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some(label),
                entries: &entries,
            });
            let pipeline = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some(label),
                bind_group_layouts: &[Some(&group)],
                immediate_size: 0,
            });
            (group, pipeline)
        };
        let tex = B::Tex(false);
        let (group, pipeline) = layout(
            "water mirror tiles",
            wgpu::ShaderStages::COMPUTE,
            &[B::Uniform, tex, tex, tex, B::Rw],
        );
        let mark = crate::traffic::create_compute_pipeline(
            device,
            &wgpu::ComputePipelineDescriptor {
                label: Some("water mirror tiles"),
                layout: Some(&pipeline),
                module: &crate::shader(device, "water mirror tiles", mark_source()),
                entry_point: Some("cs_mark"),
                compilation_options: Default::default(),
                cache: crate::pipeline_cache::of(device).as_ref(),
            },
        );
        MirrorTiles {
            mark: (group, mark),
            cut: layout("water mirror cut", wgpu::ShaderStages::FRAGMENT, &[B::Ro]),
            cut_pipeline: OnceLock::new(),
            tiles: Mutex::new(None),
        }
    }

    /// Clears `mirror` (a planar reflection's depth) for a pass that draws
    /// only what the water of `inputs` reads of it.
    pub(crate) fn encode(
        &self,
        (device, queue): (&wgpu::Device, &wgpu::Queue),
        encoder: &mut crate::Encoder,
        inputs: &MirrorTilesInputs,
        mirror: &wgpu::TextureView,
    ) {
        let (size, samples) = (mirror.texture().size(), mirror.texture().sample_count());
        let row = size.width.div_ceil(TILE);
        let count = row * size.height.div_ceil(TILE);
        let tiles = {
            let mut held = self.tiles.lock().unwrap_or_else(|e| e.into_inner());
            if held.as_ref().is_none_or(|(of, _)| *of != size) {
                let head = [size.width, size.height, row, 0];
                let words: Vec<u32> = head.into_iter().chain((0..count).map(|_| 0)).collect();
                let buffer = crate::buffer_init(
                    device,
                    queue,
                    &wgpu::util::BufferInitDescriptor {
                        label: Some("water mirror tiles"),
                        contents: bytemuck::cast_slice(&words),
                        usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST,
                    },
                );
                *held = Some((size, buffer));
            }
            held.as_ref().expect("made above").1.clone()
        };
        encoder.clear_buffer(&tiles, HEAD, None);
        let group = |layout, resources: &[wgpu::BindingResource]| {
            let entries: Vec<_> = (0..)
                .zip(resources)
                .map(|(binding, r)| wgpu::BindGroupEntry {
                    binding,
                    resource: r.clone(),
                })
                .collect();
            device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("water mirror tiles"),
                layout,
                entries: &entries,
            })
        };
        let tex = wgpu::BindingResource::TextureView;
        let screen = inputs.depth.texture().size();
        let mut pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
            label: Some("water mirror tiles"),
            timestamp_writes: None,
        });
        pass.set_pipeline(&self.mark.1);
        pass.set_bind_group(
            0,
            &group(
                &self.mark.0,
                &[
                    inputs.fx.as_entire_binding(),
                    tex(inputs.depth),
                    tex(inputs.under),
                    tex(inputs.gbuffer),
                    tiles.as_entire_binding(),
                ],
            ),
            &[],
        );
        pass.dispatch_workgroups(screen.width.div_ceil(8), screen.height.div_ceil(8), 1);
        drop(pass);
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("water mirror cut"),
            depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                view: mirror,
                depth_ops: Some(wgpu::Operations {
                    load: wgpu::LoadOp::Clear(crate::frame::projection::DEPTH_CLEAR),
                    store: wgpu::StoreOp::Store,
                }),
                stencil_ops: None,
            }),
            ..Default::default()
        });
        pass.set_pipeline(self.cut_pipeline(device, samples));
        pass.set_bind_group(0, &group(&self.cut.0, &[tiles.as_entire_binding()]), &[]);
        pass.draw(0..3, 0..1);
    }

    fn cut_pipeline(&self, device: &wgpu::Device, samples: u32) -> &wgpu::RenderPipeline {
        self.cut_pipeline.get_or_init(|| {
            let module = crate::shader(
                device,
                "water mirror cut",
                wgsl!("water_mirror_cut.wgsl").into(),
            );
            crate::traffic::create_render_pipeline(
                device,
                &wgpu::RenderPipelineDescriptor {
                    label: Some("water mirror cut"),
                    layout: Some(&self.cut.1),
                    vertex: wgpu::VertexState {
                        module: &module,
                        entry_point: Some("vs"),
                        compilation_options: Default::default(),
                        buffers: &[],
                    },
                    primitive: Default::default(),
                    depth_stencil: Some(wgpu::DepthStencilState {
                        format: DEPTH_FORMAT,
                        depth_write_enabled: Some(true),
                        depth_compare: Some(wgpu::CompareFunction::Always),
                        stencil: Default::default(),
                        bias: Default::default(),
                    }),
                    multisample: wgpu::MultisampleState {
                        count: samples,
                        ..Default::default()
                    },
                    fragment: Some(wgpu::FragmentState {
                        module: &module,
                        entry_point: Some("fs"),
                        compilation_options: Default::default(),
                        targets: &[],
                    }),
                    multiview_mask: None,
                    cache: crate::pipeline_cache::of(device).as_ref(),
                },
            )
        })
    }
}
