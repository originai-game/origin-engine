<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`load`](../load.md) · [index](../index.md)

<a id="fn-videoInfo"></a>

### `og.load.videoInfo`

A loaded video's size, frames, rate, length, texture and sound.

```ts
og.load.videoInfo(world: World, video: Video): Result<VideoInfo>
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `world` | `World` | no | The world that loaded it. |
| `video` | `Video` | no | The video. |

**Returns** `Result<VideoInfo>`: Refused for a handle og.load.video did not answer.

Binding symbol `og_load_video_info` · publish builds: kept

```rust
/// A loaded video's size, frames, rate, length, texture and sound.
#[og::returns("Refused for a handle og.load.video did not answer.")]
pub fn videoInfo(
    /// The world that loaded it.
    world: World,
    /// The video.
    video: Video,
) -> Result<VideoInfo> {
}
```

<sub>Module `load` line 729</sub>
