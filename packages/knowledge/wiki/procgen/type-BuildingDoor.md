<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`procgen`](../procgen.md) · [index](../index.md)

<a id="type-BuildingDoor"></a>

### `BuildingDoor` (struct)

A door: the rooms it joins (4294967295 the outside), its threshold's middle and width.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `storey` | `number` | `0` | — | — | — | Its storey, from 0. |
| `a` | `number` | `0` | — | — | — | One room's index (4294967295: the outside). |
| `b` | `number` | `0` | — | — | — | The other's. |
| `position` | `Vector3` | `{ x: 0, y: 0, z: 0 }` | — | — | — | Its threshold's middle. |
| `width` | `number` | `0` | — | `m` | — | Its width. |

```rust
/// A door: the rooms it joins (4294967295 the outside), its threshold's middle and width.
pub struct BuildingDoor {
    /// Its storey, from 0.
    pub storey: u32,
    /// One room's index (4294967295: the outside).
    pub a: u32,
    /// The other's.
    pub b: u32,
    /// Its threshold's middle.
    pub position: Vector3,
    /// Its width.
    #[og::unit(m)]
    pub width: f64,
}
```

<sub>Module `procgen` line 2934</sub>
