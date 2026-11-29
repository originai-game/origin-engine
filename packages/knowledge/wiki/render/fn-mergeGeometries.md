<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`render`](../render.md) · [index](../index.md)

<a id="fn-mergeGeometries"></a>

### `og.render.mergeGeometries`

Make one geometry of several placed ones for og.Mesh: one draw instead of many, mirrored halves, arrays.

```ts
og.render.mergeGeometries(world: World, desc?: MergeGeometriesDesc): Result<Geometry>
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `world` | `World` | no | The world whose renderer owns the geometry. |
| `desc` | `MergeGeometriesDesc` | yes | The parts and their placements. |

**Returns** `Result<Geometry>`: Refused for no parts, a dead geometry, or a placement with a zero scale.

Binding symbol `og_render_merge_geometries` · publish builds: kept

```rust
/// Make one geometry of several placed ones for og.Mesh: one draw instead of many, mirrored halves, arrays.
#[og::returns("Refused for no parts, a dead geometry, or a placement with a zero scale.")]
pub fn mergeGeometries(
    /// The world whose renderer owns the geometry.
    world: World,
    /// The parts and their placements.
    desc: MergeGeometriesDesc,
) -> Result<Geometry> {
}
```

<sub>Module `render` line 4442</sub>
