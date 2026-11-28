<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`flow`](../flow.md) · [index](../index.md)

<a id="fn-play"></a>

### `og.flow.play`

Play a paused flow from where it is. Systems may call it.

```ts
og.flow.play(world: World, flow: Entity): Result<void>
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `world` | `World` | no | The world. |
| `flow` | `Entity` | no | The flow. |

**Returns** `Result<void>`: Refused for an entity that is no flow.

Binding symbol `og_flow_play` · publish builds: kept

```rust
/// Play a paused flow from where it is. Systems may call it.
#[og::returns("Refused for an entity that is no flow.")]
pub fn play(
    /// The world.
    world: World,
    /// The flow.
    flow: Entity,
) -> Result<Void> {
}
```

<sub>Module `flow` line 493</sub>
