<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`render`](../render.md) · [index](../index.md)

<a id="fn-sphereGeometry"></a>

### `og.render.sphereGeometry`

Make a sphere geometry for og.Mesh (give its body a sphere Collider, not this mesh).

```ts
og.render.sphereGeometry(world: World, desc?: SphereGeometryDesc): Result<Geometry>
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `world` | `World` | no | The world whose renderer owns the geometry. |
| `desc` | `SphereGeometryDesc` | yes | Its radius, tessellation and texture repeat. |

**Returns** `Result<Geometry>`.

Binding symbol `og_render_sphere_geometry` · publish builds: kept

```rust
/// Make a sphere geometry for og.Mesh (give its body a sphere Collider, not this mesh).
pub fn sphereGeometry(
    /// The world whose renderer owns the geometry.
    world: World,
    /// Its radius, tessellation and texture repeat.
    desc: SphereGeometryDesc,
) -> Result<Geometry> {
}
```

<sub>Module `render` line 3298</sub>
