<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`terrain`](../terrain.md) · [index](../index.md)

<a id="type-TerrainStampMode"></a>

### `TerrainStampMode` (enum)

What og.terrain.stamp does to the height field under a stamp's mesh.

A string: one of the variants below. The zero value is `"carve"`.

| Variant | Doc |
|---|---|
| `"carve"` | Lower the ground under the mesh to `depth` below its underside (the lowest of its triangles over each height sample), so the mesh is the surface there; on the edge of what it covers, to the underside itself. Ground already lower is left as it is. |
| `"hole"` | Cut out every cell whose centre the mesh covers (seen from above), neither drawn nor collided with: the mesh stands in the ground's place (a cave mouth, a tunnel's portal). |

```rust
/// What og.terrain.stamp does to the height field under a stamp's mesh.
pub enum TerrainStampMode {
    /// Lower the ground under the mesh to `depth` below its underside (the lowest of its triangles over each height sample), so the mesh is the surface there; on the edge of what it covers, to the underside itself. Ground already lower is left as it is.
    carve,
    /// Cut out every cell whose centre the mesh covers (seen from above), neither drawn nor collided with: the mesh stands in the ground's place (a cave mouth, a tunnel's portal).
    hole,
}
```

<sub>Module `terrain` line 52</sub>
