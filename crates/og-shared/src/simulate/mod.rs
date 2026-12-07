//! `Authority::Simulate` client/server wire payloads and prediction reconciliation.
//!
//! Strictly platform-agnostic: uses generic opaque player claims and standard
//! `OGSW` binary framing without naming any external platform.

use crate::protocol::{AvatarState, SECTION_INPUT_COMMAND, mask};
use crate::wire::{Reader, WireError, WireResult, Writer};

#[cfg(feature = "server")]
pub mod server;

/// Maximum custom gameplay input bytes carried per [`ClientInputFrame`].
pub const MAX_INPUT_CUSTOM: usize = 32;
/// Fixed slot count of the client prediction & reconciliation ring.
pub const PREDICTION_RING_SIZE: usize = 64;
/// Maximum replicated NPC / dynamic entity deltas carried in one authoritative snapshot.
pub const MAX_AUTH_ENTITIES: usize = 1024;

/// Quantized client input frame carried in `Propose::sections` under
/// [`SECTION_INPUT_COMMAND`] (`0x10`).
///
/// Under `Authority::Simulate`, the server ignores client-proposed positions
/// and advances the player's authoritative entity strictly from these inputs.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ClientInputFrame {
    /// Monotonically increasing client input sequence (echoed as `ack_input_seq`).
    pub input_seq: u32,
    /// Client prediction tick for this input.
    pub client_tick: u64,
    /// 32-bit action button bitmask.
    pub buttons: u32,
    /// Quantized movement axes in `[-32767, 32767]`.
    pub move_xy: [i16; 2],
    /// Quantized aim yaw in `1/65536` of a full turn.
    pub aim_yaw: u16,
    /// Quantized aim pitch in `[-32767, 32767]` (`-pi/2..=pi/2`).
    pub aim_pitch: i16,
    /// Active length of `custom` (`0..=32`).
    pub custom_len: u8,
    /// Game-defined opaque input bytes.
    pub custom: [u8; MAX_INPUT_CUSTOM],
}

impl ClientInputFrame {
    pub fn custom_bytes(&self) -> &[u8] {
        let len = usize::from(self.custom_len).min(MAX_INPUT_CUSTOM);
        &self.custom[..len]
    }

    pub fn set_custom(&mut self, bytes: &[u8]) {
        let n = bytes.len().min(MAX_INPUT_CUSTOM);
        self.custom = [0; MAX_INPUT_CUSTOM];
        self.custom[..n].copy_from_slice(&bytes[..n]);
        self.custom_len = n as u8;
    }

    pub fn write(&self, w: &mut Writer) {
        w.u32(self.input_seq);
        w.u64(self.client_tick);
        w.u32(self.buttons);
        w.i16(self.move_xy[0]);
        w.i16(self.move_xy[1]);
        w.u16(self.aim_yaw);
        w.i16(self.aim_pitch);
        let len = usize::from(self.custom_len).min(MAX_INPUT_CUSTOM);
        w.u8(len as u8);
        w.buf.extend_from_slice(&self.custom[..len]);
    }

    pub fn read(r: &mut Reader) -> WireResult<Self> {
        let input_seq = r.u32()?;
        let client_tick = r.u64()?;
        let buttons = r.u32()?;
        let move_xy = [r.i16()?, r.i16()?];
        let aim_yaw = r.u16()?;
        let aim_pitch = r.i16()?;
        let custom_len = r.u8()?;
        if usize::from(custom_len) > MAX_INPUT_CUSTOM {
            return Err(WireError("client input custom payload exceeds 32 bytes"));
        }
        let mut custom = [0u8; MAX_INPUT_CUSTOM];
        for b in custom.iter_mut().take(usize::from(custom_len)) {
            *b = r.u8()?;
        }
        Ok(Self {
            input_seq,
            client_tick,
            buttons,
            move_xy,
            aim_yaw,
            aim_pitch,
            custom_len,
            custom,
        })
    }

    pub fn to_bytes(&self) -> Vec<u8> {
        let mut w = Writer::new();
        self.write(&mut w);
        w.buf
    }

    pub fn from_bytes(bytes: &[u8]) -> WireResult<Self> {
        let mut r = Reader::new(bytes);
        let f = Self::read(&mut r)?;
        if !r.done() {
            return Err(WireError("trailing bytes in client input frame"));
        }
        Ok(f)
    }

    /// Encodes as a `(tag, bytes)` section entry for `Propose::sections`.
    pub fn to_section(&self) -> (u8, Vec<u8>) {
        (SECTION_INPUT_COMMAND, self.to_bytes())
    }
}

/// One server-authoritative replicated entity (other player, NPC, projectile, prop).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ReplicatedEntityDelta {
    pub entity_id: u32,
    pub kind: u32,
    pub removed: bool,
    pub state: AvatarState,
}

/// Authoritative server snapshot (`S_AUTH_SNAPSHOT = 13`) sent under `Authority::Simulate`.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct AuthoritativeSnapshot {
    pub tick: u32,
    /// Newest [`ClientInputFrame::input_seq`] applied by the server for this player.
    pub ack_input_seq: u32,
    /// Server-authoritative state of this client's own avatar.
    pub self_state: AvatarState,
    /// Spatially culled server-authoritative entities in this client's interest area.
    pub entities: Vec<ReplicatedEntityDelta>,
}

impl AuthoritativeSnapshot {
    pub fn write(&self, w: &mut Writer) {
        w.varint(u64::from(self.tick));
        w.varint(u64::from(self.ack_input_seq));
        self.self_state.write_parts(mask::STATE, None, w);
        w.varint(self.entities.len() as u64);
        for e in &self.entities {
            w.varint(u64::from(e.entity_id));
            w.varint(u64::from(e.kind));
            w.u8(u8::from(e.removed));
            if !e.removed {
                e.state.write_parts(mask::STATE, None, w);
            }
        }
    }

    pub fn read(r: &mut Reader) -> WireResult<Self> {
        let tick = r.varint_u32()?;
        let ack_input_seq = r.varint_u32()?;
        let self_state = AvatarState::read_parts(mask::STATE, None, r)?;
        let count = r.varint()? as usize;
        if count > MAX_AUTH_ENTITIES {
            return Err(WireError("too many authoritative entities in snapshot"));
        }
        let mut entities = Vec::with_capacity(count);
        for _ in 0..count {
            let entity_id = r.varint_u32()?;
            let kind = r.varint_u32()?;
            let removed = r.u8()? != 0;
            let state = if removed {
                AvatarState::default()
            } else {
                AvatarState::read_parts(mask::STATE, None, r)?
            };
            entities.push(ReplicatedEntityDelta {
                entity_id,
                kind,
                removed,
                state,
            });
        }
        Ok(Self {
            tick,
            ack_input_seq,
            self_state,
            entities,
        })
    }
}

/// Outcome of reconciling client prediction against an [`AuthoritativeSnapshot`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ReconcileOutcome {
    /// True when the predicted position diverged beyond `eps` and inputs were replayed.
    pub corrected: bool,
    /// Euclidean position error (metres) at `ack_input_seq` before reconciliation.
    pub error_m: f64,
    /// Number of unacknowledged inputs replayed on top of `server_state`.
    pub replayed: usize,
    /// Reconciled local avatar state at the client's current input sequence.
    pub state: AvatarState,
}

/// Fixed 64-slot client prediction & reconciliation ring.
#[derive(Clone, Debug)]
pub struct PredictionRing {
    inputs: [ClientInputFrame; PREDICTION_RING_SIZE],
    predicted: [AvatarState; PREDICTION_RING_SIZE],
    occupied: [bool; PREDICTION_RING_SIZE],
    latest_seq: u32,
    /// Smooth visual error offset decayed across render frames to hide snap corrections.
    pub visual_error: [f64; 3],
}

impl Default for PredictionRing {
    fn default() -> Self {
        Self::new()
    }
}

impl PredictionRing {
    pub fn new() -> Self {
        Self {
            inputs: [ClientInputFrame::default(); PREDICTION_RING_SIZE],
            predicted: [AvatarState::default(); PREDICTION_RING_SIZE],
            occupied: [false; PREDICTION_RING_SIZE],
            latest_seq: 0,
            visual_error: [0.0; 3],
        }
    }

    pub fn latest_seq(&self) -> u32 {
        self.latest_seq
    }

    /// Records a locally predicted step for `input.input_seq`.
    pub fn record(&mut self, input: ClientInputFrame, predicted_state: AvatarState) {
        let slot = (input.input_seq as usize) % PREDICTION_RING_SIZE;
        self.inputs[slot] = input;
        self.predicted[slot] = predicted_state;
        self.occupied[slot] = true;
        if input.input_seq > self.latest_seq {
            self.latest_seq = input.input_seq;
        }
    }

    /// Reconciles the local prediction ring against `server_state` at `ack_input_seq`.
    ///
    /// If the predicted position at `ack_input_seq` differs by more than `eps`
    /// metres, rewinds to `server_state` and deterministically replays every
    /// unacknowledged input `(ack_input_seq + 1)..=latest_seq` through `step`.
    pub fn reconcile(
        &mut self,
        ack_input_seq: u32,
        server_state: AvatarState,
        cell_size: f64,
        eps: f64,
        mut step: impl FnMut(&mut AvatarState, &ClientInputFrame),
    ) -> ReconcileOutcome {
        let current_slot = (self.latest_seq as usize) % PREDICTION_RING_SIZE;
        let pre_pos = if self.occupied[current_slot] {
            self.predicted[current_slot].position(cell_size)
        } else {
            server_state.position(cell_size)
        };

        let ack_slot = (ack_input_seq as usize) % PREDICTION_RING_SIZE;
        let has_ack = self.occupied[ack_slot] && self.inputs[ack_slot].input_seq == ack_input_seq;
        let error_m = if has_ack {
            let p = self.predicted[ack_slot].position(cell_size);
            let s = server_state.position(cell_size);
            let (dx, dy, dz) = (p[0] - s[0], p[1] - s[1], p[2] - s[2]);
            (dx * dx + dy * dy + dz * dz).sqrt()
        } else {
            f64::INFINITY
        };

        if has_ack && error_m <= eps {
            return ReconcileOutcome {
                corrected: false,
                error_m,
                replayed: 0,
                state: self.predicted[current_slot],
            };
        }

        let mut state = server_state;
        if has_ack {
            self.predicted[ack_slot] = state;
        }
        let mut replayed = 0usize;
        if self.latest_seq > ack_input_seq {
            let start = ack_input_seq.saturating_add(1);
            let max_span = PREDICTION_RING_SIZE as u32;
            let from = self.latest_seq.saturating_sub(max_span - 1).max(start);
            for seq in from..=self.latest_seq {
                let idx = (seq as usize) % PREDICTION_RING_SIZE;
                if self.occupied[idx] && self.inputs[idx].input_seq == seq {
                    let inp = self.inputs[idx];
                    step(&mut state, &inp);
                    self.predicted[idx] = state;
                    replayed += 1;
                }
            }
        }

        let post_pos = state.position(cell_size);
        for i in 0..3 {
            self.visual_error[i] += pre_pos[i] - post_pos[i];
        }

        ReconcileOutcome {
            corrected: true,
            error_m,
            replayed,
            state,
        }
    }

    /// Decays `visual_error` exponentially (for smooth render-only correction blending).
    pub fn decay_visual_error(&mut self, factor: f64) {
        let f = factor.clamp(0.0, 1.0);
        for c in &mut self.visual_error {
            *c *= f;
            if c.abs() < 1e-5 {
                *c = 0.0;
            }
        }
    }
}
