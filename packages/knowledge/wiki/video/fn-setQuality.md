<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`video`](../video.md) · [index](../index.md)

<a id="fn-setQuality"></a>

### `og.video.setQuality`

Presentation-only: choose the quality tier (`auto`, `high`, `medium`, `low`) for streamed videos. Never affects simulation ticks or world hashes.

```ts
og.video.setQuality(world: World, quality: VideoQuality): Result<void>
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `world` | `World` | no | The world. |
| `quality` | `VideoQuality` | no | The quality tier. |

**Returns** `Result<void>`: Refused for an unknown quality tier.

Binding symbol `og_video_set_quality` · publish builds: kept

```rust
/// Presentation-only: choose the quality tier (`auto`, `high`, `medium`, `low`) for streamed videos. Never affects simulation ticks or world hashes.
#[og::returns("Refused for an unknown quality tier.")]
pub fn setQuality(
    /// The world.
    world: World,
    /// The quality tier.
    quality: VideoQuality,
) -> Result<Void> {
}
```

<sub>Module `video` line 99</sub>
