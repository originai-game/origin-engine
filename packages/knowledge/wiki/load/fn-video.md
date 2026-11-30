<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`load`](../load.md) · [index](../index.md)

<a id="fn-video"></a>

### `og.load.video`

Load cooked footage authored with file.video in content/**/*.ts, which og cook turns with ffmpeg into a clip (a texture array of its frames) or a stream (AV1, decoded as it plays) and its sound track. Either way it makes the video's Texture (VideoInfo.texture), which shows the frame its og.VideoPlayer is at, drawn like any texture by a material, an og.Sprite or a UI image. A stream fetches nothing here. Loading the same path again answers the same handles.

```ts
og.load.video(world: World, path: string): Result<VideoInfo>
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `world` | `World` | no | The world whose renderer and audio own it. |
| `path` | `string` | no | The video's canonical asset id, such as `base/clips/intro` for content/clips/intro.ts. |

**Returns** `Result<VideoInfo>`: Refused for a content ID not declared in the bundle or not a video. Video preparation needs ffmpeg; og doctor names missing encoders.

Binding symbol `og_load_video` · publish builds: kept

```rust
/// Load cooked footage authored with file.video in content/**/*.ts, which og cook turns with ffmpeg into a clip (a texture array of its frames) or a stream (AV1, decoded as it plays) and its sound track. Either way it makes the video's Texture (VideoInfo.texture), which shows the frame its og.VideoPlayer is at, drawn like any texture by a material, an og.Sprite or a UI image. A stream fetches nothing here. Loading the same path again answers the same handles.
#[og::returns(
    "Refused for a content ID not declared in the bundle or not a video. Video preparation needs ffmpeg; og doctor names missing encoders."
)]
pub fn video(
    /// The world whose renderer and audio own it.
    world: World,
    /// The video's canonical asset id, such as `base/clips/intro` for content/clips/intro.ts.
    path: String,
) -> Result<VideoInfo> {
}
```

<sub>Module `load` line 717</sub>
