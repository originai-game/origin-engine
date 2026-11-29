<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`render`](../render.md) · [index](../index.md)

<a id="fn-coneGeometry"></a>

### `og.render.coneGeometry`

Make a cone geometry for og.Mesh. Physics can use it as a convex Collider.mesh.

```ts
og.render.coneGeometry(world: World, desc?: ConeGeometryDesc): Result<Geometry>
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `world` | `World` | no | The world whose renderer owns the geometry. |
| `desc` | `ConeGeometryDesc` | yes | Its radius, height and tessellation. |

**Returns** `Result<Geometry>`.

Binding symbol `og_render_cone_geometry` · publish builds: kept

```rust
/// Make a cone geometry for og.Mesh. Physics can use it as a convex Collider.mesh.
pub fn coneGeometry(
    /// The world whose renderer owns the geometry.
    world: World,
    /// Its radius, height and tessellation.
    desc: ConeGeometryDesc,
) -> Result<Geometry> {
}
```

<sub>Module `render` line 4018</sub>
