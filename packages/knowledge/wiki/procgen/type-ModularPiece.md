<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`procgen`](../procgen.md) · [index](../index.md)

<a id="type-ModularPiece"></a>

### `ModularPiece` (struct)

A piece placed by og.procgen.modular.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `kind` | `number` | `0` | — | — | — | Its kind. |
| `at` | `ModularAt` | `"floor"` | — | — | — | The place it fills. |
| `position` | `Vector3` | `{ x: 0, y: 0, z: 0 }` | — | — | — | Its foot (a ceiling's: under the slab). |
| `yaw` | `number` | `0` | — | — | — | Radians about +y turning its +z to face its space. |
| `turns` | `number` | `0` | — | — | — | The same as quarter turns clockwise seen from above. |
| `level` | `number` | `0` | — | — | — | Its level. |
| `x` | `number` | `0` | — | — | — | The column of the cell it serves (a corner's odd cell). |
| `z` | `number` | `0` | — | — | — | That cell's row. |

```rust
/// A piece placed by og.procgen.modular.
pub struct ModularPiece {
    /// Its kind.
    pub kind: u32,
    /// The place it fills.
    pub at: ModularAt,
    /// Its foot (a ceiling's: under the slab).
    pub position: Vector3,
    /// Radians about +y turning its +z to face its space.
    pub yaw: f64,
    /// The same as quarter turns clockwise seen from above.
    pub turns: u32,
    /// Its level.
    pub level: u32,
    /// The column of the cell it serves (a corner's odd cell).
    pub x: u32,
    /// That cell's row.
    pub z: u32,
}
```

<sub>Module `procgen` line 3329</sub>
