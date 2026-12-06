//! `OGW2` schema-hash handshake, structured `og_core::Error` scratch encoding,
//! and binary `MQP2` `MemoryQueryPage` writer (`SCRATCH_OFFSET`).

use super::frame_header;
use crate::host::shared;
use og_api::shared_layout::{MQP2_MAGIC, SCRATCH_LEN, SCRATCH_OFFSET};
use og_api::wire::positional::{decode_structured_error, encode_structured_error, fnv1a64};
use og_core::{Error, ErrorCode, Result};

/// Compile-time `OGW2` protocol + core data-plane layout fingerprint.
pub const WIRE_SCHEMA_HASH: u64 =
    fnv1a64(b"ogw2:v2:frame_header=256:cmd_opcodes=12:mqp2:dirty_mask=64:rng_slot=32:errors=14");

/// Validates the TS/host `OGW2` schema hash handshake (`0` = ok, else [`ErrorCode::SchemaMismatch`]).
pub fn handshake(hash_lo: u32, hash_hi: u32) -> u32 {
    let actual = (hash_lo as u64) | ((hash_hi as u64) << 32);
    if actual == WIRE_SCHEMA_HASH {
        frame_header::update(|h| {
            h.schema_hash_lo = hash_lo;
            h.reply_status = 0;
            h.error_code = 0;
            h.error_len = 0;
        });
        0
    } else {
        let err = Error::with_code(
            ErrorCode::SchemaMismatch,
            format!(
                "OGW2 schema hash mismatch: host=0x{actual:016x}, runtime=0x{WIRE_SCHEMA_HASH:016x}"
            ),
        )
        .with_hint("run `sh scripts/gen-api.sh` and rebuild host + JS bundle together");
        write_error(&err);
        ErrorCode::SchemaMismatch as u32
    }
}

/// Writes a structured [`og_core::Error`] into `SCRATCH_OFFSET` and stamps `FrameHeader`.
pub fn write_error(err: &Error) {
    let bytes = encode_structured_error(err);
    let len = bytes.len().min(SCRATCH_LEN);
    shared::with(|buf| {
        buf[SCRATCH_OFFSET..SCRATCH_OFFSET + len].copy_from_slice(&bytes[..len]);
    });
    frame_header::update(|h| {
        h.reply_status = -(err.code() as i32);
        h.error_code = err.code() as u32;
        h.error_len = len as u32;
    });
}

/// Reads back the structured [`og_core::Error`] written into `SCRATCH_OFFSET`.
pub fn read_error() -> Result<Option<Error>> {
    let h = frame_header::read();
    if h.error_code == 0 || h.error_len == 0 {
        return Ok(None);
    }
    let len = (h.error_len as usize).min(SCRATCH_LEN);
    let bytes = shared::with(|buf| buf[SCRATCH_OFFSET..SCRATCH_OFFSET + len].to_vec());
    decode_structured_error(&bytes).map(Some)
}

/// One archetype entry serialized into the fixed binary `MQP2` query page.
#[derive(Clone, Copy, Debug)]
pub struct MqpArchetype<'a> {
    pub view_handle: u32,
    pub count: u32,
    pub types: &'a [u32],
}

/// Writes a fixed-format binary `MQP2` query page directly into `SHARED_BYTES[SCRATCH_OFFSET..]`,
/// eliminating per-archetype `OGWire` length pre-encoding and JS `TextDecoder` overhead.
///
/// Layout (all `u32` little-endian words starting at `SCRATCH_OFFSET`):
/// - `w[0]`: `MQP2_MAGIC` (`0x4D51_5032`)
/// - `w[1]`: `total` (total archetypes in query)
/// - `w[2]`: `tick` (world tick views belong to)
/// - `w[3]`: `epoch` (`layout_epoch`)
/// - `w[4]`: `page_count` (archetypes written in this page)
/// - repeated `page_count` times:
///   - `view_handle: u32`
///   - `count: u32`
///   - `type_count: u32`
///   - `types: [u32; type_count]`
///
/// Returns the number of archetypes written into this page.
pub fn write_mqp2_page(
    total: u32,
    tick: u32,
    epoch: u32,
    archetypes: impl Iterator<Item = MqpArchetype<'static>>,
) -> u32 {
    write_mqp_slice_iter(total, tick, epoch, archetypes)
}

/// Borrowed-lifetime version of [`write_mqp2_page`] for arbitrary slice lifetimes.
pub fn write_mqp_slice_iter<'a>(
    total: u32,
    tick: u32,
    epoch: u32,
    archetypes: impl Iterator<Item = MqpArchetype<'a>>,
) -> u32 {
    shared::with(|buf| {
        let scratch = &mut buf[SCRATCH_OFFSET..SCRATCH_OFFSET + SCRATCH_LEN];
        let max_words = scratch.len() / 4;
        if max_words < 5 {
            return 0;
        }
        let mut cursor = 5usize; // header words: magic, total, tick, epoch, page_count
        let mut written = 0u32;
        for entry in archetypes {
            let needed = 3 + entry.types.len();
            if cursor + needed > max_words {
                break;
            }
            write_u32_at(scratch, cursor, entry.view_handle);
            write_u32_at(scratch, cursor + 1, entry.count);
            write_u32_at(scratch, cursor + 2, entry.types.len() as u32);
            cursor += 3;
            for &ty in entry.types {
                write_u32_at(scratch, cursor, ty);
                cursor += 1;
            }
            written += 1;
        }
        write_u32_at(scratch, 0, MQP2_MAGIC);
        write_u32_at(scratch, 1, total);
        write_u32_at(scratch, 2, tick);
        write_u32_at(scratch, 3, epoch);
        write_u32_at(scratch, 4, written);
        written
    })
}

#[inline]
fn write_u32_at(dst: &mut [u8], word_idx: usize, val: u32) {
    let at = word_idx * 4;
    dst[at..at + 4].copy_from_slice(&val.to_le_bytes());
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mqp2_binary_page_roundtrip() {
        let t0 = [1u32, 4, 7];
        let t1 = [2u32, 9];
        let entries = [
            MqpArchetype {
                view_handle: 11,
                count: 64,
                types: &t0,
            },
            MqpArchetype {
                view_handle: 12,
                count: 8,
                types: &t1,
            },
        ];
        let count = write_mqp_slice_iter(2, 42, 3, entries.into_iter());
        assert_eq!(count, 2);
        shared::with(|buf| {
            let s = &buf[SCRATCH_OFFSET..SCRATCH_OFFSET + 64];
            let word = |i: usize| u32::from_le_bytes(s[i * 4..i * 4 + 4].try_into().unwrap());
            assert_eq!(word(0), MQP2_MAGIC);
            assert_eq!(word(1), 2);
            assert_eq!(word(2), 42);
            assert_eq!(word(3), 3);
            assert_eq!(word(4), 2);
            assert_eq!(word(5), 11);
            assert_eq!(word(6), 64);
            assert_eq!(word(7), 3);
            assert_eq!(word(8), 1);
            assert_eq!(word(9), 4);
            assert_eq!(word(10), 7);
            assert_eq!(word(11), 12);
            assert_eq!(word(12), 8);
            assert_eq!(word(13), 2);
            assert_eq!(word(14), 2);
            assert_eq!(word(15), 9);
        });
    }

    #[test]
    fn handshake_writes_structured_error_on_mismatch() {
        let lo = WIRE_SCHEMA_HASH as u32;
        let hi = (WIRE_SCHEMA_HASH >> 32) as u32;
        assert_eq!(handshake(lo, hi), 0);
        assert_eq!(handshake(lo ^ 1, hi), ErrorCode::SchemaMismatch as u32);
        let decoded = read_error().unwrap().expect("error payload");
        assert_eq!(decoded.code(), ErrorCode::SchemaMismatch);
    }
}
