<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`flow`](../flow.md) · [index](../index.md)

<a id="record-FlowChoice"></a>

### `og.FlowChoice` (event)

A flow took a choice at its cut (before og.story ran it).

Token `og.FlowChoice`, registered under the schema name `og.FlowChoice`; its value type is `FlowChoice`.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `flow` | `Entity` | `0` | — | — | — | The flow. |
| `node` | `string` | `""` | — | — | — | The node (at most 63 bytes). |
| `index` | `number` | `0` | — | — | — | The ChoiceView.index taken. |
| `timedOut` | `boolean` | `false` | — | — | — | Nothing was chosen in the window: the default was taken. |

```rust
/// A flow took a choice at its cut (before og.story ran it).
#[og::event]
pub struct FlowChoice {
    /// The flow.
    pub flow: Entity,
    /// The node (at most 63 bytes).
    pub node: String,
    /// The ChoiceView.index taken.
    pub index: u32,
    /// Nothing was chosen in the window: the default was taken.
    pub timedOut: bool,
}
```

<sub>Module `flow` line 359</sub>
