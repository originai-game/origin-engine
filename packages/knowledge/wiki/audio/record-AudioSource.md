<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`audio`](../audio.md) · [index](../index.md)

<a id="record-AudioSource"></a>

### `og.AudioSource` (component)

A sound an entity plays. Level-triggered: while `playing` is true it plays (inserting a source plays it), setting it false stops it, and a one-shot that reaches its end sets it back to false and sends og.SoundEnded.

A one-shot of F frames at rate R and pitch p started in tick S ends in tick S + ceil(F * tickRate / (R * p)) - 1. A despawned entity's voice is silenced without an event.

Also known as: sound emitter, AudioSource, AudioStreamPlayer, play a sound

Token `og.AudioSource`, registered under the schema name `og.AudioSource`; its value type is `AudioSource`.

#### Sound

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `sound` | `Sound` | `0` | — | — | — | The sound, from og.load.sound; 0 plays nothing. A handle not yet loaded waits and starts on the first tick it is there. |
| `bus` | `AudioBus` | `"sfx"` | — | — | — | The bus it plays on. |
| `volume` | `number` | `1` | 0 … 4 | — | tunable | Linear gain. |
| `playbackRate` | `number` | `1` | 0.0625 … 16 | — | tunable | Playback rate: 2 is an octave up and half as long. |
| `pan` | `number` | `0` | -1 … 1 | — | tunable | Stereo position of a non-spatial source, -1 left to 1 right. |
| `loop` | `boolean` | `false` | — | — | — | Loop between loopStart and loopEnd, seamlessly. |
| `loopStart` | `number` | `0` | ≥ 0 | `s` | — | Where a loop restarts. |
| `loopEnd` | `number` | `0` | ≥ 0 | `s` | — | Where a loop wraps; 0 is the sound's end. |

#### Distance

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `spatial` | `boolean` | `false` | — | — | — | Attenuate and pan by the entity's world transform (its og.Transform down og.Parent) relative to the listener. |
| `refDistance` | `number` | `1` | ≥ 0 | `m` | tunable | Full volume up to this distance, as Web Audio's PannerNode.refDistance. |
| `maxDistance` | `number` | `100` | ≥ 0 | `m` | tunable | No quieter past this distance, as Web Audio's PannerNode.maxDistance. |
| `rolloffFactor` | `number` | `1` | ≥ 0 | — | tunable | How fast volume falls with distance, in Web Audio's inverse model: ref / (ref + rolloff * (clamp(d, ref, max) - ref)). |

#### Playing and priority

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `playing` | `boolean` | `true` | — | — | — | Plays while true; the engine sets it false when a one-shot ends. |
| `priority` | `number` | `128` | 0 … 255 | — | — | When more than Audio.maxVoices would play, the lowest priority is stopped first (then the quietest, then the oldest), with SoundEnded reason SOUND_CULLED. |

#### Filters

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `lowpass` | `number` | `0` | 0 … 20000 | `hz` | tunable | A low-pass filter on this source, its cutoff; 0 is off. |
| `occlude` | `boolean` | `false` | — | — | — | A spatial source behind a collider (a physics ray to the listener) plays at Audio.occlusionGain through a low-pass at Audio.occlusionCutoff. |
| `distanceCutoff` | `number` | `0` | 0 … 20000 | `hz` | tunable | A spatial source's low-pass by distance: the cutoff at maxDistance, from 20 kHz at refDistance (log-linear between); 0 is off. |

#### Timing

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `startAt` | `number` | `0` | ≥ 0 | `s` | — | Starts at this world time (seconds since tick 0), to the sample, even inside a tick; 0 or a time past starts at once. Music.nextBar and Music.nextBeat give musical times. |
| `startOffset` | `number` | `0` | ≥ 0 | `s` | — | Where in the sound it starts, in seconds of the sound: started at startAt (or at once) from this far in, to the sample and at full gain, so a resumed phrase continues instead of restarting. Past a one-shot's end it plays nothing; a loop wraps into its region. |
| `fade` | `number` | `0` | 0 … 30 | `s` | tunable | Starts, stops and volume changes ramp over this long: a crossfade is one source stopped and another started with the same fade; 0 is 5 ms. |

#### Doppler and cone

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `dopplerFactor` | `number` | `1` | 0 … 10 | — | tunable | Doppler: how much the source's and listener's tick velocities along the line between them shift a spatial source's pitch: times (c - DF * vListener) / (c - DF * vSource), c Audio.speedOfSound, DF this times AudioListener.dopplerFactor (OpenAL's). 1 is physical, 0 off; DF * v is held within c/2. |
| `innerAngle` | `number` | `3.1415927` | 0 … 3.1416 | `rad` | tunable | Directivity: a spatial source plays at full volume while the listener is within this half-angle of the source's +Z, as SpotLight.angle counts a cone; pi with outerAngle pi is omnidirectional. Half of Web Audio's and three.js PositionalAudio's coneInnerAngle, in radians. |
| `outerAngle` | `number` | `3.1415927` | 0 … 3.1416 | `rad` | tunable | Past this half-angle from the source's +Z it plays at outerGain; between innerAngle and this the gain falls linearly with the angle. |
| `outerGain` | `number` | `0` | 0 … 1 | — | tunable | The gain outside outerAngle. |

#### Voice and routing

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `virtualize` | `boolean` | `false` | — | — | — | Past Audio.maxVoices it goes virtual instead of being culled: silent, its playhead running on (a one-shot still ends on its tick), and heard again from where it would be, fading in, once it stands within the cap. Without it the source is culled (SOUND_CULLED, playing false). |
| `retrigger` | `boolean` | `false` | — | — | — | Set true to start the sound again from the top (its startOffset, its startAt) this tick, playing or not, without a level change on `playing`: the voice playing ends (SOUND_RETRIGGERED) and a new one starts in the same tick. The engine sets it back to false and `playing` true. |
| `userBus` | `number` | `0` | 0 … 15 | — | — | A user bus of the bus graph (4 to 15, declared by an og.AudioBusNode) it plays into instead of `bus`; 0, or an index no node declares, plays on `bus`. |

```rust
/// A sound an entity plays. Level-triggered: while `playing` is true it plays (inserting a source plays it), setting it false stops it, and a one-shot that reaches its end sets it back to false and sends og.SoundEnded.
/// A one-shot of F frames at rate R and pitch p started in tick S ends in tick S + ceil(F * tickRate / (R * p)) - 1. A despawned entity's voice is silenced without an event.
#[og::aliases("sound emitter, AudioSource, AudioStreamPlayer, play a sound")]
#[og::component]
pub struct AudioSource {
    #[og::group("Sound")]
    /// The sound, from og.load.sound; 0 plays nothing. A handle not yet loaded waits and starts on the first tick it is there.
    pub sound: Sound,
    /// The bus it plays on.
    #[og::default(sfx)]
    pub bus: AudioBus,
    /// Linear gain.
    #[og::default(1)]
    #[og::min(0)]
    #[og::max(4)]
    #[og::tunable]
    pub volume: f32,
    /// Playback rate: 2 is an octave up and half as long.
    #[og::default(1)]
    #[og::min(0.0625)]
    #[og::max(16)]
    #[og::tunable]
    pub playbackRate: f32,
    /// Stereo position of a non-spatial source, -1 left to 1 right.
    #[og::min(-1)]
    #[og::max(1)]
    #[og::tunable]
    pub pan: f32,
    /// Loop between loopStart and loopEnd, seamlessly.
    pub r#loop: bool,
    /// Where a loop restarts.
    #[og::min(0)]
    #[og::unit(s)]
    pub loopStart: f32,
    /// Where a loop wraps; 0 is the sound's end.
    #[og::min(0)]
    #[og::unit(s)]
    pub loopEnd: f32,
    #[og::group("Distance")]
    /// Attenuate and pan by the entity's world transform (its og.Transform down og.Parent) relative to the listener.
    pub spatial: bool,
    /// Full volume up to this distance, as Web Audio's PannerNode.refDistance.
    #[og::default(1)]
    #[og::min(0)]
    #[og::unit(m)]
    #[og::tunable]
    pub refDistance: f32,
    /// No quieter past this distance, as Web Audio's PannerNode.maxDistance.
    #[og::default(100)]
    #[og::min(0)]
    #[og::unit(m)]
    #[og::tunable]
    pub maxDistance: f32,
    /// How fast volume falls with distance, in Web Audio's inverse model: ref / (ref + rolloff * (clamp(d, ref, max) - ref)).
    #[og::default(1)]
    #[og::min(0)]
    #[og::tunable]
    pub rolloffFactor: f32,
    #[og::group("Playing and priority")]
    /// Plays while true; the engine sets it false when a one-shot ends.
    #[og::default(true)]
    pub playing: bool,
    /// When more than Audio.maxVoices would play, the lowest priority is stopped first (then the quietest, then the oldest), with SoundEnded reason SOUND_CULLED.
    #[og::default(128)]
    #[og::min(0)]
    #[og::max(255)]
    pub priority: u32,
    #[og::group("Filters")]
    /// A low-pass filter on this source, its cutoff; 0 is off.
    #[og::min(0)]
    #[og::max(20000)]
    #[og::unit(hz)]
    #[og::tunable]
    pub lowpass: f32,
    /// A spatial source behind a collider (a physics ray to the listener) plays at Audio.occlusionGain through a low-pass at Audio.occlusionCutoff.
    pub occlude: bool,
    /// A spatial source's low-pass by distance: the cutoff at maxDistance, from 20 kHz at refDistance (log-linear between); 0 is off.
    #[og::min(0)]
    #[og::max(20000)]
    #[og::unit(hz)]
    #[og::tunable]
    pub distanceCutoff: f32,
    #[og::group("Timing")]
    /// Starts at this world time (seconds since tick 0), to the sample, even inside a tick; 0 or a time past starts at once. Music.nextBar and Music.nextBeat give musical times.
    #[og::min(0)]
    #[og::unit(s)]
    pub startAt: f64,
    /// Where in the sound it starts, in seconds of the sound: started at startAt (or at once) from this far in, to the sample and at full gain, so a resumed phrase continues instead of restarting. Past a one-shot's end it plays nothing; a loop wraps into its region.
    #[og::min(0)]
    #[og::unit(s)]
    pub startOffset: f64,
    /// Starts, stops and volume changes ramp over this long: a crossfade is one source stopped and another started with the same fade; 0 is 5 ms.
    #[og::min(0)]
    #[og::max(30)]
    #[og::unit(s)]
    #[og::tunable]
    pub fade: f32,
    #[og::group("Doppler and cone")]
    /// Doppler: how much the source's and listener's tick velocities along the line between them shift a spatial source's pitch: times (c - DF * vListener) / (c - DF * vSource), c Audio.speedOfSound, DF this times AudioListener.dopplerFactor (OpenAL's). 1 is physical, 0 off; DF * v is held within c/2.
    #[og::default(1)]
    #[og::min(0)]
    #[og::max(10)]
    #[og::tunable]
    pub dopplerFactor: f32,
    /// Directivity: a spatial source plays at full volume while the listener is within this half-angle of the source's +Z, as SpotLight.angle counts a cone; pi with outerAngle pi is omnidirectional. Half of Web Audio's and three.js PositionalAudio's coneInnerAngle, in radians.
    #[og::default(3.1415927)]
    #[og::min(0)]
    #[og::max(3.1416)]
    #[og::unit(rad)]
    #[og::tunable]
    pub innerAngle: f32,
    /// Past this half-angle from the source's +Z it plays at outerGain; between innerAngle and this the gain falls linearly with the angle.
    #[og::default(3.1415927)]
    #[og::min(0)]
    #[og::max(3.1416)]
    #[og::unit(rad)]
    #[og::tunable]
    pub outerAngle: f32,
    /// The gain outside outerAngle.
    #[og::min(0)]
    #[og::max(1)]
    #[og::tunable]
    pub outerGain: f32,
    #[og::group("Voice and routing")]
    /// Past Audio.maxVoices it goes virtual instead of being culled: silent, its playhead running on (a one-shot still ends on its tick), and heard again from where it would be, fading in, once it stands within the cap. Without it the source is culled (SOUND_CULLED, playing false).
    pub virtualize: bool,
    /// Set true to start the sound again from the top (its startOffset, its startAt) this tick, playing or not, without a level change on `playing`: the voice playing ends (SOUND_RETRIGGERED) and a new one starts in the same tick. The engine sets it back to false and `playing` true.
    pub retrigger: bool,
    /// A user bus of the bus graph (4 to 15, declared by an og.AudioBusNode) it plays into instead of `bus`; 0, or an index no node declares, plays on `bus`.
    #[og::min(0)]
    #[og::max(15)]
    pub userBus: u32,
}
```

<sub>Module `audio` line 63</sub>
