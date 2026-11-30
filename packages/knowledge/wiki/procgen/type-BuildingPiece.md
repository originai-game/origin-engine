<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`procgen`](../procgen.md) · [index](../index.md)

<a id="type-BuildingPiece"></a>

### `BuildingPiece` (struct)

A piece placed in an opening, at a corner or in a room.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `kind` | `number` | `0` | — | — | — | Its kind. |
| `position` | `Vector3` | `{ x: 0, y: 0, z: 0 }` | — | — | — | The opening's bottom middle, the corner's foot, or a furnishing piece's footprint's middle on its floor. |
| `yaw` | `number` | `0` | — | — | — | Radians about +y turning the piece's +z out of its wall (a furnishing's: into its room). |
| `width` | `number` | `0` | — | `m` | — | The opening it fills (0 for a corner; a furnishing's footprint width). |
| `height` | `number` | `0` | — | `m` | — | Its height. |
| `storey` | `number` | `0` | — | — | — | Its storey, from 0. |

```rust
/// A piece placed in an opening, at a corner or in a room.
pub struct BuildingPiece {
    /// Its kind.
    pub kind: u32,
    /// The opening's bottom middle, the corner's foot, or a furnishing piece's footprint's middle on its floor.
    pub position: Vector3,
    /// Radians about +y turning the piece's +z out of its wall (a furnishing's: into its room).
    pub yaw: f64,
    /// The opening it fills (0 for a corner; a furnishing's footprint width).
    #[og::unit(m)]
    pub width: f64,
    /// Its height.
    #[og::unit(m)]
    pub height: f64,
    /// Its storey, from 0.
    pub storey: u32,
}
```

<sub>Module `procgen` line 3131</sub>
