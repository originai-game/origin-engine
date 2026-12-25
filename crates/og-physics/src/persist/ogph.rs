//! Single-truth `OGPH` binary container for the `og.physics` state block.
//!
//! Layout (little-endian):
//! - `[0..4]`  `OGPH_MAGIC` (`b"OGPH"`)
//! - `[4]`     `profile: u8` (`0` = pushes only, `2` = 2D, `3` = 3D)
//! - `[5]`     `flags: u8` (`OGPH_FLAG_HAS_HEIGHTFIELD = 1 << 0`,
//!   `OGPH_FLAG_HAS_VOXELS = 1 << 1`, `OGPH_FLAG_HAS_REMADE = 1 << 2`)
//! - `[6..8]`  `reserved: u16` (`0`)
//! - `[8..12]` `payload_len: u32`
//! - `[12..]`  bincode-encoded [`OgphPayload`] (exact length `payload_len`),
//!   ending in the voxel grids and then the [`Remade`] shapes, each followed
//!   by its length, when their flag says so

use crate::shared::{Push, ShapeKey};
use og_core::{Error, ErrorKind, Result};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

pub const OGPH_MAGIC: [u8; 4] = *b"OGPH";
pub const OGPH_HEADER_LEN: usize = 12;
pub const OGPH_FLAG_HAS_HEIGHTFIELD: u8 = 1 << 0;
pub const OGPH_FLAG_HAS_VOXELS: u8 = 1 << 1;
pub const OGPH_FLAG_HAS_REMADE: u8 = 1 << 2;

/// The meshes and height fields registered anew since the last step whose
/// colliders the next one rebuilds: whole, or these chunks alone.
pub(crate) type Remade = Vec<(u64, Option<BTreeSet<u32>>)>;

/// Fixed 12-byte little-endian header for every saved `og.physics` block.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PhysicsHeader {
    pub profile: u8,
    pub flags: u8,
    pub payload_len: u32,
}

impl PhysicsHeader {
    pub fn new(profile: u8, flags: u8, payload_len: u32) -> Self {
        Self {
            profile,
            flags,
            payload_len,
        }
    }

    pub fn write_to(&self, out: &mut Vec<u8>) {
        out.extend_from_slice(&OGPH_MAGIC);
        out.push(self.profile);
        out.push(self.flags);
        out.extend_from_slice(&0u16.to_le_bytes());
        out.extend_from_slice(&self.payload_len.to_le_bytes());
    }

    pub fn read_from(bytes: &[u8]) -> Result<(Self, &[u8])> {
        if bytes.len() < OGPH_HEADER_LEN {
            return Err(Error::new(
                ErrorKind::Parse,
                format!(
                    "og.physics OGPH header truncated: expected at least {OGPH_HEADER_LEN} bytes, got {}",
                    bytes.len()
                ),
            ));
        }
        if &bytes[0..4] != OGPH_MAGIC.as_slice() {
            return Err(Error::new(
                ErrorKind::Parse,
                "og.physics block does not start with OGPH magic",
            ));
        }
        let profile = bytes[4];
        let flags = bytes[5];
        let reserved = u16::from_le_bytes([bytes[6], bytes[7]]);
        if reserved != 0 {
            return Err(Error::new(
                ErrorKind::Parse,
                format!("og.physics OGPH header has non-zero reserved field {reserved}"),
            ));
        }
        let payload_len = u32::from_le_bytes([bytes[8], bytes[9], bytes[10], bytes[11]]);
        let payload = &bytes[OGPH_HEADER_LEN..];
        if payload.len() != payload_len as usize {
            return Err(Error::new(
                ErrorKind::Parse,
                format!(
                    "og.physics OGPH payload length mismatch: header declares {payload_len} bytes, got {}",
                    payload.len()
                ),
            ));
        }
        Ok((
            Self {
                profile,
                flags,
                payload_len,
            },
            payload,
        ))
    }
}

/// Flat metadata prefix encoded ahead of raw `sim_bytes` (no double bincode wrapping).
#[derive(Serialize, Deserialize)]
struct OgphMeta<'a> {
    pushes: std::borrow::Cow<'a, [Push]>,
    asset_shapes: std::borrow::Cow<'a, [ShapeKey]>,
}

/// Decoded `OGPH` payload borrowing `sim_bytes` directly from the input slice.
pub(crate) struct OgphPayload<'a> {
    pub pushes: Vec<Push>,
    /// Asset-backed collider keys present in `sim_bytes` (for fast height-field
    /// edit checks after restore without re-decoding the simulation).
    pub asset_shapes: Vec<ShapeKey>,
    /// Unified simulation snapshot (`UnifiedSimSnapshot`), empty when `profile == 0`.
    pub sim_bytes: &'a [u8],
    /// The world's voxel grids, which its shapes are built from; empty for a
    /// world that never made one.
    pub voxels: &'a [u8],
    pub remade: Remade,
}

/// Encodes `pushes`, `asset_shapes`, and raw `sim_bytes` inside a framed `OGPH`
/// block directly into `out` without double-bincode-wrapping `sim_bytes`.
pub(crate) fn encode_ogph(
    out: &mut Vec<u8>,
    profile: u8,
    pushes: &[Push],
    asset_shapes: &[ShapeKey],
    sim_bytes: &[u8],
    voxels: &[u8],
    remade: &Remade,
) -> Result<()> {
    let failed = |what: &str, e: &dyn std::fmt::Display| {
        Error::new(
            ErrorKind::Invalid,
            format!("failed to encode og.physics OGPH {what}: {e}"),
        )
    };
    let mut pending = Vec::new();
    if !remade.is_empty() {
        og_physics_data::encode(&mut pending, remade).map_err(|e| failed("edits", &e))?;
    }
    let tails = [
        (OGPH_FLAG_HAS_VOXELS, voxels),
        (OGPH_FLAG_HAS_REMADE, pending.as_slice()),
    ];
    let tails = tails.iter().filter(|(_, bytes)| !bytes.is_empty());
    let mut meta = Vec::new();
    og_physics_data::encode(
        &mut meta,
        &OgphMeta {
            pushes: std::borrow::Cow::Borrowed(pushes),
            asset_shapes: std::borrow::Cow::Borrowed(asset_shapes),
        },
    )
    .map_err(|e| failed("metadata", &e))?;
    let meta_len = u32::try_from(meta.len()).map_err(|_| {
        Error::new(
            ErrorKind::Invalid,
            format!(
                "og.physics OGPH metadata exceeds u32 length: {} bytes",
                meta.len()
            ),
        )
    })?;
    let total = 4usize
        .checked_add(meta.len())
        .and_then(|n| n.checked_add(sim_bytes.len()))
        .and_then(|n| {
            tails.clone().try_fold(n, |n, (_, bytes)| {
                n.checked_add(bytes.len())?.checked_add(4)
            })
        });
    let payload_len = total.and_then(|n| u32::try_from(n).ok()).ok_or_else(|| {
        Error::new(
            ErrorKind::Invalid,
            "og.physics OGPH payload exceeds u32 length",
        )
    })?;
    let has_hf = asset_shapes
        .iter()
        .any(|k| k.shape & 0xff == crate::SHAPE_HEIGHTFIELD);
    let mut flags = if has_hf { OGPH_FLAG_HAS_HEIGHTFIELD } else { 0 };
    for (flag, _) in tails.clone() {
        flags |= flag;
    }
    out.reserve(OGPH_HEADER_LEN + payload_len as usize);
    PhysicsHeader::new(profile, flags, payload_len).write_to(out);
    out.extend_from_slice(&meta_len.to_le_bytes());
    out.extend_from_slice(&meta);
    out.extend_from_slice(sim_bytes);
    for (_, bytes) in tails {
        out.extend_from_slice(bytes);
        out.extend_from_slice(&(bytes.len() as u32).to_le_bytes());
    }
    Ok(())
}

/// Decodes a framed `OGPH` block into its header and borrowed [`OgphPayload`].
pub(crate) fn decode_ogph(bytes: &[u8]) -> Result<(PhysicsHeader, OgphPayload<'_>)> {
    let (header, body) = PhysicsHeader::read_from(bytes)?;
    if body.len() < 4 {
        return Err(Error::new(
            ErrorKind::Parse,
            "og.physics OGPH payload truncated before metadata length",
        ));
    }
    let meta_len = u32::from_le_bytes([body[0], body[1], body[2], body[3]]) as usize;
    let rest = &body[4..];
    if rest.len() < meta_len {
        return Err(Error::new(
            ErrorKind::Parse,
            format!(
                "og.physics OGPH metadata truncated: expected {meta_len} bytes, got {}",
                rest.len()
            ),
        ));
    }
    let meta: OgphMeta<'_> = og_physics_data::decode(&rest[..meta_len]).map_err(|e| {
        Error::new(
            ErrorKind::Parse,
            format!("og.physics OGPH metadata failed to decode: {e}"),
        )
    })?;
    let mut sim_bytes = &rest[meta_len..];
    let mut tail = |flag: u8, what: &str| {
        if header.flags & flag == 0 {
            return Ok(&[][..]);
        }
        let split = sim_bytes.split_last_chunk::<4>().and_then(|(rest, n)| {
            let at = rest.len().checked_sub(u32::from_le_bytes(*n) as usize)?;
            Some(rest.split_at(at))
        });
        let (rest, bytes) = split.ok_or_else(|| {
            Error::new(
                ErrorKind::Parse,
                format!("og.physics OGPH {what} truncated"),
            )
        })?;
        sim_bytes = rest;
        Ok(bytes)
    };
    // From the end.
    let remade = match tail(OGPH_FLAG_HAS_REMADE, "edits")? {
        [] => Remade::new(),
        bytes => og_physics_data::decode(bytes).map_err(|e| {
            Error::new(
                ErrorKind::Parse,
                format!("og.physics OGPH edits failed to decode: {e}"),
            )
        })?,
    };
    let voxels = tail(OGPH_FLAG_HAS_VOXELS, "voxels")?;
    Ok((
        header,
        OgphPayload {
            pushes: meta.pushes.into_owned(),
            asset_shapes: meta.asset_shapes.into_owned(),
            sim_bytes,
            voxels,
            remade,
        },
    ))
}
