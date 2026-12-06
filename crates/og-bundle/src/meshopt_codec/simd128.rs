//! SIMD128 meshoptimizer vertex decoder (WASM32 `simd128` hardware path plus
//! lane-exact 16-byte LUT & parallel prefix-sum kernel verified against
//! `scalar` on every target).
//!
//! Uses a 256-entry sentinel-compaction shuffle LUT (`PACK_LUT`) so every
//! 16-byte group of 1/2/4-bit encoded deltas gathers its escape bytes with a
//! single 16-byte swizzle and branchless select, followed by doubling prefix
//! sums (`W = 1`, `W = 2`, `W = 4` + XOR-rot) written single-pass into `dst`.

use super::{
    BITS_V0, BITS_V1, BYTE_GROUP_DECODE_LIMIT, BYTE_GROUP_SIZE, MeshoptScratch, Reader,
    VERTEX_BLOCK_MAX_SIZE,
};

/// For an 8-bit sentinel mask `m`, lane `i` holds the compact variable-tail
/// index `count_ones(m & ((1 << i) - 1))` when bit `i` is set, or `0x80`
/// (which `u8x16_swizzle` zeroes) when bit `i` is clear.
const PACK_LUT: [[u8; 8]; 256] = {
    let mut table = [[0x80u8; 8]; 256];
    let mut m = 0usize;
    while m < 256 {
        let mut idx = 0u8;
        let mut i = 0usize;
        while i < 8 {
            if (m & (1 << i)) != 0 {
                table[m][i] = idx;
                idx += 1;
            }
            i += 1;
        }
        m += 1;
    }
    table
};

/// Unpacks the 16 small-value lanes for a `bits ∈ {1, 2, 4}` group header.
#[inline]
fn unpack_group_header(header: &[u8], bits: u32) -> [u8; 16] {
    let mut vals = [0u8; 16];
    match bits {
        4 => {
            for hb in 0..8 {
                let b = header[hb];
                vals[hb * 2] = b >> 4;
                vals[hb * 2 + 1] = b & 0x0f;
            }
        }
        2 => {
            for hb in 0..4 {
                let b = header[hb];
                vals[hb * 4] = b >> 6;
                vals[hb * 4 + 1] = (b >> 4) & 3;
                vals[hb * 4 + 2] = (b >> 2) & 3;
                vals[hb * 4 + 3] = b & 3;
            }
        }
        1 => {
            // 1-bit groups store their bits reversed within each header byte.
            for hb in 0..2 {
                let b = header[hb];
                for bit in 0..8 {
                    vals[hb * 8 + bit] = (b >> bit) & 1;
                }
            }
        }
        _ => unreachable!("unpack_group_header only handles 1/2/4-bit groups"),
    }
    vals
}

/// Builds the 16-byte swizzle index vector and total escape byte count from
/// the 16 unpacked lanes and their sentinel value (`1`, `3`, or `15`).
#[inline]
fn build_swizzle_indices(vals: &[u8; 16], sentinel: u8) -> ([u8; 16], usize) {
    let mut m_lo = 0u8;
    let mut m_hi = 0u8;
    for i in 0..8 {
        m_lo |= u8::from(vals[i] == sentinel) << i;
        m_hi |= u8::from(vals[8 + i] == sentinel) << i;
    }
    let cnt_lo = m_lo.count_ones() as u8;
    let cnt_hi = m_hi.count_ones() as u8;
    let lo = PACK_LUT[m_lo as usize];
    let hi = PACK_LUT[m_hi as usize];
    let mut idx = [0u8; 16];
    for i in 0..8 {
        idx[i] = lo[i];
        idx[8 + i] = hi[i].wrapping_add(cnt_lo);
    }
    (idx, (cnt_lo + cnt_hi) as usize)
}

#[cfg(all(target_arch = "wasm32", target_feature = "simd128"))]
mod hw {
    use core::arch::wasm32::*;

    #[inline]
    pub(super) fn load16(s: &[u8]) -> v128 {
        u8x16(
            s[0], s[1], s[2], s[3], s[4], s[5], s[6], s[7], s[8], s[9], s[10], s[11], s[12], s[13],
            s[14], s[15],
        )
    }

    #[inline]
    pub(super) fn store16(v: v128, dst: &mut [u8]) {
        let arr: [u8; 16] = [
            u8x16_extract_lane::<0>(v),
            u8x16_extract_lane::<1>(v),
            u8x16_extract_lane::<2>(v),
            u8x16_extract_lane::<3>(v),
            u8x16_extract_lane::<4>(v),
            u8x16_extract_lane::<5>(v),
            u8x16_extract_lane::<6>(v),
            u8x16_extract_lane::<7>(v),
            u8x16_extract_lane::<8>(v),
            u8x16_extract_lane::<9>(v),
            u8x16_extract_lane::<10>(v),
            u8x16_extract_lane::<11>(v),
            u8x16_extract_lane::<12>(v),
            u8x16_extract_lane::<13>(v),
            u8x16_extract_lane::<14>(v),
            u8x16_extract_lane::<15>(v),
        ];
        dst[..16].copy_from_slice(&arr);
    }

    /// Branchless 16-byte group combine via `u8x16_swizzle` + `v128_bitselect`.
    #[inline]
    pub(super) fn combine_group(
        vals: &[u8; 16],
        idx: &[u8; 16],
        tail16: &[u8],
        sentinel: u8,
    ) -> [u8; 16] {
        let v_vals = load16(vals);
        let v_idx = load16(idx);
        let v_tail = load16(tail16);
        let gathered = u8x16_swizzle(v_tail, v_idx);
        let mask = u8x16_eq(v_vals, u8x16_splat(sentinel));
        let merged = v128_bitselect(gathered, v_vals, mask);
        let mut out = [0u8; 16];
        store16(merged, &mut out);
        out
    }

    /// 16-lane u8 unzigzag + 4-step doubling prefix sum + carry add.
    #[inline]
    pub(super) fn prefix_sum_w1(chunk: &[u8; 16], carry: u8) -> ([u8; 16], u8) {
        let v = load16(chunk);
        let half = u8x16_shr(v, 1);
        let sign = i8x16_neg(v128_and(v, u8x16_splat(1)));
        let mut s = v128_xor(half, sign);
        let z = u8x16_splat(0);
        s = i8x16_add(
            s,
            i8x16_shuffle::<16, 0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14>(s, z),
        );
        s = i8x16_add(
            s,
            i8x16_shuffle::<16, 16, 0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13>(s, z),
        );
        s = i8x16_add(
            s,
            i8x16_shuffle::<16, 16, 16, 16, 0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11>(s, z),
        );
        s = i8x16_add(
            s,
            i8x16_shuffle::<16, 16, 16, 16, 16, 16, 16, 16, 0, 1, 2, 3, 4, 5, 6, 7>(s, z),
        );
        s = i8x16_add(s, u8x16_splat(carry));
        let mut out = [0u8; 16];
        store16(s, &mut out);
        (out, out[15])
    }

    /// 8-lane u16 unzigzag + 3-step doubling prefix sum + carry add.
    #[inline]
    pub(super) fn prefix_sum_w2(lo: &[u8; 8], hi: &[u8; 8], carry: u16) -> ([u16; 8], u16) {
        let v = u16x8(
            u16::from_le_bytes([lo[0], hi[0]]),
            u16::from_le_bytes([lo[1], hi[1]]),
            u16::from_le_bytes([lo[2], hi[2]]),
            u16::from_le_bytes([lo[3], hi[3]]),
            u16::from_le_bytes([lo[4], hi[4]]),
            u16::from_le_bytes([lo[5], hi[5]]),
            u16::from_le_bytes([lo[6], hi[6]]),
            u16::from_le_bytes([lo[7], hi[7]]),
        );
        let half = u16x8_shr(v, 1);
        let sign = i16x8_neg(v128_and(v, u16x8_splat(1)));
        let mut s = v128_xor(half, sign);
        let z = u16x8_splat(0);
        s = i16x8_add(s, u16x8_shuffle::<8, 0, 1, 2, 3, 4, 5, 6>(s, z));
        s = i16x8_add(s, u16x8_shuffle::<8, 8, 0, 1, 2, 3, 4, 5>(s, z));
        s = i16x8_add(s, u16x8_shuffle::<8, 8, 8, 8, 0, 1, 2, 3>(s, z));
        s = i16x8_add(s, u16x8_splat(carry));
        let out = [
            u16x8_extract_lane::<0>(s),
            u16x8_extract_lane::<1>(s),
            u16x8_extract_lane::<2>(s),
            u16x8_extract_lane::<3>(s),
            u16x8_extract_lane::<4>(s),
            u16x8_extract_lane::<5>(s),
            u16x8_extract_lane::<6>(s),
            u16x8_extract_lane::<7>(s),
        ];
        (out, out[7])
    }

    /// 4-lane u32 rotate-left + 2-step doubling prefix XOR + carry XOR.
    #[inline]
    pub(super) fn prefix_xor_w4(
        p0: &[u8; 4],
        p1: &[u8; 4],
        p2: &[u8; 4],
        p3: &[u8; 4],
        rot: u32,
        carry: u32,
    ) -> ([u32; 4], u32) {
        let mut s = u32x4(
            u32::from_le_bytes([p0[0], p1[0], p2[0], p3[0]]).rotate_left(rot),
            u32::from_le_bytes([p0[1], p1[1], p2[1], p3[1]]).rotate_left(rot),
            u32::from_le_bytes([p0[2], p1[2], p2[2], p3[2]]).rotate_left(rot),
            u32::from_le_bytes([p0[3], p1[3], p2[3], p3[3]]).rotate_left(rot),
        );
        let z = u32x4_splat(0);
        s = v128_xor(s, u32x4_shuffle::<4, 0, 1, 2>(s, z));
        s = v128_xor(s, u32x4_shuffle::<4, 4, 0, 1>(s, z));
        s = v128_xor(s, u32x4_splat(carry));
        let out = [
            u32x4_extract_lane::<0>(s),
            u32x4_extract_lane::<1>(s),
            u32x4_extract_lane::<2>(s),
            u32x4_extract_lane::<3>(s),
        ];
        (out, out[3])
    }
}

/// Portable lane-exact mirror of the `v128` primitives above (used when
/// compiling without `wasm32 + simd128`, including native parity unit tests).
#[cfg(not(all(target_arch = "wasm32", target_feature = "simd128")))]
mod hw {
    #[inline]
    pub(super) fn combine_group(
        vals: &[u8; 16],
        idx: &[u8; 16],
        tail16: &[u8],
        sentinel: u8,
    ) -> [u8; 16] {
        let mut out = [0u8; 16];
        for i in 0..16 {
            let gathered = if idx[i] < 16 {
                tail16[idx[i] as usize]
            } else {
                0
            };
            out[i] = if vals[i] == sentinel {
                gathered
            } else {
                vals[i]
            };
        }
        out
    }

    #[inline]
    pub(super) fn prefix_sum_w1(chunk: &[u8; 16], carry: u8) -> ([u8; 16], u8) {
        let mut s = [0u8; 16];
        for i in 0..16 {
            let v = chunk[i];
            s[i] = (v >> 1) ^ 0u8.wrapping_sub(v & 1);
        }
        for shift in [1usize, 2, 4, 8] {
            let prev = s;
            for i in shift..16 {
                s[i] = s[i].wrapping_add(prev[i - shift]);
            }
        }
        for lane in &mut s {
            *lane = lane.wrapping_add(carry);
        }
        (s, s[15])
    }

    #[inline]
    pub(super) fn prefix_sum_w2(lo: &[u8; 8], hi: &[u8; 8], carry: u16) -> ([u16; 8], u16) {
        let mut s = [0u16; 8];
        for i in 0..8 {
            let v = u16::from_le_bytes([lo[i], hi[i]]);
            s[i] = (v >> 1) ^ 0u16.wrapping_sub(v & 1);
        }
        for shift in [1usize, 2, 4] {
            let prev = s;
            for i in shift..8 {
                s[i] = s[i].wrapping_add(prev[i - shift]);
            }
        }
        for lane in &mut s {
            *lane = lane.wrapping_add(carry);
        }
        (s, s[7])
    }

    #[inline]
    pub(super) fn prefix_xor_w4(
        p0: &[u8; 4],
        p1: &[u8; 4],
        p2: &[u8; 4],
        p3: &[u8; 4],
        rot: u32,
        carry: u32,
    ) -> ([u32; 4], u32) {
        let mut s = [0u32; 4];
        for i in 0..4 {
            s[i] = u32::from_le_bytes([p0[i], p1[i], p2[i], p3[i]]).rotate_left(rot);
        }
        for shift in [1usize, 2] {
            let prev = s;
            for i in shift..4 {
                s[i] ^= prev[i - shift];
            }
        }
        for lane in &mut s {
            *lane ^= carry;
        }
        (s, s[3])
    }
}

#[inline]
fn decode_bytes_group_simd(r: &mut Reader<'_>, out: &mut [u8], bits: u32) {
    match bits {
        0 => out[..BYTE_GROUP_SIZE].fill(0),
        8 => {
            out[..BYTE_GROUP_SIZE].copy_from_slice(&r.data[r.pos..r.pos + BYTE_GROUP_SIZE]);
            r.pos += BYTE_GROUP_SIZE;
        }
        1 | 2 | 4 => {
            let header_bytes = (BYTE_GROUP_SIZE * bits as usize) / 8;
            let var = r.pos + header_bytes;
            let sentinel = ((1u32 << bits) - 1) as u8;
            let vals = unpack_group_header(&r.data[r.pos..var], bits);
            let (idx, used) = build_swizzle_indices(&vals, sentinel);
            let merged = hw::combine_group(&vals, &idx, &r.data[var..var + 16], sentinel);
            out[..16].copy_from_slice(&merged);
            r.pos = var + used;
        }
        _ => unreachable!("bit widths come from the codec tables"),
    }
}

fn decode_bytes_simd(r: &mut Reader<'_>, buffer: &mut [u8], bits: &[u32]) -> Option<()> {
    debug_assert!(buffer.len().is_multiple_of(BYTE_GROUP_SIZE));
    let groups = buffer.len() / BYTE_GROUP_SIZE;
    let header_size = groups.div_ceil(4);
    if r.left() < header_size {
        return None;
    }
    let header = r.pos;
    r.pos += header_size;
    for g in 0..groups {
        if r.left() < BYTE_GROUP_DECODE_LIMIT {
            return None;
        }
        let bitsk = (r.data[header + g / 4] >> ((g % 4) * 2)) & 3;
        decode_bytes_group_simd(
            r,
            &mut buffer[g * BYTE_GROUP_SIZE..],
            *bits.get(bitsk as usize)?,
        );
    }
    Some(())
}

fn decode_deltas_w1_simd(
    planes_buf: &[u8],
    dst: &mut [u8],
    k: usize,
    vertex_count: usize,
    vertex_size: usize,
    last_vertex: &[u8],
) {
    let aligned = vertex_count.div_ceil(BYTE_GROUP_SIZE) * BYTE_GROUP_SIZE;
    for sub in 0..4 {
        let plane = &planes_buf[sub * VERTEX_BLOCK_MAX_SIZE..][..aligned];
        let mut carry = last_vertex[k + sub];
        let mut base = 0usize;
        while base < vertex_count {
            let chunk: &[u8; 16] = plane[base..base + 16].try_into().expect("16-byte chunk");
            let (vals, next_carry) = hw::prefix_sum_w1(chunk, carry);
            carry = next_carry;
            let count = 16.min(vertex_count - base);
            for (j, &b) in vals.iter().take(count).enumerate() {
                dst[(base + j) * vertex_size + k + sub] = b;
            }
            base += 16;
        }
    }
}

fn decode_deltas_w2_simd(
    planes_buf: &[u8],
    dst: &mut [u8],
    k: usize,
    vertex_count: usize,
    vertex_size: usize,
    last_vertex: &[u8],
) {
    let aligned = vertex_count.div_ceil(BYTE_GROUP_SIZE) * BYTE_GROUP_SIZE;
    for sub in [0usize, 2] {
        let p0 = &planes_buf[sub * VERTEX_BLOCK_MAX_SIZE..][..aligned];
        let p1 = &planes_buf[(sub + 1) * VERTEX_BLOCK_MAX_SIZE..][..aligned];
        let mut carry = u16::from_le_bytes([last_vertex[k + sub], last_vertex[k + sub + 1]]);
        let mut base = 0usize;
        while base < vertex_count {
            let lo: &[u8; 8] = p0[base..base + 8].try_into().expect("8-byte chunk");
            let hi: &[u8; 8] = p1[base..base + 8].try_into().expect("8-byte chunk");
            let (vals, next_carry) = hw::prefix_sum_w2(lo, hi, carry);
            carry = next_carry;
            let count = 8.min(vertex_count - base);
            for (j, &v) in vals.iter().take(count).enumerate() {
                let off = (base + j) * vertex_size + k + sub;
                dst[off..off + 2].copy_from_slice(&v.to_le_bytes());
            }
            base += 8;
        }
    }
}

fn decode_deltas_w4_xor_simd(
    planes_buf: &[u8],
    dst: &mut [u8],
    k: usize,
    vertex_count: usize,
    vertex_size: usize,
    last_vertex: &[u8],
    rot: u32,
) {
    let aligned = vertex_count.div_ceil(BYTE_GROUP_SIZE) * BYTE_GROUP_SIZE;
    let p0 = &planes_buf[..aligned];
    let p1 = &planes_buf[VERTEX_BLOCK_MAX_SIZE..VERTEX_BLOCK_MAX_SIZE + aligned];
    let p2 = &planes_buf[2 * VERTEX_BLOCK_MAX_SIZE..2 * VERTEX_BLOCK_MAX_SIZE + aligned];
    let p3 = &planes_buf[3 * VERTEX_BLOCK_MAX_SIZE..3 * VERTEX_BLOCK_MAX_SIZE + aligned];
    let mut carry = u32::from_le_bytes([
        last_vertex[k],
        last_vertex[k + 1],
        last_vertex[k + 2],
        last_vertex[k + 3],
    ]);
    let mut base = 0usize;
    while base < vertex_count {
        let c0: &[u8; 4] = p0[base..base + 4].try_into().expect("4-byte chunk");
        let c1: &[u8; 4] = p1[base..base + 4].try_into().expect("4-byte chunk");
        let c2: &[u8; 4] = p2[base..base + 4].try_into().expect("4-byte chunk");
        let c3: &[u8; 4] = p3[base..base + 4].try_into().expect("4-byte chunk");
        let (vals, next_carry) = hw::prefix_xor_w4(c0, c1, c2, c3, rot, carry);
        carry = next_carry;
        let count = 4.min(vertex_count - base);
        for (j, &v) in vals.iter().take(count).enumerate() {
            let off = (base + j) * vertex_size + k;
            dst[off..off + 4].copy_from_slice(&v.to_le_bytes());
        }
        base += 4;
    }
}

#[allow(clippy::too_many_arguments)]
pub(super) fn decode_vertex_block(
    r: &mut Reader<'_>,
    dst: &mut [u8],
    vertex_count: usize,
    vertex_size: usize,
    channels: Option<&[u8]>,
    version: u8,
    scratch: &mut MeshoptScratch,
) -> Option<()> {
    let aligned = vertex_count.div_ceil(BYTE_GROUP_SIZE) * BYTE_GROUP_SIZE;
    let control_size = if version == 0 { 0 } else { vertex_size / 4 };
    if r.left() < control_size {
        return None;
    }
    let control = r.pos;
    r.pos += control_size;
    for k in (0..vertex_size).step_by(4) {
        let ctrl_byte = if version == 0 {
            0
        } else {
            r.data[control + k / 4]
        };
        for j in 0..4 {
            let ctrl = (ctrl_byte >> (j * 2)) & 3;
            let plane =
                &mut scratch.planes[j * VERTEX_BLOCK_MAX_SIZE..j * VERTEX_BLOCK_MAX_SIZE + aligned];
            match ctrl {
                3 => {
                    if r.left() < vertex_count {
                        return None;
                    }
                    plane[..vertex_count].copy_from_slice(&r.data[r.pos..r.pos + vertex_count]);
                    plane[vertex_count..aligned].fill(0);
                    r.pos += vertex_count;
                }
                2 => plane[..aligned].fill(0),
                _ => {
                    let bits: &[u32] = if version == 0 {
                        &BITS_V0
                    } else {
                        &BITS_V1[ctrl as usize..]
                    };
                    decode_bytes_simd(r, plane, bits)?;
                }
            }
        }
        let channel = channels.map_or(0, |c| c[k / 4]);
        match channel & 3 {
            0 => decode_deltas_w1_simd(
                &*scratch.planes,
                dst,
                k,
                vertex_count,
                vertex_size,
                &scratch.last_vertex,
            ),
            1 => decode_deltas_w2_simd(
                &*scratch.planes,
                dst,
                k,
                vertex_count,
                vertex_size,
                &scratch.last_vertex,
            ),
            2 => decode_deltas_w4_xor_simd(
                &*scratch.planes,
                dst,
                k,
                vertex_count,
                vertex_size,
                &scratch.last_vertex,
                (32 - (channel as u32 >> 4)) & 31,
            ),
            _ => return None,
        }
    }
    let last_start = vertex_size * (vertex_count - 1);
    scratch.last_vertex[..vertex_size].copy_from_slice(&dst[last_start..last_start + vertex_size]);
    Some(())
}
