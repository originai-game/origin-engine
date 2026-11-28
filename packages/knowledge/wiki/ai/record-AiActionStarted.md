<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`ai`](../ai.md) · [index](../index.md)

<a id="record-AiActionStarted"></a>

### `og.AiActionStarted` (event)

A game action (kind: 'game' in a behaviour) started: play its animation, open its door or speak its dialogue, then call og.ai.finish when it ends; until then the node runs. Read the tick after. Joins the world's types only once a behaviour with a game action is loaded.

Token `og.AiActionStarted`, registered under the schema name `og.AiActionStarted`; its value type is `AiActionStarted`.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `entity` | `Entity` | `0` | — | — | — | The agent. |
| `node` | `number` | `0` | — | — | — | The action's node, an index into BehaviourInfo.nodes. |
| `name` | `string` | `""` | — | — | — | The action's name (at most 63 bytes). |
| `args` | `string` | `""` | — | — | — | Its arguments joined by spaces (at most 255 UTF-8 bytes; longer ones are refused during compilation). |

```rust
/// A game action (kind: 'game' in a behaviour) started: play its animation, open its door or speak its dialogue, then call og.ai.finish when it ends; until then the node runs. Read the tick after. Joins the world's types only once a behaviour with a game action is loaded.
#[og::event]
pub struct AiActionStarted {
    /// The agent.
    pub entity: Entity,
    /// The action's node, an index into BehaviourInfo.nodes.
    pub node: u32,
    /// The action's name (at most 63 bytes).
    pub name: String,
    /// Its arguments joined by spaces (at most 255 UTF-8 bytes; longer ones are refused during compilation).
    pub args: String,
}
```

<sub>Module `ai` line 158</sub>
