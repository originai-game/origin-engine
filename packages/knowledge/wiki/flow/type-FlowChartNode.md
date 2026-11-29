<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`flow`](../flow.md) · [index](../index.md)

<a id="type-FlowChartNode"></a>

### `FlowChartNode` (struct)

A flow node on og.flow.chart's layout.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `node` | `string` | `""` | — | — | — | Its title. |
| `title` | `string` | `""` | — | — | — | Its display title: `og-flow-title` translated when a string table has it, else as written; `node` without one. |
| `segment` | `string` | `""` | — | — | — | Its segment's asset id. |
| `poster` | `Texture` | `0` | — | — | — | Its segment's first video's poster texture handle (0 for live-only segments). |
| `kind` | `string` | `""` | — | — | — | `footage`, `live`, or `both`. |
| `chapter` | `string` | `""` | — | — | — | Its `og-flow-chapter`, if any. |
| `ending` | `string` | `""` | — | — | — | Its `og-flow-ending`, if any. |
| `depth` | `number` | `0` | — | — | — | Its column: the fewest flow nodes from the start before it (unreached nodes after the deepest). |
| `x` | `number` | `0` | — | — | — | Its centre across, graph units (NodeGraph's). |
| `y` | `number` | `0` | — | — | — | Its centre down. |

```rust
/// A flow node on og.flow.chart's layout.
pub struct FlowChartNode {
    /// Its title.
    pub node: String,
    /// Its display title: `og-flow-title` translated when a string table has it, else as written; `node` without one.
    pub title: String,
    /// Its segment's asset id.
    pub segment: String,
    /// Its segment's first video's poster texture handle (0 for live-only segments).
    pub poster: Texture,
    /// `footage`, `live`, or `both`.
    pub kind: String,
    /// Its `og-flow-chapter`, if any.
    pub chapter: String,
    /// Its `og-flow-ending`, if any.
    pub ending: String,
    /// Its column: the fewest flow nodes from the start before it (unreached nodes after the deepest).
    pub depth: u32,
    /// Its centre across, graph units (NodeGraph's).
    pub x: f32,
    /// Its centre down.
    pub y: f32,
}
```

<sub>Module `flow` line 298</sub>
