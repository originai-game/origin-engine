<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`flow`](../flow.md) · [index](../index.md)

<a id="fn-load"></a>

### `og.flow.load`

Prepare a loaded dialogue's flow: every segment's timeline (and through it every video, which fetches nothing until it plays) and og.flow's records. Call it in setup, after og.story.load, in every process that restores a flow.

```ts
og.flow.load(world: World, dialogue: string): Result<FlowInfo>
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `world` | `World` | no | The world. |
| `dialogue` | `string` | no | The dialogue (StoryAsset.name). |

**Returns** `Result<FlowInfo>`: Refused for a dialogue not loaded, a segment that is not a cooked timeline with footage or a scene, or a node's `#outcome` choices without a `flow.hold`.

Binding symbol `og_flow_load` · publish builds: kept

```rust
/// Prepare a loaded dialogue's flow: every segment's timeline (and through it every video, which fetches nothing until it plays) and og.flow's records. Call it in setup, after og.story.load, in every process that restores a flow.
#[og::returns(
    "Refused for a dialogue not loaded, a segment that is not a cooked timeline with footage or a scene, or a node's `#outcome` choices without a `flow.hold`."
)]
pub fn load(
    /// The world.
    world: World,
    /// The dialogue (StoryAsset.name).
    dialogue: String,
) -> Result<FlowInfo> {
}
```

<sub>Module `flow` line 422</sub>
