<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`flow`](../flow.md) · [index](../index.md)

<a id="fn-setSpeed"></a>

### `og.flow.setSpeed`

Set playback speed (0.25 to 4.0) for the flow's active segment (fast-forward / slow-motion). Systems may call it.

```ts
og.flow.setSpeed(world: World, flow: Entity, speed: number): Result<void>
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `world` | `World` | no | The world. |
| `flow` | `Entity` | no | The flow. |
| `speed` | `number` | no | Playback speed multiplier (0.25 to 4.0). |

**Returns** `Result<void>`: Refused for an entity that is no flow, or a speed outside 0.25 to 4.0.

Binding symbol `og_flow_set_speed` · publish builds: kept

```rust
/// Set playback speed (0.25 to 4.0) for the flow's active segment (fast-forward / slow-motion). Systems may call it.
#[og::returns("Refused for an entity that is no flow, or a speed outside 0.25 to 4.0.")]
pub fn setSpeed(
    /// The world.
    world: World,
    /// The flow.
    flow: Entity,
    /// Playback speed multiplier (0.25 to 4.0).
    speed: f32,
) -> Result<Void> {
}
```

<sub>Module `flow` line 513</sub>
