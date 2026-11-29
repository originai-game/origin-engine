<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`flow`](../flow.md) · [index](../index.md)

<a id="type-FlowCheckpoint"></a>

### `FlowCheckpoint` (struct)

A lightweight branch-rewind checkpoint: the dialogue, node and story variables (og.flow.checkpoint / og.flow.jump).

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `dialogue` | `string` | `""` | — | — | — | The dialogue name. |
| `node` | `string` | `""` | — | — | — | The flow node to resume at. |
| `vars` | `WireValue` | `null` | — | — | — | Snapshot of story variables at this node. |

```rust
/// A lightweight branch-rewind checkpoint: the dialogue, node and story variables (og.flow.checkpoint / og.flow.jump).
pub struct FlowCheckpoint {
    /// The dialogue name.
    pub dialogue: String,
    /// The flow node to resume at.
    pub node: String,
    /// Snapshot of story variables at this node.
    pub vars: WireValue,
}
```

<sub>Module `flow` line 279</sub>
