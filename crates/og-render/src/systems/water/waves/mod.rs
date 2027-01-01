//! The wave composer: every body's waves, as its vertices move and as its
//! pixels see them (`shaders/water_waves.wgsl`).
//!
//! - A sea's Gerstner waves are `og_env::ocean::Ocean::of`'s for its
//!   state: the very waves the tick floats bodies on, uploaded with their
//!   phases at the frame's origin (in f64) and shoaled by its seabed in the
//!   shaders as the tick shoals them, the shore trains and their swash
//!   included.
//! - A wave field ([`field`]) is one spectrum's cascades: a sea's waves
//!   shorter than its Gerstner waves (one field per distinct sea state in
//!   view, the nearest [`MAX_SEA_FIELDS`]), or the inland field every lake
//!   and river shares (the wind's, over a short fetch). Its spectrum is
//!   built on the CPU when it changes ([`spectrum`]); each frame it is
//!   evolved and transformed (Tessendorf 2001) on the GPU ([`fft`]), or on
//!   the CPU at 64 texels a cascade without compute ([`fft_cpu`]). Its
//!   first `fft_displace` cascades move the vertices, at most
//!   `og_env::ocean::DETAIL_HEIGHT` up or down; all of them shade.
//! - A sea and a rectangular lake are drawn as the clipmap about the eye
//!   ([`clipmap`]), clamped to the lake's or a bounded sea's rectangle;
//!   with compute their grid points are displaced once a frame ([`fill`]),
//!   else the vertices sum their waves themselves.
//!
//! Render only for what is finer than the Gerstner waves: the tick never
//! reads a field. The passes here are compute with their own bind groups;
//! the bodies' own bindings read [`BodyWaves`].

mod block;
mod clipmap;
mod fft;
mod fft_cpu;
mod field;
mod fill;
mod impact;
mod spectrum;
mod spray;

use block::ShoaledOcean;
pub(crate) use block::WavesGpu;

use super::body::{LakeOutline, WaterBody, WaterForm};
use super::quality::WaterQuality;
use block::{MAX_CASCADES, MAX_LEVELS};
use clipmap::{ClipGrid, ClipIndices, Rect};
use field::{Field, FieldKey};
use fill::{FillBody, FillGpu, FillJob, FillPass};
use glam::Vec2;
use og_env::ocean::{Ocean, SeaState};
use std::ops::Range;

/// The most sea fields a frame keeps: its nearest distinct sea states'.
pub(crate) const MAX_SEA_FIELDS: usize = 4;

/// Frames a field no body used is kept for (a body that leaves the view a
/// moment finds its field again).
const KEEP_FRAMES: u64 = 120;

/// What [`WaveSystem::prepare`] reads of a frame.
pub(crate) struct WaveFrame<'a> {
    pub bodies: &'a [WaterBody],
    /// Each body's seabed texture as its form map holds it (rgba32float:
    /// depth, distance to the waterline, its gradient; `og_env::shore`), or
    /// `None` (a body without one). The clipmap's fill shoals the waves by
    /// it as the surface's `shore_at` does.
    pub seabeds: &'a [Option<&'a wgpu::TextureView>],
    /// The world's wind (og.Wind): the inland field's.
    pub wind: Option<&'a crate::Wind>,
    pub quality: WaterQuality,
    /// The tick's time (s): the waves' clock.
    pub seconds: f64,
    /// The frame's step (s): the vertices' earlier position.
    pub dt: f32,
    /// Where the frame's origin lies in the absolute world.
    pub origin: glam::DVec3,
    /// The eye (frame coordinates).
    pub eye: glam::Vec3,
    /// The camera's far plane (m): a sea drawn to the horizon is drawn
    /// inside it (water_surface.wgsl `sea_in_reach`).
    pub far: f32,
}

/// A body's waves this frame: its block, its field (`water_waves`,
/// group 1 binding 1) and, drawn as the clipmap, its draw.
pub(crate) struct BodyWaves {
    pub gpu: WavesGpu,
    pub field: wgpu::TextureView,
    pub clip: Option<ClipDraw>,
}

/// A clipmap body's draw: its displaced grid (`clip_grid`, group 1
/// binding 11, rgba32float read with textureLoad; a one-texel placeholder
/// without compute) and the ranges of the shared index list (u32) it draws
/// with `vs_clip`, one indexed draw each, no vertex buffer.
pub(crate) struct ClipDraw {
    pub grid: wgpu::TextureView,
    pub indices: wgpu::Buffer,
    pub ranges: Vec<Range<u32>>,
}

/// See the module documentation.
pub(crate) struct WaveSystem {
    compute: bool,
    passes: Option<fft::FftPasses>,
    fill: Option<FillPass>,
    fields: Vec<Field>,
    /// The sea states' Gerstner waves and what a seabed leaves of them, with
    /// the frame each was last used in.
    oceans: Vec<(SeaState, Option<ShoaledOcean>, u64)>,
    spray: spray::Spray,
    impacts: impact::Impacts,
    indices: Option<ClipIndices>,
    /// Per body, its displaced grid (with compute).
    grids: Vec<Option<ClipGrid>>,
    jobs: Vec<FillJob>,
    /// A field of no waves, a grid of none and no seabed.
    calm: wgpu::TextureView,
    no_grid: wgpu::TextureView,
    pub(super) no_seabed: wgpu::TextureView,
    sampler: wgpu::Sampler,
    /// Per body of the last frame: its field and its block.
    bodies: Vec<(Option<usize>, WavesGpu)>,
    frame: u64,
    /// The fields' texels across and cascades.
    shape: (u32, u32),
}

fn placeholder(
    device: &wgpu::Device,
    format: wgpu::TextureFormat,
    array: bool,
) -> wgpu::TextureView {
    let dimension = if array {
        wgpu::TextureViewDimension::D2Array
    } else {
        wgpu::TextureViewDimension::D2
    };
    device
        .create_texture(&wgpu::TextureDescriptor {
            label: Some("water waves placeholder"),
            size: wgpu::Extent3d {
                width: 1,
                height: 1,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format,
            usage: wgpu::TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
            texture_binding_view_dimension: Some(dimension),
        })
        .create_view(&wgpu::TextureViewDescriptor {
            label: Some("water waves placeholder"),
            dimension: Some(dimension),
            ..Default::default()
        })
}

impl WaveSystem {
    /// The composer of a device with compute or without.
    pub fn new(device: &wgpu::Device, compute: bool) -> Self {
        WaveSystem {
            compute,
            passes: None,
            fill: compute.then(|| FillPass::new(device)),
            fields: Vec::new(),
            oceans: Vec::new(),
            spray: spray::Spray::default(),
            impacts: impact::Impacts::default(),
            indices: None,
            grids: Vec::new(),
            jobs: Vec::new(),
            calm: placeholder(device, wgpu::TextureFormat::Rgba16Float, true),
            no_grid: placeholder(device, wgpu::TextureFormat::Rgba32Float, true),
            no_seabed: placeholder(device, wgpu::TextureFormat::Rgba32Float, false),
            sampler: device.create_sampler(&wgpu::SamplerDescriptor {
                label: Some("water waves"),
                address_mode_u: wgpu::AddressMode::Repeat,
                address_mode_v: wgpu::AddressMode::Repeat,
                mag_filter: wgpu::FilterMode::Linear,
                min_filter: wgpu::FilterMode::Linear,
                mipmap_filter: wgpu::MipmapFilterMode::Linear,
                ..Default::default()
            }),
            bodies: Vec::new(),
            frame: 0,
            shape: (0, 0),
        }
    }

    fn ensure_passes(&mut self, device: &wgpu::Device, texels: u32) {
        if self.compute && self.passes.as_ref().is_none_or(|p| p.texels() != texels) {
            self.passes = Some(fft::FftPasses::new(device, texels));
        }
    }

    pub fn ahead(&mut self, device: &wgpu::Device, texels: u32, clip: bool) -> bool {
        self.ensure_passes(device, texels);
        self.passes.as_ref().is_none_or(fft::FftPasses::ahead)
            & (!clip || self.fill.as_ref().is_none_or(|f| f.pipeline.ahead()))
    }

    /// The frame's fields (each visible sea's, one per distinct state, the
    /// nearest [`MAX_SEA_FIELDS`]; the inland field with a lake or a river)
    /// brought to its time, the clipmap's indices to its eye, and each
    /// body's waves, in the order of `frame.bodies`.
    pub fn prepare(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        frame: &WaveFrame<'_>,
    ) -> Vec<BodyWaves> {
        self.frame += 1;
        let q = frame.quality;
        let count = q.fft_cascades.clamp(1, MAX_CASCADES as u32);
        let texels = if self.compute {
            q.fft_size
        } else {
            fft_cpu::CPU_TEXELS.min(q.fft_size)
        };
        if self.shape != (texels, count) {
            self.fields.clear();
            self.shape = (texels, count);
        }
        self.ensure_passes(device, texels);
        let keys = self.keys(frame);
        let phase = (frame.seconds / spectrum::FOLD).rem_euclid(1.0);
        let slots: Vec<Option<usize>> = keys
            .iter()
            .map(|k| k.map(|k| self.field_slot(device, queue, k, texels, count, phase)))
            .collect();
        let now = self.frame;
        self.fields.retain(|f| f.used + KEEP_FRAMES > now);
        // (Retaining may move a field: look the slots up again by key.)
        let slots: Vec<Option<usize>> = slots
            .iter()
            .zip(&keys)
            .map(|(s, k)| s.and(k.and_then(|k| self.fields.iter().position(|f| f.key == k))))
            .collect();
        let centres = self.clipmap(device, queue, frame);
        let oceans: Vec<Option<ShoaledOcean>> = frame
            .bodies
            .iter()
            .map(|b| match &b.form {
                WaterForm::Sea(s) => self.ocean(&s.state),
                _ => None,
            })
            .collect();
        let mut out = Vec::with_capacity(frame.bodies.len());
        let mut fills: Vec<(usize, FillGpu, Range<u32>)> = Vec::new();
        self.bodies.clear();
        for (i, body) in frame.bodies.iter().enumerate() {
            let field = slots[i].map(|s| &self.fields[s]);
            let mut g = block::body_block(frame, body, field, oceans[i].as_ref());
            let mut clip = None;
            if let (Some(centres), Some(rect)) = (&centres, clip_rect(body)) {
                let indices = self.indices.as_ref().expect("made with the centres");
                let (levels, ranges) = match rect {
                    Some(r) => indices.clamped(centres, &r),
                    None => (0..indices.levels, indices.all()),
                };
                g.head[2] = q.fft_displace.min(g.head[1] as u32) as f32;
                g.clip = [
                    indices.levels as f32,
                    indices.cells as f32,
                    if rect.is_none() {
                        frame.far * 0.95
                    } else {
                        0.0
                    },
                    f32::from(u8::from(self.compute)),
                ];
                for (row, c) in g.levels.iter_mut().zip(centres) {
                    *row = *c;
                }
                if let Some(r) = rect {
                    g.rect = [r.centre.x, r.centre.y, r.half.x, r.half.y];
                    g.rect_axis = [r.axis.x, r.axis.y, 1.0, 0.0];
                }
                if self.compute && !levels.is_empty() {
                    fills.push((i, fill::fill_block(frame, i, body, g, levels.start), levels));
                }
                clip = Some(ClipDraw {
                    grid: self.no_grid.clone(),
                    indices: indices.buffer.clone(),
                    ranges,
                });
            }
            out.push(BodyWaves {
                gpu: g,
                field: field.map_or(&self.calm, |f| &f.view).clone(),
                clip,
            });
            self.bodies.push((slots[i], g));
        }
        self.fills(device, queue, frame, &slots, &fills, &mut out);
        out
    }

    /// Records the frame's compute: the fields' transforms and mips, then
    /// the clipmap's fills. Nothing without compute.
    pub fn encode(&mut self, encoder: &mut crate::Encoder) {
        for f in &mut self.fields {
            f.encode(self.passes.as_ref(), encoder);
        }
        if let Some(fill) = &self.fill {
            fill.encode(encoder, &self.jobs);
        }
        self.jobs.clear();
    }

    /// Body `body`'s field and block of the last frame (what the foam's
    /// step and the caustics read of the sea they follow); the field is a
    /// calm placeholder for a body with none.
    pub fn field(&self, body: usize) -> Option<(&wgpu::TextureView, WavesGpu)> {
        let (slot, g) = self.bodies.get(body)?;
        Some((slot.map_or(&self.calm, |s| &self.fields[s].view), *g))
    }

    /// The variance of the Jacobian that field gives a surface read over each
    /// of the foam's [`TEXELS`](super::foam::TEXELS).
    pub fn held(&self, body: usize) -> [f32; super::foam::TEXELS.len()] {
        let slot = self.bodies.get(body).and_then(|(slot, _)| *slot);
        slot.map_or(Default::default(), |s| {
            self.fields[s].held.map(|h| h as f32)
        })
    }

    /// Each body's field: a sea's state among the nearest
    /// [`MAX_SEA_FIELDS`] distinct ones in view, the inland field for a
    /// lake or a river.
    fn keys(&self, frame: &WaveFrame<'_>) -> Vec<Option<FieldKey>> {
        let eye = Vec2::new(frame.eye.x, frame.eye.z);
        let mut seas: Vec<(SeaState, f32)> = Vec::new();
        for body in frame.bodies {
            if let WaterForm::Sea(sea) = &body.form {
                let near = clip_rect(body).flatten().map_or(0.0, |r| r.distance(eye));
                match seas.iter_mut().find(|(s, _)| *s == sea.state) {
                    Some((_, d)) => *d = d.min(near),
                    None => seas.push((sea.state, near)),
                }
            }
        }
        seas.sort_by(|a, b| a.1.total_cmp(&b.1));
        seas.truncate(MAX_SEA_FIELDS);
        let inland = FieldKey::inland(frame.wind);
        frame
            .bodies
            .iter()
            .map(|body| match &body.form {
                WaterForm::Sea(sea) => seas
                    .iter()
                    .any(|(s, _)| *s == sea.state)
                    .then_some(FieldKey::Sea(sea.state)),
                WaterForm::Lake(_) | WaterForm::River(_) => Some(inland),
            })
            .collect()
    }

    /// The slot of the field of `key`, made (in place of one no body uses
    /// this frame) if there is none, brought to `phase`.
    fn field_slot(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        key: FieldKey,
        texels: u32,
        count: u32,
        phase: f64,
    ) -> usize {
        let slot = match self.fields.iter().position(|f| f.key == key) {
            Some(s) => s,
            None => {
                let made = Field::new(device, queue, key, texels, count, self.passes.as_ref());
                match self.fields.iter().position(|f| f.used < self.frame) {
                    Some(s) => {
                        self.fields[s] = made;
                        s
                    }
                    None => {
                        self.fields.push(made);
                        self.fields.len() - 1
                    }
                }
            }
        };
        let f = &mut self.fields[slot];
        f.used = self.frame;
        f.advance(queue, phase);
        slot
    }

    /// The Gerstner waves of sea `state` and what a seabed leaves of them.
    fn ocean(&mut self, state: &SeaState) -> Option<ShoaledOcean> {
        let frame = self.frame;
        if let Some(o) = self.oceans.iter_mut().find(|o| o.0 == *state) {
            o.2 = frame;
            return o.1;
        }
        self.oceans.retain(|o| o.2 + KEEP_FRAMES > frame);
        let o = Ocean::of(state).map(|o| (o, block::shoal_rows(&o)));
        self.oceans.push((*state, o, frame));
        o
    }

    /// The clipmap's levels this frame and its indices brought to them, if
    /// a body is drawn as the clipmap.
    fn clipmap(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        frame: &WaveFrame<'_>,
    ) -> Option<Vec<[f32; 4]>> {
        if !frame.bodies.iter().any(|b| clip_rect(b).is_some()) {
            return None;
        }
        let cells = (frame.quality.clip_cells / 4 * 4).max(16);
        let levels = frame.quality.clip_levels.clamp(1, MAX_LEVELS as u32);
        if self
            .indices
            .as_ref()
            .is_none_or(|i| (i.cells, i.levels) != (cells, levels))
        {
            self.indices = Some(ClipIndices::new(device, queue, cells, levels));
            self.grids.clear();
        }
        let centres = clipmap::levels(frame.eye, frame.origin, cells, levels);
        self.indices
            .as_mut()
            .expect("made above")
            .update(queue, &centres);
        Some(centres)
    }

    /// Makes the frame's fills of `fills` (body, block, levels) and points
    /// their bodies' draws in `out` at their grids.
    fn fills(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        frame: &WaveFrame<'_>,
        slots: &[Option<usize>],
        fills: &[(usize, FillGpu, Range<u32>)],
        out: &mut [BodyWaves],
    ) {
        let Some(indices) = &self.indices else {
            return;
        };
        let (cells, levels) = (indices.cells, indices.levels);
        if self.grids.len() < frame.bodies.len() {
            self.grids.resize_with(frame.bodies.len(), || None);
        }
        for (i, _, _) in fills {
            if self.grids[*i]
                .as_ref()
                .is_none_or(|g| (g.cells, g.levels) != (cells, levels))
            {
                self.grids[*i] = Some(ClipGrid::new(device, cells, levels));
            }
        }
        let bodies: Vec<FillBody<'_>> = fills
            .iter()
            .map(|(i, block, levels)| FillBody {
                block: *block,
                field: slots[*i].map_or(&self.calm, |s| &self.fields[s].view),
                seabed: frame
                    .seabeds
                    .get(*i)
                    .copied()
                    .flatten()
                    .unwrap_or(&self.no_seabed),
                grid: &self.grids[*i].as_ref().expect("made above").view,
                levels: levels.clone(),
                cells,
            })
            .collect();
        if let Some(fill) = self.fill.as_mut() {
            self.jobs = fill.prepare(device, queue, &bodies, &self.sampler);
        }
        for (i, _, _) in fills {
            if let Some(clip) = out[*i].clip.as_mut() {
                clip.grid = self.grids[*i].as_ref().expect("made above").view.clone();
            }
        }
    }
}

/// How body `body` is drawn as the clipmap: `Some(None)` endless (a sea to
/// the horizon), `Some(Some(rect))` clamped to a rectangle (a bounded sea, a
/// rectangular lake), `None` not as the clipmap (a river, a lake's outline
/// mesh).
fn clip_rect(body: &WaterBody) -> Option<Option<Rect>> {
    match &body.form {
        WaterForm::Sea(s) if s.endless => Some(None),
        WaterForm::Sea(s) => Some(Some(Rect::of(&body.transform, s.size))),
        WaterForm::Lake(l) => match l.outline {
            LakeOutline::Rect(size) => Some(Some(Rect::of(&body.transform, size))),
            LakeOutline::Mesh { .. } => None,
        },
        WaterForm::River(_) => None,
    }
}

/// The significant height (m) of `body`'s waves under the world's `wind`:
/// a sea's for its state, a lake's the inland field's as far as it is open
/// to the wind; none for a river (its surface is its current's).
pub(crate) fn significant_height(body: &WaterBody, wind: Option<&crate::Wind>) -> f32 {
    match &body.form {
        WaterForm::Sea(s) => og_env::ocean::SeaSpectrum::of(&s.state).significant_height(),
        WaterForm::Lake(l) => {
            og_env::ocean::SeaSpectrum::of(&FieldKey::inland(wind).state()).significant_height()
                * l.exposure.clamp(0.0, 1.0)
        }
        WaterForm::River(_) => 0.0,
    }
}

/// The composer's own modules for [`crate::shader_sources`]: its compute
/// passes (its parts of the surface's module are in `super::pipelines`).
pub(crate) fn shader_sources(add: &mut dyn FnMut(&str, String)) {
    add("water fft", fft::fft_source(256));
    add("water fft mips", fft::MIPS_WGSL.to_string());
    add("water clip fill", fill::FILL_WGSL.to_string());
}
