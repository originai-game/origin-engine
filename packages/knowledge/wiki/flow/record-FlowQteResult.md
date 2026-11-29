<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`flow`](../flow.md) · [index](../index.md)

<a id="record-FlowQteResult"></a>

### `og.FlowQteResult` (event)

A quick-time event resolved with a grade (`perfect`, `good`, or `miss`).

Token `og.FlowQteResult`, registered under the schema name `og.FlowQteResult`; its value type is `FlowQteResult`.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `flow` | `Entity` | `0` | — | — | — | The flow. |
| `node` | `string` | `""` | — | — | — | The node (at most 63 bytes). |
| `choice` | `number` | `0` | — | — | — | The ChoiceView.index. |
| `grade` | `string` | `""` | — | — | — | `perfect`, `good`, or `miss` (at most 63 bytes). |

```rust
/// A quick-time event resolved with a grade (`perfect`, `good`, or `miss`).
#[og::event]
pub struct FlowQteResult {
    /// The flow.
    pub flow: Entity,
    /// The node (at most 63 bytes).
    pub node: String,
    /// The ChoiceView.index.
    pub choice: u32,
    /// `perfect`, `good`, or `miss` (at most 63 bytes).
    pub grade: String,
}
```

<sub>Module `flow` line 409</sub>
