<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`video`](../video.md) · [index](../index.md)

<a id="record-MediaIntent"></a>

### `og.MediaIntent` (event)

A request for a player to change at the next tick boundary, sent through the recorded intent path, so playback stays world state. The og.video system applies it to the entity's og.VideoPlayer and og.AudioSource.

Token `og.MediaIntent`, registered under the schema name `og.MediaIntent`; its value type is `MediaIntent`.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `player` | `Entity` | `0` | — | — | — | The entity whose player it asks. |
| `playing` | `number` | `-1` | -1 … 1 | — | — | 1 play, 0 pause, -1 as it is. |
| `seek` | `number` | `-1` | — | — | — | Seconds to seek a video to; negative: no seek. |
| `gain` | `number` | `-1` | — | — | — | Its sound's volume (0 while muted); negative: as it is. |
| `repeat` | `number` | `-1` | -1 … 1 | — | — | 1 loop, 0 not, -1 as it is. |

```rust
/// A request for a player to change at the next tick boundary, sent through the recorded intent path, so playback stays world state. The og.video system applies it to the entity's og.VideoPlayer and og.AudioSource.
#[og::event]
pub struct MediaIntent {
    /// The entity whose player it asks.
    pub player: Entity,
    /// 1 play, 0 pause, -1 as it is.
    #[og::default(-1)]
    #[og::min(-1)]
    #[og::max(1)]
    pub playing: i32,
    /// Seconds to seek a video to; negative: no seek.
    #[og::default(-1)]
    pub seek: f64,
    /// Its sound's volume (0 while muted); negative: as it is.
    #[og::default(-1)]
    pub gain: f32,
    /// 1 loop, 0 not, -1 as it is.
    #[og::default(-1)]
    #[og::min(-1)]
    #[og::max(1)]
    pub repeat: i32,
}
```

<sub>Module `video` line 116</sub>
