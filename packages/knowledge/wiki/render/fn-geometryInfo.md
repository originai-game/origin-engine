<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`render`](../render.md) · [index](../index.md)

<a id="fn-geometryInfo"></a>

### `og.render.geometryInfo`

A geometry's counts and bounds.

```ts
og.render.geometryInfo(world: World, geometry: Geometry): Result<GeometryInfo>
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `world` | `World` | no | The world whose renderer owns the geometry. |
| `geometry` | `Geometry` | no | Any geometry: made, a primitive or a loaded glTF's. |

**Returns** `Result<GeometryInfo>`: Refused for a dead geometry.

Binding symbol `og_render_geometry_info` · publish builds: kept

```rust
/// A geometry's counts and bounds.
#[og::returns("Refused for a dead geometry.")]
pub fn geometryInfo(
    /// The world whose renderer owns the geometry.
    world: World,
    /// Any geometry: made, a primitive or a loaded glTF's.
    geometry: Geometry,
) -> Result<GeometryInfo> {
}
```

<sub>Module `render` line 3786</sub>
