//! Typed OGWire values and their generated binary readers/writers.
//! `ToJson` serves native storage and external probes, never ABI decoding.

use glam::{Mat4, Quat, Vec2, Vec3, Vec4};
use serde_json::{Map, Value};
use std::collections::BTreeMap;

mod codec;
pub use codec::*;

/// Direct zero-allocation packed ECS record decoding (replaces `Layout::read_over`).
pub mod packed;
pub use packed::{FromPacked, FromPackedValue, PackedField};

/// Positional Binary Wire v2 (`OGW2`): schema-hash validated zero-key binary codec.
pub mod positional;

#[rustfmt::skip]
#[path = "generated/wire.rs"]
mod types;
pub use types::*;

/// Separates a refusal's field path from its message until binary decoding
/// shows it (`desc.points[2].x: expected a number, got "1"`).
const PATH: char = '\u{1}';

/// A refusal `e` from inside `segment` (a field name, or `[i]`).
pub fn at(segment: &str, e: String) -> String {
    match e.split_once(PATH) {
        Some((path, _)) if path.starts_with('[') => format!("{segment}{e}"),
        Some(_) => format!("{segment}.{e}"),
        None => format!("{segment}{PATH}{e}"),
    }
}

fn article(what: &str) -> &'static str {
    if what.starts_with(['A', 'E', 'I', 'O', 'U']) {
        "an"
    } else {
        "a"
    }
}

/// The refusal of an unknown enum variant or union tag.
pub fn unknown_variant(what: &str, got: &str, names: &[&str]) -> String {
    format!(
        "'{got}' is not {} {what}: {}",
        article(what),
        names.join(", ")
    )
}

/// `OneOf<A, B>`: an `A` when the value reads as one, else a `B`.
#[derive(Clone, Debug, PartialEq)]
pub enum OneOf<A, B> {
    A(A),
    B(B),
}

impl<A: Default, B> Default for OneOf<A, B> {
    fn default() -> Self {
        OneOf::A(A::default())
    }
}

/// A value written as JSON for native storage or an external probe: the
/// IDL's fields, with an optional field included only when it is set.
pub trait ToJson {
    /// Whether this is `()`, a `Result<void>`'s value, which the answer
    /// leaves out (`{ ok: true }`).
    const VOID: bool = false;
    fn to_json(&self) -> Value;
}

macro_rules! to_json_from {
    ($($t:ty),*) => {$(
        impl ToJson for $t {
            fn to_json(&self) -> Value {
                Value::from(*self)
            }
        }
    )*};
}
to_json_from!(bool, f32, u8, u32, i32, u64);

impl ToJson for f64 {
    fn to_json(&self) -> Value {
        let n = *self;
        // Open JS numbers have no integer tag. Native JSON consumers must
        // still recognize integral fields after an OGWire round trip.
        if n.fract() == 0.0 && !(n == 0.0 && n.is_sign_negative()) {
            if (0.0..u64::MAX as f64).contains(&n) {
                return Value::from(n as u64);
            }
            if (i64::MIN as f64..0.0).contains(&n) {
                return Value::from(n as i64);
            }
        }
        Value::from(n)
    }
}

impl ToJson for String {
    fn to_json(&self) -> Value {
        Value::String(self.clone())
    }
}

impl ToJson for str {
    fn to_json(&self) -> Value {
        Value::String(self.to_string())
    }
}

impl<T: ToJson + ?Sized> ToJson for &T {
    fn to_json(&self) -> Value {
        (**self).to_json()
    }
}

impl ToJson for Value {
    fn to_json(&self) -> Value {
        self.clone()
    }
}

impl ToJson for () {
    const VOID: bool = true;
    fn to_json(&self) -> Value {
        Value::Null
    }
}

impl<T: ToJson> ToJson for Option<T> {
    fn to_json(&self) -> Value {
        self.as_ref().map_or(Value::Null, ToJson::to_json)
    }
}

impl<T: ToJson> ToJson for [T] {
    fn to_json(&self) -> Value {
        Value::Array(self.iter().map(ToJson::to_json).collect())
    }
}

impl<T: ToJson> ToJson for Vec<T> {
    fn to_json(&self) -> Value {
        self.as_slice().to_json()
    }
}

impl<T: ToJson, const N: usize> ToJson for [T; N] {
    fn to_json(&self) -> Value {
        self.as_slice().to_json()
    }
}

impl<T: ToJson> ToJson for BTreeMap<String, T> {
    fn to_json(&self) -> Value {
        Value::Object(self.iter().map(|(k, v)| (k.clone(), v.to_json())).collect())
    }
}

impl<A: ToJson, B: ToJson> ToJson for OneOf<A, B> {
    fn to_json(&self) -> Value {
        match self {
            OneOf::A(a) => a.to_json(),
            OneOf::B(b) => b.to_json(),
        }
    }
}

fn object_of<const N: usize>(keys: [&str; N], values: [f32; N]) -> Value {
    Value::Object(
        keys.iter()
            .zip(values)
            .map(|(k, v)| (k.to_string(), Value::from(v)))
            .collect(),
    )
}

impl ToJson for Vec2 {
    fn to_json(&self) -> Value {
        object_of(["x", "y"], self.to_array())
    }
}

impl ToJson for Vec3 {
    fn to_json(&self) -> Value {
        object_of(["x", "y", "z"], self.to_array())
    }
}

impl ToJson for Vec4 {
    fn to_json(&self) -> Value {
        object_of(["x", "y", "z", "w"], self.to_array())
    }
}

impl ToJson for Quat {
    fn to_json(&self) -> Value {
        object_of(["x", "y", "z", "w"], self.to_array())
    }
}

/// `{ elements }`, column-major, as three.js Matrix4.
impl ToJson for Mat4 {
    fn to_json(&self) -> Value {
        let mut o = Map::new();
        o.insert("elements".into(), self.to_cols_array().to_json());
        Value::Object(o)
    }
}
