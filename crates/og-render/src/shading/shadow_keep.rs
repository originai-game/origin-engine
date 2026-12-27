//! Where a shadow view's static casters are kept while dynamic ones are
//! drawn over the live view (`shadow_cache.rs`), and how they come back.
//!
//! A local light's tile shares its layer with other lights' tiles: its
//! pass loads the layer and first clears its own square (`clear`). A kept
//! view is a depth texture of the view's side. Saving draws the
//! view's square of the atlas into it; putting it back is the first draw
//! of the pass that draws the dynamic casters: one fullscreen triangle in
//! the view's square writing the kept depth, so the casters after it are
//! tested against the static ones and the view ends as the nearest of
//! both. Both read depth as unfilterable floats (shadow_keep.wgsl): a
//! compatibility device loads no `texture_depth` and copies no part of a
//! depth texture, and one draw reads the kept texture once (a tile-based
//! GPU paid for copies into a pass that then loaded them).

use crate::gpu::bundle::Encode;
use crate::{SHADOW_FORMAT, ShadowAtlas};

pub(crate) fn source() -> String {
    format!(
        "{}{}",
        crate::post::FULLSCREEN_WGSL,
        wgsl!("shadow_keep.wgsl")
    )
}

/// A pipeline writing depth alone from one of the module's entry points.
fn depth_pipeline(
    device: &wgpu::Device,
    module: &wgpu::ShaderModule,
    label: &str,
    entry: &str,
    layout: &wgpu::BindGroupLayout,
) -> wgpu::RenderPipeline {
    let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
        label: Some(label),
        bind_group_layouts: &[Some(layout)],
        immediate_size: 0,
    });
    crate::traffic::create_render_pipeline(
        device,
        &wgpu::RenderPipelineDescriptor {
            label: Some(label),
            layout: Some(&pipeline_layout),
            vertex: wgpu::VertexState {
                module,
                entry_point: Some("vs"),
                compilation_options: Default::default(),
                buffers: &[],
            },
            primitive: Default::default(),
            // The kept depth as it is, whatever the target held.
            depth_stencil: Some(wgpu::DepthStencilState {
                format: SHADOW_FORMAT,
                depth_write_enabled: Some(true),
                depth_compare: Some(wgpu::CompareFunction::Always),
                stencil: Default::default(),
                bias: Default::default(),
            }),
            multisample: Default::default(),
            fragment: Some(wgpu::FragmentState {
                module,
                entry_point: Some(entry),
                compilation_options: Default::default(),
                targets: &[],
            }),
            multiview_mask: None,
            cache: crate::pipeline_cache::of(device).as_ref(),
        },
    )
}

/// The pipelines that clear a local view's square, save views and put
/// them back.
pub(crate) struct ShadowKeep {
    clear: wgpu::RenderPipeline,
    save: wgpu::RenderPipeline,
    save_layout: wgpu::BindGroupLayout,
    put: wgpu::RenderPipeline,
    put_layout: wgpu::BindGroupLayout,
}

/// One shadow view's static casters, or those of the square of it that
/// what moves is drawn in (weather/shelter.rs `Held`): their depth, and
/// where in the atlas it is saved from and put back (`at`: the corners in
/// texels and the layer, written with the frame's plans).
pub(crate) struct KeptLayer {
    pub(crate) size: u32,
    pub(crate) view: wgpu::TextureView,
    at: wgpu::Buffer,
    save_group: wgpu::BindGroup,
    put_group: wgpu::BindGroup,
}

impl ShadowKeep {
    pub(crate) fn new(device: &wgpu::Device) -> ShadowKeep {
        let module = crate::shader(device, "shadow keep", source());
        let unfilterable = |binding, view_dimension| {
            crate::post::layout_entry(
                binding,
                wgpu::BindingType::Texture {
                    sample_type: wgpu::TextureSampleType::Float { filterable: false },
                    view_dimension,
                    multisampled: false,
                },
            )
        };
        let save_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("shadow keep save"),
            entries: &[
                unfilterable(0, wgpu::TextureViewDimension::D2Array),
                crate::post::layout_entry(1, crate::post::UNIFORM),
            ],
        });
        let put_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("shadow keep put"),
            entries: &[
                crate::post::layout_entry(1, crate::post::UNIFORM),
                unfilterable(2, wgpu::TextureViewDimension::D2),
            ],
        });
        let clear = crate::traffic::create_render_pipeline(
            device,
            &wgpu::RenderPipelineDescriptor {
                label: Some("shadow clear"),
                layout: None,
                vertex: wgpu::VertexState {
                    module: &module,
                    entry_point: Some("vs_clear"),
                    compilation_options: Default::default(),
                    buffers: &[],
                },
                primitive: Default::default(),
                depth_stencil: Some(wgpu::DepthStencilState {
                    format: SHADOW_FORMAT,
                    depth_write_enabled: Some(true),
                    depth_compare: Some(wgpu::CompareFunction::Always),
                    stencil: Default::default(),
                    bias: Default::default(),
                }),
                multisample: Default::default(),
                fragment: None,
                multiview_mask: None,
                cache: crate::pipeline_cache::of(device).as_ref(),
            },
        );
        ShadowKeep {
            clear,
            save: depth_pipeline(device, &module, "shadow keep save", "fs_save", &save_layout),
            put: depth_pipeline(device, &module, "shadow keep put", "fs_put", &put_layout),
            save_layout,
            put_layout,
        }
    }

    /// A texture to keep a view of side `size` of `atlas` in.
    pub(crate) fn layer(&self, device: &wgpu::Device, size: u32, atlas: &ShadowAtlas) -> KeptLayer {
        let texture = crate::gpu::texture::target_texture(
            device,
            "kept shadow",
            size,
            size,
            SHADOW_FORMAT,
            wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
        );
        let view = texture.create_view(&Default::default());
        let at = crate::traffic::create_buffer(
            device,
            &wgpu::BufferDescriptor {
                label: Some("kept shadow at"),
                size: 32,
                usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            },
        );
        let save_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("kept shadow save"),
            layout: &self.save_layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::TextureView(&atlas.array_view),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: at.as_entire_binding(),
                },
            ],
        });
        let put_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("kept shadow put"),
            layout: &self.put_layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: at.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: wgpu::BindingResource::TextureView(&view),
                },
            ],
        });
        KeptLayer {
            size,
            view,
            at,
            save_group,
            put_group,
        }
    }

    /// Clears the view's square of a pass that loaded its layer (a local
    /// light's tile, whose layer holds other lights' views), before the
    /// casters drawn into it.
    pub(crate) fn clear(&self, pass: &mut impl Encode) {
        pass.set_pipeline(&self.clear);
        pass.draw(0..3, 0..1);
    }

    /// Draws `layer` into the view's square of a pass, before the casters
    /// drawn over it.
    pub(crate) fn put_back(&self, pass: &mut impl Encode, layer: &KeptLayer) {
        pass.set_pipeline(&self.put);
        pass.set_bind_group(0, &layer.put_group, &[]);
        pass.draw(0..3, 0..1);
    }

    /// Draws the view at `layer`'s place in the atlas (written with
    /// [`KeptLayer::place`]) into its kept texture.
    pub(crate) fn save(&self, encoder: &mut crate::Encoder, layer: &KeptLayer) {
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("shadow keep save"),
            color_attachments: &[],
            depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                view: &layer.view,
                depth_ops: Some(wgpu::Operations {
                    load: wgpu::LoadOp::Clear(1.0),
                    store: wgpu::StoreOp::Store,
                }),
                stencil_ops: None,
            }),
            timestamp_writes: None,
            occlusion_query_set: None,
            multiview_mask: None,
        });
        pass.set_pipeline(&self.save);
        pass.set_bind_group(0, &layer.save_group, &[]);
        pass.draw(0..3, 0..1);
    }
}

impl KeptLayer {
    /// Where in the atlas a frame saves this from, its layer and the corner
    /// in texels, and the corner it puts it back at (first, where the square
    /// it keeps moves).
    pub(crate) fn place(&self, queue: &wgpu::Queue, layer: u32, [from, back]: [[u32; 2]; 2]) {
        crate::traffic::write_buffer(
            queue,
            &self.at,
            0,
            bytemuck::cast_slice(&[from[0], from[1], layer, 0u32, back[0], back[1], 0, 0]),
        );
    }
}
