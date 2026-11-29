<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`render`](../render.md) · [index](../index.md)

<a id="fn-boxGeometry"></a>

### `og.render.boxGeometry`

Make a box geometry for og.Mesh. Physics can use it as a convex or triangle-mesh Collider.mesh too.

Also known as: cube mesh, box mesh, three.js BoxGeometry

```ts
og.render.boxGeometry(world: World, desc?: BoxGeometryDesc): Result<Geometry>
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `world` | `World` | no | The world whose renderer owns the geometry. |
| `desc` | `BoxGeometryDesc` | yes | Its extents and texture repeat. |

**Returns** `Result<Geometry>`.

Binding symbol `og_render_box_geometry` · publish builds: kept

```rust
/// Make a box geometry for og.Mesh. Physics can use it as a convex or triangle-mesh Collider.mesh too.
#[og::aliases("cube mesh, box mesh, three.js BoxGeometry")]
pub fn boxGeometry(
    /// The world whose renderer owns the geometry.
    world: World,
    /// Its extents and texture repeat.
    desc: BoxGeometryDesc,
) -> Result<Geometry> {
}
```

<sub>Module `render` line 3279</sub>
