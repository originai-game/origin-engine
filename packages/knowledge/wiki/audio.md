<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

# The `audio` module

Sound: inside the tick, the engine's og.audio system (after the game's systems and physics) turns AudioSource changes into a deterministic, time-stamped command stream; outside the tick the host's mixer renders it (an AudioWorklet on the web, the output device, a capture or a null sink natively).

The stream, not the PCM, is world state: snapshots, restore and the world hash cover it, and nothing a sink does reaches the world. Spatial sound is computed in the tick, from world transforms (og.Transform down og.Parent), so it is in the stream.

- **TypeScript**: functions are the namespace `og.audio`; components, resources and events are tokens on `og`.
- **Publish builds**: kept (members may override).
- **Core** (what most games use): `og.AudioSource`, `SoundDesc`, `og.audio.createSound`; 35 more are advanced (`og api show audio --all`).
- **Index**: [every module](index.md).

```rust
//! Sound: inside the tick, the engine's og.audio system (after the game's systems and physics) turns AudioSource changes into a deterministic, time-stamped command stream; outside the tick the host's mixer renders it (an AudioWorklet on the web, the output device, a capture or a null sink natively).
//! The stream, not the PCM, is world state: snapshots, restore and the world hash cover it, and nothing a sink does reaches the world. Spatial sound is computed in the tick, from world transforms (og.Transform down og.Parent), so it is in the stream.
#![og::module(audio, core(AudioSource, createSound, SoundDesc))]
  // declarations follow, each on its own page
```

<sub>Module `audio` line 1</sub>

## Contents

| Name | Kind | Signature | Summary |
|---|---|---|---|
| [`SOUND_FINISHED`](#const-SOUND_FINISHED) | constant |  | SoundEnded.reason: a one-shot played to its end. |
| [`SOUND_STOPPED`](#const-SOUND_STOPPED) | constant |  | SoundEnded.reason: `playing` was set to false. |
| [`SOUND_REMOVED`](#const-SOUND_REMOVED) | constant |  | SoundEnded.reason: the AudioSource was removed from a living entity. |
| [`SOUND_REPLACED`](#const-SOUND_REPLACED) | constant |  | SoundEnded.reason: `sound` changed while it played. |
| [`SOUND_CULLED`](#const-SOUND_CULLED) | constant |  | SoundEnded.reason: more sources played than Audio.maxVoices and this one stood lowest (priority, then volume, then age). |
| [`SOUND_RETRIGGERED`](#const-SOUND_RETRIGGERED) | constant |  | SoundEnded.reason: AudioSource.retrigger started the sound again from the top; a new voice plays it. |
| [`AudioBus`](audio/type-AudioBus.md) | enum |  | The bus a source plays on; every bus passes through master. |
| [`AudioBus()`](#column-AudioBus) | column kind |  | An AudioBus field: the variant's index. |
| [`PanningModel`](audio/type-PanningModel.md) | enum |  | How an AudioListener places spatial sources between the ears, as Web Audio's PannerNode.panningModel. |
| [`AudioResampler`](audio/type-AudioResampler.md) | enum |  | How the mixer resamples a voice whose pitch or sound rate differs from the output's. |
| [`AudioResampler()`](#column-AudioResampler) | column kind |  | An AudioResampler field: the variant's index. |
| [`PanningModel()`](#column-PanningModel) | column kind |  | A PanningModel field: the variant's index. |
| [`og.AudioSource`](audio/record-AudioSource.md) | component |  | A sound an entity plays. |
| [`og.AudioListener`](audio/record-AudioListener.md) | component |  | Where spatial sources are heard from: the entity's world transform (its og.Transform down og.Parent, so a listener under a camera rig hears from the rig), looking down its -Z with +X to the right (th… |
| [`og.Audio`](audio/record-Audio.md) | resource |  | Bus volumes; master scales every bus. |
| [`og.AudioBusFx`](audio/record-AudioBusFx.md) | component |  | A bus's insert effects: a high- and low-pass (12 dB/octave), a compressor, side-chain ducking by another bus, and a send to the shared reverb, whose return joins master. |
| [`og.AudioBusNode`](audio/record-AudioBusNode.md) | component |  | A user bus of the bus graph: bus `index` (4 to 15) sums the sources whose AudioSource.userBus (or AudioEvent.userBus) names it, runs its og.AudioBusFx (the one whose userBus is the index), and plays … |
| [`og.AudioSnapshot`](audio/record-AudioSnapshot.md) | component |  | A mixer snapshot (combat, underwater, paused): per-bus volumes and filters the mix blends towards while `active`, and back when not. |
| [`AudioEventOrder`](audio/type-AudioEventOrder.md) | enum |  | How a AudioEvent chooses its next sound. |
| [`AudioEventOrder()`](#column-AudioEventOrder) | column kind |  | A AudioEventOrder field: the variant's index. |
| [`og.AudioEvent`](audio/record-AudioEvent.md) | component |  | An audio event: one of a set of sounds played on each trigger, with pitch and volume jitter, a cooldown and a voice limit (footsteps, impacts, gunshots). |
| [`SoundDesc`](audio/type-SoundDesc.md) | desc struct |  | PCM a game made itself (og.audio.createSound): a tone, a procedural effect, a recording it synthesised. |
| [`og.ReverbZone`](audio/record-ReverbZone.md) | component |  | The shared reverb sounds like this room inside the og.Volume on its entity (none: everywhere). |
| [`og.Music`](audio/record-Music.md) | component |  | A musical clock: tempo, metre and where bar 1 starts. |
| [`og.MusicBeat`](audio/record-MusicBeat.md) | event |  | A beat of a Music clock, sent in the tick whose interval holds it (systems read it the tick after). |
| [`og.SoundStarted`](audio/record-SoundStarted.md) | event |  | A source started (systems read it the tick after). |
| [`og.SoundEnded`](audio/record-SoundEnded.md) | event |  | A sound ended, sent in the tick it happens (systems read it the tick after). |
| [`AudioFeedbackDesc`](audio/type-AudioFeedbackDesc.md) | desc struct |  | Presentation-only one-shot parameters. |
| [`og.audio.playFeedback`](audio/fn-playFeedback.md) | function | `(world: World, sound: Sound, desc?: AudioFeedbackDesc): Result<void>` | Play a presentation-only one-shot on the UI bus in this tick (the next tick when called between ticks). |
| [`og.audio.createSound`](audio/fn-createSound.md) | function | `(world: World, desc?: SoundDesc): Result<Sound>` | Make a sound from PCM the game computed: it plays, loops and pitches as a loaded one (AudioSource.sound, AudioEvent.sounds), always resident, stored as 16-bit PCM, and og.load.soundInfo reports it. |
| [`SfxWave`](audio/type-SfxWave.md) | enum |  | Oscillator waveform for procedural SFX synthesis. |
| [`SfxSampleDesc`](audio/type-SfxSampleDesc.md) | desc struct |  | An authored mono PCM source for a synth layer, instead of its oscillator. |
| [`SfxLayerDesc`](audio/type-SfxLayerDesc.md) | desc struct |  | One oscillator or PCM sample layer of a procedural sound effect (og.audio.synth, og.audio.createSynthSound). |
| [`SfxDesc`](audio/type-SfxDesc.md) | desc struct |  | Procedural sound effect synthesis specification: name a built-in `preset` (coin, pickup, powerup, jump, land, footstep, hit, hurt, explosion, laser, whoosh, door, death, click, select, back, error, l… |
| [`SfxSamples`](audio/type-SfxSamples.md) | struct |  | Synthesised PCM audio samples (og.audio.synth), returned as a native Float32Array over binary wire. |
| [`og.audio.synth`](audio/fn-synth.md) | function | `(desc?: SfxDesc): Result<SfxSamples>` | Synthesise a deterministic procedural sound effect into a Float32Array (48 kHz mono PCM), without mutating world state. |
| [`og.audio.createSynthSound`](audio/fn-createSynthSound.md) | function | `(world: World, desc?: SfxDesc): Result<Sound>` | Synthesise a deterministic procedural sound effect and register it directly into the world's sound bank, answering a playable Sound handle. |
| [`og.audio.outputLatency`](audio/fn-outputLatency.md) | function | `(world: World): number` | How long after its world time a sample leaves the speaker, as the host reports it: on the web the AudioContext's baseLatency and outputLatency and the worklet ring's buffer, natively the device's lat… |

## Column kinds

Each is a factory, `AudioBus(value?, options?)`, that makes one field of a component or resource layout.

| Column | Value | Typed array | Stride | Doc |
|---|---|---|---|---|
| <a id="column-AudioBus"></a>`AudioBus` | `AudioBus` | `Uint32Array` | 1 | An AudioBus field: the variant's index. |
| <a id="column-AudioResampler"></a>`AudioResampler` | `AudioResampler` | `Uint32Array` | 1 | An AudioResampler field: the variant's index. |
| <a id="column-PanningModel"></a>`PanningModel` | `PanningModel` | `Uint32Array` | 1 | A PanningModel field: the variant's index. |
| <a id="column-AudioEventOrder"></a>`AudioEventOrder` | `AudioEventOrder` | `Uint32Array` | 1 | A AudioEventOrder field: the variant's index. |

```rust
/// An AudioBus field: the variant's index.
#[og::column(array = Uint32Array, stride = 1, value = AudioBus)]
pub struct AudioBus;
```

<sub>Module `audio` line 35</sub>

```rust
/// An AudioResampler field: the variant's index.
#[og::column(array = Uint32Array, stride = 1, value = AudioResampler)]
pub struct AudioResampler;
```

<sub>Module `audio` line 55</sub>

```rust
/// A PanningModel field: the variant's index.
#[og::column(array = Uint32Array, stride = 1, value = PanningModel)]
pub struct PanningModel;
```

<sub>Module `audio` line 59</sub>

```rust
/// A AudioEventOrder field: the variant's index.
#[og::column(array = Uint32Array, stride = 1, value = AudioEventOrder)]
pub struct AudioEventOrder;
```

<sub>Module `audio` line 528</sub>

## Constants

| Constant | Type | Value | Doc |
|---|---|---|---|
| <a id="const-SOUND_FINISHED"></a>`SOUND_FINISHED` | `number` | `0` | SoundEnded.reason: a one-shot played to its end. |
| <a id="const-SOUND_STOPPED"></a>`SOUND_STOPPED` | `number` | `1` | SoundEnded.reason: `playing` was set to false. |
| <a id="const-SOUND_REMOVED"></a>`SOUND_REMOVED` | `number` | `2` | SoundEnded.reason: the AudioSource was removed from a living entity. |
| <a id="const-SOUND_REPLACED"></a>`SOUND_REPLACED` | `number` | `3` | SoundEnded.reason: `sound` changed while it played. |
| <a id="const-SOUND_CULLED"></a>`SOUND_CULLED` | `number` | `4` | SoundEnded.reason: more sources played than Audio.maxVoices and this one stood lowest (priority, then volume, then age). |
| <a id="const-SOUND_RETRIGGERED"></a>`SOUND_RETRIGGERED` | `number` | `5` | SoundEnded.reason: AudioSource.retrigger started the sound again from the top; a new voice plays it. |

```rust
/// SoundEnded.reason: a one-shot played to its end.
pub const SOUND_FINISHED: u32 = 0;
```

<sub>Module `audio` line 5</sub>

```rust
/// SoundEnded.reason: `playing` was set to false.
pub const SOUND_STOPPED: u32 = 1;
```

<sub>Module `audio` line 8</sub>

```rust
/// SoundEnded.reason: the AudioSource was removed from a living entity.
pub const SOUND_REMOVED: u32 = 2;
```

<sub>Module `audio` line 11</sub>

```rust
/// SoundEnded.reason: `sound` changed while it played.
pub const SOUND_REPLACED: u32 = 3;
```

<sub>Module `audio` line 14</sub>

```rust
/// SoundEnded.reason: more sources played than Audio.maxVoices and this one stood lowest (priority, then volume, then age).
pub const SOUND_CULLED: u32 = 4;
```

<sub>Module `audio` line 17</sub>

```rust
/// SoundEnded.reason: AudioSource.retrigger started the sound again from the top; a new voice plays it.
pub const SOUND_RETRIGGERED: u32 = 5;
```

<sub>Module `audio` line 20</sub>
