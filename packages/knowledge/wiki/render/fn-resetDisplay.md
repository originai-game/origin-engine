<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`render`](../render.md) · [index](../index.md)

<a id="fn-resetDisplay"></a>

### `og.render.resetDisplay`

Put every graphics setting back to its default (DisplaySettings' zero value: the game's own quality, frame cap auto, render scale 1, automatic quality on, no battery saver, windowed, high performance): a settings page's Reset to defaults. Applied from the next frame like og.render.setDisplay; a power preference that changes back applies at the next load.

```ts
og.render.resetDisplay(world: World): Result<void>
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `world` | `World` | no | The world whose display it is. |

**Returns** `Result<void>`: Refused for a world that is not alive.

Binding symbol `og_render_reset_display` · publish builds: kept

```rust
/// Put every graphics setting back to its default (DisplaySettings' zero value: the game's own quality, frame cap auto, render scale 1, automatic quality on, no battery saver, windowed, high performance): a settings page's Reset to defaults. Applied from the next frame like og.render.setDisplay; a power preference that changes back applies at the next load.
#[og::returns("Refused for a world that is not alive.")]
pub fn resetDisplay(
    /// The world whose display it is.
    world: World,
) -> Result<Void> {
}
```

<sub>Module `render` line 3672</sub>
