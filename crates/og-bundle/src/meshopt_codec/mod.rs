//! Zero-allocation single-pass pure-Rust decoders for meshoptimizer's vertex
//! codec (versions 0 and 1) and index codec (versions 0 and 1), split cleanly
//! into scalar and WASM32 SIMD128 kernels.
//!
//! Malformed input is always an error value, never a panic. Callers decoding
//! multiple primitives reuse a single [`MeshoptScratch`] via
//! [`decode_vertex_buffer_into`] to perform zero intermediate heap allocations
//! and zero transpose buffer copies.

mod scalar;
mod simd128;

pub(super) const VERTEX_HEADER: u8 = 0xa0;
pub(super) const INDEX_HEADER: u8 = 0xe0;
pub(super) const VERTEX_BLOCK_SIZE_BYTES: usize = 8192;
pub(super) const VERTEX_BLOCK_MAX_SIZE: usize = 256;
pub(super) const BYTE_GROUP_SIZE: usize = 16;
pub(super) const BYTE_GROUP_DECODE_LIMIT: usize = 24;
pub(super) const TAIL_MIN_SIZE_V0: usize = 32;
pub(super) const TAIL_MIN_SIZE_V1: usize = 24;
pub(super) const BITS_V0: [u32; 4] = [0, 2, 4, 8];
pub(super) const BITS_V1: [u32; 5] = [0, 1, 2, 4, 8];

#[inline]
fn vertex_block_size(vertex_size: usize) -> usize {
    let result = (VERTEX_BLOCK_SIZE_BYTES / vertex_size) & !(BYTE_GROUP_SIZE - 1);
    result.min(VERTEX_BLOCK_MAX_SIZE)
}

pub(super) struct Reader<'a> {
    pub(super) data: &'a [u8],
    pub(super) pos: usize,
    pub(super) end: usize,
}

impl Reader<'_> {
    #[inline]
    pub(super) fn left(&self) -> usize {
        self.end - self.pos
    }
}

/// Reusable scratch space for [`decode_vertex_buffer_into`].
/// Holds 4 independent 256-byte planes (1 KiB) plus the rolling `last_vertex`
/// buffer so decoding any number of primitives allocates zero temporary heap
/// memory and performs zero per-plane stack copies or transpose copies.
pub struct MeshoptScratch {
    pub(super) planes: Box<[u8; VERTEX_BLOCK_MAX_SIZE * 4]>,
    pub(super) last_vertex: [u8; 256],
}

impl Default for MeshoptScratch {
    fn default() -> Self {
        Self::new()
    }
}

impl MeshoptScratch {
    pub fn new() -> Self {
        Self {
            planes: Box::new([0u8; VERTEX_BLOCK_MAX_SIZE * 4]),
            last_vertex: [0u8; 256],
        }
    }
}

fn decode_vertex_buffer_with(
    encoded: &[u8],
    vertex_count: usize,
    vertex_size: usize,
    dst: &mut [u8],
    scratch: &mut MeshoptScratch,
    use_simd: bool,
) -> Result<(), String> {
    if vertex_size == 0 || vertex_size > 256 || !vertex_size.is_multiple_of(4) {
        return Err(format!(
            "vertex size {vertex_size} is not a multiple of 4 up to 256"
        ));
    }
    let expected = vertex_count
        .checked_mul(vertex_size)
        .ok_or_else(|| "vertex buffer byte length overflow".to_string())?;
    if dst.len() != expected {
        return Err(format!(
            "destination slice has {} bytes, expected {expected}",
            dst.len()
        ));
    }
    let malformed = || "malformed meshopt vertex stream".to_string();
    let header = *encoded.first().ok_or_else(malformed)?;
    if header & 0xf0 != VERTEX_HEADER {
        return Err("not a meshopt vertex stream".into());
    }
    let version = header & 0x0f;
    if version > 1 {
        return Err(format!(
            "meshopt vertex codec version {version} is not supported"
        ));
    }
    let tail_size = vertex_size + if version == 0 { 0 } else { vertex_size / 4 };
    let tail_min = if version == 0 {
        TAIL_MIN_SIZE_V0
    } else {
        TAIL_MIN_SIZE_V1
    };
    let tail_pad = tail_size.max(tail_min);
    if encoded.len() - 1 < tail_pad {
        return Err(malformed());
    }
    let tail = encoded.len() - tail_size;
    scratch.last_vertex[..vertex_size].copy_from_slice(&encoded[tail..tail + vertex_size]);
    let channels = (version != 0).then(|| &encoded[tail + vertex_size..]);
    let block = vertex_block_size(vertex_size);
    let mut r = Reader {
        data: encoded,
        pos: 1,
        end: encoded.len(),
    };
    let mut offset = 0;
    while offset < vertex_count {
        let n = block.min(vertex_count - offset);
        let slice = &mut dst[offset * vertex_size..(offset + n) * vertex_size];
        let ok = if use_simd {
            simd128::decode_vertex_block(&mut r, slice, n, vertex_size, channels, version, scratch)
        } else {
            scalar::decode_vertex_block(&mut r, slice, n, vertex_size, channels, version, scratch)
        };
        ok.ok_or_else(malformed)?;
        offset += n;
    }
    if r.left() != tail_pad {
        return Err(malformed());
    }
    Ok(())
}

/// Decodes `vertex_count` vertices of `vertex_size` bytes directly into `dst`
/// in a single pass using a reusable [`MeshoptScratch`] (zero heap allocations).
pub fn decode_vertex_buffer_into(
    encoded: &[u8],
    vertex_count: usize,
    vertex_size: usize,
    dst: &mut [u8],
    scratch: &mut MeshoptScratch,
) -> Result<(), String> {
    let use_simd = cfg!(all(target_arch = "wasm32", target_feature = "simd128"));
    decode_vertex_buffer_with(encoded, vertex_count, vertex_size, dst, scratch, use_simd)
}

/// Maximum decoded vertex buffer size accepted from untrusted meshopt streams.
const MAX_VERTEX_BYTES: usize = 256 * 1024 * 1024;
/// Maximum decoded index count accepted from untrusted meshopt streams.
const MAX_INDEX_COUNT: usize = 64 * 1024 * 1024;

/// Decodes `vertex_count` vertices of `vertex_size` bytes (a multiple of 4,
/// at most 256) from a meshopt vertex stream.
pub fn decode_vertex_buffer(
    encoded: &[u8],
    vertex_count: usize,
    vertex_size: usize,
) -> Result<Vec<u8>, String> {
    if vertex_count > 0 && encoded.is_empty() {
        return Err("truncated meshopt vertex buffer".to_string());
    }
    let expected = vertex_count
        .checked_mul(vertex_size)
        .filter(|&n| n <= MAX_VERTEX_BYTES)
        .ok_or_else(|| "vertex buffer byte length overflow".to_string())?;
    let mut out = vec![0u8; expected];
    let mut scratch = MeshoptScratch::new();
    decode_vertex_buffer_into(encoded, vertex_count, vertex_size, &mut out, &mut scratch)?;
    Ok(out)
}

/// Decodes `dst.len()` (a multiple of 3) triangle indices directly into `dst`.
pub fn decode_index_buffer_into(encoded: &[u8], dst: &mut [u32]) -> Result<(), String> {
    scalar::decode_index_buffer_into(encoded, dst)
}

/// Decodes `index_count` (a multiple of 3) indices from a meshopt index buffer.
pub fn decode_index_buffer(encoded: &[u8], index_count: usize) -> Result<Vec<u32>, String> {
    if index_count > 0 && encoded.is_empty() {
        return Err("truncated meshopt index buffer".to_string());
    }
    if index_count > MAX_INDEX_COUNT {
        return Err("index buffer count exceeds limit".to_string());
    }
    let mut out = vec![0u32; index_count];
    decode_index_buffer_into(encoded, &mut out)?;
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Deterministic synthetic meshopt vertex stream encoder covering v0/v1,
    /// all control modes (0, 1, 2=zero, 3=literal), all bit widths (0, 1, 2, 4, 8),
    /// sentinel escapes, and all channel delta modes (W=1, W=2, W=4 xor-rot).
    fn synth_stream(seed: u64, version: u8, vertex_count: usize, vertex_size: usize) -> Vec<u8> {
        let mut s = seed ^ 0x9E37_79B9_7F4A_7C15;
        let mut next_u64 = || -> u64 {
            s = s.wrapping_add(0x9E37_79B9_7F4A_7C15);
            let mut z = s;
            z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
            z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
            z ^ (z >> 31)
        };
        let mut out = vec![VERTEX_HEADER | version];
        let block = vertex_block_size(vertex_size);
        let mut offset = 0usize;
        while offset < vertex_count {
            let n = block.min(vertex_count - offset);
            let aligned = n.div_ceil(BYTE_GROUP_SIZE) * BYTE_GROUP_SIZE;
            let groups = aligned / BYTE_GROUP_SIZE;
            let mut ctrls = vec![0u8; vertex_size / 4];
            if version == 1 {
                for c in &mut ctrls {
                    *c = (next_u64() & 0xff) as u8;
                }
                out.extend_from_slice(&ctrls);
            }
            for &ctrl_byte in &ctrls {
                for j in 0..4 {
                    let ctrl = (ctrl_byte >> (j * 2)) & 3;
                    match ctrl {
                        3 => {
                            for _ in 0..n {
                                out.push((next_u64() & 0xff) as u8);
                            }
                        }
                        2 => {}
                        _ => {
                            let bits_table: &[u32] = if version == 0 {
                                &BITS_V0
                            } else {
                                &BITS_V1[ctrl as usize..]
                            };
                            let header_size = groups.div_ceil(4);
                            let mut gheaders = vec![0u8; header_size];
                            let mut gbits = Vec::with_capacity(groups);
                            for g in 0..groups {
                                let bk = (next_u64() & 3) as u8;
                                gheaders[g / 4] |= bk << ((g % 4) * 2);
                                gbits.push(bits_table[bk as usize]);
                            }
                            out.extend_from_slice(&gheaders);
                            for bits in gbits {
                                match bits {
                                    0 => {}
                                    8 => {
                                        for _ in 0..16 {
                                            out.push((next_u64() & 0xff) as u8);
                                        }
                                    }
                                    1 | 2 | 4 => {
                                        let hbytes = (16 * bits as usize) / 8;
                                        let sentinel = (1u32 << bits) - 1;
                                        let per_byte = 8 / bits;
                                        let mut escapes = 0usize;
                                        for _ in 0..hbytes {
                                            let hb = (next_u64() & 0xff) as u8;
                                            out.push(hb);
                                            let mut byte = if bits == 1 {
                                                hb.reverse_bits() as u32
                                            } else {
                                                hb as u32
                                            };
                                            for _ in 0..per_byte {
                                                let enc = (byte >> (8 - bits)) & sentinel;
                                                byte = (byte << bits) & 0xff;
                                                if enc == sentinel {
                                                    escapes += 1;
                                                }
                                            }
                                        }
                                        for _ in 0..escapes {
                                            out.push((next_u64() & 0xff) as u8);
                                        }
                                    }
                                    _ => unreachable!(),
                                }
                            }
                        }
                    }
                }
            }
            offset += n;
        }
        let tail_size = vertex_size + if version == 0 { 0 } else { vertex_size / 4 };
        let tail_min = if version == 0 {
            TAIL_MIN_SIZE_V0
        } else {
            TAIL_MIN_SIZE_V1
        };
        let pad = tail_size.max(tail_min) - tail_size;
        out.resize(out.len() + pad, 0);
        for _ in 0..vertex_size {
            out.push((next_u64() & 0xff) as u8);
        }
        if version == 1 {
            for _ in 0..(vertex_size / 4) {
                let mode = (next_u64() % 3) as u8; // 0=W1, 1=W2, 2=W4 xor-rot
                let rot = ((next_u64() & 0x0f) as u8) << 4;
                out.push(rot | mode);
            }
        }
        out
    }

    #[test]
    fn scalar_and_simd128_are_bit_exact_across_modes_and_sizes() {
        let mut scratch_scalar = MeshoptScratch::new();
        let mut scratch_simd = MeshoptScratch::new();
        let cases = [
            (0u8, 1usize, 4usize),
            (0, 15, 12),
            (0, 16, 16),
            (0, 17, 20),
            (0, 300, 16),
            (1, 1, 4),
            (1, 7, 12),
            (1, 16, 16),
            (1, 31, 20),
            (1, 128, 32),
            (1, 256, 16),
            (1, 513, 24),
            (1, 19, 64),
        ];
        for (idx, &(version, count, stride)) in cases.iter().enumerate() {
            for rep in 0..6u64 {
                let encoded = synth_stream((idx as u64) * 97 + rep + 1, version, count, stride);
                let mut out_scalar = vec![0u8; count * stride];
                let mut out_simd = vec![0u8; count * stride];
                decode_vertex_buffer_with(
                    &encoded,
                    count,
                    stride,
                    &mut out_scalar,
                    &mut scratch_scalar,
                    false,
                )
                .expect("scalar decode");
                decode_vertex_buffer_with(
                    &encoded,
                    count,
                    stride,
                    &mut out_simd,
                    &mut scratch_simd,
                    true,
                )
                .expect("simd128 decode");
                assert_eq!(
                    out_scalar, out_simd,
                    "bit mismatch for version={version} count={count} stride={stride} rep={rep}"
                );
            }
        }
    }

    #[test]
    fn reusable_scratch_matches_fresh_decode_and_rejects_malformed() {
        let s1 = synth_stream(11, 1, 37, 16);
        let s2 = synth_stream(22, 0, 73, 12);
        let mut reused = MeshoptScratch::new();
        let mut d1 = vec![0u8; 37 * 16];
        let mut d2 = vec![0u8; 73 * 12];
        decode_vertex_buffer_into(&s1, 37, 16, &mut d1, &mut reused).expect("d1");
        decode_vertex_buffer_into(&s2, 73, 12, &mut d2, &mut reused).expect("d2");
        assert_eq!(d1, decode_vertex_buffer(&s1, 37, 16).expect("fresh d1"));
        assert_eq!(d2, decode_vertex_buffer(&s2, 73, 12).expect("fresh d2"));
        assert!(decode_vertex_buffer(&[], 1, 16).is_err());
        assert!(decode_vertex_buffer(&[0x00; 64], 1, 16).is_err());
        assert!(decode_vertex_buffer(&[VERTEX_HEADER | 2; 64], 1, 16).is_err());
        assert!(decode_vertex_buffer_into(&s1, 37, 16, &mut d1[..10], &mut reused).is_err());
    }
}
