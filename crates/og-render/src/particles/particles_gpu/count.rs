//! What each particle system of a frame held and did, for the probe: its
//! slots, the particles its schedule spawned, how it simulated and drew,
//! and its live particles. The CPU path's are exact; compute's are the
//! alive compaction's counts (word 1 of each indirect draw), copied after
//! the compaction and read back without waiting, a frame or more later.
//! Nothing simulated or drawn reads them.

use super::INDIRECT_STRIDE;
use og_core::IdMap;
use std::sync::{Arc, Mutex};

/// How a particle system of the last frame ran ([`ParticleCount::path`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ParticlePath {
    /// Simulated in compute.
    Gpu,
    /// Simulated by the renderer on the CPU (no compute, sprite mode with
    /// sub-emitters, events, or GPU storage full: [`ParticleCount::spilled`]).
    Cpu,
    /// Simulated by the host ([`crate::RenderScene::hosted_particles`]).
    Host,
    /// Left out by the quality: a distortion where it has none.
    Off,
}

/// One particle system of the last frame ([`crate::Renderer::particle_counts`]).
#[derive(Clone, Debug, PartialEq)]
pub struct ParticleCount {
    /// Its [`crate::ParticleSystem::id`].
    pub id: u64,
    pub path: ParticlePath,
    /// Its emitter's and sub-emitters' `max_particles`.
    pub capacity: u32,
    /// The particles its emitter's schedule has spawned since it started,
    /// a prewarm's included, before the quality's thinning; `None` where
    /// the host simulates it. Sub-emitters' are not counted.
    pub spawned: Option<u64>,
    /// Its live particles, sub-emitters' included: exact on the CPU and
    /// `alive_lag` frames old from compute; `None` when unknown (compute
    /// without its compaction's count, or before one is read back).
    pub alive: Option<u32>,
    /// How many frames before this one `alive` was counted.
    pub alive_lag: u32,
    /// Its draws in the particle pass (trails apart from their heads, each
    /// sub-emitter's) and sprite-batch ranges; `None` for CPU sprite-mode
    /// particles, which join the 2D batch's own draws.
    pub draws: Option<u32>,
    /// Some of its draws at half resolution.
    pub half_res: bool,
    /// GPU-eligible but on the CPU because GPU storage ran out.
    pub spilled: bool,
    /// The share of its particles the quality keeps (`particleEmission`).
    pub thinning: f32,
}

/// A system's count as the frame planned it: compute's live count is in
/// `counted`, the indirect slots whose instance counts sum to it (`None`:
/// some of it is not counted).
pub(crate) struct Tally {
    pub count: ParticleCount,
    pub counted: Option<Vec<u32>>,
}

/// Each system's indirect slots whose instance counts sum to its live
/// particles.
type Systems = Vec<(u64, Vec<u32>)>;

struct Slot {
    buffer: wgpu::Buffer,
    mapped: Arc<Mutex<Option<bool>>>,
    /// The frame copied into it and each system's slots, until read.
    copied: Option<(u64, Systems)>,
    /// Copied into this frame, not yet mapped.
    unmapped: bool,
}

/// The ring compute's live counts are read back through.
#[derive(Default)]
pub(crate) struct AliveReadback {
    slots: Vec<Slot>,
    /// The newest counts read back, with their frame.
    latest: Option<(u64, IdMap<u64, u32>)>,
}

#[cfg_attr(feature = "publish", allow(dead_code))]
const RING: usize = 3;

// Publish builds copy nothing back (renderer.rs `simulate`).
#[cfg_attr(feature = "publish", allow(dead_code))]
impl AliveReadback {
    /// After the compaction: copies `indirect` slots `0..used` into a free
    /// readback for `frame` (none free: this frame's are not read).
    pub fn copy(
        &mut self,
        device: &wgpu::Device,
        encoder: &mut crate::Encoder,
        indirect: &wgpu::Buffer,
        used: u32,
        frame: u64,
        tallies: &[Tally],
    ) {
        // A copy recorded into a frame that was never submitted never ran.
        self.dropped();
        let systems: Systems = tallies
            .iter()
            .filter_map(|t| Some((t.count.id, t.counted.clone()?)))
            .filter(|(_, s)| !s.is_empty())
            .collect();
        if systems.is_empty() || used == 0 {
            return;
        }
        let bytes = u64::from(used) * INDIRECT_STRIDE;
        if self.slots.len() < RING {
            self.slots.push(Slot {
                buffer: readback(device, bytes),
                mapped: Arc::new(Mutex::new(None)),
                copied: None,
                unmapped: false,
            });
        }
        let Some(slot) = self
            .slots
            .iter_mut()
            .find(|s| s.copied.is_none() && s.mapped.lock().map(|m| m.is_none()).unwrap_or(false))
        else {
            return;
        };
        if slot.buffer.size() < bytes {
            slot.buffer = readback(device, bytes.next_power_of_two());
        }
        encoder.copy_buffer_to_buffer(indirect, 0, &slot.buffer, 0, bytes);
        slot.copied = Some((frame, systems));
        slot.unmapped = true;
    }

    /// After the frame's submit: maps what [`Self::copy`] copied.
    pub fn after_submit(&mut self) {
        for s in &mut self.slots {
            if std::mem::take(&mut s.unmapped) {
                let mapped = s.mapped.clone();
                crate::traffic::map_async(&s.buffer.slice(..), wgpu::MapMode::Read, move |r| {
                    *mapped.lock().unwrap_or_else(|e| e.into_inner()) = Some(r.is_ok());
                });
            }
        }
    }

    /// A frame whose commands were dropped unsubmitted: its copy never ran.
    pub fn dropped(&mut self) {
        for s in &mut self.slots {
            if std::mem::take(&mut s.unmapped) {
                s.copied = None;
            }
        }
    }

    /// Takes the readbacks that landed; answers the newest counts, with
    /// their frame.
    pub fn poll(&mut self) -> Option<&(u64, IdMap<u64, u32>)> {
        for s in &mut self.slots {
            if s.unmapped {
                continue;
            }
            let Some(ok) = s.mapped.lock().unwrap_or_else(|e| e.into_inner()).take() else {
                continue;
            };
            let copied = s.copied.take();
            if !ok {
                continue;
            }
            if let Some((frame, systems)) = copied
                && self.latest.as_ref().is_none_or(|(f, _)| *f < frame)
                && let Ok(data) = s.buffer.slice(..).get_mapped_range()
            {
                let words: &[u32] = bytemuck::cast_slice(&data);
                let word = |slot: u32| words.get(slot as usize * 8 + 1).copied().unwrap_or(0);
                let alive = systems
                    .iter()
                    .map(|(id, slots)| (*id, slots.iter().map(|&k| word(k)).sum()))
                    .collect();
                self.latest = Some((frame, alive));
            }
            s.buffer.unmap();
        }
        self.latest.as_ref()
    }
}

#[cfg_attr(feature = "publish", allow(dead_code))]
fn readback(device: &wgpu::Device, bytes: u64) -> wgpu::Buffer {
    crate::traffic::create_buffer(
        device,
        &wgpu::BufferDescriptor {
            label: Some("particle alive readback"),
            size: bytes.max(INDIRECT_STRIDE),
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        },
    )
}

/// The frame's counts: compute's live particles from the newest readback
/// (`latest`, read at `frame`), where it counted them.
pub(crate) fn counts(
    tallies: &[Tally],
    latest: Option<&(u64, IdMap<u64, u32>)>,
    frame: u64,
) -> Vec<ParticleCount> {
    tallies
        .iter()
        .map(|t| {
            let mut c = t.count.clone();
            if c.path == ParticlePath::Gpu {
                match (&t.counted, latest) {
                    (Some(s), _) if s.is_empty() => c.alive = Some(0),
                    (Some(_), Some((at, alive))) if alive.contains_key(&c.id) => {
                        c.alive = alive.get(&c.id).copied();
                        c.alive_lag = frame.saturating_sub(*at) as u32;
                    }
                    _ => c.alive = None,
                }
            }
            c
        })
        .collect()
}

#[test]
fn unknown_live_counts_stay_unknown() {
    let tally = |id, path, counted: Option<Vec<u32>>| Tally {
        count: ParticleCount {
            id,
            path,
            capacity: 64,
            spawned: Some(3),
            alive: if path == ParticlePath::Cpu {
                Some(5)
            } else {
                None
            },
            alive_lag: 0,
            draws: Some(1),
            half_res: false,
            spilled: false,
            thinning: 1.0,
        },
        counted,
    };
    let tallies = [
        tally(1, ParticlePath::Gpu, Some(vec![0])),
        tally(2, ParticlePath::Gpu, Some(Vec::new())),
        tally(3, ParticlePath::Gpu, None),
        tally(4, ParticlePath::Cpu, None),
        tally(5, ParticlePath::Gpu, Some(vec![1])),
    ];
    let alive = |c: &[ParticleCount]| c.iter().map(|c| (c.alive, c.alive_lag)).collect::<Vec<_>>();
    // Before any readback lands, compute's counts are unknown, not 0.
    assert_eq!(
        alive(&counts(&tallies, None, 10)),
        [(None, 0), (Some(0), 0), (None, 0), (Some(5), 0), (None, 0)]
    );
    // A readback from frame 8 that counted system 1 but not 5 (new since).
    let latest = (8, IdMap::from_iter([(1, 17)]));
    assert_eq!(
        alive(&counts(&tallies, Some(&latest), 10)),
        [
            (Some(17), 2),
            (Some(0), 0),
            (None, 0),
            (Some(5), 0),
            (None, 0)
        ]
    );
}
