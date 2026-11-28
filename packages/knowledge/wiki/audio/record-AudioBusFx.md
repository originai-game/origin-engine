<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`audio`](../audio.md) · [index](../index.md)

<a id="record-AudioBusFx"></a>

### `og.AudioBusFx` (component)

A bus's insert effects: a high- and low-pass (12 dB/octave), a compressor, side-chain ducking by another bus, and a send to the shared reverb, whose return joins master. One entity per bus (the first in query order counts); without one a bus passes straight through.

Changes reach the mixer through the command stream, so they are deterministic and in the world hash; the PCM is the mixer's.

Also known as: ducking, side-chain, compressor, low-pass, mixer effects, Unity AudioMixer, Godot AudioEffect

Token `og.AudioBusFx`, registered under the schema name `og.AudioBusFx`; its value type is `AudioBusFx`.

#### Bus

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `bus` | `AudioBus` | `"music"` | — | — | — | The bus these effects are on. |

#### Filters and reverb send

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `lowpass` | `number` | `0` | 0 … 20000 | `hz` | tunable | Low-pass cutoff; 0 is off. |
| `highpass` | `number` | `0` | 0 … 20000 | `hz` | tunable | High-pass cutoff; 0 is off. |
| `reverb` | `number` | `0` | 0 … 1 | — | tunable | How much of the bus goes to the reverb. |

#### Compressor

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `threshold` | `number` | `0` | -60 … 0 | `db` | tunable | The compressor's threshold; 0 dB is off. |
| `ratio` | `number` | `4` | 1 … 30 | — | tunable | The compressor's ratio: dB in over the threshold per dB out. |
| `attack` | `number` | `0.005` | 0 … 1 | `s` | tunable | The compressor's attack. |
| `release` | `number` | `0.15` | 0 … 3 | `s` | tunable | The compressor's release. |
| `makeup` | `number` | `0` | -24 … 24 | `db` | tunable | Gain after the compressor. |

#### Ducking

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `duck` | `boolean` | `false` | — | — | — | Turns this bus down while duckBus is loud: music under effects or dialogue. |
| `duckBus` | `AudioBus` | `"sfx"` | — | — | — | The bus that ducks this one. |
| `duckDepth` | `number` | `9` | 0 … 60 | `db` | tunable | How far it is turned down. |
| `duckThreshold` | `number` | `-36` | -80 … 0 | `db` | tunable | How loud the key bus must be. |
| `duckAttack` | `number` | `0.02` | 0 … 2 | `s` | tunable | How fast it goes down. |
| `duckRelease` | `number` | `0.4` | 0 … 5 | `s` | tunable | How fast it comes back. |

#### Routing

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `userBus` | `number` | `0` | 0 … 15 | — | — | A user bus (4 to 15, an og.AudioBusNode) these effects are on instead of `bus`; 0 uses `bus`. |

#### Equaliser

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `eqLow` | `number` | `0` | -24 … 24 | `db` | tunable | The equaliser's low shelf (RBJ, 12 dB/octave): its gain below eqLowFreq; 0 dB is flat. |
| `eqLowFreq` | `number` | `200` | 20 … 2000 | `hz` | tunable | The low shelf's corner frequency. |
| `eqMid` | `number` | `0` | -24 … 24 | `db` | tunable | The equaliser's mid band (a peak, or a notch below 0 dB): its gain at eqMidFreq; 0 dB is flat. |
| `eqMidFreq` | `number` | `1000` | 40 … 16000 | `hz` | tunable | The mid band's centre frequency. |
| `eqMidQ` | `number` | `0.7` | 0.1 … 10 | — | tunable | The mid band's Q: higher is narrower. |
| `eqHigh` | `number` | `0` | -24 … 24 | `db` | tunable | The equaliser's high shelf: its gain above eqHighFreq; 0 dB is flat. |
| `eqHighFreq` | `number` | `5000` | 1000 … 20000 | `hz` | tunable | The high shelf's corner frequency. |

#### Delay

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `delay` | `number` | `0` | 0 … 2 | `s` | tunable | An echo after the compressor: the delay's time, to the sample; 0 is off. |
| `delayFeedback` | `number` | `0.35` | 0 … 0.95 | — | tunable | How much of each echo feeds the next. |
| `delayMix` | `number` | `0.35` | 0 … 1 | — | tunable | How loud the echoes are, added to the dry bus. |

#### Distortion

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `distortion` | `number` | `0` | 0 … 1 | — | tunable | A tanh waveshaper after the equaliser: its drive, 0 (off) to 1 (heavy: 20x into the curve), scaled so a full-scale input stays at full scale. |
| `distortionMix` | `number` | `1` | 0 … 1 | — | tunable | How much of the distorted signal replaces the clean one. |

```rust
/// A bus's insert effects: a high- and low-pass (12 dB/octave), a compressor, side-chain ducking by another bus, and a send to the shared reverb, whose return joins master. One entity per bus (the first in query order counts); without one a bus passes straight through.
/// Changes reach the mixer through the command stream, so they are deterministic and in the world hash; the PCM is the mixer's.
#[og::aliases(
    "ducking, side-chain, compressor, low-pass, mixer effects, Unity AudioMixer, Godot AudioEffect"
)]
#[og::component]
pub struct AudioBusFx {
    #[og::group("Bus")]
    /// The bus these effects are on.
    #[og::default(music)]
    pub bus: AudioBus,
    #[og::group("Filters and reverb send")]
    /// Low-pass cutoff; 0 is off.
    #[og::min(0)]
    #[og::max(20000)]
    #[og::unit(hz)]
    #[og::tunable]
    pub lowpass: f32,
    /// High-pass cutoff; 0 is off.
    #[og::min(0)]
    #[og::max(20000)]
    #[og::unit(hz)]
    #[og::tunable]
    pub highpass: f32,
    /// How much of the bus goes to the reverb.
    #[og::min(0)]
    #[og::max(1)]
    #[og::tunable]
    pub reverb: f32,
    #[og::group("Compressor")]
    /// The compressor's threshold; 0 dB is off.
    #[og::min(-60)]
    #[og::max(0)]
    #[og::unit(db)]
    #[og::tunable]
    pub threshold: f32,
    /// The compressor's ratio: dB in over the threshold per dB out.
    #[og::default(4)]
    #[og::min(1)]
    #[og::max(30)]
    #[og::tunable]
    pub ratio: f32,
    /// The compressor's attack.
    #[og::default(0.005)]
    #[og::min(0)]
    #[og::max(1)]
    #[og::unit(s)]
    #[og::tunable]
    pub attack: f32,
    /// The compressor's release.
    #[og::default(0.15)]
    #[og::min(0)]
    #[og::max(3)]
    #[og::unit(s)]
    #[og::tunable]
    pub release: f32,
    /// Gain after the compressor.
    #[og::min(-24)]
    #[og::max(24)]
    #[og::unit(db)]
    #[og::tunable]
    pub makeup: f32,
    #[og::group("Ducking")]
    /// Turns this bus down while duckBus is loud: music under effects or dialogue.
    pub duck: bool,
    /// The bus that ducks this one.
    #[og::default(sfx)]
    pub duckBus: AudioBus,
    /// How far it is turned down.
    #[og::default(9)]
    #[og::min(0)]
    #[og::max(60)]
    #[og::unit(db)]
    #[og::tunable]
    pub duckDepth: f32,
    /// How loud the key bus must be.
    #[og::default(-36)]
    #[og::min(-80)]
    #[og::max(0)]
    #[og::unit(db)]
    #[og::tunable]
    pub duckThreshold: f32,
    /// How fast it goes down.
    #[og::default(0.02)]
    #[og::min(0)]
    #[og::max(2)]
    #[og::unit(s)]
    #[og::tunable]
    pub duckAttack: f32,
    /// How fast it comes back.
    #[og::default(0.4)]
    #[og::min(0)]
    #[og::max(5)]
    #[og::unit(s)]
    #[og::tunable]
    pub duckRelease: f32,
    #[og::group("Routing")]
    /// A user bus (4 to 15, an og.AudioBusNode) these effects are on instead of `bus`; 0 uses `bus`.
    #[og::min(0)]
    #[og::max(15)]
    pub userBus: u32,
    #[og::group("Equaliser")]
    /// The equaliser's low shelf (RBJ, 12 dB/octave): its gain below eqLowFreq; 0 dB is flat.
    #[og::min(-24)]
    #[og::max(24)]
    #[og::unit(db)]
    #[og::tunable]
    pub eqLow: f32,
    /// The low shelf's corner frequency.
    #[og::default(200)]
    #[og::min(20)]
    #[og::max(2000)]
    #[og::unit(hz)]
    #[og::tunable]
    pub eqLowFreq: f32,
    /// The equaliser's mid band (a peak, or a notch below 0 dB): its gain at eqMidFreq; 0 dB is flat.
    #[og::min(-24)]
    #[og::max(24)]
    #[og::unit(db)]
    #[og::tunable]
    pub eqMid: f32,
    /// The mid band's centre frequency.
    #[og::default(1000)]
    #[og::min(40)]
    #[og::max(16000)]
    #[og::unit(hz)]
    #[og::tunable]
    pub eqMidFreq: f32,
    /// The mid band's Q: higher is narrower.
    #[og::default(0.7)]
    #[og::min(0.1)]
    #[og::max(10)]
    #[og::tunable]
    pub eqMidQ: f32,
    /// The equaliser's high shelf: its gain above eqHighFreq; 0 dB is flat.
    #[og::min(-24)]
    #[og::max(24)]
    #[og::unit(db)]
    #[og::tunable]
    pub eqHigh: f32,
    /// The high shelf's corner frequency.
    #[og::default(5000)]
    #[og::min(1000)]
    #[og::max(20000)]
    #[og::unit(hz)]
    #[og::tunable]
    pub eqHighFreq: f32,
    #[og::group("Delay")]
    /// An echo after the compressor: the delay's time, to the sample; 0 is off.
    #[og::min(0)]
    #[og::max(2)]
    #[og::unit(s)]
    #[og::tunable]
    pub delay: f32,
    /// How much of each echo feeds the next.
    #[og::default(0.35)]
    #[og::min(0)]
    #[og::max(0.95)]
    #[og::tunable]
    pub delayFeedback: f32,
    /// How loud the echoes are, added to the dry bus.
    #[og::default(0.35)]
    #[og::min(0)]
    #[og::max(1)]
    #[og::tunable]
    pub delayMix: f32,
    #[og::group("Distortion")]
    /// A tanh waveshaper after the equaliser: its drive, 0 (off) to 1 (heavy: 20x into the curve), scaled so a full-scale input stays at full scale.
    #[og::min(0)]
    #[og::max(1)]
    #[og::tunable]
    pub distortion: f32,
    /// How much of the distorted signal replaces the clean one.
    #[og::default(1)]
    #[og::min(0)]
    #[og::max(1)]
    #[og::tunable]
    pub distortionMix: f32,
}
```

<sub>Module `audio` line 291</sub>
