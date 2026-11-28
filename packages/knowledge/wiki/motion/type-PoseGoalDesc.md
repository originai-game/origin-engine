<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`motion`](../motion.md) · [index](../index.md)

<a id="type-PoseGoalDesc"></a>

### `PoseGoalDesc` (desc struct)

A pose of the model's library where the character stands (og.motion.pose).

A desc: every field may be omitted and takes its default; `{}` is valid.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `pose` | `string` | `""` | — | — | — | The library pose (og.motion.poses); empty is `idle`. |
| `duration` | `number` | `1.5` | ≥ 0 | `s` | — | How long the goal is current. |

```rust
/// A pose of the model's library where the character stands (og.motion.pose).
#[og::desc]
pub struct PoseGoalDesc {
    /// The library pose (og.motion.poses); empty is `idle`.
    pub pose: String,
    /// How long the goal is current.
    #[og::default(1.5)]
    #[og::min(0)]
    #[og::unit(s)]
    pub duration: f32,
}
```

<sub>Module `motion` line 72</sub>
