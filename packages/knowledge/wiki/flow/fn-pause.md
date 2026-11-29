<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`flow`](../flow.md) · [index](../index.md)

<a id="fn-pause"></a>

### `og.flow.pause`

Hold a flow on its frame (a pause menu); its window's time holds too. Systems may call it.

```ts
og.flow.pause(world: World, flow: Entity): Result<void>
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `world` | `World` | no | The world. |
| `flow` | `Entity` | no | The flow. |

**Returns** `Result<void>`: Refused for an entity that is no flow.

Binding symbol `og_flow_pause` · publish builds: kept

```rust
/// Hold a flow on its frame (a pause menu); its window's time holds too. Systems may call it.
#[og::returns("Refused for an entity that is no flow.")]
pub fn pause(
    /// The world.
    world: World,
    /// The flow.
    flow: Entity,
) -> Result<Void> {
}
```

<sub>Module `flow` line 507</sub>
