<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`motion`](../motion.md) · [index](../index.md)

<a id="type-PlaceGoalDesc"></a>

### `PlaceGoalDesc` (desc struct)

A pose of the library at a place (og.motion.place): the character's hips over `position`, facing `heading`.

A desc: every field may be omitted and takes its default; `{}` is valid.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `pose` | `string` | `""` | — | — | — | The library pose; empty is `idle`. |
| `position` | `Vector3` | `{ x: 0, y: 0, z: 0 }` | — | `m` | — | Where the character stands (y is ignored: the ground is the Transform's). |
| `heading` | `number` | `0` | — | `rad` | — | Its facing: 0 looks down +Z, π/2 down +X. |
| `duration` | `number` | `1.5` | ≥ 0 | `s` | — | How long the goal is current; a driven character moves there in a straight line over it. |

```rust
/// A pose of the library at a place (og.motion.place): the character's hips over `position`, facing `heading`.
#[og::desc]
pub struct PlaceGoalDesc {
    /// The library pose; empty is `idle`.
    pub pose: String,
    /// Where the character stands (y is ignored: the ground is the Transform's).
    #[og::unit(m)]
    pub position: Vector3,
    /// Its facing: 0 looks down +Z, π/2 down +X.
    #[og::unit(rad)]
    pub heading: f32,
    /// How long the goal is current; a driven character moves there in a straight line over it.
    #[og::default(1.5)]
    #[og::min(0)]
    #[og::unit(s)]
    pub duration: f32,
}
```

<sub>Module `motion` line 84</sub>
