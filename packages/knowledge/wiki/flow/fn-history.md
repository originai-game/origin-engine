<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`flow`](../flow.md) · [index](../index.md)

<a id="fn-history"></a>

### `og.flow.history`

Recent captions and player choices recorded by this flow (backlog).

```ts
og.flow.history(world: World, flow: Entity): readonly FlowTranscriptLine[]
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `world` | `World` | no | The world. |
| `flow` | `Entity` | no | The flow. |

**Returns** `readonly FlowTranscriptLine[]`: Empty for an entity that is no flow.

Binding symbol `og_flow_history` · publish builds: kept

```rust
/// Recent captions and player choices recorded by this flow (backlog).
#[og::returns("Empty for an entity that is no flow.")]
pub fn history(
    /// The world.
    world: World,
    /// The flow.
    flow: Entity,
) -> List<FlowTranscriptLine> {
}
```

<sub>Module `flow` line 575</sub>
