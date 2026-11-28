<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`audio`](../audio.md) · [index](../index.md)

<a id="type-AudioFeedbackDesc"></a>

### `AudioFeedbackDesc` (desc struct)

Presentation-only one-shot parameters.

A desc: every field may be omitted and takes its default; `{}` is valid.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `volume` | `number` | `1` | ≥ 0 | — | — | Linear gain. |
| `playbackRate` | `number` | `1` | — | — | — | Playback rate, strictly greater than zero. |

```rust
/// Presentation-only one-shot parameters.
#[og::desc]
pub struct AudioFeedbackDesc {
    /// Linear gain.
    #[og::default(1)]
    #[og::min(0)]
    pub volume: f32,
    /// Playback rate, strictly greater than zero.
    #[og::default(1)]
    pub playbackRate: f32,
}
```

<sub>Module `audio` line 752</sub>
