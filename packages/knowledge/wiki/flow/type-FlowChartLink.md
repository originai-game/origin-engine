<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`flow`](../flow.md) · [index](../index.md)

<a id="type-FlowChartLink"></a>

### `FlowChartLink` (struct)

Where a flow node may lead, through logic nodes.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `from` | `string` | `""` | — | — | — | The node. |
| `to` | `string` | `""` | — | — | — | The flow node it may lead to. |
| `choice` | `number \| null` | `null` | — | — | — | The ChoiceView.index that leads there; null for a node without choices. |
| `label` | `string` | `""` | — | — | — | The choice's i18n text key, or empty. |
| `outcome` | `string` | `""` | — | — | — | The `#outcome` name if this link is an outcome, else empty. |
| `conditional` | `boolean` | `false` | — | — | — | True when reaching `to` passes through a Yarn condition or multiple targets. |
| `points` | `readonly number[]` | `[]` | — | — | — | A curve from one to the other as x, y pairs in graph units: a cubic leaving and arriving level, sampled in 16 segments (NodeGraph's link `points`). |

```rust
/// Where a flow node may lead, through logic nodes.
pub struct FlowChartLink {
    /// The node.
    pub from: String,
    /// The flow node it may lead to.
    pub to: String,
    /// The ChoiceView.index that leads there; null for a node without choices.
    pub choice: Option<u32>,
    /// The choice's i18n text key, or empty.
    pub label: String,
    /// The `#outcome` name if this link is an outcome, else empty.
    pub outcome: String,
    /// True when reaching `to` passes through a Yarn condition or multiple targets.
    pub conditional: bool,
    /// A curve from one to the other as x, y pairs in graph units: a cubic leaving and arriving level, sampled in 16 segments (NodeGraph's link `points`).
    pub points: List<f32>,
}
```

<sub>Module `flow` line 322</sub>
