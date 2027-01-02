//! How much of the sky a roof hides from a view's eye: the air round it
//! is as dark as that (aerial.wgsl `air_under_roof`). It is the same for all
//! the view draws, and gathering it from the irradiance field costs more than
//! a raindrop's whole shading, so one fragment a view takes it
//! (air_roof.wgsl) and is copied into the view's frame uniform
//! ([`crate::frame::FrameUniform::vol_light`] y) before its passes read it.
//! Through a texel, as the pre-exposure: the field is in every tier, compute
//! is not.

use crate::deferred::Deferred;
use crate::frame::FrameUniform;

const LABEL: &str = "air under a roof";
pub(crate) const FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba32Float;

/// The pass's module (`super::shader_sources` validates it).
pub(super) fn source() -> String {
    format!("{}{}", crate::FRAME_WGSL, wgsl!("air_roof.wgsl"))
}

/// The texel, its way into the frame uniforms and the pipeline.
pub(crate) struct Roof {
    texture: wgpu::Texture,
    view: wgpu::TextureView,
    staging: wgpu::Buffer,
    pub(crate) pipeline: Deferred<wgpu::RenderPipeline>,
}

impl Roof {
    pub(super) fn new(device: &wgpu::Device, frame_layout: &wgpu::BindGroupLayout) -> Roof {
        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some(LABEL),
            size: wgpu::Extent3d {
                width: 1,
                height: 1,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: FORMAT,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
            texture_binding_view_dimension: None,
        });
        let staging = crate::traffic::create_buffer(
            device,
            &wgpu::BufferDescriptor {
                label: Some(LABEL),
                size: 16,
                usage: wgpu::BufferUsages::COPY_SRC | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            },
        );
        let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some(LABEL),
            bind_group_layouts: &[Some(frame_layout)],
            immediate_size: 0,
        });
        let module = crate::deferred::module(device, LABEL, source());
        let pipeline = Deferred::from_render_desc_lazy(device, move || {
            let mut desc = crate::post::fullscreen_pipeline_desc(
                LABEL,
                crate::deferred::AsModule::module(&module),
                "fs_air_roof",
                &layout,
                FORMAT,
                None,
                &[],
            );
            desc.vertex_entry = "vs_air_roof".into();
            desc
        });
        Roof {
            view: texture.create_view(&Default::default()),
            texture,
            staging,
            pipeline,
        }
    }

    /// Keeps what [`Self::encode`] last took in `to`, a texel of its own: other
    /// views take theirs before the frame's exposure reads it.
    pub(crate) fn keep(&self, encoder: &mut crate::Encoder, to: &wgpu::Texture) {
        encoder.copy_texture_to_texture(
            self.texture.as_image_copy(),
            to.as_image_copy(),
            self.texture.size(),
        );
    }

    /// Takes it at the eye of `group`, a view's frame group, into `uniforms`:
    /// the frame uniforms drawn from that eye, each a buffer and where in it
    /// the uniform starts.
    pub(crate) fn encode<'a>(
        &self,
        encoder: &mut crate::Encoder,
        group: &wgpu::BindGroup,
        uniforms: impl IntoIterator<Item = (&'a wgpu::Buffer, u64)>,
    ) {
        crate::post::fullscreen_pass(
            encoder,
            LABEL,
            &self.view,
            wgpu::LoadOp::Clear(wgpu::Color::BLACK),
            Some(self.pipeline.wait()),
            group,
        );
        // Through a buffer, as post/pre_exposure.rs has it.
        encoder.copy_texture_to_buffer(
            self.texture.as_image_copy(),
            wgpu::TexelCopyBufferInfo {
                buffer: &self.staging,
                layout: wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: None,
                    rows_per_image: None,
                },
            },
            self.texture.size(),
        );
        let at = std::mem::offset_of!(FrameUniform, vol_light) as u64 + 4;
        for (buffer, start) in uniforms {
            encoder.copy_buffer_to_buffer(&self.staging, 0, buffer, start + at, 4);
        }
    }
}
