<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`flow`](../flow.md) · [index](../index.md)

<a id="fn-view"></a>

### `og.flow.view`

What a flow shows now: its picture, segment time, choices and window.

```ts
og.flow.view(world: World, flow: Entity): FlowView | null
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `world` | `World` | no | The world. |
| `flow` | `Entity` | no | The flow. |

**Returns** `FlowView | null`: Null for an entity that is no flow.

Binding symbol `og_flow_view` · publish builds: kept

```rust
/// What a flow shows now: its picture, segment time, choices and window.
#[og::returns("Null for an entity that is no flow.")]
pub fn view(
    /// The world.
    world: World,
    /// The flow.
    flow: Entity,
) -> Option<FlowView> {
}
```

<sub>Module `flow` line 451</sub>
