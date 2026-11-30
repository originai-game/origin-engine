<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`procgen`](../procgen.md) · [index](../index.md)

<a id="type-PlaceResult"></a>

### `PlaceResult` (struct)

What og.procgen.place placed. Each instance is 32 bytes, little-endian: position as three f32, metres from (startX · spacingX, 0, startZ · spacingZ); rotation as a unit quaternion x, y, z, w in four i16, each round(q · 32767); scale x, y, z as three IEEE half floats; kind as a u16; tags as a u32. `file.scatter` cooks its instances in the same layout.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `instances` | `Uint8Array` | — | — | — | — | The instances the rectangle owns (from its first sample up to, not including, its last along each axis), layer by layer in placement order. |
| `count` | `number` | `0` | — | — | — | How many. |
| `reach` | `number` | `0` | — | — | — | How far from an instance its decision reads, in metres: a halo at least this wide is seamless. |

```rust
/// What og.procgen.place placed. Each instance is 32 bytes, little-endian: position as three f32, metres from (startX · spacingX, 0, startZ · spacingZ); rotation as a unit quaternion x, y, z, w in four i16, each round(q · 32767); scale x, y, z as three IEEE half floats; kind as a u16; tags as a u32. `file.scatter` cooks its instances in the same layout.
pub struct PlaceResult {
    /// The instances the rectangle owns (from its first sample up to, not including, its last along each axis), layer by layer in placement order.
    pub instances: Uint8Array,
    /// How many.
    pub count: u32,
    /// How far from an instance its decision reads, in metres: a halo at least this wide is seamless.
    pub reach: f64,
}
```

<sub>Module `procgen` line 447</sub>
