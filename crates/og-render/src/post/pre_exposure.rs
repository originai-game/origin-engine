//! The frame's pre-exposure (pre_exposure.wgsl): the scale the main
//! camera's radiance is written into the HDR target with (frame.wgsl
//! `exposed`), so a moonless night and a noon are both stored round the
//! middle of a half float's range. A half float holds nothing under 6e-8
//! and has its ten bits only above 6e-5: a night sky of 7e-9 would be
//! stored as black, and the ground under a full moon in three bits.
//!
//! The scale is the exposure the frame before was shown with, which only
//! the GPU knows (the adapted exposure is never read back: the frames stay
//! the same from run to run). So one fragment into a 1×1 texel at the
//! start of the frame's passes takes it from the adapted exposure's
//! texture, and the texel is copied into the main camera's frame uniform
//! (`FrameUniform::exposure`) and the other uniforms of its passes, where
//! every shader of the frame reads it at no cost. The adaptation reads the
//! texel itself, shows the image with what is left of the exposure, and
//! keeps the scale's inverse with the adapted exposure for the next
//! frame, whose reads of this frame's images (TAA's history, the
//! reflections', the bounce light's) it converts by; world snapshots keep
//! the two together.

use super::{FULLSCREEN_WGSL, UNIFORM, float_texture, layout_entry};
use std::cell::Cell;

/// The texel: x the scale, y its inverse, z the inverse of the frame
/// before's, w what a light of no exposure weight is scaled by.
const FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba32Float;
const BYTES: u64 = 16;

/// The pass's module (`crate::shaders` validates it).
pub(crate) fn source() -> String {
    format!("{FULLSCREEN_WGSL}{}", wgsl!("pre_exposure.wgsl"))
}

/// `struct PreExposure` in pre_exposure.wgsl.
#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct Uniform {
    /// x: 1 under auto exposure, y: the manual EV, z: 1 when the frame
    /// before left its adapted exposure (and its scale's inverse with it),
    /// w: under a manual exposure the inverse of the frame before's scale
    /// (0: none).
    mode: [f32; 4],
    /// The meter's compensation and its EV range (x, y, z).
    meter: [f32; 4],
}

/// The scale's texel, its uniform and its way into the frame uniforms.
pub(crate) struct PreExposure {
    texture: wgpu::Texture,
    pub view: wgpu::TextureView,
    staging: wgpu::Buffer,
    uniform: wgpu::Buffer,
    /// By the frame's slot: the adapted exposure the frame before left
    /// (the other slot's) and the incident meter's grid.
    groups: [wgpu::BindGroup; 2],
    pub(crate) pipeline: crate::deferred::Deferred<wgpu::RenderPipeline>,
    /// The manual EV of the frame before, when it was drawn with one.
    manual: Cell<Option<f32>>,
    /// Whether the frame before left its exposure to this one; `None` under
    /// a manual exposure, which undoes no meter.
    follows: Cell<Option<bool>>,
    /// Whether the frame whose uniform is written has its scale.
    encoded: Cell<bool>,
}

impl PreExposure {
    /// `adapted`: the adapted exposure's two textures (frame `n` writes
    /// `n % 2`); `incident`: the incident meter's grid.
    pub fn new(
        device: &wgpu::Device,
        adapted: &[wgpu::TextureView; 2],
        incident: &wgpu::TextureView,
    ) -> PreExposure {
        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("pre-exposure"),
            size: wgpu::Extent3d {
                width: 1,
                height: 1,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: FORMAT,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT
                | wgpu::TextureUsages::TEXTURE_BINDING
                | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
            texture_binding_view_dimension: None,
        });
        let buffer = |usage| {
            crate::traffic::create_buffer(
                device,
                &wgpu::BufferDescriptor {
                    label: Some("pre-exposure"),
                    size: std::mem::size_of::<Uniform>().max(BYTES as usize) as u64,
                    usage,
                    mapped_at_creation: false,
                },
            )
        };
        let uniform = buffer(wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST);
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("pre-exposure"),
            entries: &[
                layout_entry(0, float_texture(false)),
                layout_entry(1, float_texture(false)),
                layout_entry(2, UNIFORM),
            ],
        });
        let groups = [0, 1].map(|slot: usize| {
            let texture = |binding, view| wgpu::BindGroupEntry {
                binding,
                resource: wgpu::BindingResource::TextureView(view),
            };
            device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("pre-exposure"),
                layout: &layout,
                entries: &[
                    texture(0, &adapted[1 - slot]),
                    texture(1, incident),
                    wgpu::BindGroupEntry {
                        binding: 2,
                        resource: uniform.as_entire_binding(),
                    },
                ],
            })
        });
        let pipeline = super::deferred_fullscreen(
            device,
            "pre-exposure",
            &crate::deferred::module(device, "pre-exposure", source()),
            "fs_pre_exposure",
            &device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some("pre-exposure"),
                bind_group_layouts: &[Some(&layout)],
                immediate_size: 0,
            }),
            FORMAT,
            None,
        );
        PreExposure {
            view: texture.create_view(&Default::default()),
            texture,
            staging: buffer(wgpu::BufferUsages::COPY_SRC | wgpu::BufferUsages::COPY_DST),
            uniform,
            groups,
            pipeline,
            manual: Cell::new(None),
            follows: Cell::new(None),
            encoded: Cell::new(false),
        }
    }

    /// How the frame whose uniform is written is exposed (light_leap.wgsl):
    /// 0 manual, 1 auto, 2 auto and the frame before's exposure lost.
    pub fn metered(&self) -> f32 {
        match self.follows.get() {
            None => 0.0,
            Some(true) => 1.0,
            Some(false) => 2.0,
        }
    }

    /// The manual EV of the frame before, if any (for state save/restore).
    pub fn manual(&self) -> Option<f32> {
        self.manual.get()
    }

    /// Restores or forgets the previous frame's manual EV.
    pub fn set_manual(&self, ev: Option<f32>) {
        self.manual.set(ev);
    }

    /// Writes the pass's uniform for a frame: `exposure` the camera's,
    /// `adapted` whether the frame before left its adapted exposure in the
    /// texture this frame reads.
    pub fn write(
        &self,
        queue: &wgpu::Queue,
        exposure: crate::Exposure,
        adapted: bool,
        background_luma: f32,
    ) {
        self.encoded.set(false);
        self.follows
            .set(matches!(exposure, crate::Exposure::Auto { .. }).then_some(adapted));
        let u = match exposure {
            crate::Exposure::Manual { ev } => Uniform {
                mode: [
                    0.0,
                    ev,
                    0.0,
                    self.manual.replace(Some(ev)).map_or(0.0, |e| (-e).exp2()),
                ],
                meter: [0.0; 4],
            },
            crate::Exposure::Auto {
                compensation,
                min_ev,
                max_ev,
                ..
            } => {
                self.manual.set(None);
                Uniform {
                    mode: [1.0, 0.0, adapted as u32 as f32, 0.0],
                    meter: [compensation, min_ev, max_ev.max(min_ev), background_luma],
                }
            }
        };
        crate::traffic::write_buffer(queue, &self.uniform, 0, bytemuck::bytes_of(&u));
    }

    /// Copies what a light of no exposure weight is scaled by into the
    /// exposure row at `at` of the frame uniform `buffer`, which keeps its own
    /// scale: this frame's once [`Self::encode`] has it, else the frame
    /// before's, for the passes that light by it earlier: the probes' trace and
    /// the incident meter (frame.wgsl `local_falloff`). 0, no such light,
    /// before that on a first frame; the row's own 1 under a manual exposure.
    pub fn encode_weight(&self, encoder: &mut crate::Encoder, buffer: &wgpu::Buffer, at: u64) {
        match self
            .follows
            .get()
            .map(|follows| follows || self.encoded.get())
        {
            Some(true) => encoder.copy_buffer_to_buffer(&self.staging, 12, buffer, at + 12, 4),
            Some(false) => encoder.clear_buffer(buffer, at + 12, Some(4)),
            None => {}
        }
    }

    /// Draws the frame's scale into its texel (from the adapted exposure
    /// the frame before left, by the frame's slot `slot`, and this
    /// frame's incident meter) and copies it into each of `rows`, a
    /// uniform buffer and the offset of its exposure row
    /// ([`crate::frame::FrameUniform::exposure`]), before any pass reads
    /// them.
    pub fn encode<'a>(
        &self,
        encoder: &mut crate::Encoder,
        slot: usize,
        rows: impl IntoIterator<Item = (&'a wgpu::Buffer, u64)>,
    ) {
        super::fullscreen_pass(
            encoder,
            "pre-exposure",
            &self.view,
            wgpu::LoadOp::Clear(wgpu::Color::BLACK),
            Some(self.pipeline.wait()),
            &self.groups[slot],
        );
        self.encoded.set(true);
        // Through a buffer of its own: a texel copied straight to an
        // offset that is not a multiple of 256 lands elsewhere on Metal.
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
        for (buffer, at) in rows {
            encoder.copy_buffer_to_buffer(&self.staging, 0, buffer, at, BYTES);
        }
    }
}
