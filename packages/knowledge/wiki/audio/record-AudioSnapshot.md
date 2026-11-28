<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`audio`](../audio.md) · [index](../index.md)

<a id="record-AudioSnapshot"></a>

### `og.AudioSnapshot` (component)

A mixer snapshot (combat, underwater, paused): per-bus volumes and filters the mix blends towards while `active`, and back when not. Each tick og.audio moves `weight` by tickDuration / fade and sends the blend in the stream; bus gains ramp linearly across each tick.

At weight w a bus's gain is multiplied by 1 + w * (volume - 1); its low-pass moves from 20 kHz and its high-pass from 20 Hz to the snapshot's cutoffs, log2-linear in w. Snapshots multiply gains and meet filters (the lowest low-pass and highest high-pass, AudioBusFx's included); they never write og.Audio or og.AudioBusFx.

Token `og.AudioSnapshot`, registered under the schema name `og.AudioSnapshot`; its value type is `AudioSnapshot`.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `active` | `boolean` | `false` | — | — | — | Blends in while true, out while false. |
| `fade` | `number` | `0.5` | 0 … 30 | `s` | tunable | Seconds a full blend in or out takes; 0 is at once. |
| `weight` | `number` | `0` | 0 … 1 | — | read only | How far it is blended in, 0 to 1 (written by og.audio each tick). |
| `volume` | `readonly number[]` | `[]` | — | — | a list of at most 16 `f32` (`List.f32.16`): reads a frozen copy, writes a whole array | Per bus, by index (master, music, sfx, ui, then user buses 4 to 15), the gain it multiplies in at full weight; buses past the list's length keep 1: `{ volume: [1, 0.3] }` turns the music down. |
| `lowpass` | `readonly number[]` | `[]` | — | — | a list of at most 16 `f32` (`List.f32.16`): reads a frozen copy, writes a whole array | Per bus, a low-pass cutoff in Hz at full weight; 0 or past the list's length is none: `{ lowpass: [0, 0, 600] }` muffles sfx (underwater). |
| `highpass` | `readonly number[]` | `[]` | — | — | a list of at most 16 `f32` (`List.f32.16`): reads a frozen copy, writes a whole array | Per bus, a high-pass cutoff in Hz at full weight; 0 or past the list's length is none. |

```rust
/// A mixer snapshot (combat, underwater, paused): per-bus volumes and filters the mix blends towards while `active`, and back when not. Each tick og.audio moves `weight` by tickDuration / fade and sends the blend in the stream; bus gains ramp linearly across each tick.
/// At weight w a bus's gain is multiplied by 1 + w * (volume - 1); its low-pass moves from 20 kHz and its high-pass from 20 Hz to the snapshot's cutoffs, log2-linear in w. Snapshots multiply gains and meet filters (the lowest low-pass and highest high-pass, AudioBusFx's included); they never write og.Audio or og.AudioBusFx.
#[og::component]
pub struct AudioSnapshot {
    /// Blends in while true, out while false.
    pub active: bool,
    /// Seconds a full blend in or out takes; 0 is at once.
    #[og::default(0.5)]
    #[og::min(0)]
    #[og::max(30)]
    #[og::unit(s)]
    #[og::tunable]
    pub fade: f32,
    /// How far it is blended in, 0 to 1 (written by og.audio each tick).
    #[og::min(0)]
    #[og::max(1)]
    #[og::readonly]
    pub weight: f32,
    /// Per bus, by index (master, music, sfx, ui, then user buses 4 to 15), the gain it multiplies in at full weight; buses past the list's length keep 1: `{ volume: [1, 0.3] }` turns the music down.
    pub volume: List<f32, 16>,
    /// Per bus, a low-pass cutoff in Hz at full weight; 0 or past the list's length is none: `{ lowpass: [0, 0, 600] }` muffles sfx (underwater).
    pub lowpass: List<f32, 16>,
    /// Per bus, a high-pass cutoff in Hz at full weight; 0 or past the list's length is none.
    pub highpass: List<f32, 16>,
}
```

<sub>Module `audio` line 492</sub>
