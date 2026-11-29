<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`story`](../story.md) · [index](../index.md)

<a id="type-GraphNode"></a>

### `GraphNode` (struct)

A node in a dialogue's graph.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `title` | `string` | `""` | — | — | — | Its title. |
| `headers` | `WireValue` | `null` | — | — | — | Its normalized metadata, `{ title: "kitchen", "og-flow": "base/segments/kitchen" }`. |
| `choices` | `readonly GraphChoice[]` | `[]` | — | — | — | Its choices, in order (hidden ones too). |
| `to` | `readonly string[]` | `[]` | — | — | — | The nodes its own steps may jump to, every branch of its conditions counted (a choice's leads are its own). |

```rust
/// A node in a dialogue's graph.
pub struct GraphNode {
    /// Its title.
    pub title: String,
    /// Its normalized metadata, `{ title: "kitchen", "og-flow": "base/segments/kitchen" }`.
    pub headers: WireValue,
    /// Its choices, in order (hidden ones too).
    pub choices: List<GraphChoice>,
    /// The nodes its own steps may jump to, every branch of its conditions counted (a choice's leads are its own).
    pub to: List<String>,
}
```

<sub>Module `story` line 282</sub>
