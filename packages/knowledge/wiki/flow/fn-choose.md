<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`flow`](../flow.md) · [index](../index.md)

<a id="fn-choose"></a>

### `og.flow.choose`

Take a choice while the window is open: recorded now (FlowView.window.pending; a later call replaces it) and taken at the cut (or immediately when tagged `#immediate`, held, or in a choice loop). Systems may call it; og.flow applies it this tick.

```ts
og.flow.choose(world: World, flow: Entity, index: number): Result<void>
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `world` | `World` | no | The world. |
| `flow` | `Entity` | no | The flow. |
| `index` | `number` | no | ChoiceView.index. |

**Returns** `Result<void>`: Refused outside an open window, or for a choice that is hidden, disabled or an `#outcome`.

Binding symbol `og_flow_choose` · publish builds: kept

```rust
/// Take a choice while the window is open: recorded now (FlowView.window.pending; a later call replaces it) and taken at the cut (or immediately when tagged `#immediate`, held, or in a choice loop). Systems may call it; og.flow applies it this tick.
#[og::returns(
    "Refused outside an open window, or for a choice that is hidden, disabled or an `#outcome`."
)]
pub fn choose(
    /// The world.
    world: World,
    /// The flow.
    flow: Entity,
    /// ChoiceView.index.
    index: u32,
) -> Result<Void> {
}
```

<sub>Module `flow` line 461</sub>
