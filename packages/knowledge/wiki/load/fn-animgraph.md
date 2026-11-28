<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`load`](../load.md) · [index](../index.md)

<a id="fn-animgraph"></a>

### `og.load.animgraph`

Load a cooked file.animgraph TS asset. Bindings map graph names to model clips; cook checks references and graph structure. Sprite graphs resolve sheet/rig clip names at playback. Repeated loads return the same handle.

```ts
og.load.animgraph(world: World, path: string): Result<GraphAsset>
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `world` | `World` | no | The world whose animation owns the graph. |
| `path` | `string` | no | Canonical graph ID, such as base/graphs/locomotion. |

**Returns** `Result<GraphAsset>`: Refused for an uncooked or unavailable path, invalid graph or missing bound animation clip.

Binding symbol `og_load_animgraph` · publish builds: kept

```rust
/// Load a cooked file.animgraph TS asset. Bindings map graph names to model clips; cook checks references and graph structure. Sprite graphs resolve sheet/rig clip names at playback. Repeated loads return the same handle.
#[og::returns(
    "Refused for an uncooked or unavailable path, invalid graph or missing bound animation clip."
)]
pub fn animgraph(
    /// The world whose animation owns the graph.
    world: World,
    /// Canonical graph ID, such as base/graphs/locomotion.
    path: String,
) -> Result<GraphAsset> {
}
```

<sub>Module `load` line 653</sub>
