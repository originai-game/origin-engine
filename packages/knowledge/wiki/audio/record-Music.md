<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`audio`](../audio.md) · [index](../index.md)

<a id="record-Music"></a>

### `og.Music` (component)

A musical clock: tempo, metre and where bar 1 starts. The og.music system (before og.audio) writes the bar and beat and the times of the next beat and bar line every tick, and sends MusicBeat for every beat; an AudioSource whose startAt is nextBar starts on the bar line to the sample, so stems started together stay in step and a stinger lands on the downbeat.

Token `og.Music`, registered under the schema name `og.Music`; its value type is `Music`.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `bpm` | `number` | `120` | 20 … 400 | `bpm` | tunable | Beats per minute. |
| `beatsPerBar` | `number` | `4` | 1 … 16 | — | — | Beats per bar. |
| `start` | `number` | `0` | — | `s` | — | The world time of bar 1's first beat. Can be negative when starting partway through a song. |
| `bar` | `number` | `0` | — | — | read only | The bar the next tick starts in, from 1 (0 before start; written by og.music). |
| `beat` | `number` | `0` | — | — | read only | The beat in that bar, from 1 (written by og.music). |
| `nextBeat` | `number` | `0` | — | `s` | read only | The world time of the next beat from the next tick on (written by og.music). |
| `nextBar` | `number` | `0` | — | `s` | read only | The world time of the next bar line from the next tick on (written by og.music). |

```rust
/// A musical clock: tempo, metre and where bar 1 starts. The og.music system (before og.audio) writes the bar and beat and the times of the next beat and bar line every tick, and sends MusicBeat for every beat; an AudioSource whose startAt is nextBar starts on the bar line to the sample, so stems started together stay in step and a stinger lands on the downbeat.
#[og::component]
pub struct Music {
    /// Beats per minute.
    #[og::default(120)]
    #[og::min(20)]
    #[og::max(400)]
    #[og::unit(bpm)]
    #[og::tunable]
    pub bpm: f32,
    /// Beats per bar.
    #[og::default(4)]
    #[og::min(1)]
    #[og::max(16)]
    pub beatsPerBar: u32,
    /// The world time of bar 1's first beat. Can be negative when starting partway through a song.
    #[og::unit(s)]
    pub start: f64,
    /// The bar the next tick starts in, from 1 (0 before start; written by og.music).
    #[og::readonly]
    pub bar: u32,
    /// The beat in that bar, from 1 (written by og.music).
    #[og::readonly]
    pub beat: u32,
    /// The world time of the next beat from the next tick on (written by og.music).
    #[og::unit(s)]
    #[og::readonly]
    pub nextBeat: f64,
    /// The world time of the next bar line from the next tick on (written by og.music).
    #[og::unit(s)]
    #[og::readonly]
    pub nextBar: f64,
}
```

<sub>Module `audio` line 681</sub>
