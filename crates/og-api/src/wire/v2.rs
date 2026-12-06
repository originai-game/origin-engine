//! Positional Binary Wire v2 (`OGW2`): schema-hash validated, zero-key binary codec
//! for hot-path host boundary messages and structured `og_core::Error` payloads.
//!
//! Unlike self-describing `TAG_MAP` `OGWire`, `OGW2` writes IDL-ordered fields
//! directly in little-endian layout with zero UTF-8 field names on the wire.

use crate::shared_layout::OGW2_MAGIC;
use og_core::{Error, ErrorCode, Result};

/// Compile-time FNV-1a 64-bit helper for deterministic schema-hash handshakes.
pub const fn fnv1a64(bytes: &[u8]) -> u64 {
    let mut hash = 0xcbf2_9ce4_8422_2325u64;
    let mut i = 0;
    while i < bytes.len() {
        hash ^= bytes[i] as u64;
        hash = hash.wrapping_mul(0x0100_0000_01b3);
        i += 1;
    }
    hash
}

/// Canonical `OGW2` protocol handshake hash (combined with IDL schema fingerprint).
pub const OGW2_PROTOCOL_VERSION: u32 = 2;

/// Validates a host-supplied `OGW2` schema hash against the engine's compiled hash.
pub fn verify_schema_hash(expected: u64, actual: u64) -> Result<()> {
    if expected == actual {
        Ok(())
    } else {
        Err(Error::with_code(
            ErrorCode::SchemaMismatch,
            format!(
                "OGW2 schema hash mismatch: host reported 0x{actual:016x}, engine expects 0x{expected:016x}"
            ),
        )
        .with_hint("rebuild the engine host and TypeScript bindings together with `sh scripts/gen-api.sh`"))
    }
}

/// Little-endian positional binary encoder (zero field-name strings).
#[derive(Default)]
pub struct PosWriter {
    buf: Vec<u8>,
}

impl PosWriter {
    #[inline]
    pub fn new() -> Self {
        Self { buf: Vec::new() }
    }

    #[inline]
    pub fn with_capacity(cap: usize) -> Self {
        Self {
            buf: Vec::with_capacity(cap),
        }
    }

    #[inline]
    pub fn write_magic(&mut self) {
        self.buf.extend_from_slice(&OGW2_MAGIC);
    }

    #[inline]
    pub fn write_u8(&mut self, v: u8) {
        self.buf.push(v);
    }

    #[inline]
    pub fn write_bool(&mut self, v: bool) {
        self.buf.push(u8::from(v));
    }

    #[inline]
    pub fn write_u16(&mut self, v: u16) {
        self.buf.extend_from_slice(&v.to_le_bytes());
    }

    #[inline]
    pub fn write_i32(&mut self, v: i32) {
        self.buf.extend_from_slice(&v.to_le_bytes());
    }

    #[inline]
    pub fn write_u32(&mut self, v: u32) {
        self.buf.extend_from_slice(&v.to_le_bytes());
    }

    #[inline]
    pub fn write_i64(&mut self, v: i64) {
        self.buf.extend_from_slice(&v.to_le_bytes());
    }

    #[inline]
    pub fn write_u64(&mut self, v: u64) {
        self.buf.extend_from_slice(&v.to_le_bytes());
    }

    #[inline]
    pub fn write_f32(&mut self, v: f32) {
        self.buf.extend_from_slice(&v.to_le_bytes());
    }

    #[inline]
    pub fn write_f64(&mut self, v: f64) {
        self.buf.extend_from_slice(&v.to_le_bytes());
    }

    #[inline]
    pub fn write_bytes(&mut self, bytes: &[u8]) {
        self.write_u32(bytes.len() as u32);
        self.buf.extend_from_slice(bytes);
    }

    #[inline]
    pub fn write_str(&mut self, s: &str) {
        self.write_bytes(s.as_bytes());
    }

    #[inline]
    pub fn write_opt_str(&mut self, s: Option<&str>) {
        match s {
            Some(v) => {
                self.write_u8(1);
                self.write_str(v);
            }
            None => self.write_u8(0),
        }
    }

    #[inline]
    pub fn write_opt_u64(&mut self, v: Option<u64>) {
        match v {
            Some(n) => {
                self.write_u8(1);
                self.write_u64(n);
            }
            None => self.write_u8(0),
        }
    }

    #[inline]
    pub fn write_raw(&mut self, bytes: &[u8]) {
        self.buf.extend_from_slice(bytes);
    }

    #[inline]
    pub fn as_slice(&self) -> &[u8] {
        &self.buf
    }

    #[inline]
    pub fn into_bytes(self) -> Vec<u8> {
        self.buf
    }
}

/// Little-endian positional binary decoder (bounds-checked, zero allocation on scalars).
pub struct PosReader<'a> {
    buf: &'a [u8],
    pos: usize,
}

impl<'a> PosReader<'a> {
    #[inline]
    pub fn new(buf: &'a [u8]) -> Self {
        Self { buf, pos: 0 }
    }

    #[inline]
    pub fn remaining(&self) -> usize {
        self.buf.len().saturating_sub(self.pos)
    }

    #[inline]
    pub fn position(&self) -> usize {
        self.pos
    }

    fn take(&mut self, n: usize) -> Result<&'a [u8]> {
        let end = self
            .pos
            .checked_add(n)
            .ok_or_else(|| Error::with_code(ErrorCode::ParseFailed, "OGW2 offset overflow"))?;
        let slice = self.buf.get(self.pos..end).ok_or_else(|| {
            Error::with_code(
                ErrorCode::ParseFailed,
                format!(
                    "OGW2 unexpected EOF at byte {} (needed {n}, len {})",
                    self.pos,
                    self.buf.len()
                ),
            )
        })?;
        self.pos = end;
        Ok(slice)
    }

    pub fn expect_magic(&mut self) -> Result<()> {
        let got = self.take(4)?;
        if got == OGW2_MAGIC {
            Ok(())
        } else {
            Err(Error::with_code(
                ErrorCode::ParseFailed,
                "OGW2 packet missing 'OGW2' magic header",
            ))
        }
    }

    #[inline]
    pub fn read_u8(&mut self) -> Result<u8> {
        Ok(self.take(1)?[0])
    }

    #[inline]
    pub fn read_bool(&mut self) -> Result<bool> {
        match self.read_u8()? {
            0 => Ok(false),
            1 => Ok(true),
            other => Err(Error::with_code(
                ErrorCode::ParseFailed,
                format!("OGW2 invalid bool byte {other}"),
            )),
        }
    }

    #[inline]
    pub fn read_u16(&mut self) -> Result<u16> {
        let b = self.take(2)?;
        Ok(u16::from_le_bytes([b[0], b[1]]))
    }

    #[inline]
    pub fn read_i32(&mut self) -> Result<i32> {
        let b = self.take(4)?;
        Ok(i32::from_le_bytes([b[0], b[1], b[2], b[3]]))
    }

    #[inline]
    pub fn read_u32(&mut self) -> Result<u32> {
        let b = self.take(4)?;
        Ok(u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
    }

    #[inline]
    pub fn read_i64(&mut self) -> Result<i64> {
        let b = self.take(8)?;
        Ok(i64::from_le_bytes([
            b[0], b[1], b[2], b[3], b[4], b[5], b[6], b[7],
        ]))
    }

    #[inline]
    pub fn read_u64(&mut self) -> Result<u64> {
        let b = self.take(8)?;
        Ok(u64::from_le_bytes([
            b[0], b[1], b[2], b[3], b[4], b[5], b[6], b[7],
        ]))
    }

    #[inline]
    pub fn read_f32(&mut self) -> Result<f32> {
        let b = self.take(4)?;
        Ok(f32::from_le_bytes([b[0], b[1], b[2], b[3]]))
    }

    #[inline]
    pub fn read_f64(&mut self) -> Result<f64> {
        let b = self.take(8)?;
        Ok(f64::from_le_bytes([
            b[0], b[1], b[2], b[3], b[4], b[5], b[6], b[7],
        ]))
    }

    #[inline]
    pub fn read_bytes(&mut self) -> Result<&'a [u8]> {
        let len = self.read_u32()? as usize;
        self.take(len)
    }

    #[inline]
    pub fn read_str(&mut self) -> Result<&'a str> {
        let bytes = self.read_bytes()?;
        core::str::from_utf8(bytes).map_err(|e| {
            Error::with_code(ErrorCode::ParseFailed, format!("OGW2 invalid UTF-8: {e}"))
        })
    }

    #[inline]
    pub fn read_opt_str(&mut self) -> Result<Option<&'a str>> {
        if self.read_bool()? {
            Ok(Some(self.read_str()?))
        } else {
            Ok(None)
        }
    }

    #[inline]
    pub fn read_opt_u64(&mut self) -> Result<Option<u64>> {
        if self.read_bool()? {
            Ok(Some(self.read_u64()?))
        } else {
            Ok(None)
        }
    }
}

/// Encodes a structured [`og_core::Error`] into positional `OGW2` binary bytes
/// (code + message + optional hint/entity/component/system).
pub fn encode_structured_error(err: &Error) -> Vec<u8> {
    let mut w = PosWriter::with_capacity(64 + err.reason().len());
    w.write_magic();
    w.write_u32(err.code() as u32);
    w.write_str(err.reason());
    w.write_opt_str(err.hint());
    w.write_opt_u64(err.entity());
    w.write_opt_str(err.component());
    w.write_opt_str(err.system());
    w.into_bytes()
}

/// Decodes a structured [`og_core::Error`] from positional `OGW2` binary bytes.
pub fn decode_structured_error(bytes: &[u8]) -> Result<Error> {
    let mut r = PosReader::new(bytes);
    r.expect_magic()?;
    let raw_code = r.read_u32()?;
    let code = ErrorCode::from_u32(raw_code).unwrap_or(ErrorCode::Internal);
    let message = r.read_str()?;
    let mut out = Error::with_code(code, message);
    if let Some(hint) = r.read_opt_str()? {
        out = out.with_hint(hint);
    }
    if let Some(entity) = r.read_opt_u64()? {
        out = out.with_entity(entity);
    }
    if let Some(component) = r.read_opt_str()? {
        out = out.with_component(component);
    }
    if let Some(system) = r.read_opt_str()? {
        out = out.with_system(system);
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn structured_error_roundtrip_preserves_all_fields() {
        let orig = Error::with_code(ErrorCode::DeterminismViolation, "latency read in sim tick")
            .with_hint("read outputLatency outside fixed-tick simulation")
            .with_entity(42)
            .with_component("og.Audio")
            .with_system("combat");
        let bytes = encode_structured_error(&orig);
        let decoded = decode_structured_error(&bytes).expect("decode structured error");
        assert_eq!(decoded, orig);
    }

    #[test]
    fn schema_hash_handshake_rejects_mismatch() {
        assert!(verify_schema_hash(0x1234, 0x1234).is_ok());
        let err = verify_schema_hash(0x1234, 0x9999).expect_err("must reject mismatch");
        assert_eq!(err.code(), ErrorCode::SchemaMismatch);
        assert!(err.hint().is_some());
    }
}
