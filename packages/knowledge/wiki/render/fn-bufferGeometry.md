<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`render`](../render.md) · [index](../index.md)

<a id="fn-bufferGeometry"></a>

### `og.render.bufferGeometry`

Make a geometry from attribute arrays (three.js BufferGeometry): procedural levels, 2D polygons, meshes a tool made. It draws as any geometry (og.Mesh), its BVH is built for og.render.raycast, and (desc.physics) it is a Collider.mesh at once.

```ts
og.render.bufferGeometry(world: World, desc?: BufferGeometryDesc): Result<Geometry>
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `world` | `World` | no | The world whose renderer owns the geometry. |
| `desc` | `BufferGeometryDesc` | yes | The attributes. |

**Returns** `Result<Geometry>`: Refused for an attribute whose length does not fit the vertex count, an index past the vertices, or a number that is not finite (the reason names the attribute).

Binding symbol `og_render_buffer_geometry` · publish builds: kept

```rust
/// Make a geometry from attribute arrays (three.js BufferGeometry): procedural levels, 2D polygons, meshes a tool made. It draws as any geometry (og.Mesh), its BVH is built for og.render.raycast, and (desc.physics) it is a Collider.mesh at once.
#[og::returns(
    "Refused for an attribute whose length does not fit the vertex count, an index past the vertices, or a number that is not finite (the reason names the attribute)."
)]
pub fn bufferGeometry(
    /// The world whose renderer owns the geometry.
    world: World,
    /// The attributes.
    desc: BufferGeometryDesc,
) -> Result<Geometry> {
}
```

<sub>Module `render` line 3760</sub>
