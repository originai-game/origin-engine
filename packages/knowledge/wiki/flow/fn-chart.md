<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`flow`](../flow.md) · [index](../index.md)

<a id="fn-chart"></a>

### `og.flow.chart`

A prepared dialogue's flow nodes and where each may lead, laid out for a flowchart.

```ts
og.flow.chart(world: World, dialogue: string): Result<FlowChart>
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `world` | `World` | no | The world. |
| `dialogue` | `string` | no | The dialogue (StoryAsset.name), prepared by og.flow.load. |

**Returns** `Result<FlowChart>`: Refused for a dialogue og.flow.load has not prepared.

Binding symbol `og_flow_chart` · publish builds: kept

```rust
/// A prepared dialogue's flow nodes and where each may lead, laid out for a flowchart.
#[og::returns("Refused for a dialogue og.flow.load has not prepared.")]
pub fn chart(
    /// The world.
    world: World,
    /// The dialogue (StoryAsset.name), prepared by og.flow.load.
    dialogue: String,
) -> Result<FlowChart> {
}
```

<sub>Module `flow` line 633</sub>
