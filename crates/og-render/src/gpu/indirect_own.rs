//! Indirect draws' args each in a buffer of their own, for WebKit
//! ([`crate::RenderInfo::indirect_per_draw`]).
//!
//! WebKit's Metal backend (Safari 27.2, its 7625 branches) clamps every
//! indirect draw whose pipeline has vertex buffers into one slot owned by
//! the INDIRECT buffer (`Buffer::m_indirectIndexedBuffer`,
//! `RenderPassEncoder::clampIndirectIndexBufferToValidValues`), then
//! fetches the draw's args from that slot, with nothing ordering one
//! draw's fetch before the next draw's clamp writes the same slot. Draws
//! in one pass that share an args buffer then read each other's counts:
//! spheres-20k's ground plane drew with its spheres' 1,152 indices x 518
//! instances, torn triangles and a 16-31 s frame. A cull that writes its
//! args into one buffer copies each draw's to a buffer here after the
//! cull, and its draws read those: a slot per draw.
//!
//! WebKit 6dca6330db (bug 321876) gives each draw its own scratch slot.
//! This module, and every `per_draw` that holds one, can go once the
//! oldest Safari the engine supports carries that commit.

use std::sync::Mutex;

/// One small INDIRECT buffer per draw slot, grown as needed and reused
/// frame to frame.
#[derive(Default)]
pub(crate) struct OwnArgs {
    buffers: Vec<wgpu::Buffer>,
}

/// The largest args record: `DrawIndexedIndirect`'s five words.
const RECORD: u64 = 20;

impl OwnArgs {
    /// Makes slots `0..n` (those already made are kept).
    pub fn ensure(&mut self, device: &wgpu::Device, n: usize) {
        while self.buffers.len() < n {
            self.buffers.push(crate::traffic::create_buffer(
                device,
                &wgpu::BufferDescriptor {
                    label: Some("indirect draw args"),
                    size: RECORD,
                    usage: wgpu::BufferUsages::INDIRECT | wgpu::BufferUsages::COPY_DST,
                    mapped_at_creation: false,
                },
            ));
        }
    }

    /// Copies the `bytes` (16 or 20) at `offset` in `src` to slot `slot`
    /// ([`Self::ensure`]d), encoded after what writes them.
    pub fn copy(
        &self,
        encoder: &mut wgpu::CommandEncoder,
        src: &wgpu::Buffer,
        offset: u64,
        slot: usize,
        bytes: u64,
    ) {
        debug_assert!(bytes <= RECORD);
        encoder.copy_buffer_to_buffer(src, offset, &self.buffers[slot], 0, bytes);
    }

    /// The buffer of slot `slot`, its args at offset 0.
    pub fn get(&self, slot: usize) -> &wgpu::Buffer {
        &self.buffers[slot]
    }
}

/// [`OwnArgs`] copied for the draws that read them: each slot a frame's
/// draws ask for ([`Self::drawn`]) is noted, and [`Self::copies`] copies
/// those alone, once each, in a command buffer submitted after the cull
/// and before the frame's draws. A slot copied before it is drawn
/// ([`Self::copy_now`]) is not noted.
#[derive(Default)]
pub(crate) struct DrawnArgs {
    own: OwnArgs,
    noted: Mutex<Noted>,
}

#[derive(Default)]
struct Noted {
    /// One bit per slot of the frame.
    bits: Vec<u64>,
    /// The noted slots, in the order drawn.
    slots: Vec<u32>,
}

impl DrawnArgs {
    /// Starts a frame of `n` slots: none noted yet.
    pub fn begin(&mut self, device: &wgpu::Device, n: usize) {
        self.own.ensure(device, n);
        let noted = self.noted.get_mut().expect("never poisoned");
        noted.bits.clear();
        noted.bits.resize(n.div_ceil(64), 0);
        noted.slots.clear();
    }

    /// Copies slot `slot`'s args from `offset` in `src` now (draws in the
    /// same command buffer, after the copy, read them).
    pub fn copy_now(
        &self,
        encoder: &mut wgpu::CommandEncoder,
        src: &wgpu::Buffer,
        offset: u64,
        slot: usize,
    ) {
        self.own.copy(encoder, src, offset, slot, RECORD);
    }

    /// Slot `slot`'s buffer for a draw that [`Self::copies`] serves.
    pub fn drawn(&self, slot: usize) -> &wgpu::Buffer {
        let mut noted = self.noted.lock().expect("never poisoned");
        let (word, bit) = (slot / 64, 1u64 << (slot % 64));
        if noted.bits[word] & bit == 0 {
            noted.bits[word] |= bit;
            noted.slots.push(slot as u32);
        }
        self.own.get(slot)
    }

    /// Slot `slot`'s buffer for a draw after its [`Self::copy_now`].
    pub fn copied(&self, slot: usize) -> &wgpu::Buffer {
        self.own.get(slot)
    }

    /// The copies of the noted slots, slot `s`'s from `s * 20` in `src`;
    /// `None` when no draw asked for one.
    pub fn copies(
        &self,
        device: &wgpu::Device,
        src: &wgpu::Buffer,
    ) -> Option<wgpu::CommandEncoder> {
        let mut noted = self.noted.lock().expect("never poisoned");
        if noted.slots.is_empty() {
            return None;
        }
        let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
            label: Some("indirect draw args"),
        });
        for &s in &noted.slots {
            self.own
                .copy(&mut encoder, src, s as u64 * RECORD, s as usize, RECORD);
        }
        let Noted { bits, slots } = &mut *noted;
        bits.iter_mut().for_each(|w| *w = 0);
        slots.clear();
        Some(encoder)
    }
}
