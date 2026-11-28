<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`video`](../video.md) · [index](../index.md)

<a id="type-VideoBuffering"></a>

### `VideoBuffering` (struct)

Presentation-only buffering status of active video streams.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `buffering` | `boolean` | `false` | — | — | — | Whether any active player with `wait` is currently holding the clock for decode or chunk download. |
| `progress` | `number` | `0` | — | `ratio` | — | 0 to 1: download progress of the active stream's next needed chunk (1 when ready). |
| `quality` | `VideoQuality` | `"auto"` | — | — | — | The quality tier currently active for streamed playback. |

```rust
/// Presentation-only buffering status of active video streams.
pub struct VideoBuffering {
    /// Whether any active player with `wait` is currently holding the clock for decode or chunk download.
    pub buffering: bool,
    /// 0 to 1: download progress of the active stream's next needed chunk (1 when ready).
    #[og::unit(ratio)]
    pub progress: f32,
    /// The quality tier currently active for streamed playback.
    pub quality: VideoQuality,
}
```

<sub>Module `video` line 65</sub>
