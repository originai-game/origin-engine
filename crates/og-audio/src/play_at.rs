//! One-shot spatial SFX (`og.audio.playAt`): fire-and-forget sounds with
//! deterministic seeded pitch/volume jitter and zero ECS entity allocation.

use crate::schema::Bus;
use og_core::glam::Vec3;
use og_ecs::Entity;

/// Specification for a deterministic one-shot spatial (or 2D) sound effect
/// played directly through `og.audio` without spawning an ECS entity.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PlayAtDesc {
    /// Loaded sound handle (0 plays nothing).
    pub sound: u64,
    /// Optional world-space position. `None` plays as non-spatial 2D sound.
    pub position: Option<Vec3>,
    /// Optional source entity (used to exclude self-collider in occlusion rays).
    pub entity: Option<Entity>,
    /// Target bus index (0..16; defaults to SFX = 2).
    pub bus: u8,
    /// Base linear volume (>= 0, default 1.0).
    pub volume: f32,
    /// Deterministic symmetric volume jitter fraction in `[0.0, 0.5]`.
    pub volume_jitter: f32,
    /// Base playback rate multiplier (> 0, default 1.0).
    pub pitch: f32,
    /// Deterministic symmetric pitch jitter fraction in `[0.0, 0.5]`.
    pub pitch_jitter: f32,
    /// Stereo pan when non-spatial (`[-1.0, 1.0]`).
    pub pan: f32,
    /// Spatial reference distance (metres, default 1.0).
    pub ref_distance: f32,
    /// Spatial maximum distance (metres, default 50.0).
    pub max_distance: f32,
    /// Whether physics occlusion applies when spatial.
    pub occlude: bool,
    /// Priority (for future voice culling parity).
    pub priority: u32,
}

impl Default for PlayAtDesc {
    fn default() -> Self {
        Self {
            sound: 0,
            position: None,
            entity: None,
            bus: Bus::Sfx as u8,
            volume: 1.0,
            volume_jitter: 0.0,
            pitch: 1.0,
            pitch_jitter: 0.0,
            pan: 0.0,
            ref_distance: 1.0,
            max_distance: 50.0,
            occlude: false,
            priority: 128,
        }
    }
}

impl PlayAtDesc {
    /// Creates a 2D one-shot on the SFX bus.
    pub fn new(sound: u64) -> Self {
        Self {
            sound,
            ..Self::default()
        }
    }

    /// Creates a spatial 3D one-shot at `position`.
    pub fn at(sound: u64, position: Vec3) -> Self {
        Self {
            sound,
            position: Some(position),
            ..Self::default()
        }
    }
}

/// Deterministic splitmix64 step returning a uniform value in `[-1.0, 1.0]`.
#[inline]
pub(crate) fn deterministic_signed_unit(seed: u64) -> f32 {
    let mut z = seed.wrapping_add(0x9e37_79b9_7f4a_7c15);
    z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    z ^= z >> 31;
    // Use top 24 bits for exact IEEE-754 f32 mantissa in [0, 1), mapped to [-1, 1).
    let u = ((z >> 40) as f32) * (1.0 / ((1u32 << 24) as f32));
    u * 2.0 - 1.0
}

/// Applies deterministic volume and pitch jitter derived from `(stream_hash, tick, seq)`.
#[inline]
pub(crate) fn apply_jitter(desc: &PlayAtDesc, stream_hash: u64, tick: u64, seq: u32) -> (f32, f32) {
    let base = stream_hash
        ^ tick.wrapping_mul(0x517c_c1b7_2722_0a95)
        ^ u64::from(seq).wrapping_mul(0x94d0_49bb_1331_11eb);
    let vj = desc.volume_jitter.clamp(0.0, 0.5);
    let pj = desc.pitch_jitter.clamp(0.0, 0.5);
    let vol_mul = if vj > 0.0 {
        1.0 + deterministic_signed_unit(base) * vj
    } else {
        1.0
    };
    let pitch_mul = if pj > 0.0 {
        1.0 + deterministic_signed_unit(base ^ 0xa076_1d64_78bd_642f) * pj
    } else {
        1.0
    };
    (
        (desc.volume.max(0.0) * vol_mul).max(0.0),
        (desc.pitch * pitch_mul).clamp(1.0 / 16.0, 16.0),
    )
}
