<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`motion`](../motion.md) · [index](../index.md)

<a id="type-FaceGoalDesc"></a>

### `FaceGoalDesc` (desc struct)

Turn to a heading where the character stands (og.motion.face).

A desc: every field may be omitted and takes its default; `{}` is valid.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `heading` | `number` | `0` | — | `rad` | — | The facing: 0 looks down +Z, π/2 down +X. |
| `duration` | `number` | `0.8` | ≥ 0 | `s` | — | How long the goal is current at least; a driven character's turn at turnSpeed may take longer. |

```rust
/// Turn to a heading where the character stands (og.motion.face).
#[og::desc]
pub struct FaceGoalDesc {
    /// The facing: 0 looks down +Z, π/2 down +X.
    #[og::unit(rad)]
    pub heading: f32,
    /// How long the goal is current at least; a driven character's turn at turnSpeed may take longer.
    #[og::default(0.8)]
    #[og::min(0)]
    #[og::unit(s)]
    pub duration: f32,
}
```

<sub>Module `motion` line 102</sub>
