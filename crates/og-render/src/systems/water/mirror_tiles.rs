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
use crate::deferred::Sampled;
use crate::post::fsr::{B, binding_type};
use std::sync::Mutex;

/// A tile's side (mirror pixels), as the shaders hold it.
const TILE: u32 = 8;
/// Keep the size and stride. Clear the indirect count and every tile.
const HEAD: u64 = 12;

pub(crate) struct MirrorTiles {
    mark: (wgpu::BindGroupLayout, super::Compute),
    cut: (wgpu::BindGroupLayout, Sampled<wgpu::RenderPipeline>),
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
            device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some(label),
                entries: &entries,
            })
        };
        let tex = B::Tex(false);
        let mark = layout(
            "water mirror tiles",
            wgpu::ShaderStages::COMPUTE,
            &[B::Uniform, tex, tex, tex, B::Rw],
        );
        let marks = super::compute_pipeline(
            device,
            "water mirror tiles",
            &mark,
            crate::shader(device, "water mirror tiles", mark_source()),
            "cs_mark",
        );
        let cut = layout("water mirror cut", wgpu::ShaderStages::FRAGMENT, &[B::Ro]);
        let cuts = cut_pipeline(device, &cut);
        MirrorTiles {
            mark: (mark, marks),
            cut: (cut, cuts),
            tiles: Mutex::new(None),
        }
    }

    /// Asks for the pipelines of mirrors of `samples`; whether they are made.
    pub(crate) fn ahead(&self, samples: u32) -> bool {
        self.cut.1.set_samples(samples);
        self.mark.1.ahead() & self.cut.1.cell().ahead()
    }

    /// Clears `mirror` (a planar reflection's depth) for a pass that draws
    /// only what the water of `inputs` reads of it, or all of it while the
    /// pipelines are being made. Return the count buffer for devices
    /// that can skip the draws of an empty mirror on the GPU.
    pub(crate) fn encode(
        &self,
        (device, queue): (&wgpu::Device, &wgpu::Queue),
        encoder: &mut crate::Encoder,
        inputs: &MirrorTilesInputs,
        mirror: &wgpu::TextureView,
    ) -> Option<wgpu::Buffer> {
        let size = mirror.texture().size();
        self.cut.1.set_samples(mirror.texture().sample_count());
        let made = self.mark.1.ready().zip(self.cut.1.cell().ready());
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
                        usage: wgpu::BufferUsages::STORAGE
                            | wgpu::BufferUsages::COPY_DST
                            | wgpu::BufferUsages::INDIRECT,
                    },
                );
                *held = Some((size, buffer));
            }
            held.as_ref().expect("made above").1.clone()
        };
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
        if let Some((mark, _)) = made {
            encoder.clear_buffer(&tiles, HEAD, None);
            let mut pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
                label: Some("water mirror tiles"),
                timestamp_writes: None,
            });
            pass.set_pipeline(mark);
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
        }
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
        if let Some((_, cut)) = made {
            pass.set_pipeline(cut);
            pass.set_bind_group(0, &group(&self.cut.0, &[tiles.as_entire_binding()]), &[]);
            pass.draw(0..3, 0..1);
        }
        let counted = made.is_some()
            && device.features().contains(
                wgpu::Features::MULTI_DRAW_INDIRECT_COUNT | wgpu::Features::INDIRECT_FIRST_INSTANCE,
            );
        counted.then_some(tiles)
    }
}

/// Fills the depth at the near plane where the tiles are not marked.
fn cut_pipeline(
    device: &wgpu::Device,
    layout: &wgpu::BindGroupLayout,
) -> Sampled<wgpu::RenderPipeline> {
    let module = crate::deferred::module(
        device,
        "water mirror cut",
        wgsl!("water_mirror_cut.wgsl").into(),
    );
    let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
        label: Some("water mirror cut"),
        bind_group_layouts: &[Some(layout)],
        immediate_size: 0,
    });
    Sampled::from_render_desc(device, 1, 1, move |samples, _| {
        crate::deferred::OwnedRenderPipelineDesc {
            label: "water mirror cut".into(),
            layout: Some(layout.clone()),
            vertex_module: module.get().clone(),
            vertex_entry: "vs".into(),
            vertex_buffers: Vec::new(),
            vertex_overrides: Vec::new(),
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
            fragment: Some(crate::deferred::OwnedFragmentState {
                module: module.get().clone(),
                entry_point: "fs".into(),
                overrides: Vec::new(),
                targets: Vec::new(),
            }),
            multiview_mask: None,
        }
    })
}
