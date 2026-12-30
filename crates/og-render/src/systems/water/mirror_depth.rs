//! What the effects in a planar reflection are drawn with: its camera as
//! the particles read it, and the view depth behind them, which a volume
//! ends at and a soft particle fades against (`mirror_depth.wgsl`).
//!
//! Cost: nothing without effects in the mirror; with them a triangle over
//! it.

use crate::deferred::Deferred;
use crate::particles_gpu::ParticleViewGpu;
use crate::post::fsr::{B, binding_type};
use glam::{Mat4, Vec4};

/// The view depth of open sky (common.wgsl `SKY_VIEW_DEPTH`).
const OPEN_SKY: f64 = 1e9;

pub(crate) struct MirrorDepth {
    layout: wgpu::BindGroupLayout,
    pipeline: Deferred<wgpu::RenderPipeline>,
    /// Each mirror's camera, and the rows its depth is solved by.
    slots: Vec<[wgpu::Buffer; 2]>,
}

pub(super) fn shader_sources(add: &mut dyn FnMut(&str, String)) {
    add("mirror depth", wgsl!("mirror_depth.wgsl").into());
}

impl MirrorDepth {
    pub(crate) fn new(device: &wgpu::Device, mirrors: usize) -> MirrorDepth {
        let entry = |binding, kind| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: wgpu::ShaderStages::FRAGMENT,
            ty: binding_type(kind),
            count: None,
        };
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("mirror depth"),
            entries: &[entry(0, B::Uniform), entry(1, B::Tex(false))],
        });
        let module =
            crate::deferred::module(device, "mirror depth", wgsl!("mirror_depth.wgsl").into());
        let pl = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("mirror depth"),
            bind_group_layouts: &[Some(&layout)],
            immediate_size: 0,
        });
        let pipeline = Deferred::from_render_desc_lazy(device, move || {
            crate::deferred::OwnedRenderPipelineDesc {
                label: "mirror depth".into(),
                layout: Some(pl),
                vertex_module: module.get().clone(),
                vertex_entry: "vs".into(),
                vertex_buffers: Vec::new(),
                vertex_overrides: Vec::new(),
                primitive: Default::default(),
                depth_stencil: None,
                multisample: Default::default(),
                fragment: Some(crate::deferred::OwnedFragmentState {
                    module: module.get().clone(),
                    entry_point: "fs".into(),
                    overrides: Vec::new(),
                    targets: vec![Some(wgpu::TextureFormat::R32Float.into())],
                }),
                multiview_mask: None,
            }
        });
        let uniform = |label, size| {
            crate::traffic::create_buffer(
                device,
                &wgpu::BufferDescriptor {
                    label: Some(label),
                    size,
                    usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                    mapped_at_creation: false,
                },
            )
        };
        let slots = (0..mirrors)
            .map(|_| {
                [
                    uniform(
                        "mirror particles",
                        std::mem::size_of::<ParticleViewGpu>() as u64,
                    ),
                    uniform("mirror depth", 32),
                ]
            })
            .collect();
        MirrorDepth {
            layout,
            pipeline,
            slots,
        }
    }

    /// Whether the depth can be drawn yet.
    pub(crate) fn ready(&self) -> bool {
        self.pipeline.ready().is_some()
    }

    /// Writes mirror `k`'s camera, `view_proj` its projection clipped at the
    /// mirror; answers the buffer the particles read it from.
    pub(crate) fn write(
        &self,
        queue: &wgpu::Queue,
        k: usize,
        mut view: ParticleViewGpu,
        view_proj: Mat4,
    ) -> &wgpu::Buffer {
        view.view_proj = view_proj.to_cols_array_2d();
        let [camera, rows] = &self.slots[k];
        crate::traffic::write_buffer(queue, camera, 0, bytemuck::bytes_of(&view));
        let forward = Vec4::from_array(view.cam_forward).truncate();
        let eye = Vec4::from_array(view.cam_pos).truncate();
        let back = view_proj.inverse().transpose();
        let of = [back * forward.extend(-forward.dot(eye)), back * Vec4::W];
        crate::traffic::write_buffer(
            queue,
            rows,
            0,
            bytemuck::cast_slice(&of.map(|r| r.to_array())),
        );
        camera
    }

    /// Draws mirror `k`'s view depth into `to` from its depth buffer.
    pub(crate) fn encode(
        &self,
        device: &wgpu::Device,
        encoder: &mut crate::Encoder,
        k: usize,
        depth: &wgpu::TextureView,
        to: &wgpu::TextureView,
    ) {
        let group = crate::bind_group(
            device,
            "mirror depth",
            &self.layout,
            &[
                self.slots[k][1].as_entire_binding(),
                wgpu::BindingResource::TextureView(depth),
            ],
        );
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("mirror depth"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: to,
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
        pass.set_pipeline(self.pipeline.wait());
        pass.set_bind_group(0, &group, &[]);
        pass.draw(0..3, 0..1);
    }
}
