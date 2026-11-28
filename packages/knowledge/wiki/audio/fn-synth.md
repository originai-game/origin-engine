<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`audio`](../audio.md) · [index](../index.md)

<a id="fn-synth"></a>

### `og.audio.synth`

Synthesise a deterministic procedural sound effect into a Float32Array (48 kHz mono PCM), without mutating world state.

Also known as: procedural sound, sfx synthesizer, generate audio, chiptune, sound effect

```ts
og.audio.synth(desc?: SfxDesc): Result<SfxSamples>
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `desc` | `SfxDesc` | yes | The preset or custom oscillator layers and variation settings. |

**Returns** `Result<SfxSamples>`: Refused when neither a known preset nor any layer is provided, or when a parameter is not finite.

Binding symbol `og_audio_synth` · publish builds: kept

```rust
/// Synthesise a deterministic procedural sound effect into a Float32Array (48 kHz mono PCM), without mutating world state.
#[og::aliases("procedural sound, sfx synthesizer, generate audio, chiptune, sound effect")]
#[og::returns(
    "Refused when neither a known preset nor any layer is provided, or when a parameter is not finite."
)]
pub fn synth(
    /// The preset or custom oscillator layers and variation settings.
    desc: SfxDesc,
) -> Result<SfxSamples> {
}
```

<sub>Module `audio` line 985</sub>
