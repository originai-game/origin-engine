<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`procgen`](../procgen.md) · [index](../index.md)

<a id="type-BuildingPiece"></a>

### `BuildingPiece` (struct)

A piece placed in an opening or at a corner.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `kind` | `number` | `0` | — | — | — | Its kind. |
| `position` | `Vector3` | `{ x: 0, y: 0, z: 0 }` | — | — | — | The opening's bottom middle, or the corner's foot. |
| `yaw` | `number` | `0` | — | — | — | Radians about +y turning the piece's +z out of its wall. |
| `width` | `number` | `0` | — | `m` | — | The opening it fills (0 for a corner). |
| `height` | `number` | `0` | — | `m` | — | Its height. |
| `storey` | `number` | `0` | — | — | — | Its storey, from 0. |

```rust
/// A piece placed in an opening or at a corner.
pub struct BuildingPiece {
    /// Its kind.
    pub kind: u32,
    /// The opening's bottom middle, or the corner's foot.
    pub position: Vector3,
    /// Radians about +y turning the piece's +z out of its wall.
    pub yaw: f64,
    /// The opening it fills (0 for a corner).
    #[og::unit(m)]
    pub width: f64,
    /// Its height.
    #[og::unit(m)]
    pub height: f64,
    /// Its storey, from 0.
    pub storey: u32,
}
```

<sub>Module `procgen` line 2397</sub>
