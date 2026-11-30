<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`ui`](../ui.md) · [index](../index.md)

<a id="fn-layout"></a>

### `og.ui.layout`

The resolved UI layout (screen arrangements, HUD docking slots, touch clearance, density) for this tick's viewport.

```ts
og.ui.layout(world: World): UiLayout
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `world` | `World` | no | The world. |

**Returns** `UiLayout`.

Binding symbol `og_ui_layout` · publish builds: kept

```rust
/// The resolved UI layout (screen arrangements, HUD docking slots, touch clearance, density) for this tick's viewport.
pub fn layout(
    /// The world.
    world: World,
) -> UiLayout {
}
```

<sub>Module `ui` line 429</sub>
