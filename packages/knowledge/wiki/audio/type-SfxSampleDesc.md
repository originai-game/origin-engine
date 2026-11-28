<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`audio`](../audio.md) · [index](../index.md)

<a id="type-SfxSampleDesc"></a>

### `SfxSampleDesc` (desc struct)

An authored mono PCM source for a synth layer, instead of its oscillator. Linear interpolation; outside a non-looping recording the source is silent. Envelope, pitch slide, vibrato and filters still apply.

A desc: every field may be omitted and takes its default; `{}` is valid.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `samples` | `readonly number[]` | `[]` | — | — | — | Finite mono PCM samples in -1..1; at least one sample. |
| `rate` | `number` | `0` | — | — | — | Recording sample rate in Hz, 8000..192000. |
| `reference` | `number` | `440` | ≥ 1 | `hz` | — | Layer frequency that plays the recording at original speed. |
| `loop` | `boolean` | `false` | — | — | — | Wrap at the recording's end; envelope duration remains explicit. |

```rust
/// An authored mono PCM source for a synth layer, instead of its oscillator. Linear interpolation; outside a non-looping recording the source is silent. Envelope, pitch slide, vibrato and filters still apply.
#[og::desc]
pub struct SfxSampleDesc {
    /// Finite mono PCM samples in -1..1; at least one sample.
    pub samples: List<f32>,
    /// Recording sample rate in Hz, 8000..192000.
    pub rate: u32,
    /// Layer frequency that plays the recording at original speed.
    #[og::default(440)]
    #[og::min(1)]
    #[og::unit(hz)]
    pub reference: f32,
    /// Wrap at the recording's end; envelope duration remains explicit.
    pub r#loop: bool,
}
```

<sub>Module `audio` line 803</sub>
