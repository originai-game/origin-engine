<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`flow`](../flow.md) · [index](../index.md)

<a id="fn-jump"></a>

### `og.flow.jump`

Jump a running flow directly to another flow node, optionally applying story variables from a FlowCheckpoint. Systems may call it.

```ts
og.flow.jump(world: World, flow: Entity, desc?: FlowJumpDesc): Result<void>
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `world` | `World` | no | The world. |
| `flow` | `Entity` | no | The flow. |
| `desc` | `FlowJumpDesc` | yes | The target node and optional story variables. |

**Returns** `Result<void>`: Refused for an entity that is no flow or an unknown node.

Binding symbol `og_flow_jump` · publish builds: kept

```rust
/// Jump a running flow directly to another flow node, optionally applying story variables from a FlowCheckpoint. Systems may call it.
#[og::returns("Refused for an entity that is no flow or an unknown node.")]
pub fn jump(
    /// The world.
    world: World,
    /// The flow.
    flow: Entity,
    /// The target node and optional story variables.
    desc: FlowJumpDesc,
) -> Result<Void> {
}
```

<sub>Module `flow` line 611</sub>
