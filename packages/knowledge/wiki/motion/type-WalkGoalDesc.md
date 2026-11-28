<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`motion`](../motion.md) · [index](../index.md)

<a id="type-WalkGoalDesc"></a>

### `WalkGoalDesc` (desc struct)

Walk or run to a point (og.motion.walkTo); needs og.MotionAgent.drive.

A desc: every field may be omitted and takes its default; `{}` is valid.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `position` | `Vector3` | `{ x: 0, y: 0, z: 0 }` | — | `m` | — | Where to go (y is ignored). |
| `speed` | `number` | `1.4` | 0.1 … 10 | `mps` | — | How fast: the motion walks below 2.5 m/s and runs above. |
| `pose` | `string` | `""` | — | — | — | The pose taken on arrival; empty is `idle`. |
| `arrivalHeading` | `number` | `0` | — | `rad` | — | Facing after arrival; omitted keeps the travel heading. The goal ends only after this turn completes. |
| `deceleration` | `number` | `3` | ≥ 0 | — | — | Braking near the target; 0 uses 3 m/s². A CharacterController owns ground height and collision when present; otherwise motion keeps the Transform's height. |
| `acceleration` | `number` | `4` | ≥ 0 | `mps2` | — | How fast the walk gains speed; 0 uses 4 m/s². It starts from the speed the last walk or jump left, braking only to the next walk's speed (less by the corner it turns). |

```rust
/// Walk or run to a point (og.motion.walkTo); needs og.MotionAgent.drive.
#[og::desc]
pub struct WalkGoalDesc {
    /// Where to go (y is ignored).
    #[og::unit(m)]
    pub position: Vector3,
    /// How fast: the motion walks below 2.5 m/s and runs above.
    #[og::default(1.4)]
    #[og::min(0.1)]
    #[og::max(10)]
    #[og::unit(mps)]
    pub speed: f32,
    /// The pose taken on arrival; empty is `idle`.
    pub pose: String,
    /// Facing after arrival; omitted keeps the travel heading. The goal ends only after this turn completes.
    #[og::unit(rad)]
    pub arrivalHeading: f32,
    /// Braking near the target; 0 uses 3 m/s². A CharacterController owns ground height and collision when present; otherwise motion keeps the Transform's height.
    #[og::default(3)]
    #[og::min(0)]
    pub deceleration: f32,
    /// How fast the walk gains speed; 0 uses 4 m/s². It starts from the speed the last walk or jump left, braking only to the next walk's speed (less by the corner it turns).
    #[og::default(4)]
    #[og::min(0)]
    #[og::unit(mps2)]
    pub acceleration: f32,
}
```

<sub>Module `motion` line 115</sub>
