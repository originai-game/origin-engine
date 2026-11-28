<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`flow`](../flow.md) · [index](../index.md)

<a id="type-FlowChart"></a>

### `FlowChart` (struct)

A dialogue's flow nodes laid out as a flowchart, columns by depth from the start with barycenter crossing minimisation: what a flowchart screen draws (the built-in NodeGraph), the game marking what the player has seen.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `nodes` | `readonly FlowChartNode[]` | `[]` | — | — | — | Its flow nodes, in file order. |
| `links` | `readonly FlowChartLink[]` | `[]` | — | — | — | Where each leads. |
| `width` | `number` | `0` | — | — | — | Its extent across, graph units (NodeGraph's view is `[0, 0, width, height]`). |
| `height` | `number` | `0` | — | — | — | Its extent down. |

```rust
/// A dialogue's flow nodes laid out as a flowchart, columns by depth from the start with barycenter crossing minimisation: what a flowchart screen draws (the built-in NodeGraph), the game marking what the player has seen.
pub struct FlowChart {
    /// Its flow nodes, in file order.
    pub nodes: List<FlowChartNode>,
    /// Where each leads.
    pub links: List<FlowChartLink>,
    /// Its extent across, graph units (NodeGraph's view is `[0, 0, width, height]`).
    pub width: f32,
    /// Its extent down.
    pub height: f32,
}
```

<sub>Module `flow` line 336</sub>
