<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`motion`](../motion.md) · [index](../index.md)

<a id="fn-clear"></a>

### `og.motion.clear`

Drop the agent's goals, the current one included: the character holds where it is.

```ts
og.motion.clear(world: World, entity: Entity): Result<void>
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `world` | `World` | no | The world. |
| `entity` | `Entity` | no | An entity with an og.MotionAgent. |

**Returns** `Result<void>`: Refused for an entity without og.MotionAgent.

Binding symbol `og_motion_clear` · publish builds: kept

```rust
/// Drop the agent's goals, the current one included: the character holds where it is.
#[og::returns("Refused for an entity without og.MotionAgent.")]
pub fn clear(
    /// The world.
    world: World,
    /// An entity with an og.MotionAgent.
    entity: Entity,
) -> Result<Void> {
}
```

<sub>Module `motion` line 362</sub>
