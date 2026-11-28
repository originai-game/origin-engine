<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`audio`](../audio.md) · [index](../index.md)

<a id="type-SfxSamples"></a>

### `SfxSamples` (struct)

Synthesised PCM audio samples (og.audio.synth), returned as a native Float32Array over binary wire.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `samples` | `Float32Array` | — | — | — | — | Mono floating-point PCM samples in [-1, 1]. |
| `rate` | `number` | `0` | — | `hz` | — | Sample rate. |
| `channels` | `number` | `0` | — | — | — | Channel count (1 mono). |

```rust
/// Synthesised PCM audio samples (og.audio.synth), returned as a native Float32Array over binary wire.
pub struct SfxSamples {
    /// Mono floating-point PCM samples in [-1, 1].
    pub samples: Float32Array,
    /// Sample rate.
    #[og::unit(hz)]
    pub rate: u32,
    /// Channel count (1 mono).
    pub channels: u32,
}
```

<sub>Module `audio` line 974</sub>
