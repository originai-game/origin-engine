<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`render`](../render.md) · [index](../index.md)

<a id="fn-csgGeometry"></a>

### `og.render.csgGeometry`

Make the union, difference or intersection of two placed geometries for og.Mesh. Chain calls for more operands (a cube minus six spheres is six calls); each result is a geometry like any other.

```ts
og.render.csgGeometry(world: World, desc?: CsgGeometryDesc): Result<Geometry>
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `world` | `World` | no | The world whose renderer owns the geometry. |
| `desc` | `CsgGeometryDesc` | yes | The operation and its operands. |

**Returns** `Result<Geometry>`: Refused for a dead geometry, a placement with a zero scale, or a position that is not finite.

Binding symbol `og_render_csg_geometry` · publish builds: kept

```rust
/// Make the union, difference or intersection of two placed geometries for og.Mesh. Chain calls for more operands (a cube minus six spheres is six calls); each result is a geometry like any other.
#[og::returns(
    "Refused for a dead geometry, a placement with a zero scale, or a position that is not finite."
)]
pub fn csgGeometry(
    /// The world whose renderer owns the geometry.
    world: World,
    /// The operation and its operands.
    desc: CsgGeometryDesc,
) -> Result<Geometry> {
}
```

<sub>Module `render` line 4428</sub>
