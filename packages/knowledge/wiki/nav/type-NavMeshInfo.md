<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`nav`](../nav.md) · [index](../index.md)

<a id="type-NavMeshInfo"></a>

### `NavMeshInfo` (struct)

A navmesh's shape.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `mesh` | `Navigation` | `0` | — | — | — | What NavAgent.nav and the queries take. |
| `polygons` | `number` | `0` | — | — | — | Its convex polygons. |
| `tiles` | `number` | `0` | — | — | — | Its tiles. |
| `min` | `Vector3` | `{ x: 0, y: 0, z: 0 }` | — | `m` | — | The lowest corner of the box around its polygons. |
| `max` | `Vector3` | `{ x: 0, y: 0, z: 0 }` | — | `m` | — | The highest corner of the box around its polygons (its highest walkable floor's y). |
| `cellSize` | `number` | `0` | — | `m` | — | Its voxel width. |
| `profile` | `string` | `""` | — | — | — | The agent profile it was baked for (og.nav.load's profile); empty for a navmesh of one unnamed agent and for og.nav.build. |

```rust
/// A navmesh's shape.
pub struct NavMeshInfo {
    /// What NavAgent.nav and the queries take.
    pub mesh: Navigation,
    /// Its convex polygons.
    pub polygons: u32,
    /// Its tiles.
    pub tiles: u32,
    /// The lowest corner of the box around its polygons.
    #[og::unit(m)]
    pub min: Vector3,
    /// The highest corner of the box around its polygons (its highest walkable floor's y).
    #[og::unit(m)]
    pub max: Vector3,
    /// Its voxel width.
    #[og::unit(m)]
    pub cellSize: f32,
    /// The agent profile it was baked for (og.nav.load's profile); empty for a navmesh of one unnamed agent and for og.nav.build.
    pub profile: String,
}
```

<sub>Module `nav` line 543</sub>
