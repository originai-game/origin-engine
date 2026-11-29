<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`physics`](../physics.md) · [index](../index.md)

<a id="type-MeshDesc"></a>

### `MeshDesc` (desc struct)

Geometry for convex, triangle-mesh and polyline colliders, in the mesh's own space.

A desc: every field may be omitted and takes its default; `{}` is valid.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `positions` | `readonly Vector3[]` | `[]` | — | — | — | Vertex positions (2D polygons use x and y). |
| `indices` | `readonly number[]` | `[]` | — | — | — | Triangles as triples of indices into positions; a convex hull ignores them; a polyline uses empty for an open chain or [a, b, a] triples per segment. |

```rust
/// Geometry for convex, triangle-mesh and polyline colliders, in the mesh's own space.
#[og::desc]
pub struct MeshDesc {
    /// Vertex positions (2D polygons use x and y).
    pub positions: List<Vector3>,
    /// Triangles as triples of indices into positions; a convex hull ignores them; a polyline uses empty for an open chain or [a, b, a] triples per segment.
    pub indices: List<u32>,
}
```

<sub>Module `physics` line 2596</sub>
