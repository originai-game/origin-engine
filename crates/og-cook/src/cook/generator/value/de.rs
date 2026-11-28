//! Direct `serde::Deserializer` over canonical `OGAV\x01` author IR.
//!
//! Decodes validated `Value<'_>` trees and typed numeric `Buffer<'_>` slices
//! directly into Rust input structs without building intermediate
//! `serde_json::Value` trees.

use super::{Buffer, Element, Value};
use serde::de::{
    self, Deserializer, EnumAccess, IntoDeserializer, MapAccess, SeqAccess, VariantAccess, Visitor,
};
use std::collections::BTreeMap;
use std::fmt;

/// Priority discriminator keys emitted first during map iteration so adjacently
/// tagged serde enums (`tag = "kind", content = "desc"`, `tag = "op", content = "args"`)
/// dispatch to the variant before reading large payload buffers, avoiding
/// `serde::__private::de::Content` buffering.
const TAG_KEYS: &[&str] = &["$ogFile", "kind", "op", "type"];

#[derive(Debug, Clone)]
pub struct ValueError(pub String);

impl fmt::Display for ValueError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for ValueError {}

impl de::Error for ValueError {
    fn custom<T: fmt::Display>(msg: T) -> Self {
        Self(msg.to_string())
    }
}

/// Zero-copy `serde::Deserializer` borrowing a parsed `OGAV\x01` [`Value`].
#[derive(Clone, Copy)]
pub struct ValueDe<'a>(pub &'a Value<'a>);

fn f64_to_i64(v: f64) -> Result<i64, ValueError> {
    if v.is_finite() && v.fract() == 0.0 && v >= i64::MIN as f64 && v < -(i64::MIN as f64) {
        Ok(v as i64)
    } else {
        Err(ValueError(format!("expected i64 integer, got {v}")))
    }
}

fn f64_to_u64(v: f64) -> Result<u64, ValueError> {
    if v.is_finite() && v.fract() == 0.0 && v >= 0.0 && v < u64::MAX as f64 {
        Ok(v as u64)
    } else {
        Err(ValueError(format!("expected u64 integer, got {v}")))
    }
}

fn f64_to_f32(v: f64) -> Result<f32, ValueError> {
    if v.is_finite() && (f64::from(f32::MIN)..=f64::from(f32::MAX)).contains(&v) {
        Ok(v as f32)
    } else {
        Err(ValueError(format!("float out of f32 range: {v}")))
    }
}

fn visit_f64_any<'de, V: Visitor<'de>>(v: f64, visitor: V) -> Result<V::Value, ValueError> {
    if v.fract() == 0.0 && v >= 0.0 && v < u64::MAX as f64 {
        visitor.visit_u64(v as u64)
    } else if v.fract() == 0.0 && v >= i64::MIN as f64 && v < 0.0 {
        visitor.visit_i64(v as i64)
    } else {
        visitor.visit_f64(v)
    }
}

fn unexpected_kind(v: &Value<'_>) -> &'static str {
    match v {
        Value::Null => "null",
        Value::Bool(_) => "boolean",
        Value::Number(_) => "number",
        Value::String(_) => "string",
        Value::Array(_) => "array",
        Value::Object(_) => "object",
        Value::Buffer(_) => "typed array",
    }
}

impl<'de> Deserializer<'de> for ValueDe<'de> {
    type Error = ValueError;

    fn deserialize_any<V: Visitor<'de>>(self, visitor: V) -> Result<V::Value, Self::Error> {
        match self.0 {
            Value::Null => visitor.visit_unit(),
            Value::Bool(b) => visitor.visit_bool(*b),
            Value::Number(n) => visit_f64_any(*n, visitor),
            Value::String(s) => visitor.visit_borrowed_str(s),
            Value::Array(items) => visitor.visit_seq(ArraySeqAccess { items }),
            Value::Object(map) => visitor.visit_map(ObjectMapAccess::new(map)),
            Value::Buffer(buf) => visitor.visit_seq(BufferSeqAccess::new(buf)),
        }
    }

    fn deserialize_bool<V: Visitor<'de>>(self, visitor: V) -> Result<V::Value, Self::Error> {
        match self.0 {
            Value::Bool(b) => visitor.visit_bool(*b),
            other => Err(ValueError(format!(
                "expected boolean, got {}",
                unexpected_kind(other)
            ))),
        }
    }

    fn deserialize_i8<V: Visitor<'de>>(self, visitor: V) -> Result<V::Value, Self::Error> {
        match self.0 {
            Value::Number(v) => {
                let n = f64_to_i64(*v)?;
                let n = i8::try_from(n).map_err(|_| ValueError(format!("i8 out of range: {v}")))?;
                visitor.visit_i8(n)
            }
            other => Err(ValueError(format!(
                "expected i8, got {}",
                unexpected_kind(other)
            ))),
        }
    }

    fn deserialize_i16<V: Visitor<'de>>(self, visitor: V) -> Result<V::Value, Self::Error> {
        match self.0 {
            Value::Number(v) => {
                let n = f64_to_i64(*v)?;
                let n =
                    i16::try_from(n).map_err(|_| ValueError(format!("i16 out of range: {v}")))?;
                visitor.visit_i16(n)
            }
            other => Err(ValueError(format!(
                "expected i16, got {}",
                unexpected_kind(other)
            ))),
        }
    }

    fn deserialize_i32<V: Visitor<'de>>(self, visitor: V) -> Result<V::Value, Self::Error> {
        match self.0 {
            Value::Number(v) => {
                let n = f64_to_i64(*v)?;
                let n =
                    i32::try_from(n).map_err(|_| ValueError(format!("i32 out of range: {v}")))?;
                visitor.visit_i32(n)
            }
            other => Err(ValueError(format!(
                "expected i32, got {}",
                unexpected_kind(other)
            ))),
        }
    }

    fn deserialize_i64<V: Visitor<'de>>(self, visitor: V) -> Result<V::Value, Self::Error> {
        match self.0 {
            Value::Number(v) => visitor.visit_i64(f64_to_i64(*v)?),
            other => Err(ValueError(format!(
                "expected i64, got {}",
                unexpected_kind(other)
            ))),
        }
    }

    fn deserialize_i128<V: Visitor<'de>>(self, visitor: V) -> Result<V::Value, Self::Error> {
        match self.0 {
            Value::Number(v) => visitor.visit_i128(i128::from(f64_to_i64(*v)?)),
            other => Err(ValueError(format!(
                "expected i128, got {}",
                unexpected_kind(other)
            ))),
        }
    }

    fn deserialize_u8<V: Visitor<'de>>(self, visitor: V) -> Result<V::Value, Self::Error> {
        match self.0 {
            Value::Number(v) => {
                let n = f64_to_u64(*v)?;
                let n = u8::try_from(n).map_err(|_| ValueError(format!("u8 out of range: {v}")))?;
                visitor.visit_u8(n)
            }
            other => Err(ValueError(format!(
                "expected u8, got {}",
                unexpected_kind(other)
            ))),
        }
    }

    fn deserialize_u16<V: Visitor<'de>>(self, visitor: V) -> Result<V::Value, Self::Error> {
        match self.0 {
            Value::Number(v) => {
                let n = f64_to_u64(*v)?;
                let n =
                    u16::try_from(n).map_err(|_| ValueError(format!("u16 out of range: {v}")))?;
                visitor.visit_u16(n)
            }
            other => Err(ValueError(format!(
                "expected u16, got {}",
                unexpected_kind(other)
            ))),
        }
    }

    fn deserialize_u32<V: Visitor<'de>>(self, visitor: V) -> Result<V::Value, Self::Error> {
        match self.0 {
            Value::Number(v) => {
                let n = f64_to_u64(*v)?;
                let n =
                    u32::try_from(n).map_err(|_| ValueError(format!("u32 out of range: {v}")))?;
                visitor.visit_u32(n)
            }
            other => Err(ValueError(format!(
                "expected u32, got {}",
                unexpected_kind(other)
            ))),
        }
    }

    fn deserialize_u64<V: Visitor<'de>>(self, visitor: V) -> Result<V::Value, Self::Error> {
        match self.0 {
            Value::Number(v) => visitor.visit_u64(f64_to_u64(*v)?),
            other => Err(ValueError(format!(
                "expected u64, got {}",
                unexpected_kind(other)
            ))),
        }
    }

    fn deserialize_u128<V: Visitor<'de>>(self, visitor: V) -> Result<V::Value, Self::Error> {
        match self.0 {
            Value::Number(v) => visitor.visit_u128(u128::from(f64_to_u64(*v)?)),
            other => Err(ValueError(format!(
                "expected u128, got {}",
                unexpected_kind(other)
            ))),
        }
    }

    fn deserialize_f32<V: Visitor<'de>>(self, visitor: V) -> Result<V::Value, Self::Error> {
        match self.0 {
            Value::Number(v) => visitor.visit_f32(f64_to_f32(*v)?),
            other => Err(ValueError(format!(
                "expected f32, got {}",
                unexpected_kind(other)
            ))),
        }
    }

    fn deserialize_f64<V: Visitor<'de>>(self, visitor: V) -> Result<V::Value, Self::Error> {
        match self.0 {
            Value::Number(v) => visitor.visit_f64(*v),
            other => Err(ValueError(format!(
                "expected f64, got {}",
                unexpected_kind(other)
            ))),
        }
    }

    fn deserialize_char<V: Visitor<'de>>(self, visitor: V) -> Result<V::Value, Self::Error> {
        match self.0 {
            Value::String(s) => {
                let mut chars = s.chars();
                match (chars.next(), chars.next()) {
                    (Some(c), None) => visitor.visit_char(c),
                    _ => Err(ValueError(format!(
                        "expected single character string, got {s:?}"
                    ))),
                }
            }
            other => Err(ValueError(format!(
                "expected string, got {}",
                unexpected_kind(other)
            ))),
        }
    }

    fn deserialize_str<V: Visitor<'de>>(self, visitor: V) -> Result<V::Value, Self::Error> {
        match self.0 {
            Value::String(s) => visitor.visit_borrowed_str(s),
            other => Err(ValueError(format!(
                "expected string, got {}",
                unexpected_kind(other)
            ))),
        }
    }

    fn deserialize_string<V: Visitor<'de>>(self, visitor: V) -> Result<V::Value, Self::Error> {
        self.deserialize_str(visitor)
    }

    fn deserialize_bytes<V: Visitor<'de>>(self, visitor: V) -> Result<V::Value, Self::Error> {
        match self.0 {
            Value::String(s) => visitor.visit_borrowed_str(s),
            Value::Array(_) | Value::Buffer(_) => self.deserialize_seq(visitor),
            other => Err(ValueError(format!(
                "expected sequence, got {}",
                unexpected_kind(other)
            ))),
        }
    }

    fn deserialize_byte_buf<V: Visitor<'de>>(self, visitor: V) -> Result<V::Value, Self::Error> {
        self.deserialize_bytes(visitor)
    }

    fn deserialize_option<V: Visitor<'de>>(self, visitor: V) -> Result<V::Value, Self::Error> {
        match self.0 {
            Value::Null => visitor.visit_none(),
            _ => visitor.visit_some(self),
        }
    }

    fn deserialize_unit<V: Visitor<'de>>(self, visitor: V) -> Result<V::Value, Self::Error> {
        match self.0 {
            Value::Null => visitor.visit_unit(),
            other => Err(ValueError(format!(
                "expected null, got {}",
                unexpected_kind(other)
            ))),
        }
    }

    fn deserialize_unit_struct<V: Visitor<'de>>(
        self,
        _name: &'static str,
        visitor: V,
    ) -> Result<V::Value, Self::Error> {
        self.deserialize_unit(visitor)
    }

    fn deserialize_newtype_struct<V: Visitor<'de>>(
        self,
        _name: &'static str,
        visitor: V,
    ) -> Result<V::Value, Self::Error> {
        visitor.visit_newtype_struct(self)
    }

    fn deserialize_seq<V: Visitor<'de>>(self, visitor: V) -> Result<V::Value, Self::Error> {
        match self.0 {
            Value::Array(items) => visitor.visit_seq(ArraySeqAccess { items }),
            Value::Buffer(buf) => visitor.visit_seq(BufferSeqAccess::new(buf)),
            other => Err(ValueError(format!(
                "expected array, got {}",
                unexpected_kind(other)
            ))),
        }
    }

    fn deserialize_tuple<V: Visitor<'de>>(
        self,
        _len: usize,
        visitor: V,
    ) -> Result<V::Value, Self::Error> {
        self.deserialize_seq(visitor)
    }

    fn deserialize_tuple_struct<V: Visitor<'de>>(
        self,
        _name: &'static str,
        _len: usize,
        visitor: V,
    ) -> Result<V::Value, Self::Error> {
        self.deserialize_seq(visitor)
    }

    fn deserialize_map<V: Visitor<'de>>(self, visitor: V) -> Result<V::Value, Self::Error> {
        match self.0 {
            Value::Object(map) => visitor.visit_map(ObjectMapAccess::new(map)),
            other => Err(ValueError(format!(
                "expected object, got {}",
                unexpected_kind(other)
            ))),
        }
    }

    fn deserialize_struct<V: Visitor<'de>>(
        self,
        _name: &'static str,
        _fields: &'static [&'static str],
        visitor: V,
    ) -> Result<V::Value, Self::Error> {
        self.deserialize_map(visitor)
    }

    fn deserialize_enum<V: Visitor<'de>>(
        self,
        _name: &'static str,
        _variants: &'static [&'static str],
        visitor: V,
    ) -> Result<V::Value, Self::Error> {
        match self.0 {
            Value::String(s) => visitor.visit_enum(s.as_str().into_deserializer()),
            Value::Object(map) => {
                if map.len() != 1 {
                    return Err(ValueError(format!(
                        "expected externally tagged enum object with 1 key, got {} keys",
                        map.len()
                    )));
                }
                let (variant, value) = map.iter().next().unwrap();
                visitor.visit_enum(ObjectEnumAccess {
                    variant: variant.as_str(),
                    value,
                })
            }
            other => Err(ValueError(format!(
                "expected string or object for enum, got {}",
                unexpected_kind(other)
            ))),
        }
    }

    fn deserialize_identifier<V: Visitor<'de>>(self, visitor: V) -> Result<V::Value, Self::Error> {
        self.deserialize_str(visitor)
    }

    fn deserialize_ignored_any<V: Visitor<'de>>(self, visitor: V) -> Result<V::Value, Self::Error> {
        visitor.visit_unit()
    }
}

struct ArraySeqAccess<'a> {
    items: &'a [Value<'a>],
}

impl<'de> SeqAccess<'de> for ArraySeqAccess<'de> {
    type Error = ValueError;

    fn next_element_seed<T: de::DeserializeSeed<'de>>(
        &mut self,
        seed: T,
    ) -> Result<Option<T::Value>, Self::Error> {
        let Some((first, rest)) = self.items.split_first() else {
            return Ok(None);
        };
        self.items = rest;
        seed.deserialize(ValueDe(first)).map(Some)
    }

    fn size_hint(&self) -> Option<usize> {
        Some(self.items.len())
    }
}

struct BufferSeqAccess<'a> {
    element: Element,
    width: usize,
    bytes: &'a [u8],
}

impl<'a> BufferSeqAccess<'a> {
    fn new(buf: &Buffer<'a>) -> Self {
        Self {
            element: buf.element,
            width: buf.element.width(),
            bytes: buf.as_bytes(),
        }
    }
}

impl<'de> SeqAccess<'de> for BufferSeqAccess<'de> {
    type Error = ValueError;

    fn next_element_seed<T: de::DeserializeSeed<'de>>(
        &mut self,
        seed: T,
    ) -> Result<Option<T::Value>, Self::Error> {
        if self.bytes.is_empty() {
            return Ok(None);
        }
        let (head, tail) = self.bytes.split_at(self.width);
        self.bytes = tail;
        seed.deserialize(BufferElemDe {
            element: self.element,
            bytes: head,
        })
        .map(Some)
    }

    fn size_hint(&self) -> Option<usize> {
        Some(self.bytes.len() / self.width)
    }
}

#[derive(Clone, Copy)]
struct BufferElemDe<'a> {
    element: Element,
    bytes: &'a [u8],
}

impl BufferElemDe<'_> {
    fn as_f64(self) -> f64 {
        match self.element {
            Element::I8 => f64::from(self.bytes[0] as i8),
            Element::U8 | Element::U8Clamped => f64::from(self.bytes[0]),
            Element::I16 => f64::from(i16::from_le_bytes(self.bytes.try_into().unwrap())),
            Element::U16 => f64::from(u16::from_le_bytes(self.bytes.try_into().unwrap())),
            Element::I32 => f64::from(i32::from_le_bytes(self.bytes.try_into().unwrap())),
            Element::U32 => f64::from(u32::from_le_bytes(self.bytes.try_into().unwrap())),
            Element::F32 => f64::from(f32::from_le_bytes(self.bytes.try_into().unwrap())),
            Element::F64 => f64::from_le_bytes(self.bytes.try_into().unwrap()),
        }
    }
}

impl<'de> Deserializer<'de> for BufferElemDe<'de> {
    type Error = ValueError;

    fn deserialize_any<V: Visitor<'de>>(self, visitor: V) -> Result<V::Value, Self::Error> {
        match self.element {
            Element::I8 => visitor.visit_i8(self.bytes[0] as i8),
            Element::U8 | Element::U8Clamped => visitor.visit_u8(self.bytes[0]),
            Element::I16 => visitor.visit_i16(i16::from_le_bytes(self.bytes.try_into().unwrap())),
            Element::U16 => visitor.visit_u16(u16::from_le_bytes(self.bytes.try_into().unwrap())),
            Element::I32 => visitor.visit_i32(i32::from_le_bytes(self.bytes.try_into().unwrap())),
            Element::U32 => visitor.visit_u32(u32::from_le_bytes(self.bytes.try_into().unwrap())),
            Element::F32 => {
                let v = f32::from_le_bytes(self.bytes.try_into().unwrap());
                visit_f64_any(f64::from(v), visitor)
            }
            Element::F64 => {
                visit_f64_any(f64::from_le_bytes(self.bytes.try_into().unwrap()), visitor)
            }
        }
    }

    fn deserialize_i8<V: Visitor<'de>>(self, visitor: V) -> Result<V::Value, Self::Error> {
        if self.element == Element::I8 {
            return visitor.visit_i8(self.bytes[0] as i8);
        }
        let v = self.as_f64();
        let n = i8::try_from(f64_to_i64(v)?)
            .map_err(|_| ValueError(format!("i8 out of range: {v}")))?;
        visitor.visit_i8(n)
    }

    fn deserialize_i16<V: Visitor<'de>>(self, visitor: V) -> Result<V::Value, Self::Error> {
        if self.element == Element::I16 {
            return visitor.visit_i16(i16::from_le_bytes(self.bytes.try_into().unwrap()));
        }
        let v = self.as_f64();
        let n = i16::try_from(f64_to_i64(v)?)
            .map_err(|_| ValueError(format!("i16 out of range: {v}")))?;
        visitor.visit_i16(n)
    }

    fn deserialize_i32<V: Visitor<'de>>(self, visitor: V) -> Result<V::Value, Self::Error> {
        if self.element == Element::I32 {
            return visitor.visit_i32(i32::from_le_bytes(self.bytes.try_into().unwrap()));
        }
        let v = self.as_f64();
        let n = i32::try_from(f64_to_i64(v)?)
            .map_err(|_| ValueError(format!("i32 out of range: {v}")))?;
        visitor.visit_i32(n)
    }

    fn deserialize_i64<V: Visitor<'de>>(self, visitor: V) -> Result<V::Value, Self::Error> {
        visitor.visit_i64(f64_to_i64(self.as_f64())?)
    }

    fn deserialize_i128<V: Visitor<'de>>(self, visitor: V) -> Result<V::Value, Self::Error> {
        visitor.visit_i128(i128::from(f64_to_i64(self.as_f64())?))
    }

    fn deserialize_u8<V: Visitor<'de>>(self, visitor: V) -> Result<V::Value, Self::Error> {
        if matches!(self.element, Element::U8 | Element::U8Clamped) {
            return visitor.visit_u8(self.bytes[0]);
        }
        let v = self.as_f64();
        let n = u8::try_from(f64_to_u64(v)?)
            .map_err(|_| ValueError(format!("u8 out of range: {v}")))?;
        visitor.visit_u8(n)
    }

    fn deserialize_u16<V: Visitor<'de>>(self, visitor: V) -> Result<V::Value, Self::Error> {
        if self.element == Element::U16 {
            return visitor.visit_u16(u16::from_le_bytes(self.bytes.try_into().unwrap()));
        }
        let v = self.as_f64();
        let n = u16::try_from(f64_to_u64(v)?)
            .map_err(|_| ValueError(format!("u16 out of range: {v}")))?;
        visitor.visit_u16(n)
    }

    fn deserialize_u32<V: Visitor<'de>>(self, visitor: V) -> Result<V::Value, Self::Error> {
        if self.element == Element::U32 {
            return visitor.visit_u32(u32::from_le_bytes(self.bytes.try_into().unwrap()));
        }
        let v = self.as_f64();
        let n = u32::try_from(f64_to_u64(v)?)
            .map_err(|_| ValueError(format!("u32 out of range: {v}")))?;
        visitor.visit_u32(n)
    }

    fn deserialize_u64<V: Visitor<'de>>(self, visitor: V) -> Result<V::Value, Self::Error> {
        visitor.visit_u64(f64_to_u64(self.as_f64())?)
    }

    fn deserialize_u128<V: Visitor<'de>>(self, visitor: V) -> Result<V::Value, Self::Error> {
        visitor.visit_u128(u128::from(f64_to_u64(self.as_f64())?))
    }

    fn deserialize_f32<V: Visitor<'de>>(self, visitor: V) -> Result<V::Value, Self::Error> {
        if self.element == Element::F32 {
            return visitor.visit_f32(f32::from_le_bytes(self.bytes.try_into().unwrap()));
        }
        visitor.visit_f32(f64_to_f32(self.as_f64())?)
    }

    fn deserialize_f64<V: Visitor<'de>>(self, visitor: V) -> Result<V::Value, Self::Error> {
        visitor.visit_f64(self.as_f64())
    }

    fn deserialize_option<V: Visitor<'de>>(self, visitor: V) -> Result<V::Value, Self::Error> {
        visitor.visit_some(self)
    }

    fn deserialize_newtype_struct<V: Visitor<'de>>(
        self,
        _name: &'static str,
        visitor: V,
    ) -> Result<V::Value, Self::Error> {
        visitor.visit_newtype_struct(self)
    }

    fn deserialize_ignored_any<V: Visitor<'de>>(self, visitor: V) -> Result<V::Value, Self::Error> {
        visitor.visit_unit()
    }

    serde::forward_to_deserialize_any! {
        bool char str string bytes byte_buf unit unit_struct seq tuple tuple_struct
        map struct enum identifier
    }
}

struct ObjectMapAccess<'a> {
    map: &'a BTreeMap<String, Value<'a>>,
    tag_index: usize,
    iter: std::collections::btree_map::Iter<'a, String, Value<'a>>,
    pending_value: Option<&'a Value<'a>>,
    remaining: usize,
}

impl<'a> ObjectMapAccess<'a> {
    fn new(map: &'a BTreeMap<String, Value<'a>>) -> Self {
        Self {
            map,
            tag_index: 0,
            iter: map.iter(),
            pending_value: None,
            remaining: map.len(),
        }
    }
}

impl<'de> MapAccess<'de> for ObjectMapAccess<'de> {
    type Error = ValueError;

    fn next_key_seed<K: de::DeserializeSeed<'de>>(
        &mut self,
        seed: K,
    ) -> Result<Option<K::Value>, Self::Error> {
        while self.tag_index < TAG_KEYS.len() {
            let tag = TAG_KEYS[self.tag_index];
            self.tag_index += 1;
            if let Some((k, v)) = self.map.get_key_value(tag) {
                self.pending_value = Some(v);
                self.remaining -= 1;
                return seed.deserialize(MapKeyDe(k.as_str())).map(Some);
            }
        }
        for (k, v) in self.iter.by_ref() {
            if TAG_KEYS.contains(&k.as_str()) {
                continue;
            }
            self.pending_value = Some(v);
            self.remaining -= 1;
            return seed.deserialize(MapKeyDe(k.as_str())).map(Some);
        }
        Ok(None)
    }

    fn next_value_seed<V: de::DeserializeSeed<'de>>(
        &mut self,
        seed: V,
    ) -> Result<V::Value, Self::Error> {
        let value = self
            .pending_value
            .take()
            .ok_or_else(|| ValueError("map value requested before key".into()))?;
        seed.deserialize(ValueDe(value))
    }

    fn size_hint(&self) -> Option<usize> {
        Some(self.remaining)
    }
}

/// Map key deserializer supporting both string keys and decimal integer map keys
/// (such as `BTreeMap<u32, _>` and `BTreeMap<u8, _>`), matching `serde_json`.
#[derive(Clone, Copy)]
struct MapKeyDe<'a>(&'a str);

macro_rules! parse_key_int {
    ($method:ident, $ty:ty, $visit:ident) => {
        fn $method<V: Visitor<'de>>(self, visitor: V) -> Result<V::Value, Self::Error> {
            let n = self.0.parse::<$ty>().map_err(|_| {
                ValueError(format!("invalid {} map key {:?}", stringify!($ty), self.0))
            })?;
            visitor.$visit(n)
        }
    };
}

impl<'de> Deserializer<'de> for MapKeyDe<'de> {
    type Error = ValueError;

    fn deserialize_any<V: Visitor<'de>>(self, visitor: V) -> Result<V::Value, Self::Error> {
        visitor.visit_borrowed_str(self.0)
    }

    parse_key_int!(deserialize_i8, i8, visit_i8);
    parse_key_int!(deserialize_i16, i16, visit_i16);
    parse_key_int!(deserialize_i32, i32, visit_i32);
    parse_key_int!(deserialize_i64, i64, visit_i64);
    parse_key_int!(deserialize_i128, i128, visit_i128);
    parse_key_int!(deserialize_u8, u8, visit_u8);
    parse_key_int!(deserialize_u16, u16, visit_u16);
    parse_key_int!(deserialize_u32, u32, visit_u32);
    parse_key_int!(deserialize_u64, u64, visit_u64);
    parse_key_int!(deserialize_u128, u128, visit_u128);

    fn deserialize_option<V: Visitor<'de>>(self, visitor: V) -> Result<V::Value, Self::Error> {
        visitor.visit_some(self)
    }

    fn deserialize_newtype_struct<V: Visitor<'de>>(
        self,
        _name: &'static str,
        visitor: V,
    ) -> Result<V::Value, Self::Error> {
        visitor.visit_newtype_struct(self)
    }

    fn deserialize_enum<V: Visitor<'de>>(
        self,
        _name: &'static str,
        _variants: &'static [&'static str],
        visitor: V,
    ) -> Result<V::Value, Self::Error> {
        visitor.visit_enum(self.0.into_deserializer())
    }

    serde::forward_to_deserialize_any! {
        bool f32 f64 char str string bytes byte_buf unit unit_struct seq tuple
        tuple_struct map struct identifier ignored_any
    }
}

struct ObjectEnumAccess<'a> {
    variant: &'a str,
    value: &'a Value<'a>,
}

impl<'de> EnumAccess<'de> for ObjectEnumAccess<'de> {
    type Error = ValueError;
    type Variant = ObjectVariantAccess<'de>;

    fn variant_seed<V: de::DeserializeSeed<'de>>(
        self,
        seed: V,
    ) -> Result<(V::Value, Self::Variant), Self::Error> {
        let variant = seed.deserialize(self.variant.into_deserializer())?;
        Ok((variant, ObjectVariantAccess { value: self.value }))
    }
}

struct ObjectVariantAccess<'a> {
    value: &'a Value<'a>,
}

impl<'de> VariantAccess<'de> for ObjectVariantAccess<'de> {
    type Error = ValueError;

    fn unit_variant(self) -> Result<(), Self::Error> {
        match self.value {
            Value::Null => Ok(()),
            other => Err(ValueError(format!(
                "expected null for unit variant, got {}",
                unexpected_kind(other)
            ))),
        }
    }

    fn newtype_variant_seed<T: de::DeserializeSeed<'de>>(
        self,
        seed: T,
    ) -> Result<T::Value, Self::Error> {
        seed.deserialize(ValueDe(self.value))
    }

    fn tuple_variant<V: Visitor<'de>>(
        self,
        _len: usize,
        visitor: V,
    ) -> Result<V::Value, Self::Error> {
        ValueDe(self.value).deserialize_seq(visitor)
    }

    fn struct_variant<V: Visitor<'de>>(
        self,
        _fields: &'static [&'static str],
        visitor: V,
    ) -> Result<V::Value, Self::Error> {
        ValueDe(self.value).deserialize_map(visitor)
    }
}
