//! Binary `MQP2` `MemoryQueryPage` writer (`SCRATCH_OFFSET`).

use crate::host::shared;
use og_api::shared_layout::{MQP2_MAGIC, SCRATCH_LEN, SCRATCH_OFFSET};

/// One archetype entry serialized into the fixed binary `MQP2` query page.
#[derive(Clone, Copy, Debug)]
pub struct MqpArchetype<'a> {
    pub view_handle: u32,
    pub count: u32,
    pub types: &'a [u32],
}

/// Writes a fixed-format binary `MQP2` query page directly into `SHARED_BYTES[SCRATCH_OFFSET..]`.
///
/// Layout (`u32` little-endian words starting at `SCRATCH_OFFSET`):
/// `[MQP2_MAGIC, total, tick, epoch, page_count, (view_handle, count, type_count, types...)...]`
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
        let mut cursor = 5usize;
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
}
