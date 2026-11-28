<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`anim`](../anim.md) · [index](../index.md)

<a id="fn-graph"></a>

### `og.anim.graph`

Register a typed blend-tree graph for AnimationGraph.asset. Clip motions resolve by name against clips.

```ts
og.anim.graph(world: World, desc?: GraphDesc): Result<GraphAsset>
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `world` | `World` | no | The world whose animation owns the graph. |
| `desc` | `GraphDesc` | yes | Named motions, layers, parameters and the clips they may name. |

**Returns** `Result<GraphAsset>`: Refused for unknown names, cycles, invalid numbers or clip names clips lacks.

Binding symbol `og_anim_graph` · publish builds: kept

```rust
/// Register a typed blend-tree graph for AnimationGraph.asset. Clip motions resolve by name against clips.
#[og::returns("Refused for unknown names, cycles, invalid numbers or clip names clips lacks.")]
pub fn graph(
    /// The world whose animation owns the graph.
    world: World,
    /// Named motions, layers, parameters and the clips they may name.
    desc: GraphDesc,
) -> Result<GraphAsset> {
}
```

<sub>Module `anim` line 929</sub>
