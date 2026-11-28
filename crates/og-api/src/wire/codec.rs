//! `OGWire`: unified little-endian binary wire codec for the Origin Engine Host
//! ABI (`Self::Bytes` / `Uint8Array`) and offline procedural generation.
//!
//! A single self-describing tagged binary stream:
//! - Exact IEEE-754 floats (preserving `NaN`, `±Infinity`, `-0`, and 53-bit handles)
//! - Inline stride-aligned TypedArrays for zero-copy JS views on decode
//! - 1-byte `Result<void>` Ok (`TAG_OK_VOID`)
//! - Direct zero-intermediate-allocation decoding (`FromWire`) and encoding
//!   (`ToWire`) for every IDL struct, enum, union, math type, and dynamic value.

use super::{OneOf, PATH, at, unknown_variant};
use glam::{Mat4, Quat, Vec2, Vec3, Vec4};
use serde_json::{Map, Number, Value};
use std::collections::BTreeMap;

pub const TAG_NULL: u8 = 0x00;
pub const TAG_FALSE: u8 = 0x01;
pub const TAG_TRUE: u8 = 0x02;
pub const TAG_I32: u8 = 0x03;
pub const TAG_U32: u8 = 0x04;
pub const TAG_F64: u8 = 0x05;
pub const TAG_STR: u8 = 0x06;
pub const TAG_ARRAY: u8 = 0x07;
pub const TAG_MAP: u8 = 0x08;
pub const TAG_TYPED_ARRAY: u8 = 0x09;
pub const TAG_OK_VOID: u8 = 0x0A;
pub const TAG_OK_VALUE: u8 = 0x0B;
pub const TAG_ERR: u8 = 0x0C;
pub const TAG_F32: u8 = 0x0D;
pub const TAG_VEC2: u8 = 0x0E;
pub const TAG_VEC3: u8 = 0x0F;
pub const TAG_VEC4: u8 = 0x10;

pub const TA_U8: u8 = 0;
pub const TA_I32: u8 = 1;
pub const TA_U32: u8 = 2;
pub const TA_F32: u8 = 3;
pub const TA_F64: u8 = 4;

fn ta_stride(subtag: u8) -> Option<usize> {
    match subtag {
        TA_U8 => Some(1),
        TA_I32 | TA_U32 | TA_F32 => Some(4),
        TA_F64 => Some(8),
        _ => None,
    }
}

pub fn ta_name(subtag: u8) -> &'static str {
    match subtag {
        TA_U8 => "Uint8Array",
        TA_I32 => "Int32Array",
        TA_U32 => "Uint32Array",
        TA_F32 => "Float32Array",
        TA_F64 => "Float64Array",
        _ => "TypedArray",
    }
}

fn article(what: &str) -> &'static str {
    if what.starts_with(['A', 'E', 'I', 'O', 'U']) {
        "an"
    } else {
        "a"
    }
}

// ── Writer ────────────────────────────────────────────────────────────────

/// Little-endian `OGWire` binary writer.
#[derive(Default)]
pub struct WireWriter {
    buf: Vec<u8>,
}

impl WireWriter {
    pub fn new() -> Self {
        Self { buf: Vec::new() }
    }

    pub fn with_capacity(cap: usize) -> Self {
        Self {
            buf: Vec::with_capacity(cap),
        }
    }

    pub fn into_bytes(self) -> Vec<u8> {
        self.buf
    }

    #[inline]
    pub fn write_null(&mut self) {
        self.buf.push(TAG_NULL);
    }

    #[inline]
    pub fn write_bool(&mut self, v: bool) {
        self.buf.push(if v { TAG_TRUE } else { TAG_FALSE });
    }

    #[inline]
    pub fn write_i32(&mut self, v: i32) {
        self.buf.push(TAG_I32);
        self.buf.extend_from_slice(&v.to_le_bytes());
    }

    #[inline]
    pub fn write_u32(&mut self, v: u32) {
        self.buf.push(TAG_U32);
        self.buf.extend_from_slice(&v.to_le_bytes());
    }

    #[inline]
    pub fn write_f32(&mut self, v: f32) {
        self.buf.push(TAG_F32);
        self.buf.extend_from_slice(&v.to_le_bytes());
    }

    #[inline]
    pub fn write_f64(&mut self, v: f64) {
        self.buf.push(TAG_F64);
        self.buf.extend_from_slice(&v.to_le_bytes());
    }

    #[inline]
    pub fn write_u64(&mut self, v: u64) {
        if let Ok(u) = u32::try_from(v) {
            self.write_u32(u);
        } else {
            self.write_f64(v as f64);
        }
    }

    #[inline]
    pub fn write_key(&mut self, key: &str) {
        let len = u32::try_from(key.len()).expect("wire key length fits u32");
        self.buf.extend_from_slice(&len.to_le_bytes());
        self.buf.extend_from_slice(key.as_bytes());
    }

    #[inline]
    pub fn write_str(&mut self, s: &str) {
        self.buf.push(TAG_STR);
        self.write_key(s);
    }

    #[inline]
    pub fn begin_array(&mut self, count: usize) {
        let len = u32::try_from(count).expect("wire array length fits u32");
        self.buf.push(TAG_ARRAY);
        self.buf.extend_from_slice(&len.to_le_bytes());
    }

    #[inline]
    pub fn begin_map(&mut self, count: usize) {
        let len = u32::try_from(count).expect("wire map length fits u32");
        self.buf.push(TAG_MAP);
        self.buf.extend_from_slice(&len.to_le_bytes());
    }

    /// Starts a map whose field count is filled in later via [`Self::end_map_patch`].
    #[inline]
    pub fn begin_map_patch(&mut self) -> usize {
        self.buf.push(TAG_MAP);
        let at = self.buf.len();
        self.buf.extend_from_slice(&0u32.to_le_bytes());
        at
    }

    #[inline]
    pub fn end_map_patch(&mut self, count_pos: usize, count: u32) {
        self.buf[count_pos..count_pos + 4].copy_from_slice(&count.to_le_bytes());
    }

    #[inline]
    pub fn write_vec2(&mut self, v: Vec2) {
        self.buf.push(TAG_VEC2);
        self.buf.extend_from_slice(&v.x.to_le_bytes());
        self.buf.extend_from_slice(&v.y.to_le_bytes());
    }

    #[inline]
    pub fn write_vec3(&mut self, v: Vec3) {
        self.buf.push(TAG_VEC3);
        self.buf.extend_from_slice(&v.x.to_le_bytes());
        self.buf.extend_from_slice(&v.y.to_le_bytes());
        self.buf.extend_from_slice(&v.z.to_le_bytes());
    }

    #[inline]
    pub fn write_vec4(&mut self, v: Vec4) {
        self.buf.push(TAG_VEC4);
        self.buf.extend_from_slice(&v.x.to_le_bytes());
        self.buf.extend_from_slice(&v.y.to_le_bytes());
        self.buf.extend_from_slice(&v.z.to_le_bytes());
        self.buf.extend_from_slice(&v.w.to_le_bytes());
    }

    #[inline]
    pub fn write_quat(&mut self, q: Quat) {
        self.buf.push(TAG_VEC4);
        self.buf.extend_from_slice(&q.x.to_le_bytes());
        self.buf.extend_from_slice(&q.y.to_le_bytes());
        self.buf.extend_from_slice(&q.z.to_le_bytes());
        self.buf.extend_from_slice(&q.w.to_le_bytes());
    }

    #[inline]
    pub fn write_ok_void(&mut self) {
        self.buf.push(TAG_OK_VOID);
    }

    #[inline]
    pub fn write_ok_tag(&mut self) {
        self.buf.push(TAG_OK_VALUE);
    }

    #[inline]
    pub fn write_err(&mut self, reason: &str) {
        self.buf.push(TAG_ERR);
        self.write_key(reason);
    }

    /// Tag, subtag, count, then a pad byte giving the zero bytes that follow
    /// it. The writer aligns the data to its own buffer's start for zero-copy
    /// views; readers skip the recorded pad, so a value decodes the same when
    /// it is read from a slice that starts elsewhere (a procgen argument).
    fn begin_typed(&mut self, subtag: u8, count: usize, stride: usize) {
        let len = u32::try_from(count).expect("typed array count fits u32");
        self.buf.push(TAG_TYPED_ARRAY);
        self.buf.push(subtag);
        self.buf.extend_from_slice(&len.to_le_bytes());
        let pad = (stride - (self.buf.len() + 1) % stride) % stride;
        self.buf.push(pad as u8);
        self.buf.resize(self.buf.len() + pad, 0);
    }

    pub fn write_typed_u8(&mut self, data: &[u8]) {
        self.begin_typed(TA_U8, data.len(), 1);
        self.buf.extend_from_slice(data);
    }

    pub fn write_typed_i32(&mut self, data: &[i32]) {
        self.begin_typed(TA_I32, data.len(), 4);
        self.buf.reserve(data.len() * 4);
        for &x in data {
            self.buf.extend_from_slice(&x.to_le_bytes());
        }
    }

    pub fn write_typed_u32(&mut self, data: &[u32]) {
        self.begin_typed(TA_U32, data.len(), 4);
        self.buf.reserve(data.len() * 4);
        for &x in data {
            self.buf.extend_from_slice(&x.to_le_bytes());
        }
    }

    pub fn write_typed_f32(&mut self, data: &[f32]) {
        self.begin_typed(TA_F32, data.len(), 4);
        self.buf.reserve(data.len() * 4);
        for &x in data {
            self.buf.extend_from_slice(&x.to_le_bytes());
        }
    }

    pub fn write_typed_f64(&mut self, data: &[f64]) {
        self.begin_typed(TA_F64, data.len(), 8);
        self.buf.reserve(data.len() * 8);
        for &x in data {
            self.buf.extend_from_slice(&x.to_le_bytes());
        }
    }
}

/// TypedArray writers invoked by generated `ToWire` impls for IDL TypedArray fields.
#[inline]
pub fn write_typed_u8(w: &mut WireWriter, data: &[u8]) {
    w.write_typed_u8(data);
}
#[inline]
pub fn write_typed_i32(w: &mut WireWriter, data: &[i32]) {
    w.write_typed_i32(data);
}
#[inline]
pub fn write_typed_u32(w: &mut WireWriter, data: &[u32]) {
    w.write_typed_u32(data);
}
#[inline]
pub fn write_typed_f32(w: &mut WireWriter, data: &[f32]) {
    w.write_typed_f32(data);
}
#[inline]
pub fn write_typed_f64(w: &mut WireWriter, data: &[f64]) {
    w.write_typed_f64(data);
}

// ── Reader ────────────────────────────────────────────────────────────────

/// Zero-copy little-endian `OGWire` binary reader.
#[derive(Clone)]
pub struct WireReader<'a> {
    buf: &'a [u8],
    pos: usize,
}

impl<'a> WireReader<'a> {
    #[inline]
    pub fn new(buf: &'a [u8]) -> Self {
        Self { buf, pos: 0 }
    }

    #[inline]
    pub fn pos(&self) -> usize {
        self.pos
    }

    #[inline]
    pub fn set_pos(&mut self, pos: usize) {
        self.pos = pos;
    }

    #[inline]
    pub fn remaining(&self) -> usize {
        self.buf.len().saturating_sub(self.pos)
    }

    #[inline]
    pub fn peek_tag(&self) -> Result<u8, String> {
        self.buf
            .get(self.pos)
            .copied()
            .ok_or_else(|| "unexpected end of wire payload".to_string())
    }

    #[inline]
    pub fn read_u8(&mut self) -> Result<u8, String> {
        let b = self.peek_tag()?;
        self.pos += 1;
        Ok(b)
    }

    #[inline]
    pub fn read_tag(&mut self) -> Result<u8, String> {
        self.read_u8()
    }

    fn take(&mut self, n: usize) -> Result<&'a [u8], String> {
        let end = self
            .pos
            .checked_add(n)
            .filter(|&e| e <= self.buf.len())
            .ok_or_else(|| "truncated wire payload".to_string())?;
        let slice = &self.buf[self.pos..end];
        self.pos = end;
        Ok(slice)
    }

    #[inline]
    pub fn read_u32_raw(&mut self) -> Result<u32, String> {
        let b = self.take(4)?;
        Ok(u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
    }

    #[inline]
    fn read_i32_raw(&mut self) -> Result<i32, String> {
        let b = self.take(4)?;
        Ok(i32::from_le_bytes([b[0], b[1], b[2], b[3]]))
    }

    #[inline]
    fn read_f32_raw(&mut self) -> Result<f32, String> {
        let b = self.take(4)?;
        Ok(f32::from_le_bytes([b[0], b[1], b[2], b[3]]))
    }

    #[inline]
    fn read_f64_raw(&mut self) -> Result<f64, String> {
        let b = self.take(8)?;
        Ok(f64::from_le_bytes([
            b[0], b[1], b[2], b[3], b[4], b[5], b[6], b[7],
        ]))
    }

    #[inline]
    pub fn read_key(&mut self) -> Result<&'a str, String> {
        let len = self.read_u32_raw()? as usize;
        let bytes = self.take(len)?;
        std::str::from_utf8(bytes).map_err(|e| format!("invalid utf-8 in wire string: {e}"))
    }

    pub fn read_str(&mut self) -> Result<&'a str, String> {
        if self.peek_tag()? != TAG_STR {
            return Err(format!("expected a string, got {}", self.describe_peek()));
        }
        self.pos += 1;
        self.read_key()
    }

    pub fn read_number(&mut self) -> Result<f64, String> {
        match self.peek_tag()? {
            TAG_I32 => {
                self.pos += 1;
                Ok(f64::from(self.read_i32_raw()?))
            }
            TAG_U32 => {
                self.pos += 1;
                Ok(f64::from(self.read_u32_raw()?))
            }
            TAG_F32 => {
                self.pos += 1;
                Ok(f64::from(self.read_f32_raw()?))
            }
            TAG_F64 => {
                self.pos += 1;
                self.read_f64_raw()
            }
            _ => Err(format!("expected a number, got {}", self.describe_peek())),
        }
    }

    pub fn peek_number(&self) -> Option<f64> {
        let mut r = self.clone();
        r.read_number().ok()
    }

    pub fn read_map_len(&mut self) -> Result<usize, String> {
        if self.peek_tag()? != TAG_MAP {
            return Err(format!("expected an object, got {}", self.describe_peek()));
        }
        self.pos += 1;
        Ok(self.read_u32_raw()? as usize)
    }

    pub fn read_array_len(&mut self) -> Result<usize, String> {
        if self.peek_tag()? != TAG_ARRAY {
            return Err(format!("expected a list, got {}", self.describe_peek()));
        }
        self.pos += 1;
        Ok(self.read_u32_raw()? as usize)
    }

    pub fn read_typed_array(&mut self) -> Result<(u8, usize, &'a [u8]), String> {
        if self.peek_tag()? != TAG_TYPED_ARRAY {
            return Err(format!(
                "expected a TypedArray, got {}",
                self.describe_peek()
            ));
        }
        self.pos += 1;
        let subtag = self.read_u8()?;
        let count = self.read_u32_raw()? as usize;
        let stride =
            ta_stride(subtag).ok_or_else(|| format!("unknown wire TypedArray tag {subtag}"))?;
        let pad = self.read_u8()? as usize;
        if pad >= stride.max(1) {
            return Err(format!(
                "wire TypedArray pad {pad} is not below its stride {stride}"
            ));
        }
        self.take(pad)?;
        let byte_len = count
            .checked_mul(stride)
            .ok_or_else(|| "wire TypedArray length overflow".to_string())?;
        let raw = self.take(byte_len)?;
        Ok((subtag, count, raw))
    }

    pub fn peek_typed_array_subtag(&self) -> Option<u8> {
        if self.buf.get(self.pos).copied() == Some(TAG_TYPED_ARRAY) {
            self.buf.get(self.pos + 1).copied()
        } else {
            None
        }
    }

    pub fn skip_value(&mut self) -> Result<(), String> {
        self.skip_value_depth(0)
    }

    fn skip_value_depth(&mut self, depth: u32) -> Result<(), String> {
        if depth > 128 {
            return Err("wire nesting exceeds limit".to_string());
        }
        match self.read_tag()? {
            TAG_NULL | TAG_FALSE | TAG_TRUE | TAG_OK_VOID => Ok(()),
            TAG_I32 | TAG_U32 | TAG_F32 => {
                self.take(4)?;
                Ok(())
            }
            TAG_F64 | TAG_VEC2 => {
                self.take(8)?;
                Ok(())
            }
            TAG_VEC3 => {
                self.take(12)?;
                Ok(())
            }
            TAG_VEC4 => {
                self.take(16)?;
                Ok(())
            }
            TAG_STR | TAG_ERR => {
                let len = self.read_u32_raw()? as usize;
                self.take(len)?;
                Ok(())
            }
            TAG_OK_VALUE => self.skip_value_depth(depth + 1),
            TAG_ARRAY => {
                let count = self.read_u32_raw()? as usize;
                for _ in 0..count {
                    self.skip_value_depth(depth + 1)?;
                }
                Ok(())
            }
            TAG_MAP => {
                let count = self.read_u32_raw()? as usize;
                for _ in 0..count {
                    let klen = self.read_u32_raw()? as usize;
                    self.take(klen)?;
                    self.skip_value_depth(depth + 1)?;
                }
                Ok(())
            }
            TAG_TYPED_ARRAY => {
                self.pos -= 1;
                let _ = self.read_typed_array()?;
                Ok(())
            }
            other => Err(format!("unknown wire tag 0x{other:02x}")),
        }
    }

    /// Whether the next value is a `TAG_MAP` that is empty or contains at least
    /// one key in `keys`.
    pub fn peek_map_has_any(&self, keys: &[&str]) -> bool {
        let mut r = self.clone();
        let Ok(count) = r.read_map_len() else {
            return false;
        };
        if count == 0 {
            return true;
        }
        for _ in 0..count {
            let Ok(k) = r.read_key() else {
                return false;
            };
            if keys.contains(&k) {
                return true;
            }
            if r.skip_value().is_err() {
                return false;
            }
        }
        false
    }

    /// Reads the string discriminator `tag_key` from the `TAG_MAP` at the
    /// current position without advancing `self`.
    pub fn peek_map_tag_key(&self, tag_key: &str, tags: &[&str]) -> Result<&'a str, String> {
        let mut r = self.clone();
        let count = r.read_map_len()?;
        let mut found: Option<&'a str> = None;
        for _ in 0..count {
            let k = r.read_key()?;
            if k == tag_key {
                found = Some(r.read_str().map_err(|e| at(tag_key, e))?);
            } else {
                r.skip_value()?;
            }
        }
        found.ok_or_else(|| at(tag_key, format!("missing: one of {}", tags.join(", "))))
    }

    /// Short human-readable summary of the next value for refusal messages.
    pub fn describe_peek(&self) -> String {
        let mut r = self.clone();
        let Ok(tag) = r.peek_tag() else {
            return "<eof>".into();
        };
        match tag {
            TAG_NULL => "null".into(),
            TAG_FALSE => "false".into(),
            TAG_TRUE => "true".into(),
            TAG_I32 => {
                r.pos += 1;
                r.read_i32_raw().map_or("number".into(), |n| n.to_string())
            }
            TAG_U32 => {
                r.pos += 1;
                r.read_u32_raw().map_or("number".into(), |n| n.to_string())
            }
            TAG_F32 => {
                r.pos += 1;
                r.read_f32_raw().map_or("number".into(), |n| n.to_string())
            }
            TAG_F64 => {
                r.pos += 1;
                r.read_f64_raw().map_or("number".into(), |n| n.to_string())
            }
            TAG_STR => match r.read_str() {
                Ok(s) => {
                    let q = format!("{s:?}");
                    if q.chars().count() > 40 {
                        format!("{}…", q.chars().take(40).collect::<String>())
                    } else {
                        q
                    }
                }
                Err(_) => "string".into(),
            },
            TAG_ARRAY => "[...]".into(),
            TAG_MAP => "{...}".into(),
            TAG_VEC2 | TAG_VEC3 | TAG_VEC4 => "{...}".into(),
            TAG_TYPED_ARRAY => r
                .peek_typed_array_subtag()
                .map_or("TypedArray".into(), |t| ta_name(t).into()),
            TAG_OK_VOID | TAG_OK_VALUE | TAG_ERR => "{ok,...}".into(),
            other => format!("wire(0x{other:02x})"),
        }
    }
}

// ── Traits & entry points ─────────────────────────────────────────────────

/// A value decoded directly from its `OGWire` binary form.
pub trait FromWire: Sized {
    fn from_wire(r: &mut WireReader<'_>) -> Result<Self, String>;

    fn from_wire_over(r: &mut WireReader<'_>, base: Self) -> Result<Self, String> {
        let _ = base;
        Self::from_wire(r)
    }

    fn reads_wire(r: &WireReader<'_>) -> bool {
        let _ = r;
        true
    }

    fn from_wire_null(default: Self) -> Self {
        default
    }

    fn typed_array_subtag() -> Option<u8> {
        None
    }

    fn from_typed_array(subtag: u8, bytes: &[u8]) -> Option<Result<Vec<Self>, String>> {
        let _ = (subtag, bytes);
        None
    }
}

/// A value encoded directly to its `OGWire` binary form.
pub trait ToWire {
    /// Whether this is `()`, a `Result<void>`'s value, encoded as 1-byte `TAG_OK_VOID`.
    const VOID: bool = false;
    fn to_wire(&self, w: &mut WireWriter);
}

/// Decodes an `OGWire` binary argument (absent, empty, or `TAG_NULL`: the
/// type's IDL default) into `T`. A refusal names `name` and the failing field path.
pub fn decode<T: FromWire + Default>(bytes: Option<&[u8]>, name: &str) -> Result<T, String> {
    let Some(bytes) = bytes else {
        return Ok(T::default());
    };
    if bytes.is_empty() {
        return Ok(T::default());
    }
    let mut r = WireReader::new(bytes);
    if r.peek_tag() == Ok(TAG_NULL) {
        return Ok(T::default());
    }
    T::from_wire(&mut r).map_err(|e| at(name, e).replacen(PATH, ": ", 1))
}

/// Decodes an `OGWire` binary argument directly into a dynamic `serde_json::Value`
/// (for open/reflection APIs). Absent or empty input decodes as `Value::Null`.
pub fn decode_value(bytes: Option<&[u8]>) -> Result<Value, String> {
    let Some(bytes) = bytes else {
        return Ok(Value::Null);
    };
    if bytes.is_empty() {
        return Ok(Value::Null);
    }
    let mut r = WireReader::new(bytes);
    Value::from_wire(&mut r)
}

/// Encodes `value` into an `OGWire` byte vector.
pub fn encode_value<T: ToWire + ?Sized>(value: &T) -> Vec<u8> {
    let mut w = WireWriter::new();
    value.to_wire(&mut w);
    w.into_bytes()
}

/// Encodes `Result<T, String>` into an `OGWire` byte vector:
/// `Ok(())` is 1 byte (`TAG_OK_VOID`), `Ok(v)` is `TAG_OK_VALUE + v`,
/// `Err(reason)` is `TAG_ERR + reason`.
pub fn encode_result<T: ToWire>(r: Result<T, String>) -> Vec<u8> {
    match r {
        Ok(_) if T::VOID => vec![TAG_OK_VOID],
        Ok(v) => {
            let mut w = WireWriter::new();
            w.write_ok_tag();
            v.to_wire(&mut w);
            w.into_bytes()
        }
        Err(reason) => encode_err(&reason),
    }
}

/// Encodes an `OGWire` refusal (`{ ok: false, reason }`).
pub fn encode_err(reason: &str) -> Vec<u8> {
    let mut w = WireWriter::with_capacity(5 + reason.len());
    w.write_err(reason);
    w.into_bytes()
}

/// Encodes `Result<Vec<f32>, String>` returning a `Float32Array` payload on Ok.
pub fn encode_result_f32s(r: Result<Vec<f32>, String>) -> Vec<u8> {
    match r {
        Ok(v) => {
            let mut w = WireWriter::with_capacity(16 + v.len() * 4);
            w.write_ok_tag();
            w.write_typed_f32(&v);
            w.into_bytes()
        }
        Err(reason) => encode_err(&reason),
    }
}

/// Encodes `Result<Vec<u8>, String>` returning a `Uint8Array` payload on Ok.
pub fn encode_result_bytes(r: Result<Vec<u8>, String>) -> Vec<u8> {
    match r {
        Ok(v) => {
            let mut w = WireWriter::with_capacity(12 + v.len());
            w.write_ok_tag();
            w.write_typed_u8(&v);
            w.into_bytes()
        }
        Err(reason) => encode_err(&reason),
    }
}

/// Encodes `Result<Vec<u32>, String>` returning a `Uint32Array` payload on Ok.
pub fn encode_result_u32s(r: Result<Vec<u32>, String>) -> Vec<u8> {
    match r {
        Ok(v) => {
            let mut w = WireWriter::with_capacity(16 + v.len() * 4);
            w.write_ok_tag();
            w.write_typed_u32(&v);
            w.into_bytes()
        }
        Err(reason) => encode_err(&reason),
    }
}

// ── Helpers for generated structs/enums/unions ────────────────────────────

/// Reads one struct field value over `cur` (handling `TAG_NULL` via `from_wire_null`).
pub fn wire_field_over<T: FromWire>(
    r: &mut WireReader<'_>,
    key: &str,
    cur: T,
) -> Result<T, String> {
    if r.peek_tag() == Ok(TAG_NULL) {
        let _ = r.read_tag();
        Ok(T::from_wire_null(cur))
    } else {
        T::from_wire_over(r, cur).map_err(|e| at(key, e))
    }
}

/// Reads an enum's variant name from `r`, refusing non-strings naming all variants.
pub fn wire_variant<'a>(
    r: &mut WireReader<'a>,
    what: &str,
    names: &[&str],
) -> Result<&'a str, String> {
    if r.peek_tag()? != TAG_STR {
        return Err(format!(
            "expected {} {what} name ({}), got {}",
            article(what),
            names.join(", "),
            r.describe_peek()
        ));
    }
    r.read_str()
}

/// Peeks a tagged union's discriminator from `r` without consuming the map.
pub fn wire_union_tag<'a>(
    r: &WireReader<'a>,
    tag_key: &str,
    tags: &[&str],
) -> Result<&'a str, String> {
    r.peek_map_tag_key(tag_key, tags)
}

pub fn wire_unknown_variant(what: &str, got: &str, names: &[&str]) -> String {
    unknown_variant(what, got, names)
}

// ── FromWire impls ────────────────────────────────────────────────────────

fn wire_whole(r: &mut WireReader<'_>, lo: f64, hi: f64, what: &str) -> Result<f64, String> {
    let shown = r.describe_peek();
    let n = r.read_number()?;
    if n.fract() == 0.0 && n >= lo && n <= hi {
        Ok(n)
    } else {
        Err(format!("expected {what}, got {shown}"))
    }
}

impl FromWire for bool {
    fn reads_wire(r: &WireReader<'_>) -> bool {
        matches!(r.peek_tag(), Ok(TAG_FALSE | TAG_TRUE))
    }
    fn from_wire(r: &mut WireReader<'_>) -> Result<Self, String> {
        match r.peek_tag()? {
            TAG_FALSE => {
                r.pos += 1;
                Ok(false)
            }
            TAG_TRUE => {
                r.pos += 1;
                Ok(true)
            }
            _ => Err(format!("expected true or false, got {}", r.describe_peek())),
        }
    }
}

impl FromWire for f32 {
    fn reads_wire(r: &WireReader<'_>) -> bool {
        matches!(r.peek_tag(), Ok(TAG_I32 | TAG_U32 | TAG_F32 | TAG_F64))
    }
    fn from_wire_null(_: Self) -> Self {
        f32::NAN
    }
    fn from_wire(r: &mut WireReader<'_>) -> Result<Self, String> {
        r.read_number().map(|n| n as f32)
    }
    fn typed_array_subtag() -> Option<u8> {
        Some(TA_F32)
    }
    fn from_typed_array(subtag: u8, bytes: &[u8]) -> Option<Result<Vec<Self>, String>> {
        if subtag != TA_F32 {
            return Some(Err(format!(
                "expected a Float32Array, got {}",
                ta_name(subtag)
            )));
        }
        let out = bytes
            .as_chunks::<4>()
            .0
            .iter()
            .copied()
            .map(f32::from_le_bytes)
            .collect();
        Some(Ok(out))
    }
}

impl FromWire for f64 {
    fn reads_wire(r: &WireReader<'_>) -> bool {
        matches!(r.peek_tag(), Ok(TAG_I32 | TAG_U32 | TAG_F32 | TAG_F64))
    }
    fn from_wire_null(_: Self) -> Self {
        f64::NAN
    }
    fn from_wire(r: &mut WireReader<'_>) -> Result<Self, String> {
        r.read_number()
    }
    fn typed_array_subtag() -> Option<u8> {
        Some(TA_F64)
    }
    fn from_typed_array(subtag: u8, bytes: &[u8]) -> Option<Result<Vec<Self>, String>> {
        if subtag != TA_F64 {
            return Some(Err(format!(
                "expected a Float64Array, got {}",
                ta_name(subtag)
            )));
        }
        let out = bytes
            .as_chunks::<8>()
            .0
            .iter()
            .copied()
            .map(f64::from_le_bytes)
            .collect();
        Some(Ok(out))
    }
}

impl FromWire for u32 {
    fn reads_wire(r: &WireReader<'_>) -> bool {
        matches!(r.peek_tag(), Ok(TAG_I32 | TAG_U32 | TAG_F32 | TAG_F64))
    }
    fn from_wire(r: &mut WireReader<'_>) -> Result<Self, String> {
        if r.peek_tag() == Ok(TAG_U32) {
            r.pos += 1;
            return r.read_u32_raw();
        }
        wire_whole(
            r,
            0.0,
            u32::MAX as f64,
            "a whole number from 0 to 4294967295",
        )
        .map(|n| n as u32)
    }
    fn typed_array_subtag() -> Option<u8> {
        Some(TA_U32)
    }
    fn from_typed_array(subtag: u8, bytes: &[u8]) -> Option<Result<Vec<Self>, String>> {
        if subtag != TA_U32 {
            return Some(Err(format!(
                "expected a Uint32Array, got {}",
                ta_name(subtag)
            )));
        }
        let out = bytes
            .as_chunks::<4>()
            .0
            .iter()
            .copied()
            .map(u32::from_le_bytes)
            .collect();
        Some(Ok(out))
    }
}

impl FromWire for i32 {
    fn reads_wire(r: &WireReader<'_>) -> bool {
        matches!(r.peek_tag(), Ok(TAG_I32 | TAG_U32 | TAG_F32 | TAG_F64))
    }
    fn from_wire(r: &mut WireReader<'_>) -> Result<Self, String> {
        if r.peek_tag() == Ok(TAG_I32) {
            r.pos += 1;
            return r.read_i32_raw();
        }
        wire_whole(
            r,
            i32::MIN as f64,
            i32::MAX as f64,
            "a whole number from -2147483648 to 2147483647",
        )
        .map(|n| n as i32)
    }
    fn typed_array_subtag() -> Option<u8> {
        Some(TA_I32)
    }
    fn from_typed_array(subtag: u8, bytes: &[u8]) -> Option<Result<Vec<Self>, String>> {
        if subtag != TA_I32 {
            return Some(Err(format!(
                "expected an Int32Array, got {}",
                ta_name(subtag)
            )));
        }
        let out = bytes
            .as_chunks::<4>()
            .0
            .iter()
            .copied()
            .map(i32::from_le_bytes)
            .collect();
        Some(Ok(out))
    }
}

impl FromWire for u8 {
    fn reads_wire(r: &WireReader<'_>) -> bool {
        r.peek_number()
            .is_some_and(|n| n.fract() == 0.0 && (0.0..=255.0).contains(&n))
    }
    fn from_wire(r: &mut WireReader<'_>) -> Result<Self, String> {
        wire_whole(r, 0.0, 255.0, "a whole number from 0 to 255").map(|n| n as u8)
    }
    fn typed_array_subtag() -> Option<u8> {
        Some(TA_U8)
    }
    fn from_typed_array(subtag: u8, bytes: &[u8]) -> Option<Result<Vec<Self>, String>> {
        if subtag != TA_U8 {
            return Some(Err(format!(
                "expected a Uint8Array, got {}",
                ta_name(subtag)
            )));
        }
        Some(Ok(bytes.to_vec()))
    }
}

impl FromWire for u64 {
    fn reads_wire(r: &WireReader<'_>) -> bool {
        matches!(r.peek_tag(), Ok(TAG_I32 | TAG_U32 | TAG_F32 | TAG_F64))
    }
    fn from_wire(r: &mut WireReader<'_>) -> Result<Self, String> {
        if r.peek_tag() == Ok(TAG_U32) {
            r.pos += 1;
            return Ok(u64::from(r.read_u32_raw()?));
        }
        wire_whole(r, 0.0, 9007199254740991.0, "a handle").map(|n| n as u64)
    }
}

impl FromWire for String {
    fn reads_wire(r: &WireReader<'_>) -> bool {
        r.peek_tag() == Ok(TAG_STR)
    }
    fn from_wire(r: &mut WireReader<'_>) -> Result<Self, String> {
        r.read_str().map(str::to_string)
    }
}

fn f64_to_json_value(n: f64) -> Value {
    if n.is_finite() && n.fract() == 0.0 && !n.is_sign_negative() && n <= 9007199254740991.0 {
        return Value::from(n as u64);
    }
    if n.is_finite() && n.fract() == 0.0 && (-9007199254740991.0..=9007199254740991.0).contains(&n)
    {
        return Value::from(n as i64);
    }
    Number::from_f64(n).map_or(Value::Null, Value::Number)
}

impl FromWire for Value {
    fn from_wire(r: &mut WireReader<'_>) -> Result<Self, String> {
        value_from_wire(r, 0)
    }
}

fn value_from_wire(r: &mut WireReader<'_>, depth: u32) -> Result<Value, String> {
    if depth > 128 {
        return Err("wire nesting exceeds limit".to_string());
    }
    match r.read_tag()? {
        TAG_NULL => Ok(Value::Null),
        TAG_FALSE => Ok(Value::Bool(false)),
        TAG_TRUE => Ok(Value::Bool(true)),
        TAG_I32 => Ok(Value::from(r.read_i32_raw()?)),
        TAG_U32 => Ok(Value::from(r.read_u32_raw()?)),
        TAG_F32 => {
            Ok(Number::from_f64(f64::from(r.read_f32_raw()?)).map_or(Value::Null, Value::Number))
        }
        TAG_F64 => Ok(f64_to_json_value(r.read_f64_raw()?)),
        TAG_STR => Ok(Value::String(r.read_key()?.to_string())),
        TAG_ARRAY => {
            let count = r.read_u32_raw()? as usize;
            let mut items = Vec::with_capacity(count.min(r.remaining()));
            for _ in 0..count {
                items.push(value_from_wire(r, depth + 1)?);
            }
            Ok(Value::Array(items))
        }
        TAG_MAP => {
            let count = r.read_u32_raw()? as usize;
            let mut m = Map::with_capacity(count.min(r.remaining() / 5));
            for _ in 0..count {
                let k = r.read_key()?.to_string();
                let v = value_from_wire(r, depth + 1)?;
                m.insert(k, v);
            }
            Ok(Value::Object(m))
        }
        TAG_TYPED_ARRAY => {
            r.pos -= 1;
            let (subtag, count, raw) = r.read_typed_array()?;
            let mut out = Vec::with_capacity(count);
            match subtag {
                TA_U8 => {
                    for &b in raw {
                        out.push(Value::from(b));
                    }
                }
                TA_I32 => {
                    for &chunk in raw.as_chunks::<4>().0 {
                        out.push(Value::from(i32::from_le_bytes(chunk)));
                    }
                }
                TA_U32 => {
                    for &chunk in raw.as_chunks::<4>().0 {
                        out.push(Value::from(u32::from_le_bytes(chunk)));
                    }
                }
                TA_F32 => {
                    for &chunk in raw.as_chunks::<4>().0 {
                        let f = f32::from_le_bytes(chunk);
                        out.push(Number::from_f64(f64::from(f)).map_or(Value::Null, Value::Number));
                    }
                }
                TA_F64 => {
                    for &chunk in raw.as_chunks::<8>().0 {
                        out.push(f64_to_json_value(f64::from_le_bytes(chunk)));
                    }
                }
                _ => return Err(format!("unknown wire TypedArray tag {subtag}")),
            }
            Ok(Value::Array(out))
        }
        TAG_VEC2 => {
            let x = r.read_f32_raw()?;
            let y = r.read_f32_raw()?;
            let mut m = Map::with_capacity(2);
            m.insert("x".into(), Value::from(x));
            m.insert("y".into(), Value::from(y));
            Ok(Value::Object(m))
        }
        TAG_VEC3 => {
            let x = r.read_f32_raw()?;
            let y = r.read_f32_raw()?;
            let z = r.read_f32_raw()?;
            let mut m = Map::with_capacity(3);
            m.insert("x".into(), Value::from(x));
            m.insert("y".into(), Value::from(y));
            m.insert("z".into(), Value::from(z));
            Ok(Value::Object(m))
        }
        TAG_VEC4 => {
            let x = r.read_f32_raw()?;
            let y = r.read_f32_raw()?;
            let z = r.read_f32_raw()?;
            let w = r.read_f32_raw()?;
            let mut m = Map::with_capacity(4);
            m.insert("x".into(), Value::from(x));
            m.insert("y".into(), Value::from(y));
            m.insert("z".into(), Value::from(z));
            m.insert("w".into(), Value::from(w));
            Ok(Value::Object(m))
        }
        TAG_OK_VOID => {
            let mut m = Map::with_capacity(1);
            m.insert("ok".into(), Value::Bool(true));
            Ok(Value::Object(m))
        }
        TAG_OK_VALUE => {
            let v = value_from_wire(r, depth + 1)?;
            let mut m = Map::with_capacity(2);
            m.insert("ok".into(), Value::Bool(true));
            m.insert("value".into(), v);
            Ok(Value::Object(m))
        }
        TAG_ERR => {
            let reason = r.read_key()?.to_string();
            let mut m = Map::with_capacity(2);
            m.insert("ok".into(), Value::Bool(false));
            m.insert("reason".into(), Value::String(reason));
            Ok(Value::Object(m))
        }
        other => Err(format!("unknown wire tag 0x{other:02x}")),
    }
}

impl<T: FromWire> FromWire for Option<T> {
    fn from_wire(r: &mut WireReader<'_>) -> Result<Self, String> {
        if r.peek_tag() == Ok(TAG_NULL) {
            r.pos += 1;
            Ok(None)
        } else {
            T::from_wire(r).map(Some)
        }
    }
    fn reads_wire(r: &WireReader<'_>) -> bool {
        r.peek_tag() == Ok(TAG_NULL) || T::reads_wire(r)
    }
    fn from_wire_over(r: &mut WireReader<'_>, base: Self) -> Result<Self, String> {
        if r.peek_tag() == Ok(TAG_NULL) {
            r.pos += 1;
            return Ok(None);
        }
        match base {
            Some(b) => T::from_wire_over(r, b).map(Some),
            None => T::from_wire(r).map(Some),
        }
    }
}

impl<T: FromWire> FromWire for Vec<T> {
    fn from_wire(r: &mut WireReader<'_>) -> Result<Self, String> {
        if r.peek_tag() == Ok(TAG_TYPED_ARRAY) {
            let (subtag, _, raw) = r.read_typed_array()?;
            if let Some(res) = T::from_typed_array(subtag, raw) {
                return res;
            }
            return Err(format!("expected a list, got {}", ta_name(subtag)));
        }
        let count = r.read_array_len()?;
        let mut out = Vec::with_capacity(count.min(r.remaining()));
        for i in 0..count {
            out.push(T::from_wire(r).map_err(|e| at(&format!("[{i}]"), e))?);
        }
        Ok(out)
    }
    fn reads_wire(r: &WireReader<'_>) -> bool {
        if let Some(subtag) = r.peek_typed_array_subtag() {
            return T::typed_array_subtag() == Some(subtag);
        }
        let mut fork = r.clone();
        let Ok(count) = fork.read_array_len() else {
            return false;
        };
        for _ in 0..count {
            if !T::reads_wire(&fork) || fork.skip_value().is_err() {
                return false;
            }
        }
        true
    }
}

impl<T: FromWire + Default + Copy, const N: usize> FromWire for [T; N] {
    fn from_wire(r: &mut WireReader<'_>) -> Result<Self, String> {
        let items: Vec<T> = Vec::from_wire(r)?;
        if items.len() != N {
            return Err(format!("expected {N} values, got {}", items.len()));
        }
        let mut out = [T::default(); N];
        out.copy_from_slice(&items);
        Ok(out)
    }
}

impl<T: FromWire> FromWire for BTreeMap<String, T> {
    fn from_wire(r: &mut WireReader<'_>) -> Result<Self, String> {
        let count = r.read_map_len()?;
        let mut out = BTreeMap::new();
        for _ in 0..count {
            let k = r.read_key()?.to_string();
            let v = T::from_wire(r).map_err(|e| at(&k, e))?;
            out.insert(k, v);
        }
        Ok(out)
    }
}

impl<A: FromWire, B: FromWire> FromWire for OneOf<A, B> {
    fn from_wire(r: &mut WireReader<'_>) -> Result<Self, String> {
        let start = r.pos();
        let a_reads = A::reads_wire(r);
        let ea = match A::from_wire(r) {
            Ok(a) if a_reads => return Ok(OneOf::A(a)),
            Err(e) if a_reads && e.contains(PATH) => return Err(e),
            Ok(_) => None,
            Err(e) => Some(e),
        };
        r.set_pos(start);
        B::from_wire(r).map(OneOf::B).map_err(|eb| match ea {
            None => eb,
            Some(ea) if ea == eb || eb.contains(PATH) => eb,
            Some(ea) => format!("{ea}; or {eb}"),
        })
    }
    fn reads_wire(r: &WireReader<'_>) -> bool {
        A::reads_wire(r) || B::reads_wire(r)
    }
}

fn wire_components<const N: usize>(
    r: &mut WireReader<'_>,
    keys: [&str; N],
    mut out: [f32; N],
) -> Result<[f32; N], String> {
    let count = r.read_map_len()?;
    for _ in 0..count {
        let k = r.read_key()?;
        if let Some(i) = keys.iter().position(|&cand| cand == k) {
            out[i] = wire_field_over(r, k, out[i])?;
        } else {
            r.skip_value()?;
        }
    }
    Ok(out)
}

impl FromWire for Vec2 {
    fn reads_wire(r: &WireReader<'_>) -> bool {
        r.peek_tag() == Ok(TAG_VEC2) || r.peek_map_has_any(&["x", "y"])
    }
    fn from_wire(r: &mut WireReader<'_>) -> Result<Self, String> {
        Self::from_wire_over(r, Vec2::ZERO)
    }
    fn from_wire_over(r: &mut WireReader<'_>, base: Self) -> Result<Self, String> {
        if r.peek_tag() == Ok(TAG_VEC2) {
            r.pos += 1;
            let x = r.read_f32_raw()?;
            let y = r.read_f32_raw()?;
            return Ok(Vec2::new(x, y));
        }
        wire_components(r, ["x", "y"], base.to_array()).map(Vec2::from_array)
    }
}

impl FromWire for Vec3 {
    fn reads_wire(r: &WireReader<'_>) -> bool {
        r.peek_tag() == Ok(TAG_VEC3) || r.peek_map_has_any(&["x", "y", "z"])
    }
    fn from_wire(r: &mut WireReader<'_>) -> Result<Self, String> {
        Self::from_wire_over(r, Vec3::ZERO)
    }
    fn from_wire_over(r: &mut WireReader<'_>, base: Self) -> Result<Self, String> {
        if r.peek_tag() == Ok(TAG_VEC3) {
            r.pos += 1;
            let x = r.read_f32_raw()?;
            let y = r.read_f32_raw()?;
            let z = r.read_f32_raw()?;
            return Ok(Vec3::new(x, y, z));
        }
        wire_components(r, ["x", "y", "z"], base.to_array()).map(Vec3::from_array)
    }
}

impl FromWire for Vec4 {
    fn reads_wire(r: &WireReader<'_>) -> bool {
        r.peek_tag() == Ok(TAG_VEC4) || r.peek_map_has_any(&["x", "y", "z", "w"])
    }
    fn from_wire(r: &mut WireReader<'_>) -> Result<Self, String> {
        Self::from_wire_over(r, Vec4::ZERO)
    }
    fn from_wire_over(r: &mut WireReader<'_>, base: Self) -> Result<Self, String> {
        if r.peek_tag() == Ok(TAG_VEC4) {
            r.pos += 1;
            let x = r.read_f32_raw()?;
            let y = r.read_f32_raw()?;
            let z = r.read_f32_raw()?;
            let w = r.read_f32_raw()?;
            return Ok(Vec4::new(x, y, z, w));
        }
        wire_components(r, ["x", "y", "z", "w"], base.to_array()).map(Vec4::from_array)
    }
}

impl FromWire for Quat {
    fn reads_wire(r: &WireReader<'_>) -> bool {
        r.peek_tag() == Ok(TAG_VEC4) || r.peek_map_has_any(&["x", "y", "z", "w"])
    }
    fn from_wire(r: &mut WireReader<'_>) -> Result<Self, String> {
        Self::from_wire_over(r, Quat::IDENTITY)
    }
    fn from_wire_over(r: &mut WireReader<'_>, base: Self) -> Result<Self, String> {
        if r.peek_tag() == Ok(TAG_VEC4) {
            r.pos += 1;
            let x = r.read_f32_raw()?;
            let y = r.read_f32_raw()?;
            let z = r.read_f32_raw()?;
            let w = r.read_f32_raw()?;
            return Ok(Quat::from_xyzw(x, y, z, w));
        }
        wire_components(r, ["x", "y", "z", "w"], base.to_array()).map(Quat::from_array)
    }
}

impl FromWire for Mat4 {
    fn from_wire(r: &mut WireReader<'_>) -> Result<Self, String> {
        let count = r.read_map_len()?;
        let mut e = Mat4::IDENTITY.to_cols_array();
        for _ in 0..count {
            let k = r.read_key()?;
            if k == "elements" {
                e = wire_field_over(r, "elements", e)?;
            } else {
                r.skip_value()?;
            }
        }
        Ok(Mat4::from_cols_array(&e))
    }
}

// ── ToWire impls ──────────────────────────────────────────────────────────

impl ToWire for bool {
    fn to_wire(&self, w: &mut WireWriter) {
        w.write_bool(*self);
    }
}

impl ToWire for i32 {
    fn to_wire(&self, w: &mut WireWriter) {
        w.write_i32(*self);
    }
}

impl ToWire for u32 {
    fn to_wire(&self, w: &mut WireWriter) {
        w.write_u32(*self);
    }
}

impl ToWire for u8 {
    fn to_wire(&self, w: &mut WireWriter) {
        w.write_u32(u32::from(*self));
    }
}

impl ToWire for f32 {
    fn to_wire(&self, w: &mut WireWriter) {
        w.write_f32(*self);
    }
}

impl ToWire for f64 {
    fn to_wire(&self, w: &mut WireWriter) {
        w.write_f64(*self);
    }
}

impl ToWire for u64 {
    fn to_wire(&self, w: &mut WireWriter) {
        w.write_u64(*self);
    }
}

impl ToWire for String {
    fn to_wire(&self, w: &mut WireWriter) {
        w.write_str(self);
    }
}

impl ToWire for str {
    fn to_wire(&self, w: &mut WireWriter) {
        w.write_str(self);
    }
}

impl<T: ToWire + ?Sized> ToWire for &T {
    fn to_wire(&self, w: &mut WireWriter) {
        (**self).to_wire(w);
    }
}

impl ToWire for () {
    const VOID: bool = true;
    fn to_wire(&self, w: &mut WireWriter) {
        w.write_null();
    }
}

impl ToWire for Value {
    fn to_wire(&self, w: &mut WireWriter) {
        match self {
            Value::Null => w.write_null(),
            Value::Bool(b) => w.write_bool(*b),
            Value::Number(n) => {
                if let Some(i) = n.as_i64().and_then(|v| i32::try_from(v).ok()) {
                    w.write_i32(i);
                } else if let Some(u) = n.as_u64().and_then(|v| u32::try_from(v).ok()) {
                    w.write_u32(u);
                } else {
                    w.write_f64(n.as_f64().unwrap_or(f64::NAN));
                }
            }
            Value::String(s) => w.write_str(s),
            Value::Array(items) => {
                w.begin_array(items.len());
                for item in items {
                    item.to_wire(w);
                }
            }
            Value::Object(map) => {
                w.begin_map(map.len());
                for (k, v) in map {
                    w.write_key(k);
                    v.to_wire(w);
                }
            }
        }
    }
}

impl<T: ToWire> ToWire for Option<T> {
    fn to_wire(&self, w: &mut WireWriter) {
        match self {
            Some(v) => v.to_wire(w),
            None => w.write_null(),
        }
    }
}

impl<T: ToWire> ToWire for [T] {
    fn to_wire(&self, w: &mut WireWriter) {
        w.begin_array(self.len());
        for item in self {
            item.to_wire(w);
        }
    }
}

impl<T: ToWire> ToWire for Vec<T> {
    fn to_wire(&self, w: &mut WireWriter) {
        self.as_slice().to_wire(w);
    }
}

impl<T: ToWire, const N: usize> ToWire for [T; N] {
    fn to_wire(&self, w: &mut WireWriter) {
        self.as_slice().to_wire(w);
    }
}

impl<T: ToWire> ToWire for BTreeMap<String, T> {
    fn to_wire(&self, w: &mut WireWriter) {
        w.begin_map(self.len());
        for (k, v) in self {
            w.write_key(k);
            v.to_wire(w);
        }
    }
}

impl<A: ToWire, B: ToWire> ToWire for OneOf<A, B> {
    fn to_wire(&self, w: &mut WireWriter) {
        match self {
            OneOf::A(a) => a.to_wire(w),
            OneOf::B(b) => b.to_wire(w),
        }
    }
}

impl ToWire for Vec2 {
    fn to_wire(&self, w: &mut WireWriter) {
        w.write_vec2(*self);
    }
}

impl ToWire for Vec3 {
    fn to_wire(&self, w: &mut WireWriter) {
        w.write_vec3(*self);
    }
}

impl ToWire for Vec4 {
    fn to_wire(&self, w: &mut WireWriter) {
        w.write_vec4(*self);
    }
}

impl ToWire for Quat {
    fn to_wire(&self, w: &mut WireWriter) {
        w.write_quat(*self);
    }
}

impl ToWire for Mat4 {
    fn to_wire(&self, w: &mut WireWriter) {
        w.begin_map(1);
        w.write_key("elements");
        self.to_cols_array().to_wire(w);
    }
}
