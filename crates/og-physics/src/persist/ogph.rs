//! Single-truth `OGPH` binary container for the `og.physics` state block.
//!
//! Layout (little-endian):
//! - `[0..4]`  `OGPH_MAGIC` (`b"OGPH"`)
//! - `[4]`     `profile: u8` (`0` = pushes only, `2` = 2D, `3` = 3D)
//! - `[5]`     `flags: u8` (`OGPH_FLAG_HAS_HEIGHTFIELD = 1 << 0`)
//! - `[6..8]`  `reserved: u16` (`0`)
//! - `[8..12]` `payload_len: u32`
//! - `[12..]`  bincode-encoded [`OgphPayload`] (exact length `payload_len`)

use crate::shared::{Push, ShapeKey};
use og_core::{Error, ErrorKind, Result};
use serde::{Deserialize, Serialize};

pub const OGPH_MAGIC: [u8; 4] = *b"OGPH";
pub const OGPH_HEADER_LEN: usize = 12;
pub const OGPH_FLAG_HAS_HEIGHTFIELD: u8 = 1 << 0;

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

/// Unified bincode payload carried inside an `OGPH` block.
#[derive(Serialize, Deserialize)]
pub(crate) struct OgphPayload {
    pub pushes: Vec<Push>,
    /// Asset-backed collider keys present in `sim_bytes` (for fast height-field
    /// edit checks after restore without re-decoding the simulation).
    pub asset_shapes: Vec<ShapeKey>,
    /// Unified simulation snapshot (`UnifiedSimSnapshot`), empty when `profile == 0`.
    pub sim_bytes: Vec<u8>,
}

/// Encodes `payload` inside a framed `OGPH` block into `out`.
pub(crate) fn encode_ogph(out: &mut Vec<u8>, profile: u8, payload: &OgphPayload) -> Result<()> {
    let mut body = Vec::new();
    og_physics_data::encode(&mut body, payload).map_err(|e| {
        Error::new(
            ErrorKind::Invalid,
            format!("failed to encode og.physics OGPH payload: {e}"),
        )
    })?;
    let payload_len = u32::try_from(body.len()).map_err(|_| {
        Error::new(
            ErrorKind::Invalid,
            format!(
                "og.physics OGPH payload exceeds u32 length: {} bytes",
                body.len()
            ),
        )
    })?;
    let has_hf = payload
        .asset_shapes
        .iter()
        .any(|k| k.shape & 0xff == crate::SHAPE_HEIGHTFIELD);
    let flags = if has_hf { OGPH_FLAG_HAS_HEIGHTFIELD } else { 0 };
    out.reserve(OGPH_HEADER_LEN + body.len());
    PhysicsHeader::new(profile, flags, payload_len).write_to(out);
    out.extend_from_slice(&body);
    Ok(())
}

/// Decodes a framed `OGPH` block into its header and [`OgphPayload`].
pub(crate) fn decode_ogph(bytes: &[u8]) -> Result<(PhysicsHeader, OgphPayload)> {
    let (header, body) = PhysicsHeader::read_from(bytes)?;
    let payload: OgphPayload = og_physics_data::decode(body).map_err(|e| {
        Error::new(
            ErrorKind::Parse,
            format!("og.physics OGPH payload failed to decode: {e}"),
        )
    })?;
    Ok((header, payload))
}
