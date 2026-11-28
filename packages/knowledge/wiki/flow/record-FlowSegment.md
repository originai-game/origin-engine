<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`flow`](../flow.md) · [index](../index.md)

<a id="record-FlowSegment"></a>

### `og.FlowSegment` (event)

A flow began a node's segment.

Token `og.FlowSegment`, registered under the schema name `og.FlowSegment`; its value type is `FlowSegment`.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `flow` | `Entity` | `0` | — | — | — | The flow. |
| `node` | `string` | `""` | — | — | — | The node (at most 63 bytes). |
| `segment` | `string` | `""` | — | — | — | Its segment's asset id (at most 63 bytes). |

```rust
/// A flow began a node's segment.
#[og::event]
pub struct FlowSegment {
    /// The flow.
    pub flow: Entity,
    /// The node (at most 63 bytes).
    pub node: String,
    /// Its segment's asset id (at most 63 bytes).
    pub segment: String,
}
```

<sub>Module `flow` line 348</sub>
