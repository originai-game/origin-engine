<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`flow`](../flow.md) · [index](../index.md)

<a id="type-FlowMusicDesc"></a>

### `FlowMusicDesc` (desc struct)

Persistent cross-segment background music (og.flow.setMusic or `og-flow-music` header).

A desc: every field may be omitted and takes its default; `{}` is valid.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `sound` | `string` | `""` | — | — | — | The sound asset id to play across segments; empty stops persistent flow music. |
| `volume` | `number` | `1` | 0 … 2 | — | — | Target linear volume (0 to 2). |
| `fade` | `number` | `0.5` | ≥ 0 | `s` | — | Crossfade duration in seconds. |
| `duck` | `number` | `0.4` | 0 … 1 | — | — | Volume multiplier while a segment plays video audio (0 to 1; 1 disables ducking). |

```rust
/// Persistent cross-segment background music (og.flow.setMusic or `og-flow-music` header).
#[og::desc]
pub struct FlowMusicDesc {
    /// The sound asset id to play across segments; empty stops persistent flow music.
    pub sound: String,
    /// Target linear volume (0 to 2).
    #[og::default(1)]
    #[og::min(0)]
    #[og::max(2)]
    pub volume: f32,
    /// Crossfade duration in seconds.
    #[og::default(0.5)]
    #[og::min(0)]
    #[og::unit(s)]
    pub fade: f32,
    /// Volume multiplier while a segment plays video audio (0 to 1; 1 disables ducking).
    #[og::default(0.4)]
    #[og::min(0)]
    #[og::max(1)]
    pub duck: f32,
}
```

<sub>Module `flow` line 253</sub>
