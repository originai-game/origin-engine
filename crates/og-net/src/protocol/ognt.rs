//! Compact binary lockstep & rollback wire protocol (`OGNT`).
//!
//! Eliminates 60 Hz JSON+base64 serialization overhead and multi-megabyte
//! head-of-line blocking for start/late-join/desync snapshots by splitting
//! LZ4-compressed snapshots into bounded 64 KiB verified chunks.
//!
//! Frame layout (all integers little-endian):
//! ```text
//! Header (5 B): [magic: 2 B = b"OG"] [tag: 1 B] [epoch: 2 B LE]
//!
//! 0x01 INPUT_BATCH:
//!   [seat: 1 B] [ack_tick: 8 B] [first_tick: 8 B] [hold_since: 8 B (u64::MAX=none)]
//!   [count: 1 B (<=64)]
//!   repeat count: [len: u16 LE] [bytes: len B]
//!
//! 0x02 HASH_BATCH:
//!   [first_tick: 8 B] [count: 1 B] [hashes: count * 8 B]
//!
//! 0x03 SNAPSHOT_CHUNK:
//!   [transfer_id: 4 B] [kind: 1 B] [tick: 8 B]
//!   [chunk_idx: 2 B] [total_chunks: 2 B] [uncompressed_len: 4 B]
//!   [digest: 16 B] [payload_len: 4 B] [lz4_chunk: payload_len B]
//!
//! 0x04 SNAPSHOT_ACK:
//!   [transfer_id: 4 B] [next_expected: 2 B]
//!
//! 0x05 CONTROL:
//!   [op: 1 B] [payload_len: 4 B] [payload: payload_len B]
//! ```

use og_core::hash::StableHasher;
use std::collections::BTreeMap;

/// Two-byte binary frame magic (`"OG"`).
pub const OGNT_MAGIC: [u8; 2] = *b"OG";

pub const TAG_INPUT_BATCH: u8 = 0x01;
pub const TAG_HASH_BATCH: u8 = 0x02;
pub const TAG_SNAPSHOT_CHUNK: u8 = 0x03;
pub const TAG_SNAPSHOT_ACK: u8 = 0x04;
pub const TAG_CONTROL: u8 = 0x05;

/// Snapshot transfer kinds.
pub const SNAPSHOT_KIND_START: u8 = 0;
pub const SNAPSHOT_KIND_DESYNC: u8 = 1;

/// Maximum compressed payload carried in one `SNAPSHOT_CHUNK` frame (64 KiB).
pub const MAX_SNAPSHOT_CHUNK: usize = 64 * 1024;
/// Maximum input ticks packed into one `INPUT_BATCH` frame.
pub const MAX_INPUT_BATCH: usize = 64;
/// Maximum uncompressed snapshot size accepted by reassembly (64 MiB).
pub const MAX_REASSEMBLED_SNAPSHOT: usize = 64 << 20;

/// One decoded `OGNT` binary frame.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OgntFrame {
    pub epoch: u16,
    pub msg: OgntMsg,
}

/// Payload of an `OGNT` binary frame.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum OgntMsg {
    InputBatch {
        seat: u8,
        ack_tick: u64,
        first_tick: u64,
        hold_since: Option<u64>,
        inputs: Vec<Vec<u8>>,
    },
    HashBatch {
        first_tick: u64,
        hashes: Vec<u64>,
    },
    SnapshotChunk {
        transfer_id: u32,
        kind: u8,
        tick: u64,
        chunk_idx: u16,
        total_chunks: u16,
        uncompressed_len: u32,
        digest: [u8; 16],
        payload: Vec<u8>,
    },
    SnapshotAck {
        transfer_id: u32,
        next_expected: u16,
    },
    Control {
        op: u8,
        payload: Vec<u8>,
    },
}

/// Deterministic 128-bit digest for snapshot integrity verification.
pub fn snapshot_digest(raw: &[u8]) -> [u8; 16] {
    let mut lo = StableHasher::new();
    lo.write(b"OGNT-DIGEST-LO");
    lo.write_u64(raw.len() as u64);
    lo.write(raw);
    let mut hi = StableHasher::new();
    hi.write(b"OGNT-DIGEST-HI");
    hi.write(raw);
    hi.write_u64(lo.finish());
    let mut out = [0u8; 16];
    out[..8].copy_from_slice(&lo.finish().to_le_bytes());
    out[8..].copy_from_slice(&hi.finish().to_le_bytes());
    out
}

impl OgntFrame {
    /// Encodes this frame into a new byte buffer.
    pub fn encode(&self) -> Vec<u8> {
        let mut out = Vec::with_capacity(64);
        self.encode_into(&mut out);
        out
    }

    /// Appends this frame's binary wire representation to `out`.
    pub fn encode_into(&self, out: &mut Vec<u8>) {
        out.extend_from_slice(&OGNT_MAGIC);
        let tag = match &self.msg {
            OgntMsg::InputBatch { .. } => TAG_INPUT_BATCH,
            OgntMsg::HashBatch { .. } => TAG_HASH_BATCH,
            OgntMsg::SnapshotChunk { .. } => TAG_SNAPSHOT_CHUNK,
            OgntMsg::SnapshotAck { .. } => TAG_SNAPSHOT_ACK,
            OgntMsg::Control { .. } => TAG_CONTROL,
        };
        out.push(tag);
        out.extend_from_slice(&self.epoch.to_le_bytes());
        match &self.msg {
            OgntMsg::InputBatch {
                seat,
                ack_tick,
                first_tick,
                hold_since,
                inputs,
            } => {
                out.push(*seat);
                out.extend_from_slice(&ack_tick.to_le_bytes());
                out.extend_from_slice(&first_tick.to_le_bytes());
                out.extend_from_slice(&hold_since.unwrap_or(u64::MAX).to_le_bytes());
                let count = inputs.len().min(MAX_INPUT_BATCH);
                out.push(count as u8);
                for inp in inputs.iter().take(count) {
                    let len = u16::try_from(inp.len()).unwrap_or(u16::MAX);
                    out.extend_from_slice(&len.to_le_bytes());
                    out.extend_from_slice(&inp[..usize::from(len)]);
                }
            }
            OgntMsg::HashBatch { first_tick, hashes } => {
                out.extend_from_slice(&first_tick.to_le_bytes());
                let count = hashes.len().min(usize::from(u8::MAX));
                out.push(count as u8);
                for h in hashes.iter().take(count) {
                    out.extend_from_slice(&h.to_le_bytes());
                }
            }
            OgntMsg::SnapshotChunk {
                transfer_id,
                kind,
                tick,
                chunk_idx,
                total_chunks,
                uncompressed_len,
                digest,
                payload,
            } => {
                out.extend_from_slice(&transfer_id.to_le_bytes());
                out.push(*kind);
                out.extend_from_slice(&tick.to_le_bytes());
                out.extend_from_slice(&chunk_idx.to_le_bytes());
                out.extend_from_slice(&total_chunks.to_le_bytes());
                out.extend_from_slice(&uncompressed_len.to_le_bytes());
                out.extend_from_slice(digest);
                out.extend_from_slice(&(payload.len() as u32).to_le_bytes());
                out.extend_from_slice(payload);
            }
            OgntMsg::SnapshotAck {
                transfer_id,
                next_expected,
            } => {
                out.extend_from_slice(&transfer_id.to_le_bytes());
                out.extend_from_slice(&next_expected.to_le_bytes());
            }
            OgntMsg::Control { op, payload } => {
                out.push(*op);
                out.extend_from_slice(&(payload.len() as u32).to_le_bytes());
                out.extend_from_slice(payload);
            }
        }
    }

    /// Decodes a single `OGNT` binary frame.
    pub fn decode(bytes: &[u8]) -> Result<OgntFrame, String> {
        let mut r = SliceReader::new(bytes);
        let magic = r.take(2)?;
        if magic != OGNT_MAGIC {
            return Err("ognt: bad frame magic".into());
        }
        let tag = r.u8()?;
        let epoch = r.u16()?;
        let msg = match tag {
            TAG_INPUT_BATCH => {
                let seat = r.u8()?;
                let ack_tick = r.u64()?;
                let first_tick = r.u64()?;
                let hold_raw = r.u64()?;
                let hold_since = (hold_raw != u64::MAX).then_some(hold_raw);
                let count = usize::from(r.u8()?);
                if count > MAX_INPUT_BATCH {
                    return Err(format!("ognt: input batch count {count} exceeds limit"));
                }
                let mut inputs = Vec::with_capacity(count);
                for _ in 0..count {
                    let len = usize::from(r.u16()?);
                    inputs.push(r.take(len)?.to_vec());
                }
                OgntMsg::InputBatch {
                    seat,
                    ack_tick,
                    first_tick,
                    hold_since,
                    inputs,
                }
            }
            TAG_HASH_BATCH => {
                let first_tick = r.u64()?;
                let count = usize::from(r.u8()?);
                let mut hashes = Vec::with_capacity(count);
                for _ in 0..count {
                    hashes.push(r.u64()?);
                }
                OgntMsg::HashBatch { first_tick, hashes }
            }
            TAG_SNAPSHOT_CHUNK => {
                let transfer_id = r.u32()?;
                let kind = r.u8()?;
                let tick = r.u64()?;
                let chunk_idx = r.u16()?;
                let total_chunks = r.u16()?;
                let uncompressed_len = r.u32()?;
                let mut digest = [0u8; 16];
                digest.copy_from_slice(r.take(16)?);
                let payload_len = r.u32()? as usize;
                if payload_len > MAX_SNAPSHOT_CHUNK {
                    return Err(format!(
                        "ognt: snapshot chunk length {payload_len} exceeds {MAX_SNAPSHOT_CHUNK}"
                    ));
                }
                let payload = r.take(payload_len)?.to_vec();
                OgntMsg::SnapshotChunk {
                    transfer_id,
                    kind,
                    tick,
                    chunk_idx,
                    total_chunks,
                    uncompressed_len,
                    digest,
                    payload,
                }
            }
            TAG_SNAPSHOT_ACK => OgntMsg::SnapshotAck {
                transfer_id: r.u32()?,
                next_expected: r.u16()?,
            },
            TAG_CONTROL => {
                let op = r.u8()?;
                let len = r.u32()? as usize;
                let payload = r.take(len)?.to_vec();
                OgntMsg::Control { op, payload }
            }
            other => return Err(format!("ognt: unknown tag 0x{other:02x}")),
        };
        if !r.done() {
            return Err("ognt: trailing bytes after frame".into());
        }
        Ok(OgntFrame { epoch, msg })
    }
}

/// Splits a raw snapshot into LZ4-compressed 64 KiB `SNAPSHOT_CHUNK` frames.
pub struct SnapshotChunker;

impl SnapshotChunker {
    pub fn chunk(
        transfer_id: u32,
        kind: u8,
        tick: u64,
        epoch: u16,
        raw_snapshot: &[u8],
    ) -> Result<Vec<OgntFrame>, String> {
        let uncompressed_len = u32::try_from(raw_snapshot.len())
            .map_err(|_| "ognt: snapshot exceeds u32 length".to_string())?;
        if raw_snapshot.len() > MAX_REASSEMBLED_SNAPSHOT {
            return Err("ognt: snapshot exceeds max transfer size".into());
        }
        let digest = snapshot_digest(raw_snapshot);
        let compressed = lz4_flex::block::compress(raw_snapshot);
        let chunk_count = compressed.len().div_ceil(MAX_SNAPSHOT_CHUNK).max(1);
        let total_chunks = u16::try_from(chunk_count)
            .map_err(|_| "ognt: snapshot requires too many chunks".to_string())?;
        let mut frames = Vec::with_capacity(chunk_count);
        for idx in 0..chunk_count {
            let start = idx * MAX_SNAPSHOT_CHUNK;
            let end = (start + MAX_SNAPSHOT_CHUNK).min(compressed.len());
            let payload = if start < compressed.len() {
                compressed[start..end].to_vec()
            } else {
                Vec::new()
            };
            frames.push(OgntFrame {
                epoch,
                msg: OgntMsg::SnapshotChunk {
                    transfer_id,
                    kind,
                    tick,
                    chunk_idx: idx as u16,
                    total_chunks,
                    uncompressed_len,
                    digest,
                    payload,
                },
            });
        }
        Ok(frames)
    }
}

/// Reassembles out-of-order LZ4-compressed `SNAPSHOT_CHUNK` frames and verifies
/// the uncompressed snapshot's 128-bit digest.
#[derive(Default)]
pub struct SnapshotReassembler {
    transfers: BTreeMap<u32, PendingTransfer>,
}

struct PendingTransfer {
    kind: u8,
    tick: u64,
    total_chunks: u16,
    uncompressed_len: u32,
    digest: [u8; 16],
    chunks: Vec<Option<Vec<u8>>>,
    received: usize,
}

/// Completed, verified snapshot returned by [`SnapshotReassembler::push`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CompletedSnapshot {
    pub transfer_id: u32,
    pub kind: u8,
    pub tick: u64,
    pub bytes: Vec<u8>,
}

impl SnapshotReassembler {
    pub fn new() -> Self {
        Self::default()
    }

    /// Accepts one `SnapshotChunk`, returning the next expected chunk index for
    /// `SNAPSHOT_ACK` and, once all chunks arrive, the decompressed & verified snapshot.
    pub fn push(&mut self, msg: &OgntMsg) -> Result<(u16, Option<CompletedSnapshot>), String> {
        let OgntMsg::SnapshotChunk {
            transfer_id,
            kind,
            tick,
            chunk_idx,
            total_chunks,
            uncompressed_len,
            digest,
            payload,
        } = msg
        else {
            return Err("ognt: expected SnapshotChunk".into());
        };
        if *total_chunks == 0 || *chunk_idx >= *total_chunks {
            return Err("ognt: invalid snapshot chunk index".into());
        }
        if (*uncompressed_len as usize) > MAX_REASSEMBLED_SNAPSHOT {
            return Err("ognt: snapshot exceeds max reassembly limit".into());
        }
        let entry = self
            .transfers
            .entry(*transfer_id)
            .or_insert_with(|| PendingTransfer {
                kind: *kind,
                tick: *tick,
                total_chunks: *total_chunks,
                uncompressed_len: *uncompressed_len,
                digest: *digest,
                chunks: vec![None; usize::from(*total_chunks)],
                received: 0,
            });
        if entry.total_chunks != *total_chunks
            || entry.uncompressed_len != *uncompressed_len
            || entry.digest != *digest
            || entry.tick != *tick
            || entry.kind != *kind
        {
            return Err("ognt: inconsistent snapshot chunk metadata".into());
        }
        let slot = &mut entry.chunks[usize::from(*chunk_idx)];
        if slot.is_none() {
            *slot = Some(payload.clone());
            entry.received += 1;
        }
        let next_expected = entry
            .chunks
            .iter()
            .position(Option::is_none)
            .unwrap_or(usize::from(entry.total_chunks)) as u16;
        if entry.received < usize::from(entry.total_chunks) {
            return Ok((next_expected, None));
        }
        let done = self.transfers.remove(transfer_id).expect("present");
        let total_comp: usize = done.chunks.iter().flatten().map(Vec::len).sum();
        let mut compressed = Vec::with_capacity(total_comp);
        for chunk in done.chunks.into_iter().flatten() {
            compressed.extend_from_slice(&chunk);
        }
        let bytes = lz4_flex::block::decompress(&compressed, done.uncompressed_len as usize)
            .map_err(|e| format!("ognt: snapshot decompress failed: {e}"))?;
        if snapshot_digest(&bytes) != done.digest {
            return Err("ognt: snapshot digest mismatch".into());
        }
        Ok((
            next_expected,
            Some(CompletedSnapshot {
                transfer_id: *transfer_id,
                kind: done.kind,
                tick: done.tick,
                bytes,
            }),
        ))
    }

    pub fn active_transfers(&self) -> usize {
        self.transfers.len()
    }
}

struct SliceReader<'a> {
    buf: &'a [u8],
    pos: usize,
}

impl<'a> SliceReader<'a> {
    fn new(buf: &'a [u8]) -> Self {
        Self { buf, pos: 0 }
    }

    fn done(&self) -> bool {
        self.pos == self.buf.len()
    }

    fn take(&mut self, n: usize) -> Result<&'a [u8], String> {
        let end = self
            .pos
            .checked_add(n)
            .filter(|&e| e <= self.buf.len())
            .ok_or_else(|| "ognt: unexpected end of frame".to_string())?;
        let s = &self.buf[self.pos..end];
        self.pos = end;
        Ok(s)
    }

    fn u8(&mut self) -> Result<u8, String> {
        Ok(self.take(1)?[0])
    }

    fn u16(&mut self) -> Result<u16, String> {
        Ok(u16::from_le_bytes(self.take(2)?.try_into().unwrap()))
    }

    fn u32(&mut self) -> Result<u32, String> {
        Ok(u32::from_le_bytes(self.take(4)?.try_into().unwrap()))
    }

    fn u64(&mut self) -> Result<u64, String> {
        Ok(u64::from_le_bytes(self.take(8)?.try_into().unwrap()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use og_core::base64;
    use serde_json::json;

    #[test]
    fn input_batch_roundtrips_and_beats_json_base64_bandwidth() {
        let inputs: Vec<Vec<u8>> = (0..16)
            .map(|i| vec![i as u8, 0xaa, 0xbb, 0xcc, 1, 2, 3, 4])
            .collect();
        let frame = OgntFrame {
            epoch: 3,
            msg: OgntMsg::InputBatch {
                seat: 1,
                ack_tick: 1200,
                first_tick: 1201,
                hold_since: Some(100),
                inputs: inputs.clone(),
            },
        };
        let wire = frame.encode();
        let decoded = OgntFrame::decode(&wire).unwrap();
        assert_eq!(decoded, frame);

        let json_equiv = json!({
            "k": "inputs",
            "a": 1200,
            "e": 3,
            "t": 1201,
            "s": 1,
            "h": 100,
            "i": inputs.iter().map(|b| base64::encode(b)).collect::<Vec<_>>(),
        })
        .to_string();
        assert!(
            wire.len() < json_equiv.len(),
            "binary OGNT ({}) must be smaller than JSON+base64 ({})",
            wire.len(),
            json_equiv.len()
        );
    }

    #[test]
    fn hash_ack_and_control_roundtrip() {
        for frame in [
            OgntFrame {
                epoch: 7,
                msg: OgntMsg::HashBatch {
                    first_tick: 50,
                    hashes: vec![0xdead_beef_cafe_babe, 0x0123_4567_89ab_cdef],
                },
            },
            OgntFrame {
                epoch: 8,
                msg: OgntMsg::SnapshotAck {
                    transfer_id: 99,
                    next_expected: 4,
                },
            },
            OgntFrame {
                epoch: 9,
                msg: OgntMsg::Control {
                    op: 2,
                    payload: b"admit-payload".to_vec(),
                },
            },
        ] {
            let wire = frame.encode();
            assert_eq!(OgntFrame::decode(&wire).unwrap(), frame);
        }
    }

    #[test]
    fn lz4_chunked_snapshot_reassembles_out_of_order_and_rejects_corruption() {
        // Pseudo-random + structured payload > 150 KiB so it spans multiple compressed chunks.
        let mut raw = Vec::with_capacity(220 * 1024);
        let mut s = 0x1234_5678_9abc_def0u64;
        for i in 0..(220 * 1024) {
            if i % 3 == 0 {
                s = s.wrapping_mul(6364136223846793005).wrapping_add(1);
                raw.push((s >> 32) as u8);
            } else {
                raw.push((i & 0xff) as u8);
            }
        }
        let frames = SnapshotChunker::chunk(42, SNAPSHOT_KIND_START, 777, 2, &raw).unwrap();
        assert!(
            frames.len() >= 2,
            "expected multi-chunk snapshot, got {}",
            frames.len()
        );

        let mut reassembler = SnapshotReassembler::new();
        let mut completed = None;
        for f in frames.iter().rev() {
            let wire = f.encode();
            let decoded = OgntFrame::decode(&wire).unwrap();
            let (_, done) = reassembler.push(&decoded.msg).unwrap();
            if done.is_some() {
                completed = done;
            }
        }
        let done = completed.expect("snapshot completed");
        assert_eq!(done.transfer_id, 42);
        assert_eq!(done.tick, 777);
        assert_eq!(done.bytes, raw);
        assert_eq!(reassembler.active_transfers(), 0);

        // Corrupt a single byte in the digest and ensure reassembly fails.
        let mut bad = frames.clone();
        if let OgntMsg::SnapshotChunk { digest, .. } = &mut bad[0].msg {
            digest[0] ^= 0xff;
        }
        let mut bad_reassembler = SnapshotReassembler::new();
        let mut err = None;
        for f in &bad {
            if let Err(e) = bad_reassembler.push(&f.msg) {
                err = Some(e);
                break;
            }
        }
        assert!(err.is_some(), "corrupted digest must be rejected");
    }
}
