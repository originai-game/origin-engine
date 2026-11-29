<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`flow`](../flow.md) · [index](../index.md)

<a id="record-FlowEnded"></a>

### `og.FlowEnded` (event)

A flow's last segment reached its cut with the conversation ended.

Token `og.FlowEnded`, registered under the schema name `og.FlowEnded`; its value type is `FlowEnded`.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `flow` | `Entity` | `0` | — | — | — | The flow. |
| `node` | `string` | `""` | — | — | — | The last node (at most 63 bytes). |
| `ending` | `string` | `""` | — | — | — | Its `og-flow-ending`, empty without one (at most 63 bytes). |

```rust
/// A flow's last segment reached its cut with the conversation ended.
#[og::event]
pub struct FlowEnded {
    /// The flow.
    pub flow: Entity,
    /// The last node (at most 63 bytes).
    pub node: String,
    /// Its `og-flow-ending`, empty without one (at most 63 bytes).
    pub ending: String,
}
```

<sub>Module `flow` line 387</sub>
