//! Direct zero-allocation packed-byte decoding (`FromPacked` / `FromPackedValue`)
//! for ECS components and resources.
//!
//! Replaces `Layout::read_over`, which previously serialized packed ECS bytes into
//! a heap `OGWire` map (`WireWriter`) and immediately parsed them back with `WireReader`.

use super::WireValue;
use glam::{Mat4, Quat, Vec2, Vec3, Vec4};
use og_core::reflect::FieldType;
use std::collections::BTreeMap;

/// Borrowed view of one packed ECS field slice with its reflected metadata.
#[derive(Clone, Copy, Debug)]
pub struct PackedField<'a> {
    pub bytes: &'a [u8],
    pub ty: FieldType,
    pub variants: &'a [String],
    pub color: bool,
}

impl<'a> PackedField<'a> {
    #[inline]
    pub fn f32_at(&self, lane: usize) -> Result<f32, String> {
        let off = lane * 4;
        let b: [u8; 4] = self
            .bytes
            .get(off..off + 4)
            .ok_or_else(|| {
                format!(
                    "packed f32 lane {lane} out of bounds (len {})",
                    self.bytes.len()
                )
            })?
            .try_into()
            .unwrap();
        Ok(f32::from_le_bytes(b))
    }

    #[inline]
    pub fn f64_at(&self, lane: usize) -> Result<f64, String> {
        let off = lane * 8;
        let b: [u8; 8] = self
            .bytes
            .get(off..off + 8)
            .ok_or_else(|| {
                format!(
                    "packed f64 lane {lane} out of bounds (len {})",
                    self.bytes.len()
                )
            })?
            .try_into()
            .unwrap();
        Ok(f64::from_le_bytes(b))
    }

    #[inline]
    pub fn u32_at(&self, lane: usize) -> Result<u32, String> {
        let off = lane * 4;
        let b: [u8; 4] = self
            .bytes
            .get(off..off + 4)
            .ok_or_else(|| {
                format!(
                    "packed u32 lane {lane} out of bounds (len {})",
                    self.bytes.len()
                )
            })?
            .try_into()
            .unwrap();
        Ok(u32::from_le_bytes(b))
    }

    #[inline]
    pub fn i32_at(&self, lane: usize) -> Result<i32, String> {
        let off = lane * 4;
        let b: [u8; 4] = self
            .bytes
            .get(off..off + 4)
            .ok_or_else(|| {
                format!(
                    "packed i32 lane {lane} out of bounds (len {})",
                    self.bytes.len()
                )
            })?
            .try_into()
            .unwrap();
        Ok(i32::from_le_bytes(b))
    }

    #[inline]
    pub fn u64_at(&self, lane: usize) -> Result<u64, String> {
        let off = lane * 8;
        let b: [u8; 8] = self
            .bytes
            .get(off..off + 8)
            .ok_or_else(|| {
                format!(
                    "packed u64 lane {lane} out of bounds (len {})",
                    self.bytes.len()
                )
            })?
            .try_into()
            .unwrap();
        Ok(u64::from_le_bytes(b))
    }

    #[inline]
    pub fn number_f64(&self) -> Result<f64, String> {
        match self.ty {
            FieldType::F32 => Ok(f64::from(self.f32_at(0)?)),
            FieldType::F64 => self.f64_at(0),
            FieldType::I32 => Ok(f64::from(self.i32_at(0)?)),
            FieldType::U32 | FieldType::Enum => Ok(f64::from(self.u32_at(0)?)),
            FieldType::U64 => Ok(self.u64_at(0)? as f64),
            FieldType::I64 => {
                let b: [u8; 8] = self
                    .bytes
                    .get(..8)
                    .ok_or_else(|| "packed i64 short".to_string())?
                    .try_into()
                    .unwrap();
                Ok(i64::from_le_bytes(b) as f64)
            }
            FieldType::Bool => Ok(if self.bytes.iter().any(|&x| x != 0) {
                1.0
            } else {
                0.0
            }),
            other => Err(format!("packed field type {} is not numeric", other.name())),
        }
    }
}

/// Direct zero-OGWire field decoder from packed ECS column bytes.
pub trait FromPackedValue: Sized {
    fn from_packed(f: PackedField<'_>) -> Result<Self, String>;
}

/// Direct zero-OGWire record decoder implemented for every generated `wire::record::*` struct
/// and for [`WireValue`].
pub trait FromPacked: Sized {
    fn read_packed_field(&mut self, name: &str, f: PackedField<'_>) -> Result<(), String>;
}

impl FromPackedValue for bool {
    #[inline]
    fn from_packed(f: PackedField<'_>) -> Result<Self, String> {
        Ok(f.bytes.iter().any(|&b| b != 0))
    }
}

impl FromPackedValue for f32 {
    #[inline]
    fn from_packed(f: PackedField<'_>) -> Result<Self, String> {
        match f.ty {
            FieldType::F32 => f.f32_at(0),
            _ => Ok(f.number_f64()? as f32),
        }
    }
}

impl FromPackedValue for f64 {
    #[inline]
    fn from_packed(f: PackedField<'_>) -> Result<Self, String> {
        f.number_f64()
    }
}

impl FromPackedValue for u32 {
    #[inline]
    fn from_packed(f: PackedField<'_>) -> Result<Self, String> {
        match f.ty {
            FieldType::U32 | FieldType::Enum => f.u32_at(0),
            FieldType::I32 => Ok(f.i32_at(0)? as u32),
            FieldType::U64 => Ok(f.u64_at(0)? as u32),
            _ => Ok(f.number_f64()? as u32),
        }
    }
}

impl FromPackedValue for i32 {
    #[inline]
    fn from_packed(f: PackedField<'_>) -> Result<Self, String> {
        match f.ty {
            FieldType::I32 => f.i32_at(0),
            FieldType::U32 | FieldType::Enum => Ok(f.u32_at(0)? as i32),
            _ => Ok(f.number_f64()? as i32),
        }
    }
}

impl FromPackedValue for u64 {
    #[inline]
    fn from_packed(f: PackedField<'_>) -> Result<Self, String> {
        match f.ty {
            FieldType::U64 => f.u64_at(0),
            FieldType::U32 | FieldType::Enum => Ok(u64::from(f.u32_at(0)?)),
            _ => Ok(f.number_f64()? as u64),
        }
    }
}

impl FromPackedValue for u8 {
    #[inline]
    fn from_packed(f: PackedField<'_>) -> Result<Self, String> {
        Ok(f.number_f64()? as u8)
    }
}

impl FromPackedValue for String {
    fn from_packed(f: PackedField<'_>) -> Result<Self, String> {
        if f.ty.is_string() {
            return Ok(og_core::unpack_str(f.bytes).to_owned());
        }
        if f.ty == FieldType::Ease {
            return Ok(og_core::ease::Ease::from_bytes(f.bytes)
                .map(|e| e.to_text())
                .unwrap_or_default());
        }
        if matches!(f.ty, FieldType::U32 | FieldType::Enum) && !f.variants.is_empty() {
            let i = f.u32_at(0)? as usize;
            if let Some(name) = f.variants.get(i) {
                return Ok(name.clone());
            }
        }
        Err(format!("cannot decode {} as String", f.ty.name()))
    }
}

impl FromPackedValue for Vec2 {
    #[inline]
    fn from_packed(f: PackedField<'_>) -> Result<Self, String> {
        Ok(Vec2::new(f.f32_at(0)?, f.f32_at(1)?))
    }
}

impl FromPackedValue for Vec3 {
    #[inline]
    fn from_packed(f: PackedField<'_>) -> Result<Self, String> {
        Ok(Vec3::new(f.f32_at(0)?, f.f32_at(1)?, f.f32_at(2)?))
    }
}

impl FromPackedValue for Vec4 {
    #[inline]
    fn from_packed(f: PackedField<'_>) -> Result<Self, String> {
        Ok(Vec4::new(
            f.f32_at(0)?,
            f.f32_at(1)?,
            f.f32_at(2)?,
            f.f32_at(3)?,
        ))
    }
}

impl FromPackedValue for Quat {
    #[inline]
    fn from_packed(f: PackedField<'_>) -> Result<Self, String> {
        Ok(Quat::from_xyzw(
            f.f32_at(0)?,
            f.f32_at(1)?,
            f.f32_at(2)?,
            f.f32_at(3)?,
        ))
    }
}

impl FromPackedValue for Mat4 {
    #[inline]
    fn from_packed(f: PackedField<'_>) -> Result<Self, String> {
        let mut cols = [0.0f32; 16];
        for (i, slot) in cols.iter_mut().enumerate() {
            *slot = f.f32_at(i)?;
        }
        Ok(Mat4::from_cols_array(&cols))
    }
}

impl FromPackedValue for crate::wire::Color {
    #[inline]
    fn from_packed(f: PackedField<'_>) -> Result<Self, String> {
        Ok(Self {
            r: f.f32_at(0)?,
            g: f.f32_at(1)?,
            b: f.f32_at(2)?,
        })
    }
}

impl<T: FromPackedValue> FromPackedValue for Option<T> {
    fn from_packed(f: PackedField<'_>) -> Result<Self, String> {
        if f.ty == FieldType::Ease && og_core::ease::Ease::from_bytes(f.bytes).is_none() {
            return Ok(None);
        }
        T::from_packed(f).map(Some)
    }
}

fn scalar_field_type(scalar: og_core::reflect::Scalar) -> FieldType {
    use og_core::reflect::Scalar;
    match scalar {
        Scalar::F32 => FieldType::F32,
        Scalar::F64 => FieldType::F64,
        Scalar::I32 => FieldType::I32,
        Scalar::U32 => FieldType::U32,
        Scalar::I64 => FieldType::I64,
        Scalar::U64 => FieldType::U64,
        Scalar::Bool => FieldType::Bool,
        Scalar::Utf8 => FieldType::U32,
    }
}

impl<T: FromPackedValue> FromPackedValue for Vec<T> {
    fn from_packed(f: PackedField<'_>) -> Result<Self, String> {
        if let Some((elem_scalar, _)) = f.ty.list_of() {
            let elem_ty = scalar_field_type(elem_scalar);
            let mut out = Vec::new();
            for elem in og_core::list_elements(f.ty, f.bytes) {
                out.push(T::from_packed(PackedField {
                    bytes: elem,
                    ty: elem_ty,
                    variants: f.variants,
                    color: false,
                })?);
            }
            return Ok(out);
        }
        Err(format!("cannot decode non-list {} as Vec", f.ty.name()))
    }
}

/// Converts a single packed field directly into a [`WireValue`] without OGWire re-encoding.
pub fn packed_to_wire_value(f: PackedField<'_>) -> Result<WireValue, String> {
    if let Some((elem_scalar, _)) = f.ty.list_of() {
        let elem_ty = scalar_field_type(elem_scalar);
        let mut items = Vec::new();
        for elem in og_core::list_elements(f.ty, f.bytes) {
            items.push(packed_to_wire_value(PackedField {
                bytes: elem,
                ty: elem_ty,
                variants: f.variants,
                color: false,
            })?);
        }
        return Ok(WireValue::Array(items));
    }
    if f.ty.is_string() {
        return Ok(WireValue::String(og_core::unpack_str(f.bytes).to_owned()));
    }
    match f.ty {
        FieldType::F32 => Ok(WireValue::Number(f64::from(f.f32_at(0)?))),
        FieldType::F64 => Ok(WireValue::Number(f.f64_at(0)?)),
        FieldType::I32 => Ok(WireValue::Number(f64::from(f.i32_at(0)?))),
        FieldType::U32 | FieldType::Enum => {
            let v = f.u32_at(0)?;
            if let Some(name) = f.variants.get(v as usize) {
                Ok(WireValue::String(name.clone()))
            } else {
                Ok(WireValue::Number(f64::from(v)))
            }
        }
        FieldType::U64 => Ok(WireValue::Number(f.u64_at(0)? as f64)),
        FieldType::I64 => {
            let b: [u8; 8] = f.bytes[..8].try_into().map_err(|_| "short i64")?;
            Ok(WireValue::Number(i64::from_le_bytes(b) as f64))
        }
        FieldType::Bool => Ok(WireValue::Bool(f.bytes.iter().any(|&x| x != 0))),
        FieldType::Ease => match og_core::ease::Ease::from_bytes(f.bytes) {
            Some(ease) => Ok(WireValue::String(ease.to_text())),
            None => Ok(WireValue::Null),
        },
        FieldType::Vec2 => {
            let mut m = BTreeMap::new();
            m.insert("x".into(), WireValue::Number(f64::from(f.f32_at(0)?)));
            m.insert("y".into(), WireValue::Number(f64::from(f.f32_at(1)?)));
            Ok(WireValue::Object(m))
        }
        FieldType::Vec3 => {
            let mut m = BTreeMap::new();
            let [k0, k1, k2] = if f.color {
                ["r", "g", "b"]
            } else {
                ["x", "y", "z"]
            };
            m.insert(k0.into(), WireValue::Number(f64::from(f.f32_at(0)?)));
            m.insert(k1.into(), WireValue::Number(f64::from(f.f32_at(1)?)));
            m.insert(k2.into(), WireValue::Number(f64::from(f.f32_at(2)?)));
            Ok(WireValue::Object(m))
        }
        FieldType::Vec4 | FieldType::Quat => {
            let mut m = BTreeMap::new();
            m.insert("x".into(), WireValue::Number(f64::from(f.f32_at(0)?)));
            m.insert("y".into(), WireValue::Number(f64::from(f.f32_at(1)?)));
            m.insert("z".into(), WireValue::Number(f64::from(f.f32_at(2)?)));
            m.insert("w".into(), WireValue::Number(f64::from(f.f32_at(3)?)));
            Ok(WireValue::Object(m))
        }
        FieldType::Mat4 => {
            let mut elems = Vec::with_capacity(16);
            for i in 0..16 {
                elems.push(WireValue::Number(f64::from(f.f32_at(i)?)));
            }
            let mut m = BTreeMap::new();
            m.insert("elements".into(), WireValue::Array(elems));
            Ok(WireValue::Object(m))
        }
        other => Err(format!("unsupported packed field type {}", other.name())),
    }
}

impl FromPacked for WireValue {
    fn read_packed_field(&mut self, name: &str, f: PackedField<'_>) -> Result<(), String> {
        let val = packed_to_wire_value(f)?;
        match self {
            WireValue::Object(map) => {
                map.insert(name.to_owned(), val);
            }
            _ => {
                let mut map = BTreeMap::new();
                map.insert(name.to_owned(), val);
                *self = WireValue::Object(map);
            }
        }
        Ok(())
    }
}
