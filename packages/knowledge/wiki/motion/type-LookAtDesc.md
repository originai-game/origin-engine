<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`motion`](../motion.md) · [index](../index.md)

<a id="type-LookAtDesc"></a>

### `LookAtDesc` (desc struct)

A timed look over locomotion: spine, neck and head share the turn, never the hips or legs. An omitted target releases the look over blend seconds.

A desc: every field may be omitted and takes its default; `{}` is valid.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `target` | `Vector3` | `{ x: 0, y: 0, z: 0 }` | — | `m` | — | World point to look at; omitted releases the current look. |
| `duration` | `number` | `2` | ≥ 0 | `s` | — | Seconds held after blending in, before blending out. |
| `blend` | `number` | `0.2` | ≥ 0 | `s` | — | Seconds to enter and leave; 0 is immediate. |
| `maxYaw` | `number` | `1.92` | 0 … 3.141593 | `rad` | — | Maximum yaw from the animated forward. |
| `maxPitch` | `number` | `0.6` | 0 … 1.570796 | `rad` | — | Maximum pitch from the animated forward. |
| `weight` | `number` | `1` | 0 … 1 | — | — | Contribution of the look. |

```rust
/// A timed look over locomotion: spine, neck and head share the turn, never the hips or legs. An omitted target releases the look over blend seconds.
#[og::desc]
pub struct LookAtDesc {
    /// World point to look at; omitted releases the current look.
    #[og::unit(m)]
    pub target: Vector3,
    /// Seconds held after blending in, before blending out.
    #[og::default(2)]
    #[og::min(0)]
    #[og::unit(s)]
    pub duration: f32,
    /// Seconds to enter and leave; 0 is immediate.
    #[og::default(0.2)]
    #[og::min(0)]
    #[og::unit(s)]
    pub blend: f32,
    /// Maximum yaw from the animated forward.
    #[og::default(1.92)]
    #[og::min(0)]
    #[og::max(3.141593)]
    #[og::unit(rad)]
    pub maxYaw: f32,
    /// Maximum pitch from the animated forward.
    #[og::default(0.6)]
    #[og::min(0)]
    #[og::max(1.570796)]
    #[og::unit(rad)]
    pub maxPitch: f32,
    /// Contribution of the look.
    #[og::default(1)]
    #[og::min(0)]
    #[og::max(1)]
    pub weight: f32,
}
```

<sub>Module `motion` line 175</sub>
