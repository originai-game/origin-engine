<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`flow`](../flow.md) · [index](../index.md)

<a id="record-FlowInspected"></a>

### `og.FlowInspected` (event)

An `inspect` hotspot was triggered without cutting (og.flow.inspect).

Token `og.FlowInspected`, registered under the schema name `og.FlowInspected`; its value type is `FlowInspected`.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `flow` | `Entity` | `0` | — | — | — | The flow. |
| `node` | `string` | `""` | — | — | — | The node (at most 63 bytes). |
| `hotspot` | `string` | `""` | — | — | — | The hotspot's id (at most 63 bytes). |

```rust
/// An `inspect` hotspot was triggered without cutting (og.flow.inspect).
#[og::event]
pub struct FlowInspected {
    /// The flow.
    pub flow: Entity,
    /// The node (at most 63 bytes).
    pub node: String,
    /// The hotspot's id (at most 63 bytes).
    pub hotspot: String,
}
```

<sub>Module `flow` line 394</sub>
