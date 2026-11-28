<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`motion`](../motion.md) · [index](../index.md)

<a id="type-ReactionDesc"></a>

### `ReactionDesc` (desc struct)

An authored humanoid reaction over locomotion: entry, a held interval and exit from a cooked file['motion-action'] TS declaration (source, clip, optional rig, holdStart and holdEnd, optional hand and handTarget). Timing and strength belong to the tick; the generated pose is presentation only.

A desc: every field may be omitted and takes its default; `{}` is valid.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `action` | `string` | `""` | — | — | — | The canonical motion-action content ID, such as base/actions/brace. Empty releases the current reaction. |
| `direction` | `Vector3` | `{ x: 0, y: 0, z: 0 }` | — | — | — | World direction the character reacts toward (toward the wind source for a brace); zero keeps the character's facing. |
| `strength` | `number` | `1` | 0 … 1 | — | — | Contribution of the authored reaction; 0 leaves locomotion unchanged. |
| `duration` | `number` | `1` | ≥ 0 | `s` | — | Seconds to hold between the action's holdStart and holdEnd, after its entry; then play its exit. |
| `blend` | `number` | `0.2` | ≥ 0 | `s` | — | Seconds to blend in and out; 0 is immediate. |

```rust
/// An authored humanoid reaction over locomotion: entry, a held interval and exit from a cooked file['motion-action'] TS declaration (source, clip, optional rig, holdStart and holdEnd, optional hand and handTarget). Timing and strength belong to the tick; the generated pose is presentation only.
#[og::desc]
pub struct ReactionDesc {
    /// The canonical motion-action content ID, such as base/actions/brace. Empty releases the current reaction.
    pub action: String,
    /// World direction the character reacts toward (toward the wind source for a brace); zero keeps the character's facing.
    pub direction: Vector3,
    /// Contribution of the authored reaction; 0 leaves locomotion unchanged.
    #[og::default(1)]
    #[og::min(0)]
    #[og::max(1)]
    pub strength: f32,
    /// Seconds to hold between the action's holdStart and holdEnd, after its entry; then play its exit.
    #[og::default(1)]
    #[og::min(0)]
    #[og::unit(s)]
    pub duration: f32,
    /// Seconds to blend in and out; 0 is immediate.
    #[og::default(0.2)]
    #[og::min(0)]
    #[og::unit(s)]
    pub blend: f32,
}
```

<sub>Module `motion` line 210</sub>
