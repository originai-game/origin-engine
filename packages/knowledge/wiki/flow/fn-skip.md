<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`flow`](../flow.md) · [index](../index.md)

<a id="fn-skip"></a>

### `og.flow.skip`

Skip ahead in the segment playing: to its window's open (flow.open) when that is ahead, else to its cut, which takes the pending choice, else the default. For a segment the player has seen; what was seen is the game's. Systems may call it.

```ts
og.flow.skip(world: World, flow: Entity): Result<void>
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `world` | `World` | no | The world. |
| `flow` | `Entity` | no | The flow. |

**Returns** `Result<void>`: Refused for an entity that is no flow, or one that has ended.

Binding symbol `og_flow_skip` · publish builds: kept

```rust
/// Skip ahead in the segment playing: to its window's open (flow.open) when that is ahead, else to its cut, which takes the pending choice, else the default. For a segment the player has seen; what was seen is the game's. Systems may call it.
#[og::returns("Refused for an entity that is no flow, or one that has ended.")]
pub fn skip(
    /// The world.
    world: World,
    /// The flow.
    flow: Entity,
) -> Result<Void> {
}
```

<sub>Module `flow` line 607</sub>
