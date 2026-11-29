<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`render`](../render.md) · [index](../index.md)

<a id="fn-rockGeometry"></a>

### `og.render.rockGeometry`

Make a rock for og.Mesh: planar joints, bedding ledges and chipped edges, never a sphere.

Also known as: rock, boulder, stone, crag, scree, cliff block, procedural rock

```ts
og.render.rockGeometry(world: World, desc?: RockGeometryDesc): Result<Geometry>
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `world` | `World` | no | The world whose renderer owns the geometry. |
| `desc` | `RockGeometryDesc` | yes | Its size, joints, ledges, chips and relief. |

**Returns** `Result<Geometry>`: Refused for a size that is not positive or planes that keep nothing.

Binding symbol `og_render_rock_geometry` · publish builds: kept

```rust
/// Make a rock for og.Mesh: planar joints, bedding ledges and chipped edges, never a sphere.
#[og::aliases("rock, boulder, stone, crag, scree, cliff block, procedural rock")]
#[og::returns("Refused for a size that is not positive or planes that keep nothing.")]
pub fn rockGeometry(
    /// The world whose renderer owns the geometry.
    world: World,
    /// Its size, joints, ledges, chips and relief.
    desc: RockGeometryDesc,
) -> Result<Geometry> {
}
```

<sub>Module `render` line 4489</sub>
