<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`motion`](../motion.md) · [index](../index.md)

<a id="fn-pose"></a>

### `og.motion.pose`

Queue a library pose where the character stands, after its other goals.

Also known as: emote, gesture, wave, wave hello, humanoid gesture, idle pose, play a pose

```ts
og.motion.pose(world: World, entity: Entity, desc?: PoseGoalDesc): Result<void>
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `world` | `World` | no | The world. |
| `entity` | `Entity` | no | An entity with an og.MotionAgent. |
| `desc` | `PoseGoalDesc` | yes | The pose and how long it is current. |

**Returns** `Result<void>`: Refused for an entity without og.MotionAgent or a pose the library lacks (og.motion.poses).

Binding symbol `og_motion_pose` · publish builds: kept

```rust
/// Queue a library pose where the character stands, after its other goals.
#[og::aliases("emote, gesture, wave, wave hello, humanoid gesture, idle pose, play a pose")]
#[og::returns(
    "Refused for an entity without og.MotionAgent or a pose the library lacks (og.motion.poses)."
)]
pub fn pose(
    /// The world.
    world: World,
    /// An entity with an og.MotionAgent.
    entity: Entity,
    /// The pose and how long it is current.
    desc: PoseGoalDesc,
) -> Result<Void> {
}
```

<sub>Module `motion` line 292</sub>
