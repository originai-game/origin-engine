<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`audio`](../audio.md) · [index](../index.md)

<a id="fn-createSynthSound"></a>

### `og.audio.createSynthSound`

Synthesise a deterministic procedural sound effect and register it directly into the world's sound bank, answering a playable Sound handle.

```ts
og.audio.createSynthSound(world: World, desc?: SfxDesc): Result<Sound>
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `world` | `World` | no | The world that owns the sound. |
| `desc` | `SfxDesc` | yes | The preset or custom oscillator layers and variation settings. |

**Returns** `Result<Sound>`: Refused when synthesis fails or the engine has no audio bank.

Binding symbol `og_audio_create_synth_sound` · publish builds: kept

```rust
/// Synthesise a deterministic procedural sound effect and register it directly into the world's sound bank, answering a playable Sound handle.
#[og::returns("Refused when synthesis fails or the engine has no audio bank.")]
pub fn createSynthSound(
    /// The world that owns the sound.
    world: World,
    /// The preset or custom oscillator layers and variation settings.
    desc: SfxDesc,
) -> Result<Sound> {
}
```

<sub>Module `audio` line 996</sub>
