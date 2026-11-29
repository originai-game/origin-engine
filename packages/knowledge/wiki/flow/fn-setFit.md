<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`flow`](../flow.md) · [index](../index.md)

<a id="fn-setFit"></a>

### `og.flow.setFit`

Presentation-only: set how this flow's video plate fits the viewport (`cover` crops to fill; `contain` letterboxes cleanly). Never affects simulation ticks or world hashes.

```ts
og.flow.setFit(world: World, flow: Entity, fit: BackgroundFit): Result<void>
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `world` | `World` | no | The world. |
| `flow` | `Entity` | no | The flow. |
| `fit` | `BackgroundFit` | no | Viewport fit mode (`cover` or `contain`). |

**Returns** `Result<void>`: Refused for an entity that is no flow or an unknown fit.

Binding symbol `og_flow_set_fit` · publish builds: kept

```rust
/// Presentation-only: set how this flow's video plate fits the viewport (`cover` crops to fill; `contain` letterboxes cleanly). Never affects simulation ticks or world hashes.
#[og::returns("Refused for an entity that is no flow or an unknown fit.")]
pub fn setFit(
    /// The world.
    world: World,
    /// The flow.
    flow: Entity,
    /// Viewport fit mode (`cover` or `contain`).
    fit: BackgroundFit,
) -> Result<Void> {
}
```

<sub>Module `flow` line 529</sub>
