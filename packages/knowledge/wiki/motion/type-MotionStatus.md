<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`motion`](../motion.md) · [index](../index.md)

<a id="type-MotionStatus"></a>

### `MotionStatus` (struct)

An agent's goals, as the game set them: the current goal and how many wait. Deterministic: the same on every GPU, the model's progress never shows here.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `goal` | `MotionGoalKind` | `"none"` | — | — | — | The current goal (none: the queue is empty and the character holds). |
| `pose` | `string` | `""` | — | — | — | The current goal's pose (walkTo's arrival pose), empty for none and face. |
| `target` | `Vector3` | `{ x: 0, y: 0, z: 0 }` | — | `m` | — | Where the current goal goes (pose and face: where the goal started; jump: its start plus its distance along its heading, on flat ground). |
| `heading` | `number` | `0` | — | `rad` | — | The heading the current goal faces (walkTo: towards its target). |
| `elapsed` | `number` | `0` | — | `s` | — | How long the current goal has been current. |
| `airborne` | `boolean` | `false` | — | — | — | The current goal is a jump between its takeoff and its landing tick. |
| `queued` | `number` | `0` | — | — | — | Goals waiting after the current one. |
| `completed` | `number` | `0` | — | — | — | Goals finished since the agent's first. |
| `looking` | `boolean` | `false` | — | — | — | A look is active, including its entry or release. |
| `reacting` | `boolean` | `false` | — | — | — | A reaction is active, including its entry or release. |

```rust
/// An agent's goals, as the game set them: the current goal and how many wait. Deterministic: the same on every GPU, the model's progress never shows here.
pub struct MotionStatus {
    /// The current goal (none: the queue is empty and the character holds).
    pub goal: MotionGoalKind,
    /// The current goal's pose (walkTo's arrival pose), empty for none and face.
    pub pose: String,
    /// Where the current goal goes (pose and face: where the goal started; jump: its start plus its distance along its heading, on flat ground).
    #[og::unit(m)]
    pub target: Vector3,
    /// The heading the current goal faces (walkTo: towards its target).
    #[og::unit(rad)]
    pub heading: f32,
    /// How long the current goal has been current.
    #[og::unit(s)]
    pub elapsed: f32,
    /// The current goal is a jump between its takeoff and its landing tick.
    pub airborne: bool,
    /// Goals waiting after the current one.
    pub queued: u32,
    /// Goals finished since the agent's first.
    pub completed: u32,
    /// A look is active, including its entry or release.
    pub looking: bool,
    /// A reaction is active, including its entry or release.
    pub reacting: bool,
}
```

<sub>Module `motion` line 234</sub>
