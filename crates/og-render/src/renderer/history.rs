//! The frame history the display carries from one frame to the next, kept
//! with a world snapshot (presentation checkpoints):
//! TAA's, SMAA T2x's and FSR's histories, screen-space GI's copy of the lit
//! image, probe GI's estimator and records, the reflections' accumulation
//! and the clouds' history, the previous camera, clock, wind and sway
//! (motion vectors), the temporal phase (the jitter, the shadow filters'
//! spiral, the screen noise), the
//! adapted exposure, the tick-stepped wind field and trample map, and each
//! streamed terrain tile's fade. [`Renderer::save_state`] copies them on
//! the GPU (no readback) and [`Renderer::restore_state`] copies them
//! back, so the display frames after a restore are the frames the
//! uninterrupted run drew from that tick, byte for byte on one host and
//! backend.
//!
//! A part whose GPU state is not there to copy back into (made since at
//! another size, or not made yet) starts afresh instead, as it would after
//! a resize. The newest saves keep their copies within [`HISTORY_BYTES`];
//! an older one keeps only its CPU part, and its restore starts the GPU
//! histories afresh, said by [`Renderer::restore_state`]'s answer.

use super::*;
use std::collections::VecDeque;

/// Saves kept: as many as og-runtime's presentation checkpoints.
const SAVES: usize = 64;
/// The GPU bytes the saves' copies may hold together; the newest save
/// keeps its copy whatever its size.
const HISTORY_BYTES: u64 = 768 << 20;

/// The GPU parts of a save, each copied back or started afresh on its own.
struct GpuParts {
    taa: Option<GpuCopy>,
    taa_depth: Option<GpuCopy>,
    resolved_depth: Option<GpuCopy>,
    smaa: Option<GpuCopy>,
    gi: Option<((u32, u32), GpuCopy)>,
    gi_denoise: Option<post::gi_denoise::GiDenoiseSave>,
    gi_probes: Option<gi_probes::GiSave>,
    ssr: Option<ssr::SsrSave>,
    clouds: Option<clouds::CloudsSave>,
    volumetric: volumetric::VolumetricSave,
    fsr: post::fsr::FsrSave,
    wind: wind_field::WindSave,
    trample: trample::TrampleSave,
}

impl GpuParts {
    fn bytes(&self) -> u64 {
        self.taa.as_ref().map_or(0, GpuCopy::bytes)
            + self.taa_depth.as_ref().map_or(0, GpuCopy::bytes)
            + self.resolved_depth.as_ref().map_or(0, GpuCopy::bytes)
            + self.smaa.as_ref().map_or(0, GpuCopy::bytes)
            + self.gi.as_ref().map_or(0, |(_, c)| c.bytes())
            + self
                .gi_denoise
                .as_ref()
                .map_or(0, post::gi_denoise::GiDenoiseSave::bytes)
            + self.gi_probes.as_ref().map_or(0, gi_probes::GiSave::bytes)
            + self.ssr.as_ref().map_or(0, ssr::SsrSave::bytes)
            + self.clouds.as_ref().map_or(0, clouds::CloudsSave::bytes)
            + self.volumetric.bytes()
            + post::fsr::FsrPasses::saved_bytes(&self.fsr)
            + self.wind.bytes()
            + self.trample.bytes()
    }
}

/// One [`Renderer::save_state`], or what a capture puts back.
pub(crate) struct FrameSave {
    /// [`post::PostPasses::save_exposure`]'s.
    exposure: u64,
    /// `frame_index` (its parity picks the ping-pong slots) and the phase.
    parity: u64,
    phase: u64,
    taa_history: Option<Mat4>,
    taa_history_frames: u64,
    /// The GI copy held the frame before the save's next.
    gi_valid: bool,
    prev_view_proj: Option<Mat4>,
    previous_time: Option<f32>,
    previous_wind: Option<crate::wind::WindSample>,
    cloud_drift: Option<crate::clouds::CloudDrift>,
    previous_sway: Vec<f32>,
    drawn_origin: Vec3,
    sun_grids: [crate::shadow_fit::SunGrid; crate::frame::CASCADES + 1],
    stylise_chain: Option<u16>,
    sky: Option<(f32, Vec3)>,
    terrain: terrain::TerrainSave,
    /// `None` once dropped for [`HISTORY_BYTES`].
    gpu: Option<GpuParts>,
}

/// The saves kept, newest last.
#[derive(Default)]
pub(crate) struct Saves {
    next: u64,
    kept: VecDeque<(u64, FrameSave)>,
}

/// The occlusion and the screen-space GI a frame draws in the AO passes.
pub(crate) type AoShown = (
    Option<AmbientOcclusion>,
    Option<crate::ssgi::ScreenSpaceGlobalIllumination>,
);

/// Cross-frame temporal history, presentation checkpoints, and frame counters.
pub(crate) struct TemporalState {
    pub(crate) persistent: crate::post::Persistent,
    /// What the frame carries to the next: the previous camera, clock and
    /// wind (motion vectors), TAA's history, and the origin it is in.
    pub(crate) history: FrameHistory,
    /// The frame histories kept for world snapshots (`renderer/history.rs`).
    pub(crate) saves: Saves,
    /// The frame whose lit image screen-space GI's copy holds
    /// (`Persistent::gi`, without TAA); forgotten with the TAA history.
    pub(crate) gi_history: Option<u64>,
    /// The last frame's stylisation primitives, on or off
    /// ([`Stylise::chain_bits`]): a change resets the TAA history.
    pub(crate) stylise_chain: Option<u16>,
    /// The live sky's light in the last frame, and where its sun stood: a
    /// clock set to another part of the day starts auto exposure afresh.
    pub(crate) sky: Option<(f32, Vec3)>,
    /// What the AO passes last drew whole (`render/effects.rs`): drawn on
    /// while the pipelines of what takes its place are made.
    pub(crate) ao_shown: Option<AoShown>,
    /// Frames rendered so far.
    pub(crate) frame_index: u64,
    /// `frame_index` at the last [`crate::Renderer::render_capture`]: the
    /// temporal phase ([`crate::Renderer::phase`]) counts from it.
    pub(crate) phase_base: u64,
}

/// What a restore brought back.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Restored {
    /// Everything the save kept: the next frame is the uninterrupted run's.
    Whole,
    /// The adapted exposure and the CPU state, with the GPU histories
    /// started afresh (the save's copies were dropped for memory).
    Afresh,
    /// Nothing kept by that id (0, or a save no longer kept): the frame
    /// history starts afresh.
    None,
}

impl Renderer {
    /// Keeps the frame history (module docs) for a world snapshot; a
    /// [`Renderer::restore_state`] with the answer brings it back. Kept
    /// on the GPU, no readback: the last [`SAVES`] saves, their GPU copies
    /// within [`HISTORY_BYTES`].
    pub fn save_state(&mut self) -> RendererState {
        let save = self.take_frames();
        let saves = &mut self.temporal.saves;
        saves.next += 1;
        let id = saves.next;
        saves.kept.push_back((id, save));
        while saves.kept.len() > SAVES {
            saves.kept.pop_front();
        }
        // The newest copies within the budget, the newest whatever it holds.
        let mut bytes = 0u64;
        for (i, (_, s)) in saves.kept.iter_mut().rev().enumerate() {
            if let Some(g) = &s.gpu {
                bytes += g.bytes();
                if i > 0 && bytes > HISTORY_BYTES {
                    s.gpu = None;
                }
            }
        }
        RendererState { id }
    }

    /// The frame history now, copied (module docs).
    pub(crate) fn take_frames(&mut self) -> FrameSave {
        let mut encoder = Encoder::untimed(self.device.create_command_encoder(
            &wgpu::CommandEncoderDescriptor {
                label: Some("save state"),
            },
        ));
        let exposure = self.post.save_exposure(&mut encoder);
        let gpu = {
            let device = &self.device;
            let e: &mut wgpu::CommandEncoder = &mut encoder;
            let pair = |p: &Option<[wgpu::TextureView; 2]>, e: &mut wgpu::CommandEncoder| {
                p.as_ref()
                    .map(|[a, b]| GpuCopy::of(device, e, &[a.texture(), b.texture()], &[]))
            };
            GpuParts {
                taa: pair(&self.temporal.persistent.history, e),
                taa_depth: self
                    .temporal
                    .persistent
                    .taa_depth
                    .as_ref()
                    .map(|(_, view)| GpuCopy::of(device, e, &[view.texture()], &[])),
                resolved_depth: self
                    .temporal
                    .persistent
                    .resolved_depth
                    .as_ref()
                    .map(|(_, view)| GpuCopy::of(device, e, &[view.texture()], &[])),
                smaa: pair(&self.temporal.persistent.smaa_history, e),
                gi: self.temporal.persistent.gi.as_ref().map(|(size, [a, b])| {
                    (
                        *size,
                        GpuCopy::of(device, e, &[a.texture(), b.texture()], &[]),
                    )
                }),
                gi_denoise: self
                    .post
                    .gi_denoise
                    .save(device, e, self.temporal.frame_index),
                gi_probes: self
                    .gi_probes
                    .as_ref()
                    .and_then(|g| g.save(device, e, &self.lights.field)),
                ssr: self.ssr.save(device, e),
                clouds: self.sky.clouds_low.temporal.save(device, e),
                volumetric: self.volumetric.save(device, e, self.temporal.frame_index),
                fsr: self.post.fsr.save(device, e),
                wind: self.world.wind_field.save(device, e),
                trample: self.world.trample.save(device, e),
            }
        };
        self.queue.submit(Some(encoder.finish()));
        FrameSave {
            exposure,
            parity: self.temporal.frame_index % 2,
            phase: self.phase(),
            taa_history: self.temporal.history.taa_history,
            taa_history_frames: self.temporal.history.taa_history_frames,
            gi_valid: self
                .temporal
                .gi_history
                .is_some_and(|f| f + 1 == self.temporal.frame_index),
            prev_view_proj: self.temporal.history.prev_view_proj,
            previous_time: self.temporal.history.previous_time,
            previous_wind: self.temporal.history.previous_wind,
            cloud_drift: self.temporal.history.cloud_drift,
            previous_sway: self.rw.instances.previous_sway.clone(),
            drawn_origin: self.temporal.history.drawn_origin,
            sun_grids: self.shadows.sun_grids,
            stylise_chain: self.temporal.stylise_chain,
            sky: self.temporal.sky,
            terrain: self
                .world
                .terrain
                .get()
                .map(|t| t.save())
                .unwrap_or_default(),
            gpu: Some(gpu),
        }
    }

    /// Brings back what [`Renderer::save_state`] kept: the frames drawn
    /// next go on from the saved frame's history. A save no longer kept
    /// (or 0) starts the frame history afresh, as a camera cut does, and
    /// the next adapted frame takes the metered exposure.
    pub fn restore_state(&mut self, state: RendererState) -> Restored {
        let at = self
            .temporal
            .saves
            .kept
            .iter()
            .position(|(id, _)| *id == state.id && state.id != 0);
        let restored = match at {
            None => {
                self.forget_frames();
                let mut encoder = Encoder::untimed(self.device.create_command_encoder(
                    &wgpu::CommandEncoderDescriptor {
                        label: Some("restore state"),
                    },
                ));
                self.post.restore_exposure(&mut encoder, 0);
                self.queue.submit(Some(encoder.finish()));
                Restored::None
            }
            Some(at) => {
                let (id, save) = self.temporal.saves.kept.remove(at).expect("found");
                let whole = self.put_frames(&save);
                self.temporal.saves.kept.insert(at, (id, save));
                if whole {
                    Restored::Whole
                } else {
                    Restored::Afresh
                }
            }
        };
        self.views.stale = true;
        restored
    }

    /// Puts back the frame history of [`Renderer::take_frames`]: true when
    /// every part came back, false when some started afresh.
    pub(crate) fn put_frames(&mut self, s: &FrameSave) -> bool {
        self.forget_frames();
        let mut encoder = Encoder::untimed(self.device.create_command_encoder(
            &wgpu::CommandEncoderDescriptor {
                label: Some("restore state"),
            },
        ));
        self.post.restore_exposure(&mut encoder, s.exposure);
        // The ping-pong slots go by the frame's parity: on the saved one, so
        // each history is read from the slot it was written to.
        // `frame_index` only grows (readbacks are stamped with it).
        if self.temporal.frame_index % 2 != s.parity {
            self.temporal.frame_index += 1;
        }
        self.temporal.phase_base = self.temporal.frame_index.saturating_sub(s.phase);
        self.temporal.history.prev_view_proj = s.prev_view_proj;
        self.temporal.history.previous_time = s.previous_time;
        self.temporal.history.previous_wind = s.previous_wind;
        self.temporal.history.cloud_drift = s.cloud_drift;
        self.rw.instances.previous_sway.clone_from(&s.previous_sway);
        self.rw.instances.sway_serial = None;
        self.rw.instances.sway_rev = None;
        self.temporal.history.drawn_origin = s.drawn_origin;
        self.shadows.sun_grids = s.sun_grids;
        self.temporal.stylise_chain = s.stylise_chain;
        self.temporal.sky = s.sky;
        if let Some(t) = self.world.terrain.get_mut() {
            t.restore(&s.terrain);
        }
        let mut whole = s.gpu.is_some();
        if let Some(g) = &s.gpu {
            let e: &mut wgpu::CommandEncoder = &mut encoder;
            let pair = |c: &Option<GpuCopy>,
                        p: &Option<[wgpu::TextureView; 2]>,
                        e: &mut wgpu::CommandEncoder| match (c, p) {
                (Some(c), Some([a, b])) => c.back(e, &[a.texture(), b.texture()], &[]),
                (None, None) => true,
                _ => false,
            };
            let depth = match (&g.taa_depth, &self.temporal.persistent.taa_depth) {
                (Some(c), Some((_, view))) => c.back(e, &[view.texture()], &[]),
                (None, None) => true,
                // A save before the first TAA frame had no valid history
                // to test depth against; its first frame starts fresh.
                (None, Some(_)) => s.taa_history.is_none(),
                _ => false,
            };
            let resolved_depth = match (&g.resolved_depth, &self.temporal.persistent.resolved_depth)
            {
                (Some(c), Some((_, view))) => c.back(e, &[view.texture()], &[]),
                (None, None) => true,
                (None, Some(_)) => s.taa_history.is_none(),
                _ => false,
            };
            let smaa = pair(&g.smaa, &self.temporal.persistent.smaa_history, e);
            if pair(&g.taa, &self.temporal.persistent.history, e) && depth && resolved_depth && smaa
            {
                self.temporal.history.taa_history = s.taa_history;
                self.temporal.history.taa_history_frames = s.taa_history_frames;
            } else {
                self.temporal.history.taa_history = None;
                self.temporal.history.taa_history_frames = 0;
                whole = false;
            }
            let gi = match (&g.gi, &self.temporal.persistent.gi) {
                (Some((size, c)), Some((now, [a, b]))) if size == now => {
                    c.back(e, &[a.texture(), b.texture()], &[])
                }
                (None, _) => !s.gi_valid,
                _ => false,
            };
            if gi && s.gi_valid {
                self.temporal.gi_history = Some(self.temporal.frame_index - 1);
            }
            whole &= gi;
            whole &=
                self.post
                    .gi_denoise
                    .restore(e, g.gi_denoise.as_ref(), self.temporal.frame_index);
            whole &= match &mut self.gi_probes {
                Some(probes) => probes.restore(e, &mut self.lights.field, g.gi_probes.as_ref()),
                None => g.gi_probes.is_none(),
            };
            whole &= self.ssr.restore(e, g.ssr.as_ref());
            whole &= self.sky.clouds_low.temporal.restore(e, g.clouds.as_ref());
            whole &= self
                .volumetric
                .restore(e, &g.volumetric, self.temporal.frame_index);
            whole &= self.post.fsr.restore(e, &g.fsr);
            whole &= self.world.wind_field.restore(e, &g.wind);
            whole &= self.world.trample.restore(e, &g.trample);
        }
        self.queue.submit(Some(encoder.finish()));
        whole
    }
}

/// Per-axis frame change revisions tracked across the renderer.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct FrameRevisions {
    pub(crate) instances: instances::InstanceRevisions,
    // Consumed by P2-P4 pipeline/cull/world caches.
    #[allow(dead_code)]
    pub(crate) pose: u64,
    #[allow(dead_code)]
    pub(crate) view: u64,
    #[allow(dead_code)]
    pub(crate) origin: u64,
    #[allow(dead_code)]
    pub(crate) resource: (u64, u64, u64),
}

/// What the frame carries to the next: the previous camera, clock and
/// wind (motion vectors), TAA's history, and the origin it is in.
pub(crate) struct FrameHistory {
    /// The previous frame's unjittered view-projection (motion vectors).
    pub(crate) prev_view_proj: Option<Mat4>,
    /// The last drawn clock, including frames with no simulation tick.
    pub(crate) previous_time: Option<f32>,
    /// The last drawn wind, tick and tick rate, including paused frames.
    pub(crate) previous_wind: Option<crate::wind::WindSample>,
    /// How far the wind had carried the clouds in the last frame.
    pub(crate) cloud_drift: Option<crate::clouds::CloudDrift>,
    /// The previous frame's unjittered view-projection, when TAA history is valid.
    pub(crate) taa_history: Option<Mat4>,
    /// Frames TAA has accumulated into its history since it was last
    /// reset, this one included (0 without TAA): [`Renderer::history`].
    pub(crate) taa_history_frames: u64,
    /// The scene origin the last frame was drawn at ([`RenderScene::origin`]):
    /// the history above is in its coordinates.
    pub(crate) drawn_origin: Vec3,
    /// Per-axis frame revisions.
    pub(crate) revisions: FrameRevisions,
    /// Cached pose key from the previous frame to detect pose changes.
    pub(crate) last_pose_key: Option<u64>,
    /// Cached view key from the previous frame to detect camera/viewport changes.
    pub(crate) last_view_key: Option<u64>,
}
