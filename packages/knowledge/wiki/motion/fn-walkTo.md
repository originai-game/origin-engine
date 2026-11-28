<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`motion`](../motion.md) · [index](../index.md)

<a id="fn-walkTo"></a>

### `og.motion.walkTo`

Queue a walk (or a run, above 2.5 m/s) to a point; needs og.MotionAgent.drive. The mover travels in a straight line, gains speed at acceleration up to speed, brakes at deceleration to stop at the target (or to the speed the next queued walk or jump starts at), and turns at turnSpeed. With a CharacterController it writes the controller's move input before physics; collision and ground height remain the controller's. The goal ends on actual arrival and completion of arrivalHeading, when supplied.

Also known as: walk to, move to, go to, locomotion goal, natural movement, Unreal MoveTo

```ts
og.motion.walkTo(world: World, entity: Entity, desc?: WalkGoalDesc): Result<void>
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `world` | `World` | no | The world. |
| `entity` | `Entity` | no | An entity with an og.MotionAgent. |
| `desc` | `WalkGoalDesc` | yes | Where, how fast, and the pose on arrival. |

**Returns** `Result<void>`: Refused for an entity without og.MotionAgent or without drive, or a position that is not finite.

Binding symbol `og_motion_walk_to` · publish builds: kept

```rust
/// Queue a walk (or a run, above 2.5 m/s) to a point; needs og.MotionAgent.drive. The mover travels in a straight line, gains speed at acceleration up to speed, brakes at deceleration to stop at the target (or to the speed the next queued walk or jump starts at), and turns at turnSpeed. With a CharacterController it writes the controller's move input before physics; collision and ground height remain the controller's. The goal ends on actual arrival and completion of arrivalHeading, when supplied.
#[og::aliases("walk to, move to, go to, locomotion goal, natural movement, Unreal MoveTo")]
#[og::returns(
    "Refused for an entity without og.MotionAgent or without drive, or a position that is not finite."
)]
pub fn walkTo(
    /// The world.
    world: World,
    /// An entity with an og.MotionAgent.
    entity: Entity,
    /// Where, how fast, and the pose on arrival.
    desc: WalkGoalDesc,
) -> Result<Void> {
}
```

<sub>Module `motion` line 333</sub>
