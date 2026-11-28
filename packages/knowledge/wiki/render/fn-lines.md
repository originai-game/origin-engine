<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`render`](../render.md) · [index](../index.md)

<a id="fn-lines"></a>

### `og.render.lines`

Draw lines this frame. Systems and commands may call it; the list is cleared at every tick, so submit them every tick they should show (og.Lines keeps a static set).

```ts
og.render.lines(world: World, desc?: LinesDesc): Result<void>
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `world` | `World` | no | The world whose renderer draws them. |
| `desc` | `LinesDesc` | yes | The points and the look. |

**Returns** `Result<void>`: Refused for fewer than two points or a colours list whose length is not the points'.

Binding symbol `og_render_lines` · publish builds: kept

```rust
/// Draw lines this frame. Systems and commands may call it; the list is cleared at every tick, so submit them every tick they should show (og.Lines keeps a static set).
#[og::returns(
    "Refused for fewer than two points or a colours list whose length is not the points'."
)]
pub fn lines(
    /// The world whose renderer draws them.
    world: World,
    /// The points and the look.
    desc: LinesDesc,
) -> Result<Void> {
}
```

<sub>Module `render` line 4497</sub>
