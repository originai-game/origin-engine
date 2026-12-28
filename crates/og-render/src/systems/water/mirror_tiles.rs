//! Which tiles of a planar reflection the water in view reads, so its pass
//! shades no others: a river across a valley covers a few hundredths of the
//! screen, its mirror all of it. After the water's prepass each of its
//! pixels marks the tiles its taps fall in (`water_mirror_tiles.wgsl`), by
//! the rule the surface reads them by (`water_planar.wgsl`); the mirror's
//! depth then starts at the near plane everywhere else
//! (`water_mirror_cut.wgsl`), and its clouds' march skips the texels that
//! depth, with the mirrored ground in it, covers. What the water shows is
//! the same.
//!
//! Cost: a compute dispatch over the frame, which leaves dry pixels at
//! once, and a depth-only triangle over the mirror.

use crate::DEPTH_FORMAT;
use crate::deferred::{Deferred, Sampled};
use crate::post::fsr::{B, binding_type};
use std::sync::Mutex;

/// A tile's side (mirror pixels), as the shaders hold it.
const TILE: u32 = 8;
/// Keep the size and stride. Clear the indirect count and every tile.
const HEAD: u64 = 12;
/// The view depth of open sky (common.wgsl `SKY_VIEW_DEPTH`).
const OPEN_SKY: f64 = 1e9;

pub(crate) struct MirrorTiles {
    mark: (wgpu::BindGroupLayout, super::Compute),
    cut: (wgpu::BindGroupLayout, Sampled<wgpu::RenderPipeline>),
    /// Writes what the march of the mirror's clouds skips, as the view depth
    /// it reads (clouds_temporal.wgsl `clouds_scene_depth`).
    clouds: (wgpu::BindGroupLayout, Deferred<wgpu::RenderPipeline>),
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
        let covered = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("water mirror clouds cut"),
            entries: &[wgpu::BindGroupLayoutEntry {
                binding: 1,
                visibility: wgpu::ShaderStages::FRAGMENT,
                ty: binding_type(tex),
                count: None,
            }],
        });
        let (cuts, clouds) = cut_pipelines(device, &cut, &covered);
        MirrorTiles {
            mark: (mark, marks),
            cut: (cut, cuts),
            clouds: (covered, clouds),
            tiles: Mutex::new(None),
        }
    }

    /// Asks for the pipelines of mirrors of `samples`; whether they are made.
    pub(crate) fn ahead(&self, samples: u32) -> bool {
        self.cut.1.set_samples(samples);
        self.mark.1.ahead() & self.cut.1.cell().ahead() & self.clouds.1.ahead()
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
        let read = group(&self.cut.0, &[tiles.as_entire_binding()]);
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
            pass.set_bind_group(0, &read, &[]);
            pass.draw(0..3, 0..1);
        }
        drop(pass);
        let counted = made.is_some()
            && device.features().contains(
                wgpu::Features::MULTI_DRAW_INDIRECT_COUNT | wgpu::Features::INDIRECT_FIRST_INSTANCE,
            );
        counted.then_some(tiles)
    }

    /// Writes into `covered` which texels of a march the depth `mirror`
    /// leaves nothing to see of; none while the pipeline is being made.
    pub(crate) fn cover(
        &self,
        device: &wgpu::Device,
        encoder: &mut crate::Encoder,
        mirror: &wgpu::TextureView,
        covered: &wgpu::TextureView,
    ) {
        let (layout, pipeline) = &self.clouds;
        let group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("water mirror clouds cut"),
            layout,
            entries: &[wgpu::BindGroupEntry {
                binding: 1,
                resource: wgpu::BindingResource::TextureView(mirror),
            }],
        });
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("water mirror clouds cut"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: covered,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Clear(wgpu::Color {
                        r: OPEN_SKY,
                        ..wgpu::Color::BLACK
                    }),
                    store: wgpu::StoreOp::Store,
                },
            })],
            ..Default::default()
        });
        if let Some(pipeline) = pipeline.ready() {
            pass.set_pipeline(pipeline);
            pass.set_bind_group(0, &group, &[]);
            pass.draw(0..3, 0..1);
        }
    }
}

/// Fill the depth at the near plane where the tiles are not marked, and the
/// clouds' view depth at the eye where that depth covers a texel.
fn cut_pipelines(
    device: &wgpu::Device,
    cut: &wgpu::BindGroupLayout,
    covered: &wgpu::BindGroupLayout,
) -> (
    Sampled<wgpu::RenderPipeline>,
    Deferred<wgpu::RenderPipeline>,
) {
    let module = crate::deferred::module(
        device,
        "water mirror cut",
        wgsl!("water_mirror_cut.wgsl").into(),
    );
    let [cut, covered] = [cut, covered].map(|layout| {
        device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("water mirror cut"),
            bind_group_layouts: &[Some(layout)],
            immediate_size: 0,
        })
    });
    let desc = move |label: &'static str, entry: &'static str, samples: u32, depth: bool| {
        let layout = if depth { &cut } else { &covered };
        crate::deferred::OwnedRenderPipelineDesc {
            label: label.into(),
            layout: Some(layout.clone()),
            vertex_module: module.get().clone(),
            vertex_entry: "vs".into(),
            vertex_buffers: Vec::new(),
            vertex_overrides: Vec::new(),
            primitive: Default::default(),
            depth_stencil: depth.then(|| wgpu::DepthStencilState {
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
                entry_point: entry.into(),
                overrides: Vec::new(),
                targets: match depth {
                    true => Vec::new(),
                    false => vec![Some(wgpu::TextureFormat::R32Float.into())],
                },
            }),
            multiview_mask: None,
        }
    };
    let clouds = desc.clone();
    (
        Sampled::from_render_desc(device, 1, 1, move |samples, _| {
            desc("water mirror cut", "fs", samples, true)
        }),
        Deferred::from_render_desc_lazy(device, move || {
            clouds("water mirror clouds cut", "fs_clouds", 1, false)
        }),
    )
}
