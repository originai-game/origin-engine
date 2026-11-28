<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`audio`](../audio.md) · [index](../index.md)

<a id="type-SfxWave"></a>

### `SfxWave` (enum)

Oscillator waveform for procedural SFX synthesis.

A string: one of the variants below. The zero value is `"square"`.

| Variant | Doc |
|---|---|
| `"square"` | PolyBLEP band-limited pulse/square wave (controlled by duty). |
| `"saw"` | PolyBLEP band-limited sawtooth wave. |
| `"sine"` | Pure sine wave. |
| `"triangle"` | Triangle wave. |
| `"noise"` | Deterministic white or sample-and-hold noise (SplitMix64). |

```rust
/// Oscillator waveform for procedural SFX synthesis.
pub enum SfxWave {
    /// PolyBLEP band-limited pulse/square wave (controlled by duty).
    square,
    /// PolyBLEP band-limited sawtooth wave.
    saw,
    /// Pure sine wave.
    sine,
    /// Triangle wave.
    triangle,
    /// Deterministic white or sample-and-hold noise (SplitMix64).
    noise,
}
```

<sub>Module `audio` line 789</sub>
