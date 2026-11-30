<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`procgen`](../procgen.md) · [index](../index.md)

<a id="type-TerrainSite"></a>

### `TerrainSite` (struct)

A settlement site a roads stage chose.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `position` | `Vector2` | `{ x: 0, y: 0 }` | — | `m` | — | Terrain-local x and z (a Vector2's y is z). |
| `score` | `number` | `0` | — | — | — | Its score, 0 to 1. |

```rust
/// A settlement site a roads stage chose.
pub struct TerrainSite {
    /// Terrain-local x and z (a Vector2's y is z).
    #[og::unit(m)]
    pub position: Vector2,
    /// Its score, 0 to 1.
    pub score: f32,
}
```

<sub>Module `procgen` line 2032</sub>
