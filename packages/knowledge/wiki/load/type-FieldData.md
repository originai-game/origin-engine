<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`load`](../load.md) · [index](../index.md)

<a id="type-FieldData"></a>

### `FieldData` (struct)

Lossless sampled scalar/vector lattice from a TS file.field declaration; x fastest, then y, then z, channels interleaved. No normalization or resampling.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `dimensions` | `[number, number, number]` | `[0, 0, 0]` | — | — | — | Positive sample counts along x, y, z. |
| `channels` | `number` | `0` | — | — | — | One to four scalar channels per cell; units and meaning belong to the author. |
| `origin` | `[number, number, number]` | `[0, 0, 0]` | — | — | — | Coordinates of the first lattice sample. |
| `spacing` | `[number, number, number]` | `[0, 0, 0]` | — | — | — | Positive distance between samples on each axis, in authored coordinate units. |
| `values` | `Float32Array` | — | — | — | — | Finite samples; dimensions product times channels, at most 16,777,216 scalars. |

```rust
/// Lossless sampled scalar/vector lattice from a TS file.field declaration; x fastest, then y, then z, channels interleaved. No normalization or resampling.
pub struct FieldData {
    /// Positive sample counts along x, y, z.
    pub dimensions: Array<u32, 3>,
    /// One to four scalar channels per cell; units and meaning belong to the author.
    pub channels: u32,
    /// Coordinates of the first lattice sample.
    pub origin: Array<f32, 3>,
    /// Positive distance between samples on each axis, in authored coordinate units.
    pub spacing: Array<f32, 3>,
    /// Finite samples; dimensions product times channels, at most 16,777,216 scalars.
    pub values: Float32Array,
}
```

<sub>Module `load` line 9</sub>
