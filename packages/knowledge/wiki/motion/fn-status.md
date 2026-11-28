<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`motion`](../motion.md) · [index](../index.md)

<a id="fn-status"></a>

### `og.motion.status`

The agent's current goal and queue.

```ts
og.motion.status(world: World, entity: Entity): Result<MotionStatus>
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `world` | `World` | no | The world. |
| `entity` | `Entity` | no | An entity with an og.MotionAgent. |

**Returns** `Result<MotionStatus>`: Refused for an entity without og.MotionAgent.

Binding symbol `og_motion_status` · publish builds: kept

```rust
/// The agent's current goal and queue.
#[og::returns("Refused for an entity without og.MotionAgent.")]
pub fn status(
    /// The world.
    world: World,
    /// An entity with an og.MotionAgent.
    entity: Entity,
) -> Result<MotionStatus> {
}
```

<sub>Module `motion` line 398</sub>
