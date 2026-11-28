<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`nav`](../nav.md) · [index](../index.md)

<a id="type-NavMeshDesc"></a>

### `NavMeshDesc` (desc struct)

A navmesh built at runtime over a flat floor (a procedural level): the floor box, the boxes it carves out, and the agent it is for.

A desc: every field may be omitted and takes its default; `{}` is valid.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `min` | `Vector3` | `{ x: 0, y: 0, z: 0 }` | — | `m` | — | The floor's lowest corner (its y is the floor's height). |
| `max` | `Vector3` | `{ x: 16, y: 1, z: 16 }` | — | `m` | — | The floor's highest corner. |
| `blocked` | `readonly NavBox[]` | `[]` | — | — | — | Boxes standing on the floor (walls, crates). |
| `cellSize` | `number` | `0.25` | 0.02 … 4 | `m` | — | The voxel width. |
| `agentRadius` | `number` | `0.4` | 0 … 10 | `m` | — | Walls are kept this far away. |
| `agentHeight` | `number` | `1.8` | 0.1 … 20 | `m` | — | The agent's height. |
| `tileSize` | `number` | `32` | 8 … 256 | — | — | Cells per tile side: an obstacle rebuilds the tiles it touches. |

```rust
/// A navmesh built at runtime over a flat floor (a procedural level): the floor box, the boxes it carves out, and the agent it is for.
#[og::desc]
pub struct NavMeshDesc {
    /// The floor's lowest corner (its y is the floor's height).
    #[og::unit(m)]
    pub min: Vector3,
    /// The floor's highest corner.
    #[og::default(16, 1, 16)]
    #[og::unit(m)]
    pub max: Vector3,
    /// Boxes standing on the floor (walls, crates).
    pub blocked: List<NavBox>,
    /// The voxel width.
    #[og::default(0.25)]
    #[og::min(0.02)]
    #[og::max(4)]
    #[og::unit(m)]
    pub cellSize: f32,
    /// Walls are kept this far away.
    #[og::default(0.4)]
    #[og::min(0)]
    #[og::max(10)]
    #[og::unit(m)]
    pub agentRadius: f32,
    /// The agent's height.
    #[og::default(1.8)]
    #[og::min(0.1)]
    #[og::max(20)]
    #[og::unit(m)]
    pub agentHeight: f32,
    /// Cells per tile side: an obstacle rebuilds the tiles it touches.
    #[og::default(32)]
    #[og::min(8)]
    #[og::max(256)]
    pub tileSize: u32,
}
```

<sub>Module `nav` line 506</sub>
