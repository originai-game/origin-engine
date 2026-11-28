<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`audio`](../audio.md) · [index](../index.md)

<a id="record-Audio"></a>

### `og.Audio` (resource)

Bus volumes; master scales every bus. A change ramps over 256 frames in the mixer.

Token `og.Audio`, registered under the schema name `og.Audio`; its value type is `Audio`.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `master` | `number` | `1` | 0 … 2 | — | tunable | Gain of the master bus, applied to every sound. |
| `music` | `number` | `1` | 0 … 2 | — | tunable | Gain of the music bus. |
| `sfx` | `number` | `1` | 0 … 2 | — | tunable | Gain of the sfx bus. |
| `ui` | `number` | `1` | 0 … 2 | — | tunable | Gain of the ui bus. |
| `maxVoices` | `number` | `32` | 1 … 256 | — | — | The most sources that play at once; past it the lowest AudioSource.priority is stopped (SoundEnded reason SOUND_CULLED). |
| `occlusionGain` | `number` | `0.35` | 0 … 1 | — | tunable | The gain of an occluded source (AudioSource.occlude). |
| `occlusionCutoff` | `number` | `900` | 20 … 20000 | `hz` | tunable | The low-pass cutoff of an occluded source. |
| `reverbRoom` | `number` | `0.6` | 0 … 1 | — | tunable | The shared reverb's room size (the AudioBusFx.reverb sends feed it). |
| `reverbDamping` | `number` | `0.4` | 0 … 1 | — | tunable | The shared reverb's damping of high frequencies. |
| `outputLatency` | `number` | `0` | ≥ 0 | `s` | read only | Seconds from a sample's world time to the speaker, as the host reports it (og.audio.outputLatency). |
| `speedOfSound` | `number` | `343.3` | 1 … 10000 | `mps` | tunable | The speed of sound Doppler shifts are computed against (AudioSource.dopplerFactor). |
| `resampler` | `AudioResampler` | `"sinc"` | — | — | — | How voices are resampled: sinc (the default) or linear, the mix before round 4, for a game that relies on its exact output. A sound at the output's rate played at pitch 1 is its own samples either way. |

```rust
/// Bus volumes; master scales every bus. A change ramps over 256 frames in the mixer.
#[og::resource]
pub struct Audio {
    /// Gain of the master bus, applied to every sound.
    #[og::default(1)]
    #[og::min(0)]
    #[og::max(2)]
    #[og::tunable]
    pub master: f32,
    /// Gain of the music bus.
    #[og::default(1)]
    #[og::min(0)]
    #[og::max(2)]
    #[og::tunable]
    pub music: f32,
    /// Gain of the sfx bus.
    #[og::default(1)]
    #[og::min(0)]
    #[og::max(2)]
    #[og::tunable]
    pub sfx: f32,
    /// Gain of the ui bus.
    #[og::default(1)]
    #[og::min(0)]
    #[og::max(2)]
    #[og::tunable]
    pub ui: f32,
    /// The most sources that play at once; past it the lowest AudioSource.priority is stopped (SoundEnded reason SOUND_CULLED).
    #[og::default(32)]
    #[og::min(1)]
    #[og::max(256)]
    pub maxVoices: u32,
    /// The gain of an occluded source (AudioSource.occlude).
    #[og::default(0.35)]
    #[og::min(0)]
    #[og::max(1)]
    #[og::tunable]
    pub occlusionGain: f32,
    /// The low-pass cutoff of an occluded source.
    #[og::default(900)]
    #[og::min(20)]
    #[og::max(20000)]
    #[og::unit(hz)]
    #[og::tunable]
    pub occlusionCutoff: f32,
    /// The shared reverb's room size (the AudioBusFx.reverb sends feed it).
    #[og::default(0.6)]
    #[og::min(0)]
    #[og::max(1)]
    #[og::tunable]
    pub reverbRoom: f32,
    /// The shared reverb's damping of high frequencies.
    #[og::default(0.4)]
    #[og::min(0)]
    #[og::max(1)]
    #[og::tunable]
    pub reverbDamping: f32,
    /// Seconds from a sample's world time to the speaker, as the host reports it (og.audio.outputLatency).
    #[og::min(0)]
    #[og::unit(s)]
    #[og::readonly]
    pub outputLatency: f64,
    /// The speed of sound Doppler shifts are computed against (AudioSource.dopplerFactor).
    #[og::default(343.3)]
    #[og::min(1)]
    #[og::max(10000)]
    #[og::unit(mps)]
    #[og::tunable]
    pub speedOfSound: f32,
    /// How voices are resampled: sinc (the default) or linear, the mix before round 4, for a game that relies on its exact output. A sound at the output's rate played at pitch 1 is its own samples either way.
    #[og::default(sinc)]
    pub resampler: AudioResampler,
}
```

<sub>Module `audio` line 217</sub>
