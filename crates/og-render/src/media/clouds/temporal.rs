//! The cloud target's history (Schneider 2015, the temporal upsampling of
//! the Horizon Zero Dawn clouds): which texel of each two by two a frame
//! marches, the last frame's clouds reprojected by each layer's own wind,
//! and what breaks the history.

use super::block::CloudDrift;
use super::kinds::{CirrusForm, CloudForm};
use super::layers::{CloudLayer, Clouds};
use super::low::low_size;
use glam::Vec3;

/// sky.wgsl `CloudsTemporal`.
#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct TemporalUniform {
    prev_view_proj: [[f32; 4]; 4],
    size: [f32; 4],
    mode: [f32; 4],
    /// Each layer's (low, middle, high) previous-frame displacement of a
    /// cloud feature in frame space (`origin_delta - wind_delta`); w: 1
    /// when valid.
    shift: [[f32; 4]; 3],
}

/// The texel of each two by two that the frame of `phase` marches: the four in turn, each across from the last.
fn block_offset(phase: u64) -> [f32; 2] {
    [[0.0, 0.0], [1.0, 1.0], [1.0, 0.0], [0.0, 1.0]][(phase % 4) as usize]
}

/// How far the frame of `phase` moves the march's dither, in texels along
/// the diagonal.
fn dither_turn(phase: u64) -> f32 {
    const RANGE_PER_TEXEL: f64 = 52.982_918_9 * (0.067_110_56 + 0.005_837_15);
    let ordered = [0.0, 0.5, 0.25, 0.75][(phase % 4) as usize];
    let again = ((phase / 4) % 64) as f64 * 0.618_033_988_75;
    ((ordered + again).fract() / RANGE_PER_TEXEL) as f32
}

/// Snapshot of cloud lighting/shape parameters to detect discontinuous jumps
/// that must invalidate temporal history (seed or forms changed, a cover or a
/// height jumped, a lightning flash's onset, a sun jump). The clouds' life
/// is continuous and keeps the history.
#[derive(Clone, Copy, PartialEq)]
struct CloudTemporalKey {
    forms: [CloudForm; 4],
    high: [CirrusForm; 2],
    seed: u32,
    flash_on: bool,
    /// Each layer's (low, middle, high) cover, density, base and
    /// mean height.
    layers: [[f32; 4]; 3],
    mixes: [f32; 3],
    weather: [f32; 4],
    color: Vec3,
    lifetime: f32,
    scale: f32,
    sun_dir: Vec3,
}

impl CloudTemporalKey {
    fn of(c: &Clouds, sun_dir: Vec3) -> Self {
        let layer = |l: &CloudLayer| {
            let (share, room) = (l.second(), l.thickness.max(1.0));
            let height = l.form.top(room) * (1.0 - share) + l.mix_form.top(room) * share;
            [l.coverage, l.density, l.base, height]
        };
        Self {
            forms: [c.low.form, c.low.mix_form, c.middle.form, c.middle.mix_form],
            high: [c.high.form, c.high.mix_form],
            seed: c.seed,
            flash_on: c.flash.w > 0.0,
            layers: [
                layer(&c.low),
                layer(&c.middle),
                [c.high.coverage, c.high.opacity, c.high.altitude, 0.0],
            ],
            mixes: [c.low.mix, c.middle.mix, c.high.mix],
            weather: [c.low.rain, c.middle.rain, c.low.shear, c.middle.shear],
            color: c.color,
            lifetime: c.lifetime,
            scale: c.scale,
            sun_dir: sun_dir.normalize_or(Vec3::Y),
        }
    }

    /// Volumetric layer `l`'s two forms and the second's share.
    fn kinds(&self, l: usize) -> (&[CloudForm], f32) {
        (&self.forms[2 * l..2 * l + 2], self.mixes[l])
    }

    fn continuous(&self, prev: &Self) -> bool {
        let near = |a: &[f32; 4], b: &[f32; 4]| {
            (a[0] - b[0]).abs() <= 0.06
                && (a[1] - b[1]).abs() <= 0.02
                && (a[2] - b[2]).abs() <= 100.0
                && (a[3] - b[3]).abs() <= 200.0
        };
        [0, 1].iter().all(|&l| turned(self.kinds(l), prev.kinds(l)))
            && self.high == prev.high
            && self.seed == prev.seed
            && self.flash_on == prev.flash_on
            && self.lifetime == prev.lifetime
            && (self.color - prev.color).abs().max_element() <= 0.06
            && self
                .weather
                .iter()
                .zip(prev.weather)
                .all(|(a, b)| (a - b).abs() <= 0.06)
            && self
                .layers
                .iter()
                .zip(&prev.layers)
                .all(|(a, b)| near(a, b))
            && (self.mixes[2] - prev.mixes[2]).abs() <= 0.06
            && (self.scale - prev.scale).abs() <= self.scale.max(500.0) * 0.1
            && self.sun_dir.dot(prev.sun_dir) >= 0.985
    }
}

/// Whether a layer's clouds in `now` are `prev`'s a frame on: its forms
/// where they are any of it, and the second's share; or its second form, all
/// of it, become the first ([`Clouds::storm`]).
fn turned((now, share): (&[CloudForm], f32), (prev, was): (&[CloudForm], f32)) -> bool {
    let near = |a: &CloudForm, b: &CloudForm| a.apart(b) <= 1.0;
    let none = |a: f32, b: f32| a.max(b) <= 0.06;
    ((share - was).abs() <= 0.06
        && (none(1.0 - share, 1.0 - was) || near(&now[0], &prev[0]))
        && (none(share, was) || near(&now[1], &prev[1])))
        || (none(1.0 - was, share) && near(&now[0], &prev[1]))
}

/// Previous frame's temporal state for cloud reprojection.
#[derive(Clone, Copy)]
struct DrawnTemporal {
    phase: u64,
    /// How many frames in a row have reprojected the history before this one.
    reprojected: u32,
    view_proj: glam::Mat4,
    origin: Vec3,
    seconds: f64,
    drift: CloudDrift,
    key: CloudTemporalKey,
}

/// The cloud target's history (Schneider 2015, the temporal upsampling of the Horizon Zero Dawn clouds): the last
/// frame's resolved clouds and depths, the raster view-projection and world state that frame marched with, and
/// the uniform that tells this frame's march and resolve which texel of each two by two it marches.
pub(crate) struct CloudsTemporal {
    /// Group 2 of the march with a prepass (its view depth at 1) and of the resolve.
    depth: wgpu::BindGroupLayout,
    pub resolve: wgpu::BindGroupLayout,
    pub uniform: wgpu::Buffer,
    pub march_group: wgpu::BindGroup,
    /// The step of a march without a history (a mirror's), and its group.
    pub still: wgpu::Buffer,
    pub still_group: wgpu::BindGroup,
    /// What gathers the view depth.
    nearest: wgpu::Sampler,
    pub depth_cache: std::cell::RefCell<crate::gpu::bind_cache::SingleBindCache<wgpu::TextureView>>,
    #[allow(clippy::type_complexity)]
    pub resolve_cache: std::cell::RefCell<
        crate::gpu::bind_cache::SingleBindCache<(
            wgpu::TextureView,
            wgpu::TextureView,
            wgpu::TextureView,
            wgpu::TextureView,
        )>,
    >,
    history: Option<(wgpu::Texture, wgpu::TextureView)>,
    history_depth: Option<(wgpu::Texture, wgpu::TextureView)>,
    /// The cloud depth's format ([`cloud_depth_format`]).
    depth_format: wgpu::TextureFormat,
    /// Committed temporal state from the last frame that actually encoded the cloud pass.
    drawn: std::cell::Cell<Option<DrawnTemporal>>,
    /// Prepared temporal state awaiting commit once `CloudsPass::encode` records draw+copy.
    pending: std::cell::Cell<Option<DrawnTemporal>>,
    /// This frame marches one texel in four and resolves ([`CloudsTemporal::prepare`]).
    pub reproject: bool,
}

/// [`CloudsTemporal::save`]: the history's copy and the frame that wrote it.
pub(crate) struct CloudsSave {
    copy: crate::gpu::copy::GpuCopy,
    drawn: Option<DrawnTemporal>,
}

impl CloudsSave {
    pub(crate) fn bytes(&self) -> u64 {
        self.copy.bytes()
    }
}

impl CloudsTemporal {
    pub(crate) fn new(
        device: &wgpu::Device,
        march: wgpu::BindGroupLayout,
        depth: wgpu::BindGroupLayout,
        resolve: wgpu::BindGroupLayout,
        depth_format: wgpu::TextureFormat,
    ) -> CloudsTemporal {
        // Zeroed as made: every texel marched, dithered, which is the still step for good.
        let step = |label| {
            let uniform = crate::traffic::create_buffer(
                device,
                &wgpu::BufferDescriptor {
                    label: Some(label),
                    size: std::mem::size_of::<TemporalUniform>() as u64,
                    usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                    mapped_at_creation: false,
                },
            );
            let group = device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("clouds low march"),
                layout: &march,
                entries: &[wgpu::BindGroupEntry {
                    binding: 2,
                    resource: uniform.as_entire_binding(),
                }],
            });
            (uniform, group)
        };
        let (uniform, march_group) = step("clouds temporal");
        let (still, still_group) = step("clouds still");
        CloudsTemporal {
            depth,
            resolve,
            uniform,
            march_group,
            still,
            still_group,
            nearest: device.create_sampler(&wgpu::SamplerDescriptor {
                label: Some("clouds depth"),
                ..Default::default()
            }),
            depth_cache: Default::default(),
            resolve_cache: Default::default(),
            history: None,
            history_depth: None,
            depth_format,
            drawn: std::cell::Cell::new(None),
            pending: std::cell::Cell::new(None),
            reproject: false,
        }
    }

    /// Group 2 of a march of `step` (`uniform` or `still`) under the view depth `view`.
    pub(crate) fn depth_group(
        &self,
        device: &wgpu::Device,
        view: &wgpu::TextureView,
        step: &wgpu::Buffer,
    ) -> wgpu::BindGroup {
        device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("clouds low depth"),
            layout: &self.depth,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::TextureView(view),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: step.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 8,
                    resource: wgpu::BindingResource::Sampler(&self.nearest),
                },
            ],
        })
    }

    /// Writes the step of the frame of `phase` at `frame_size` (its cloud
    /// texel `texel` pixels each way), using the same jittered `view_proj`
    /// that generated the rays through the stored texels,
    /// plus `origin`, `seconds`, `clouds`, their `drift`, and `sun_dir` to account for camera
    /// translation, world-origin shifts, wind drift, and discontinuous jumps.
    /// Does not commit `drawn` until [`CloudsTemporal::commit`] is called after
    /// the cloud pass actually encodes (preventing reprojection against black
    /// history while deferred pipelines compile).
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn prepare(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        frame_size: (u32, u32),
        texel: u32,
        phase: u64,
        view_proj: glam::Mat4,
        origin: Vec3,
        seconds: f64,
        clouds: &Clouds,
        drift: CloudDrift,
        sun_dir: Vec3,
        cut: bool,
    ) {
        let (w, h) = low_size(frame_size.0, frame_size.1, texel);
        if self
            .history
            .as_ref()
            .is_none_or(|(t, _)| (t.width(), t.height()) != (w, h))
        {
            let make = |label, format| {
                let texture = device.create_texture(&wgpu::TextureDescriptor {
                    label: Some(label),
                    size: wgpu::Extent3d {
                        width: w,
                        height: h,
                        depth_or_array_layers: 1,
                    },
                    mip_level_count: 1,
                    sample_count: 1,
                    dimension: wgpu::TextureDimension::D2,
                    format,
                    usage: wgpu::TextureUsages::TEXTURE_BINDING
                        | wgpu::TextureUsages::COPY_SRC
                        | wgpu::TextureUsages::COPY_DST,
                    view_formats: &[],
                    texture_binding_view_dimension: None,
                });
                let view = texture.create_view(&Default::default());
                (texture, view)
            };
            self.history = Some(make("clouds history", crate::HDR_FORMAT));
            self.history_depth = Some(make("clouds history depth", self.depth_format));
            self.drawn.set(None);
            self.pending.set(None);
        }
        let key = CloudTemporalKey::of(clouds, sun_dir);
        let previous = self.drawn.get().filter(|prev| {
            prev.phase + 1 == phase
                && !cut
                && (seconds - prev.seconds).abs() <= 1.0
                && key.continuous(&prev.key)
        });
        self.reproject = previous.is_some();
        let reprojected = previous.map_or(0, |prev| prev.reprojected.saturating_add(1));
        let [x, y] = block_offset(phase);
        // In an accelerated sunrise the light can cross a solar radius in
        // one frame. The old cloud colour then belongs to a different sky.
        let light_change = previous.map_or(0.0, |prev| {
            if key.flash_on {
                1.0
            } else {
                (key.sun_dir.distance(prev.key.sun_dir) / 0.27_f32.to_radians()).min(1.0)
            }
        });
        let shift = std::array::from_fn(|i| match previous {
            Some(prev) => {
                let gone = drift.since(&prev.drift)[i];
                let wind_delta = Vec3::new(gone.x, 0.0, gone.y);
                let delta = (origin - prev.origin) - wind_delta;
                [delta.x, delta.y, delta.z, 1.0]
            }
            None => [0.0; 4],
        });
        let u = TemporalUniform {
            prev_view_proj: previous
                .map_or(view_proj, |p| p.view_proj)
                .to_cols_array_2d(),
            size: [w as f32, h as f32, x, y],
            mode: [
                f32::from(u8::from(self.reproject)),
                if self.reproject {
                    dither_turn(phase)
                } else {
                    0.0
                },
                reprojected as f32,
                light_change,
            ],
            shift,
        };
        crate::traffic::write_buffer(queue, &self.uniform, 0, bytemuck::bytes_of(&u));
        self.pending.set(Some(DrawnTemporal {
            phase,
            reprojected,
            view_proj,
            origin,
            seconds,
            drift,
            key,
        }));
    }

    /// Commits the prepared temporal state once the cloud pass has actually
    /// encoded and copied this frame's cloud color & depth into history.
    pub(crate) fn commit(&self) {
        if let Some(p) = self.pending.take() {
            self.drawn.set(Some(p));
        }
    }

    /// The history: what the resolve reads, and what this frame's cloud target is copied into after it.
    pub(crate) fn history(&self) -> &(wgpu::Texture, wgpu::TextureView) {
        self.history.as_ref().expect("CloudsTemporal::prepare")
    }

    /// The history depth: what the resolve reads for truncation continuity, and what `clouds.depth` copies into.
    pub(crate) fn history_depth(&self) -> &(wgpu::Texture, wgpu::TextureView) {
        self.history_depth
            .as_ref()
            .expect("CloudsTemporal::prepare")
    }

    /// Forgets the history (a resize, a new scene, a readback).
    pub(crate) fn reset(&mut self) {
        self.drawn.set(None);
        self.pending.set(None);
    }

    /// The history copied for a presentation checkpoint; `None` before a frame had clouds.
    pub(crate) fn save(
        &self,
        device: &wgpu::Device,
        encoder: &mut wgpu::CommandEncoder,
    ) -> Option<CloudsSave> {
        let (texture, _) = self.history.as_ref()?;
        let (depth, _) = self.history_depth.as_ref()?;
        Some(CloudsSave {
            copy: crate::gpu::copy::GpuCopy::of(device, encoder, &[texture, depth], &[]),
            drawn: self.drawn.get(),
        })
    }

    /// Brings back [`CloudsTemporal::save`]'s history; true when it came back or neither had one (it starts afresh
    /// otherwise).
    pub(crate) fn restore(
        &mut self,
        encoder: &mut wgpu::CommandEncoder,
        saved: Option<&CloudsSave>,
    ) -> bool {
        self.drawn.set(None);
        self.pending.set(None);
        match (saved, &self.history, &self.history_depth) {
            (None, _, _) => true,
            (Some(s), Some((texture, _)), Some((depth, _))) => {
                let back = s.copy.back(encoder, &[texture, depth], &[]);
                if back {
                    self.drawn.set(s.drawn);
                }
                back
            }
            (Some(_), _, _) => false,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::kinds::CloudKind;
    use super::*;

    #[test]
    fn a_weather_that_turns_the_clouds_keeps_their_history() {
        let follows = |from: &Clouds, to: &Clouds| {
            let key = |c| CloudTemporalKey::of(c, Vec3::Y);
            key(to).continuous(&key(from))
        };
        // A rain's closed deck, before a storm's first towers and with them.
        let mut deck = Clouds::default();
        deck.low.mix_form = CloudKind::Nimbostratus.form();
        deck.low.mix = 1.0;
        deck.low.coverage = 1.0;
        let mut storm = deck;
        storm.storm(0.005, &CloudKind::Cumulonimbus.form());
        assert!(follows(&deck, &storm));
        // One deck turning into another, over the middle of its way, where
        // the billows are gone and come back finer.
        let to = CloudKind::Stratocumulus.form();
        let turning = |share| {
            let mut c = deck;
            c.low.mix_form = deck.low.mix_form.turned(&to, share);
            c
        };
        assert!(follows(&turning(0.497), &turning(0.503)));
        assert!(!follows(&deck, &turning(1.0)));
    }
}
