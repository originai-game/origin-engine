<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`render`](../render.md) · [index](../index.md)

<a id="fn-sweepGeometry"></a>

### `og.render.sweepGeometry`

Make a section swept along a path for og.Mesh, tapered and twisted by keys.

```ts
og.render.sweepGeometry(world: World, desc?: SweepGeometryDesc): Result<Geometry>
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `world` | `World` | no | The world whose renderer owns the geometry. |
| `desc` | `SweepGeometryDesc` | yes | The section, path, keys and caps. |

**Returns** `Result<Geometry>`: Refused for a path that is not alive, a section of fewer than three points or of no area, or a value that is not finite.

Binding symbol `og_render_sweep_geometry` · publish builds: kept

```rust
/// Make a section swept along a path for og.Mesh, tapered and twisted by keys.
#[og::custom]
#[og::returns(
    "Refused for a path that is not alive, a section of fewer than three points or of no area, or a value that is not finite."
)]
pub fn sweepGeometry(
    /// The world whose renderer owns the geometry.
    world: World,
    /// The section, path, keys and caps.
    desc: SweepGeometryDesc,
) -> Result<Geometry> {
}
```

<sub>Module `render` line 4500</sub>
