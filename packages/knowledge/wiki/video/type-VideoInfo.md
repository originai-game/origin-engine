<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`video`](../video.md) · [index](../index.md)

<a id="type-VideoInfo"></a>

### `VideoInfo` (struct)

What og.load.video loaded.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `video` | `Video` | `0` | — | — | — | The video. |
| `texture` | `Texture` | `0` | — | — | — | The texture that shows the frame its og.VideoPlayer is at (frame 0 until one plays it). |
| `sound` | `Sound` | `0` | — | — | — | Its sound track (og.load.sound's kind of handle, for an og.AudioSource); 0 when it has none or was cooked with `audio: false`. |
| `width` | `number` | `0` | — | — | — | Each frame's width in texels. |
| `height` | `number` | `0` | — | — | — | Each frame's height in texels. |
| `frames` | `number` | `0` | — | — | — | Frames kept (at most 256). |
| `fps` | `number` | `0` | — | — | — | Frames per second kept. |
| `seconds` | `number` | `0` | — | `s` | — | frames / fps. |
| `format` | `string` | `""` | — | — | — | The frames' encoding on the GPU (`rgba8`, `bc7`, `astc4x4`, `etc2`; a stream's texture is `rgba8`). |
| `bytes` | `number` | `0` | — | `bytes` | — | Bytes its frames take on the GPU (a stream: its texture's, one frame). |
| `streamed` | `boolean` | `false` | — | — | — | Whether it is a stream (`stream: true`: decoded as it plays) rather than a clip of cooked frames. |
| `aiGenerated` | `boolean` | `false` | — | — | — | Whether the footage was made by a generative model (`aiGenerated: true` in file.video): a game or store labels AI content from it. |
| `alpha` | `boolean` | `false` | — | — | — | Whether its frames carry the source's alpha (`alpha: true` in file.video): keyed footage drawn over the scene through its texture shows the scene where the matte is clear. |
| `codec` | `string` | `""` | — | — | — | The codec this host plays a stream in: `av1`, or `hevc` or `h264` where the browser decodes no AV1 and the cook made that rendition; empty for a clip. |
| `poster` | `Texture` | `0` | — | — | — | A stream's first frame as an ordinary texture, ready as soon as the bundle is (a menu's thumbnail, the picture while the stream is fetched); for a clip, VideoInfo.texture. |
| `qualities` | `readonly string[]` | `[]` | — | — | — | The quality tiers cooked for this stream, highest first (`high`, `medium`, `low`); empty for a clip. |
| `audioLocales` | `readonly string[]` | `[]` | — | — | — | Locale tags of alternate audio tracks cooked beside this video (`audioLocale`); empty when only the base track exists. |

```rust
/// What og.load.video loaded.
pub struct VideoInfo {
    /// The video.
    pub video: Video,
    /// The texture that shows the frame its og.VideoPlayer is at (frame 0 until one plays it).
    pub texture: Texture,
    /// Its sound track (og.load.sound's kind of handle, for an og.AudioSource); 0 when it has none or was cooked with `audio: false`.
    pub sound: Sound,
    /// Each frame's width in texels.
    pub width: u32,
    /// Each frame's height in texels.
    pub height: u32,
    /// Frames kept (at most 256).
    pub frames: u32,
    /// Frames per second kept.
    pub fps: u32,
    /// frames / fps.
    #[og::unit(s)]
    pub seconds: f32,
    /// The frames' encoding on the GPU (`rgba8`, `bc7`, `astc4x4`, `etc2`; a stream's texture is `rgba8`).
    pub format: String,
    /// Bytes its frames take on the GPU (a stream: its texture's, one frame).
    #[og::unit(bytes)]
    pub bytes: f64,
    /// Whether it is a stream (`stream: true`: decoded as it plays) rather than a clip of cooked frames.
    pub streamed: bool,
    /// Whether the footage was made by a generative model (`aiGenerated: true` in file.video): a game or store labels AI content from it.
    pub aiGenerated: bool,
    /// Whether its frames carry the source's alpha (`alpha: true` in file.video): keyed footage drawn over the scene through its texture shows the scene where the matte is clear.
    pub alpha: bool,
    /// The codec this host plays a stream in: `av1`, or `hevc` or `h264` where the browser decodes no AV1 and the cook made that rendition; empty for a clip.
    pub codec: String,
    /// A stream's first frame as an ordinary texture, ready as soon as the bundle is (a menu's thumbnail, the picture while the stream is fetched); for a clip, VideoInfo.texture.
    pub poster: Texture,
    /// The quality tiers cooked for this stream, highest first (`high`, `medium`, `low`); empty for a clip.
    pub qualities: List<String>,
    /// Locale tags of alternate audio tracks cooked beside this video (`audioLocale`); empty when only the base track exists.
    pub audioLocales: List<String>,
}
```

<sub>Module `video` line 13</sub>
