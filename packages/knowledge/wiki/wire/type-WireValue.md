<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`wire`](../wire.md) · [index](../index.md)

<a id="type-WireValue"></a>

### `WireValue` (union)

A recursive open value carried directly by OGWire's primitive tags, never a wrapper object.

Selected by the OGWire primitive tag; no wrapper object.

| Case | Payload | Doc |
|---|---|---|
| `Null` | — | No value. |
| `Bool` | `bool` | True or false. |
| `Number` | `f64` | An IEEE-754 number, including NaN, infinities and negative zero. |
| `String` | `String` | UTF-8 text. |
| `Array` | `List<WireValue>` | An ordered list of open values. |
| `Object` | `Map<WireValue>` | Open values keyed by strings. |
| `Vector2` | [`Vector2`](../math/type-Vector2.md#type-Vector2) | A compact two-component vector, exposed as `{ x, y }`. |
| `Vector3` | [`Vector3`](../math/type-Vector3.md#type-Vector3) | A compact three-component vector, exposed as `{ x, y, z }`. |
| `Quaternion` | [`Quaternion`](../math/type-Quaternion.md#type-Quaternion) | A compact quaternion, exposed as `{ x, y, z, w }`. |
| `U8` | `Uint8Array` | Unsigned bytes, kept distinct from an ordinary list. |
| `I32` | `Int32Array` | Signed 32-bit integers. |
| `U32` | `Uint32Array` | Unsigned 32-bit integers. |
| `F32` | `Float32Array` | IEEE-754 32-bit floats. |
| `F64` | `Float64Array` | IEEE-754 64-bit floats. |

```rust
/// A recursive open value carried directly by OGWire's primitive tags, never a wrapper object.
#[og::union(primitive)]
pub enum WireValue {
    /// No value.
    Null,
    /// True or false.
    Bool(bool),
    /// An IEEE-754 number, including NaN, infinities and negative zero.
    Number(f64),
    /// UTF-8 text.
    String(String),
    /// An ordered list of open values.
    Array(List<WireValue>),
    /// Open values keyed by strings.
    Object(Map<WireValue>),
    /// A compact two-component vector, exposed as `{ x, y }`.
    Vector2(Vector2),
    /// A compact three-component vector, exposed as `{ x, y, z }`.
    Vector3(Vector3),
    /// A compact quaternion, exposed as `{ x, y, z, w }`.
    Quaternion(Quaternion),
    /// Unsigned bytes, kept distinct from an ordinary list.
    U8(Uint8Array),
    /// Signed 32-bit integers.
    I32(Int32Array),
    /// Unsigned 32-bit integers.
    U32(Uint32Array),
    /// IEEE-754 32-bit floats.
    F32(Float32Array),
    /// IEEE-754 64-bit floats.
    F64(Float64Array),
}
```

<sub>Module `wire` line 3</sub>
