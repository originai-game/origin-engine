<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`render`](../render.md) · [index](../index.md)

<a id="fn-points"></a>

### `og.render.points`

Draw a point cloud this frame. Systems and commands may call it; the list is cleared at every tick.

```ts
og.render.points(world: World, desc?: PointsDesc): Result<void>
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `world` | `World` | no | The world whose renderer draws it. |
| `desc` | `PointsDesc` | yes | The positions and the look. |

**Returns** `Result<void>`: Refused for a colours list whose length is not the points'.

Binding symbol `og_render_points` · publish builds: kept

```rust
/// Draw a point cloud this frame. Systems and commands may call it; the list is cleared at every tick.
#[og::returns("Refused for a colours list whose length is not the points'.")]
pub fn points(
    /// The world whose renderer draws it.
    world: World,
    /// The positions and the look.
    desc: PointsDesc,
) -> Result<Void> {
}
```

<sub>Module `render` line 4548</sub>
