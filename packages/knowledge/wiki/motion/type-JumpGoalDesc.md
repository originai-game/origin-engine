<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`motion`](../motion.md) · [index](../index.md)

<a id="type-JumpGoalDesc"></a>

### `JumpGoalDesc` (desc struct)

A jump (og.motion.jump); needs og.MotionAgent.drive. The simulation owns its whole arc: after `prepare` it takes off in the tick, through an og.CharacterController's jump when there is one (landing where the controller reaches ground), else on the fixed ballistic arc of `height` back to the takeoff height. The goal ends `recover` seconds after the landing tick. The generated jump is drawn in place on that flight (docs/design.md §2.7).

A desc: every field may be omitted and takes its default; `{}` is valid.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `height` | `number` | `0.5` | 0 … 5 | `m` | — | The apex over the takeoff height, with gravity og.Physics.gravity (times the controller's gravityScale). |
| `distance` | `number` | `0` | 0 … 20 | `m` | — | How far it travels across the ground while in the air, along `heading`; 0 jumps in place. |
| `heading` | `number` | `0` | — | `rad` | — | The way it faces and travels: 0 looks down +Z, π/2 down +X; omitted keeps its facing when the jump starts. It turns there at turnSpeed while preparing. |
| `prepare` | `number` | `0.25` | ≥ 0 | `s` | — | Seconds of preparation (the crouch) before takeoff. |
| `recover` | `number` | `0.35` | ≥ 0 | `s` | — | Seconds after the landing tick before the goal ends. |
| `pose` | `string` | `""` | — | — | — | The pose held after the jump; empty is `idle`. |

```rust
/// A jump (og.motion.jump); needs og.MotionAgent.drive. The simulation owns its whole arc: after `prepare` it takes off in the tick, through an og.CharacterController's jump when there is one (landing where the controller reaches ground), else on the fixed ballistic arc of `height` back to the takeoff height. The goal ends `recover` seconds after the landing tick. The generated jump is drawn in place on that flight (docs/design.md §2.7).
#[og::desc]
pub struct JumpGoalDesc {
    /// The apex over the takeoff height, with gravity og.Physics.gravity (times the controller's gravityScale).
    #[og::default(0.5)]
    #[og::min(0)]
    #[og::max(5)]
    #[og::unit(m)]
    pub height: f32,
    /// How far it travels across the ground while in the air, along `heading`; 0 jumps in place.
    #[og::default(0)]
    #[og::min(0)]
    #[og::max(20)]
    #[og::unit(m)]
    pub distance: f32,
    /// The way it faces and travels: 0 looks down +Z, π/2 down +X; omitted keeps its facing when the jump starts. It turns there at turnSpeed while preparing.
    #[og::unit(rad)]
    pub heading: f32,
    /// Seconds of preparation (the crouch) before takeoff.
    #[og::default(0.25)]
    #[og::min(0)]
    #[og::unit(s)]
    pub prepare: f32,
    /// Seconds after the landing tick before the goal ends.
    #[og::default(0.35)]
    #[og::min(0)]
    #[og::unit(s)]
    pub recover: f32,
    /// The pose held after the jump; empty is `idle`.
    pub pose: String,
}
```

<sub>Module `motion` line 143</sub>
