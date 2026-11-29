<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`flow`](../flow.md) · [index](../index.md)

<a id="fn-checkpoint"></a>

### `og.flow.checkpoint`

Capture a lightweight branch-rewind checkpoint: the current dialogue, flow node, and story variables.

```ts
og.flow.checkpoint(world: World, flow: Entity): Result<FlowCheckpoint>
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `world` | `World` | no | The world. |
| `flow` | `Entity` | no | The flow. |

**Returns** `Result<FlowCheckpoint>`: Refused for an entity that is no flow or has no active node.

Binding symbol `og_flow_checkpoint` · publish builds: kept

```rust
/// Capture a lightweight branch-rewind checkpoint: the current dialogue, flow node, and story variables.
#[og::returns("Refused for an entity that is no flow or has no active node.")]
pub fn checkpoint(
    /// The world.
    world: World,
    /// The flow.
    flow: Entity,
) -> Result<FlowCheckpoint> {
}
```

<sub>Module `flow` line 601</sub>
