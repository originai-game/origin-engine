//! 32-byte shared local deterministic Mulberry32 `RngSlot` (`FrameHeader` `0x80..0xA0`).
//!
//! TypeScript game code steps `rng_state` locally using 32-bit `Math.imul` integer arithmetic
//! matching `og_core::Rng::next_u32()` bit-for-bit, avoiding per-draw FFI round-trips.
//! Rust publishes the slot before entering a system that declares `og.Rng` and commits
//! `rng_state` back into ECS `og.Rng` on return when `rng_dirty != 0`.

use super::frame_header;
use og_api::shared_layout::FRAME_FLAG_RNG_WRITABLE;
use og_core::Rng;

/// Publishes `rng` into `FrameHeader`'s 32B `RngSlot` (`0x80..0xA0`).
pub fn publish(rng: &Rng, writable: bool, bump_epoch: bool) {
    frame_header::update(|h| {
        h.rng_seed = rng.seed();
        h.rng_state = rng.save();
        h.rng_dirty = 0;
        if bump_epoch {
            h.rng_epoch = h.rng_epoch.wrapping_add(1);
        }
        if writable {
            h.flags |= FRAME_FLAG_RNG_WRITABLE;
        } else {
            h.flags &= !FRAME_FLAG_RNG_WRITABLE;
        }
    });
}

/// Commits any JS-side draws from `FrameHeader::rng_state` back into `rng`.
/// Returns `true` if `rng` was updated.
pub fn commit(rng: &mut Rng) -> bool {
    let mut updated = false;
    frame_header::update(|h| {
        if h.rng_dirty != 0 {
            rng.restore(h.rng_state);
            h.rng_dirty = 0;
            updated = true;
        }
        h.flags &= !FRAME_FLAG_RNG_WRITABLE;
    });
    updated
}

/// Reference Mulberry32 step matching `og_core::Rng::next_u32()` and JS `frame-header.ts`.
#[inline]
pub fn step_mulberry32(state: &mut u32) -> u32 {
    *state = state.wrapping_add(0x9e37_79b9);
    let mut value = *state;
    value = (value ^ (value >> 15)).wrapping_mul(value | 1);
    value ^= value.wrapping_add((value ^ (value >> 7)).wrapping_mul(value | 61));
    value ^ (value >> 14)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mulberry32_slot_matches_og_core_rng_100k_draws() {
        let mut core_rng = Rng::new(0x1234_5678);
        publish(&core_rng, true, true);
        let mut h = frame_header::read();
        for _ in 0..100_000 {
            let expected = core_rng.next_u32();
            let actual = step_mulberry32(&mut h.rng_state);
            assert_eq!(actual, expected);
        }
        h.rng_dirty = 1;
        frame_header::write(h);

        let mut synced = Rng::new(0x1234_5678);
        assert!(commit(&mut synced));
        assert_eq!(synced.save(), core_rng.save());
        assert_eq!(synced.next_u32(), core_rng.next_u32());
    }
}
