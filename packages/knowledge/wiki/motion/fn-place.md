<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`motion`](../motion.md) · [index](../index.md)

<a id="fn-place"></a>

### `og.motion.place`

Queue a library pose at a place and heading; needs og.MotionAgent.drive (the mover takes the Transform there).

```ts
og.motion.place(world: World, entity: Entity, desc?: PlaceGoalDesc): Result<void>
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `world` | `World` | no | The world. |
| `entity` | `Entity` | no | An entity with an og.MotionAgent. |
| `desc` | `PlaceGoalDesc` | yes | The pose, place, heading and duration. |

**Returns** `Result<void>`: Refused for an entity without og.MotionAgent or without drive, a pose the library lacks, or a position that is not finite.

Binding symbol `og_motion_place` · publish builds: kept

```rust
/// Queue a library pose at a place and heading; needs og.MotionAgent.drive (the mover takes the Transform there).
#[og::returns(
    "Refused for an entity without og.MotionAgent or without drive, a pose the library lacks, or a position that is not finite."
)]
pub fn place(
    /// The world.
    world: World,
    /// An entity with an og.MotionAgent.
    entity: Entity,
    /// The pose, place, heading and duration.
    desc: PlaceGoalDesc,
) -> Result<Void> {
}
```

<sub>Module `motion` line 307</sub>
