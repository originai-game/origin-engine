<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`audio`](../audio.md) · [index](../index.md)

<a id="type-SfxLayerDesc"></a>

### `SfxLayerDesc` (desc struct)

One oscillator or PCM sample layer of a procedural sound effect (og.audio.synth, og.audio.createSynthSound).

A desc: every field may be omitted and takes its default; `{}` is valid.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `sample` | `SfxSampleDesc \| null` | `null` | — | — | — | Optional recording instead of wave. FM is oscillator-only; sample layers reject it. |
| `wave` | `SfxWave` | `"square"` | — | — | — | Oscillator waveform. |
| `freq` | `number` | `440` | 0 … 48000 | `hz` | — | Start frequency (for noise, >= 24000 or 0 runs full-rate white noise; lower values sample-and-hold at freq). |
| `freqEnd` | `number` | `0` | 0 … 48000 | `hz` | — | Optional target end frequency overriding slide when > 0 (0: use slide). |
| `slide` | `number` | `0` | -24 … 24 | — | — | Pitch slide in octaves per second. |
| `arpAt` | `number` | `0` | 0 … 30 | `s` | — | Seconds in when the frequency multiplies by arp (0: never). |
| `arp` | `number` | `0` | 0 … 16 | — | — | Frequency multiplier applied at arpAt. |
| `vibDepth` | `number` | `0` | 0 … 4 | — | — | Vibrato depth in octaves. |
| `vibRate` | `number` | `0` | 0 … 100 | `hz` | — | Vibrato modulation rate. |
| `attack` | `number` | `0.002` | 0 … 30 | `s` | — | Attack ramp duration. |
| `sustain` | `number` | `0.05` | 0 … 30 | `s` | — | Sustain duration. |
| `decay` | `number` | `0.15` | 0 … 30 | `s` | — | Decay duration. |
| `sustainLevel` | `number` | `1` | 0 … 1 | `ratio` | — | Envelope sustain level (1 keeps attack-sustain-decay; below 1 enables ADSR decay to sustainLevel). |
| `release` | `number` | `0` | 0 … 30 | `s` | — | Release tail duration after sustain. |
| `punch` | `number` | `0` | 0 … 2 | — | — | Smoothed initial punch boost over sustain. |
| `duty` | `number` | `0.5` | 0.02 … 0.98 | `ratio` | — | Square pulse duty cycle. |
| `lowpass` | `number` | `0` | 0 … 20000 | `hz` | — | Low-pass filter cutoff (0: off). |
| `lpSlide` | `number` | `0` | -24 … 24 | — | — | Low-pass cutoff slide in octaves per second. |
| `q` | `number` | `0` | 0 … 20 | — | — | Low-pass resonance Q (> 0 uses a Cytomic 2-pole SVF; 0 uses one-pole). |
| `highpass` | `number` | `0` | 0 … 20000 | `hz` | — | High-pass filter cutoff (0: off). |
| `fmFreq` | `number` | `0` | 0 … 20000 | `hz` | — | FM modulator frequency (0: off). |
| `fmIndex` | `number` | `0` | 0 … 32 | — | — | FM modulation index in radians (0: off). |
| `drive` | `number` | `0` | 0 … 32 | — | — | Soft-clip saturation drive (> 0 enables tanh waveshaping). |
| `gain` | `number` | `0.5` | 0 … 4 | — | — | Layer output gain. |
| `delay` | `number` | `0` | 0 … 30 | `s` | — | Start delay from time 0. |

```rust
/// One oscillator or PCM sample layer of a procedural sound effect (og.audio.synth, og.audio.createSynthSound).
#[og::desc]
pub struct SfxLayerDesc {
    /// Optional recording instead of wave. FM is oscillator-only; sample layers reject it.
    pub sample: Option<SfxSampleDesc>,
    /// Oscillator waveform.
    #[og::default(square)]
    pub wave: SfxWave,
    /// Start frequency (for noise, >= 24000 or 0 runs full-rate white noise; lower values sample-and-hold at freq).
    #[og::default(440)]
    #[og::min(0)]
    #[og::max(48000)]
    #[og::unit(hz)]
    pub freq: f32,
    /// Optional target end frequency overriding slide when > 0 (0: use slide).
    #[og::min(0)]
    #[og::max(48000)]
    #[og::unit(hz)]
    pub freqEnd: f32,
    /// Pitch slide in octaves per second.
    #[og::min(-24)]
    #[og::max(24)]
    pub slide: f32,
    /// Seconds in when the frequency multiplies by arp (0: never).
    #[og::min(0)]
    #[og::max(30)]
    #[og::unit(s)]
    pub arpAt: f32,
    /// Frequency multiplier applied at arpAt.
    #[og::min(0)]
    #[og::max(16)]
    pub arp: f32,
    /// Vibrato depth in octaves.
    #[og::min(0)]
    #[og::max(4)]
    pub vibDepth: f32,
    /// Vibrato modulation rate.
    #[og::min(0)]
    #[og::max(100)]
    #[og::unit(hz)]
    pub vibRate: f32,
    /// Attack ramp duration.
    #[og::default(0.002)]
    #[og::min(0)]
    #[og::max(30)]
    #[og::unit(s)]
    pub attack: f32,
    /// Sustain duration.
    #[og::default(0.05)]
    #[og::min(0)]
    #[og::max(30)]
    #[og::unit(s)]
    pub sustain: f32,
    /// Decay duration.
    #[og::default(0.15)]
    #[og::min(0)]
    #[og::max(30)]
    #[og::unit(s)]
    pub decay: f32,
    /// Envelope sustain level (1 keeps attack-sustain-decay; below 1 enables ADSR decay to sustainLevel).
    #[og::default(1)]
    #[og::min(0)]
    #[og::max(1)]
    #[og::unit(ratio)]
    pub sustainLevel: f32,
    /// Release tail duration after sustain.
    #[og::min(0)]
    #[og::max(30)]
    #[og::unit(s)]
    pub release: f32,
    /// Smoothed initial punch boost over sustain.
    #[og::min(0)]
    #[og::max(2)]
    pub punch: f32,
    /// Square pulse duty cycle.
    #[og::default(0.5)]
    #[og::min(0.02)]
    #[og::max(0.98)]
    #[og::unit(ratio)]
    pub duty: f32,
    /// Low-pass filter cutoff (0: off).
    #[og::min(0)]
    #[og::max(20000)]
    #[og::unit(hz)]
    pub lowpass: f32,
    /// Low-pass cutoff slide in octaves per second.
    #[og::min(-24)]
    #[og::max(24)]
    pub lpSlide: f32,
    /// Low-pass resonance Q (> 0 uses a Cytomic 2-pole SVF; 0 uses one-pole).
    #[og::min(0)]
    #[og::max(20)]
    pub q: f32,
    /// High-pass filter cutoff (0: off).
    #[og::min(0)]
    #[og::max(20000)]
    #[og::unit(hz)]
    pub highpass: f32,
    /// FM modulator frequency (0: off).
    #[og::min(0)]
    #[og::max(20000)]
    #[og::unit(hz)]
    pub fmFreq: f32,
    /// FM modulation index in radians (0: off).
    #[og::min(0)]
    #[og::max(32)]
    pub fmIndex: f32,
    /// Soft-clip saturation drive (> 0 enables tanh waveshaping).
    #[og::min(0)]
    #[og::max(32)]
    pub drive: f32,
    /// Layer output gain.
    #[og::default(0.5)]
    #[og::min(0)]
    #[og::max(4)]
    pub gain: f32,
    /// Start delay from time 0.
    #[og::min(0)]
    #[og::max(30)]
    #[og::unit(s)]
    pub delay: f32,
}
```

<sub>Module `audio` line 819</sub>
