<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`procgen`](../procgen.md) · [index](../index.md)

<a id="type-BuildingLeaf"></a>

### `BuildingLeaf` (struct)

A door leaf, its mesh in its own frame: the hinge's foot at the origin, +x across the doorway, +y up, +z out of its wall (out of the building, or toward room `b`).

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `storey` | `number` | `0` | — | — | — | Its storey, from 0. |
| `a` | `number` | `0` | — | — | — | The room on its -z side (4294967295: the outside). |
| `b` | `number` | `0` | — | — | — | The room its +z faces (4294967295: the outside). |
| `position` | `Vector3` | `{ x: 0, y: 0, z: 0 }` | — | — | — | Its hinge's foot, closed. |
| `yaw` | `number` | `0` | — | — | — | Radians about +y turning its frame into the building's. |
| `width` | `number` | `0` | — | `m` | — | Across the doorway. |
| `height` | `number` | `0` | — | `m` | — | Its height. |
| `thickness` | `number` | `0` | — | `m` | — | Its thickness, along its z. |
| `mesh` | `SplineMesh` | — | — | — | — | Its triangles (label `leaf`), uvs in metres. |

```rust
/// A door leaf, its mesh in its own frame: the hinge's foot at the origin, +x across the doorway, +y up, +z out of its wall (out of the building, or toward room `b`).
pub struct BuildingLeaf {
    /// Its storey, from 0.
    pub storey: u32,
    /// The room on its -z side (4294967295: the outside).
    pub a: u32,
    /// The room its +z faces (4294967295: the outside).
    pub b: u32,
    /// Its hinge's foot, closed.
    pub position: Vector3,
    /// Radians about +y turning its frame into the building's.
    pub yaw: f64,
    /// Across the doorway.
    #[og::unit(m)]
    pub width: f64,
    /// Its height.
    #[og::unit(m)]
    pub height: f64,
    /// Its thickness, along its z.
    #[og::unit(m)]
    pub thickness: f64,
    /// Its triangles (label `leaf`), uvs in metres.
    pub mesh: SplineMesh,
}
```

<sub>Module `procgen` line 3002</sub>
