<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`terrain`](../terrain.md) · [index](../index.md)

<a id="type-TerrainBounds"></a>

### `TerrainBounds` (struct)

A terrain's box in world space.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `min` | `Vector3` | `{ x: 0, y: 0, z: 0 }` | — | `m` | — | The lowest corner. |
| `max` | `Vector3` | `{ x: 0, y: 0, z: 0 }` | — | `m` | — | The highest corner. |

```rust
/// A terrain's box in world space.
pub struct TerrainBounds {
    /// The lowest corner.
    #[og::unit(m)]
    pub min: Vector3,
    /// The highest corner.
    #[og::unit(m)]
    pub max: Vector3,
}
```

<sub>Module `terrain` line 573</sub>
