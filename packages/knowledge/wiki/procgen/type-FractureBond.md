<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`procgen`](../procgen.md) · [index](../index.md)

<a id="type-FractureBond"></a>

### `FractureBond` (struct)

A shared contact face between two touching fracture pieces.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `a` | `number` | `0` | — | — | — | First piece index (`a < b`). |
| `b` | `number` | `0` | — | — | — | Second piece index. |
| `centroid` | `Vector3` | `{ x: 0, y: 0, z: 0 }` | — | `m` | — | Area-weighted contact centroid. |
| `normal` | `Vector3` | `{ x: 0, y: 0, z: 0 }` | — | — | — | Unit contact normal from piece `a` towards piece `b`. |
| `area` | `number` | `0` | — | — | — | Contact surface area. |

```rust
/// A shared contact face between two touching fracture pieces.
pub struct FractureBond {
    /// First piece index (`a < b`).
    pub a: u32,
    /// Second piece index.
    pub b: u32,
    /// Area-weighted contact centroid.
    #[og::unit(m)]
    pub centroid: Vector3,
    /// Unit contact normal from piece `a` towards piece `b`.
    pub normal: Vector3,
    /// Contact surface area.
    pub area: f32,
}
```

<sub>Module `procgen` line 1594</sub>
