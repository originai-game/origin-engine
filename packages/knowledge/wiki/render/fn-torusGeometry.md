<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`render`](../render.md) · [index](../index.md)

<a id="fn-torusGeometry"></a>

### `og.render.torusGeometry`

Make a torus geometry for og.Mesh. Physics can use it as a triangle-mesh Collider.mesh.

```ts
og.render.torusGeometry(world: World, desc?: TorusGeometryDesc): Result<Geometry>
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `world` | `World` | no | The world whose renderer owns the geometry. |
| `desc` | `TorusGeometryDesc` | yes | Its radii and tessellation. |

**Returns** `Result<Geometry>`.

Binding symbol `og_render_torus_geometry` · publish builds: kept

```rust
/// Make a torus geometry for og.Mesh. Physics can use it as a triangle-mesh Collider.mesh.
pub fn torusGeometry(
    /// The world whose renderer owns the geometry.
    world: World,
    /// Its radii and tessellation.
    desc: TorusGeometryDesc,
) -> Result<Geometry> {
}
```

<sub>Module `render` line 4033</sub>
