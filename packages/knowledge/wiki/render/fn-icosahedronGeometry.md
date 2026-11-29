<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`render`](../render.md) · [index](../index.md)

<a id="fn-icosahedronGeometry"></a>

### `og.render.icosahedronGeometry`

Make an icosahedron (twenty faces) for og.Mesh; with detail, a geodesic sphere.

```ts
og.render.icosahedronGeometry(world: World, desc?: SolidGeometryDesc): Result<Geometry>
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `world` | `World` | no | The world whose renderer owns the geometry. |
| `desc` | `SolidGeometryDesc` | yes | Its radius and detail. |

**Returns** `Result<Geometry>`.

Binding symbol `og_render_icosahedron_geometry` · publish builds: kept

```rust
/// Make an icosahedron (twenty faces) for og.Mesh; with detail, a geodesic sphere.
pub fn icosahedronGeometry(
    /// The world whose renderer owns the geometry.
    world: World,
    /// Its radius and detail.
    desc: SolidGeometryDesc,
) -> Result<Geometry> {
}
```

<sub>Module `render` line 4453</sub>
