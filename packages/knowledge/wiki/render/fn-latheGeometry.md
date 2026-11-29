<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`render`](../render.md) · [index](../index.md)

<a id="fn-latheGeometry"></a>

### `og.render.latheGeometry`

Make a solid of revolution for og.Mesh: a profile turned round +Y.

```ts
og.render.latheGeometry(world: World, desc?: LatheGeometryDesc): Result<Geometry>
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `world` | `World` | no | The world whose renderer owns the geometry. |
| `desc` | `LatheGeometryDesc` | yes | The profile and the turn. |

**Returns** `Result<Geometry>`: Refused for fewer than two points or one that is not finite.

Binding symbol `og_render_lathe_geometry` · publish builds: kept

```rust
/// Make a solid of revolution for og.Mesh: a profile turned round +Y.
#[og::returns("Refused for fewer than two points or one that is not finite.")]
pub fn latheGeometry(
    /// The world whose renderer owns the geometry.
    world: World,
    /// The profile and the turn.
    desc: LatheGeometryDesc,
) -> Result<Geometry> {
}
```

<sub>Module `render` line 4357</sub>
