//! The overlay pass ([`crate::Overlay`]): screen-space sprites and MSDF
//! text drawn after every post effect into the output, with per-instance
//! clip rectangles. Sorted like the world's 2D batch (layer, kind, texture,
//! texture array or font; submission order within a run), one instanced
//! draw per run.

use crate::deferred::Deferred;
use crate::scene::{Overlay, TextureArrayHandle, TextureHandle};
use crate::{RenderError, Renderer};
use glam::Vec2;

/// `struct OverlayIn` in overlay.wgsl (and overlay_array.wgsl).
#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
pub(crate) struct OverlayInstance {
    position_rotation: [f32; 4],
    size_anchor: [f32; 4],
    uv_rect: [f32; 4],
    color: [f32; 4],
    clip: [f32; 4],
    /// A sprite drawn from a texture array: its layer
    /// (`shaders/overlay_array.wgsl`). Zero otherwise.
    layer: f32,
}

pub(crate) const OVERLAY_STRIDE: u64 = std::mem::size_of::<OverlayInstance>() as u64;

pub(crate) const OVERLAY_LAYOUT: wgpu::VertexBufferLayout<'static> = wgpu::VertexBufferLayout {
    array_stride: OVERLAY_STRIDE,
    step_mode: wgpu::VertexStepMode::Instance,
    attributes: &wgpu::vertex_attr_array![0 => Float32x4, 1 => Float32x4, 2 => Float32x4, 3 => Float32x4, 4 => Float32x4, 5 => Float32],
};

/// What one overlay run draws with.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub(crate) enum OverlaySource {
    /// A sprite texture (`None`: solid white).
    Sprite(Option<TextureHandle>),
    /// Text's glyphs from a page of the glyph atlas: distance fields or
    /// colour glyphs.
    Glyphs(og_draw::glyphs::GlyphTier, u16),
    Array(TextureArrayHandle),
}

/// Consecutive instances drawn with one pipeline and group.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct OverlayRun {
    pub source: OverlaySource,
    /// Into the overlay instances.
    pub first: u32,
    pub count: u32,
}

/// The overlay's sorted instances and runs for one frame.
pub(crate) struct OverlayFrame {
    pub instances: Vec<OverlayInstance>,
    pub runs: Vec<OverlayRun>,
    /// The first of the runs over the UI's layer (a game's screen layers
    /// above `UI_LAYER`): og-ui's paint arena draws before it
    /// (ui/paint.rs).
    pub ui_at: usize,
    pub sprites: u32,
    pub glyphs: u32,
}

/// No clip: far outside any output.
const UNCLIPPED: [f32; 4] = [-1.0e9, -1.0e9, 1.0e9, 1.0e9];

/// Clip rectangle `clip` of `overlay` as x0 y0 x1 y1.
fn clip_rect(overlay: &Overlay, clip: Option<u32>, what: &str) -> Result<[f32; 4], RenderError> {
    let Some(i) = clip else {
        return Ok(UNCLIPPED);
    };
    let [x, y, w, h] = *overlay.clips.get(i as usize).ok_or_else(|| {
        RenderError::InvalidHandle(format!(
            "overlay {what}: clip {i} of {}",
            overlay.clips.len()
        ))
    })?;
    Ok([x, y, x + w.max(0.0), y + h.max(0.0)])
}

/// Sorts an overlay's sprites and texts into runs (the world batch's
/// order). `sides`: the glyph atlas's page side by tier, which its texts'
/// glyphs read. `array_layers(a)`: the layers of an uploaded texture array
/// (`None`: not uploaded or removed). A sprite drawn from an array
/// ([`Overlay::sprite_arrays`]) joins its array's run.
pub(crate) fn build(
    overlay: &Overlay,
    texture_count: usize,
    array_layers: impl Fn(TextureArrayHandle) -> Option<u32>,
    sides: [f32; 3],
) -> Result<OverlayFrame, RenderError> {
    let arrays = crate::sprites::array_entries(
        &overlay.sprite_arrays,
        overlay.sprites.len(),
        "overlay sprite",
        array_layers,
    )?;
    // (layer, source, index into `ov`)
    let mut keyed: Vec<(i32, OverlaySource, u32)> =
        Vec::with_capacity(overlay.sprites.len() + overlay.texts.len() * 8);
    let mut ov: Vec<OverlayInstance> = Vec::with_capacity(overlay.sprites.len());
    for (i, s) in overlay.sprites.iter().enumerate() {
        let mut inst = OverlayInstance {
            position_rotation: [s.position.x, s.position.y, 0.0, s.rotation],
            size_anchor: [s.size.x, s.size.y, s.anchor.x, s.anchor.y],
            uv_rect: s.uv_rect,
            color: s.color,
            clip: clip_rect(overlay, s.clip, &format!("sprite {i}"))?,
            layer: 0.0,
        };
        let source = if let Some(&(array, layer)) = arrays.get(&(i as u32)) {
            inst.layer = layer as f32;
            OverlaySource::Array(array)
        } else {
            if let Some(t) = s.texture
                && t.index() >= texture_count
            {
                return Err(RenderError::InvalidHandle(format!(
                    "overlay sprite {i}: texture {}",
                    t.index()
                )));
            }
            OverlaySource::Sprite(s.texture)
        };
        keyed.push((s.layer, source, ov.len() as u32));
        ov.push(inst);
    }
    let sprites = keyed.len() as u32;
    for (i, text) in overlay.texts.iter().enumerate() {
        let clip = clip_rect(overlay, text.clip, &format!("text {i}"))?;
        let origin = text.position.truncate();
        for g in &text.glyphs {
            let [l, b, r, t] = g.rect;
            if r <= l || t <= b {
                continue;
            }
            let color = g.tier == og_draw::glyphs::GlyphTier::Color;
            let side = sides[g.tier as usize];
            let [ul, ut, ur, ub] = g.uv.map(f32::from);
            // The glyph's top left in y-down em, turned clockwise about
            // the text's origin by its quad's rotation.
            keyed.push((
                text.layer,
                OverlaySource::Glyphs(g.tier, g.page),
                ov.len() as u32,
            ));
            let (sin, cos) = text.rotation.sin_cos();
            let corner = Vec2::new(l, -t) * text.size;
            let corner = Vec2::new(
                corner.x * cos - corner.y * sin,
                corner.x * sin + corner.y * cos,
            );
            ov.push(OverlayInstance {
                position_rotation: [origin.x + corner.x, origin.y + corner.y, 0.0, text.rotation],
                size_anchor: [(r - l) * text.size, (t - b) * text.size, 0.0, 0.0],
                uv_rect: [ul / side, ut / side, ur / side, ub / side],
                // A colour glyph keeps its colours, at the text's alpha.
                color: if color {
                    [1.0, 1.0, 1.0, text.color[3]]
                } else {
                    text.color
                },
                clip,
                layer: 0.0,
            });
        }
    }
    let glyphs = keyed.len() as u32 - sprites;
    og_core::sort::sort_by(&mut keyed, |a, b| (a.0, a.1).cmp(&(b.0, b.1)));
    let mut runs: Vec<OverlayRun> = Vec::new();
    let mut instances = Vec::with_capacity(ov.len());
    let mut ui_at = None;
    for (layer, source, index) in keyed {
        // The paint arena draws between the runs under the UI's layer and
        // those over it: none merges across.
        let over_ui = layer >= 1 << 21 && ui_at.is_none();
        if over_ui {
            ui_at = Some(runs.len());
        }
        instances.push(ov[index as usize]);
        let first = instances.len() as u32 - 1;
        match runs.last_mut() {
            Some(run) if run.source == source && !over_ui => run.count += 1,
            _ => runs.push(OverlayRun {
                source,
                first,
                count: 1,
            }),
        }
    }
    Ok(OverlayFrame {
        instances,
        ui_at: ui_at.unwrap_or(runs.len()),
        runs,
        sprites,
        glyphs,
    })
}

/// The overlay's sprite and MSDF pipelines for one target format.
pub(crate) struct OverlayPipelines {
    pub sprite: Deferred<wgpu::RenderPipeline>,
    pub msdf: Deferred<wgpu::RenderPipeline>,
}

/// The overlay's pipelines and buffers: in the output's format and, for a
/// non-sRGB output the backend can view as sRGB, in that sRGB format.
pub(crate) struct OverlayRenderer {
    pub output: OverlayPipelines,
    pub linear: Option<OverlayPipelines>,
    /// Group 0 (the frame uniform), and the formats of `output` and
    /// `linear`: what the array sprite variant (src/sprite_array.rs) is
    /// made with.
    pub layout: wgpu::BindGroupLayout,
    pub output_format: wgpu::TextureFormat,
    pub linear_format: Option<wgpu::TextureFormat>,
    /// The frame uniform ([`OverlayRenderer::uniform`]) and its group 0.
    pub uniform: wgpu::Buffer,
    pub group: wgpu::BindGroup,
    pub buffer: wgpu::Buffer,
    pub upload: crate::gpu::buffers::RetainedUpload,
    /// The last frame's overlay as built, and what it was built from: an
    /// overlay with the same [`Overlay::key`] at the same target is not
    /// built or uploaded again (`Renderer::draw_frame`).
    pub kept: Option<(KeptOverlay, OverlayFrame)>,
}

/// What an [`OverlayFrame`] was made from beyond its overlay's contents:
/// their key, the target and the texture tables it was made against.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct KeptOverlay {
    pub key: u64,
    pub width: u32,
    pub height: u32,
    pub scale: u32,
    /// The textures' and texture arrays' revisions, hashed: a texture
    /// array that streams in changes what an overlay is built into (its
    /// layers).
    pub revisions: u64,
    pub textures: usize,
}

impl OverlayRenderer {
    /// Makes one of its pipelines no frame used yet, the output's first (Renderer::warm).
    pub(crate) fn warm(&self) -> bool {
        let o = &self.output;
        crate::deferred::warm_one(&[&o.sprite, &o.msdf])
            || self
                .linear
                .as_ref()
                .is_some_and(|l| crate::deferred::warm_one(&[&l.sprite, &l.msdf]))
    }

    pub fn new(
        device: &wgpu::Device,
        output_format: wgpu::TextureFormat,
        linear_format: Option<wgpu::TextureFormat>,
        sprite_layout: &wgpu::BindGroupLayout,
    ) -> OverlayRenderer {
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("overlay"),
            entries: &[wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Uniform,
                    has_dynamic_offset: false,
                    min_binding_size: None,
                },
                count: None,
            }],
        });
        let pl = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("overlay"),
            bind_group_layouts: &[Some(&layout), Some(sprite_layout)],
            immediate_size: 0,
        });
        let module = crate::gpu::shader_module(
            device,
            wgpu::ShaderModuleDescriptor {
                label: Some("overlay"),
                source: wgpu::ShaderSource::Wgsl(overlay_source().into()),
            },
        );
        const BUFFERS: &[Option<wgpu::VertexBufferLayout<'static>>] = &[Some(OVERLAY_LAYOUT)];
        let pipeline = |label: &'static str, fs: &'static str, format: wgpu::TextureFormat| {
            let (pl, module) = (pl.clone(), module.clone());
            Deferred::from_render_desc_lazy(device, move || {
                use std::borrow::Cow;
                crate::deferred::OwnedRenderPipelineDesc {
                    label: Cow::Borrowed(label),
                    layout: Some(pl),
                    vertex_module: module.clone(),
                    vertex_entry: Cow::Borrowed("vs"),
                    vertex_buffers: BUFFERS
                        .iter()
                        .map(|b| {
                            b.clone()
                                .map(crate::deferred::OwnedVertexBufferLayout::from)
                        })
                        .collect(),
                    vertex_overrides: Vec::new(),
                    primitive: Default::default(),
                    depth_stencil: None,
                    multisample: Default::default(),
                    fragment: Some(crate::deferred::OwnedFragmentState {
                        module,
                        entry_point: Cow::Borrowed(fs),
                        overrides: Vec::new(),
                        targets: vec![Some(wgpu::ColorTargetState {
                            format,
                            blend: Some(wgpu::BlendState::ALPHA_BLENDING),
                            write_mask: wgpu::ColorWrites::ALL,
                        })],
                    }),
                    multiview_mask: None,
                }
            })
        };
        let buffer = crate::traffic::create_buffer(
            device,
            &wgpu::BufferDescriptor {
                label: Some("overlay instances"),
                size: OVERLAY_STRIDE * 256,
                usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            },
        );
        let uniform = crate::traffic::create_buffer(
            device,
            &wgpu::BufferDescriptor {
                label: Some("overlay frame"),
                size: 16,
                usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            },
        );
        let group = crate::bind_group(
            device,
            "overlay frame",
            &layout,
            &[uniform.as_entire_binding()],
        );
        let pipelines = |format| OverlayPipelines {
            sprite: pipeline("overlay sprite", "fs", format),
            msdf: pipeline("overlay msdf", "fs_msdf", format),
        };
        OverlayRenderer {
            output: pipelines(output_format),
            linear: linear_format.map(pipelines),
            layout,
            output_format,
            linear_format,
            uniform,
            group,
            buffer,
            upload: Default::default(),
            kept: None,
        }
    }

    /// The uniform (overlay.wgsl's `OverlayFrame`) for `overlay` on an
    /// output of `width`×`height` device pixels: its scale, or (0) the
    /// scale that fits its height to the output, and whether the shader
    /// encodes sRGB.
    pub fn uniform(width: u32, height: u32, overlay: &Overlay, encode: bool) -> [f32; 4] {
        [
            width as f32,
            height as f32,
            Self::scale(height, overlay),
            encode as u32 as f32,
        ]
    }

    /// Device pixels per CSS pixel of `overlay` on an output `height` tall.
    pub fn scale(height: u32, overlay: &Overlay) -> f32 {
        if overlay.scale > 0.0 {
            overlay.scale
        } else if overlay.height > 0.0 {
            height as f32 / overlay.height
        } else {
            1.0
        }
    }
}

impl Renderer {
    /// Draws `runs` into `pass`, through the output's sRGB view's
    /// pipelines when `linear`. Returns the draws.
    pub(crate) fn draw_overlay_runs<'p>(
        &'p self,
        pass: &mut wgpu::RenderPass<'p>,
        runs: &[OverlayRun],
        linear: bool,
    ) -> u32 {
        let pipes = match linear {
            true => self
                .overlay
                .linear
                .as_ref()
                .expect("an sRGB view's pipelines"),
            false => &self.overlay.output,
        };
        pass.set_bind_group(0, &self.overlay.group, &[]);
        let mut draws = 0;
        for run in runs {
            let (pipeline, group) = match run.source {
                OverlaySource::Sprite(t) => (
                    pipes.sprite.get(),
                    match t {
                        None => &self.sprite.white_sprite_group,
                        Some(t) => self.rw.cache.sprite_groups[t.index()]
                            .as_ref()
                            .expect("made before the pass"),
                    },
                ),
                OverlaySource::Glyphs(tier, page) => {
                    let Some(group) = self.paint.glyph_group(tier, page) else {
                        continue;
                    };
                    // A colour page's glyphs are images.
                    let pipeline = if tier == og_draw::glyphs::GlyphTier::Color {
                        pipes.sprite.get()
                    } else {
                        pipes.msdf.get()
                    };
                    (pipeline, group)
                }
                OverlaySource::Array(a) => (
                    self.sprite
                        .sprite_arrays
                        .as_ref()
                        .expect("made before the pass")
                        .overlay(linear)
                        .into(),
                    &self.rw.cache.sprite_array_groups[a.index()]
                        .as_ref()
                        .expect("made before the pass")
                        .0,
                ),
            };
            let Some(pipeline) = pipeline else {
                continue;
            };
            pass.set_pipeline(pipeline);
            pass.set_bind_group(1, group, &[]);
            let start = run.first as u64 * OVERLAY_STRIDE;
            pass.set_vertex_buffer(
                0,
                self.overlay
                    .buffer
                    .slice(start..start + run.count as u64 * OVERLAY_STRIDE),
            );
            pass.draw(0..6, 0..run.count);
            draws += 1;
        }
        draws
    }
}

/// The texture arrays of the array runs (for bind groups made before the pass).
pub(crate) fn run_arrays(frame: &OverlayFrame) -> impl Iterator<Item = TextureArrayHandle> + '_ {
    frame.runs.iter().filter_map(|r| match r.source {
        OverlaySource::Array(a) => Some(a),
        _ => None,
    })
}

/// The texture of a sprite run (for bind groups made before the pass).
pub(crate) fn run_textures(
    frame: &OverlayFrame,
) -> impl Iterator<Item = Option<TextureHandle>> + '_ {
    frame.runs.iter().filter_map(|r| match r.source {
        OverlaySource::Sprite(t) => Some(t),
        _ => None,
    })
}

/// The overlay's module: the UI's common code, then overlay.wgsl
/// (`crate::shaders` validates it).
pub(crate) fn overlay_source() -> String {
    format!(
        "{}{}{}",
        crate::LIBRARY_WGSL,
        crate::ui::UI_COMMON_WGSL,
        OVERLAY_WGSL
    )
}

const OVERLAY_WGSL: &str = wgsl!("overlay.wgsl");
