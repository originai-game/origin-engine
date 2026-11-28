<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`audio`](../audio.md) · [index](../index.md)

<a id="type-SoundDesc"></a>

### `SoundDesc` (desc struct)

PCM a game made itself (og.audio.createSound): a tone, a procedural effect, a recording it synthesised.

A desc: every field may be omitted and takes its default; `{}` is valid.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `samples` | `Float32Array` | — | — | — | — | The samples, -1 to 1 (clamped), interleaved by channel: frames * channels values; at least one frame. |
| `rate` | `number` | `48000` | 8000 … 192000 | `hz` | — | Samples per second per channel. |
| `channels` | `number` | `1` | 1 … 2 | — | — | Interleaved channels, 1 or 2. |

```rust
/// PCM a game made itself (og.audio.createSound): a tone, a procedural effect, a recording it synthesised.
#[og::desc]
pub struct SoundDesc {
    /// The samples, -1 to 1 (clamped), interleaved by channel: frames * channels values; at least one frame.
    pub samples: Float32Array,
    /// Samples per second per channel.
    #[og::default(48000)]
    #[og::min(8000)]
    #[og::max(192000)]
    #[og::unit(hz)]
    pub rate: u32,
    /// Interleaved channels, 1 or 2.
    #[og::default(1)]
    #[og::min(1)]
    #[og::max(2)]
    pub channels: u32,
}
```

<sub>Module `audio` line 631</sub>
