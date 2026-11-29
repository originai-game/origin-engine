<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`render`](../render.md) · [index](../index.md)

<a id="fn-dodecahedronGeometry"></a>

### `og.render.dodecahedronGeometry`

Make a dodecahedron (twelve pentagons, thirty-six triangles) for og.Mesh.

```ts
og.render.dodecahedronGeometry(world: World, desc?: SolidGeometryDesc): Result<Geometry>
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `world` | `World` | no | The world whose renderer owns the geometry. |
| `desc` | `SolidGeometryDesc` | yes | Its radius and detail. |

**Returns** `Result<Geometry>`.

Binding symbol `og_render_dodecahedron_geometry` · publish builds: kept

```rust
/// Make a dodecahedron (twelve pentagons, thirty-six triangles) for og.Mesh.
pub fn dodecahedronGeometry(
    /// The world whose renderer owns the geometry.
    world: World,
    /// Its radius and detail.
    desc: SolidGeometryDesc,
) -> Result<Geometry> {
}
```

<sub>Module `render` line 4388</sub>
