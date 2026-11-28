<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`motion`](../motion.md) · [index](../index.md)

<a id="fn-face"></a>

### `og.motion.face`

Queue a turn to a heading where the character stands; needs og.MotionAgent.drive.

```ts
og.motion.face(world: World, entity: Entity, desc?: FaceGoalDesc): Result<void>
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `world` | `World` | no | The world. |
| `entity` | `Entity` | no | An entity with an og.MotionAgent. |
| `desc` | `FaceGoalDesc` | yes | The heading and the least time the goal is current. |

**Returns** `Result<void>`: Refused for an entity without og.MotionAgent or without drive.

Binding symbol `og_motion_face` · publish builds: kept

```rust
/// Queue a turn to a heading where the character stands; needs og.MotionAgent.drive.
#[og::returns("Refused for an entity without og.MotionAgent or without drive.")]
pub fn face(
    /// The world.
    world: World,
    /// An entity with an og.MotionAgent.
    entity: Entity,
    /// The heading and the least time the goal is current.
    desc: FaceGoalDesc,
) -> Result<Void> {
}
```

<sub>Module `motion` line 321</sub>
