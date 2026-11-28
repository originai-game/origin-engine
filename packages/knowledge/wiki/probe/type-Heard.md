<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`probe`](../probe.md) · [index](../index.md)

<a id="type-Heard"></a>

### `Heard` (struct)

What the host's mixer rendered last: the audio up to the current tick.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `tick` | `number` | `0` | — | — | — | The tick it ends at. |
| `rate` | `number` | `0` | — | `hz` | — | Frames per second. |
| `frames` | `number` | `0` | — | — | — | Stereo frames in the WAV. |
| `peak` | `number` | `0` | — | — | — | The largest sample, 0 to 1. |
| `rms` | `number` | `0` | — | — | — | The root mean square of both channels. |
| `wav` | `string` | `""` | — | — | — | A 16-bit stereo WAV, base64. |

```rust
/// What the host's mixer rendered last: the audio up to the current tick.
pub struct Heard {
    /// The tick it ends at.
    pub tick: u32,
    /// Frames per second.
    #[og::unit(hz)]
    pub rate: u32,
    /// Stereo frames in the WAV.
    pub frames: u32,
    /// The largest sample, 0 to 1.
    pub peak: f32,
    /// The root mean square of both channels.
    pub rms: f32,
    /// A 16-bit stereo WAV, base64.
    pub wav: String,
}
```

<sub>Module `probe` line 422</sub>
