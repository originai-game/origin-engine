<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`render`](../render.md) · [index](../index.md)

<a id="fn-display"></a>

### `og.render.display`

What the display draws now: the settings, the frame cap resolved, the render scale automatic quality chose, the scene's size, the device losses survived, the GPU memory, and what the browser decides (vsync, fullscreen now, the adapter's power preference and whether a restart is needed).

```ts
og.render.display(world: World): DisplayInfo | null
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `world` | `World` | no | The world asked. |

**Returns** `DisplayInfo | null`: Null when the world has no engine, or when its renderer is in use and cannot be read at that moment.

Binding symbol `og_render_display` · publish builds: kept

```rust
/// What the display draws now: the settings, the frame cap resolved, the render scale automatic quality chose, the scene's size, the device losses survived, the GPU memory, and what the browser decides (vsync, fullscreen now, the adapter's power preference and whether a restart is needed).
#[og::returns(
    "Null when the world has no engine, or when its renderer is in use and cannot be read at that moment."
)]
pub fn display(
    /// The world asked.
    world: World,
) -> Option<DisplayInfo> {
}
```

<sub>Module `render` line 3680</sub>
