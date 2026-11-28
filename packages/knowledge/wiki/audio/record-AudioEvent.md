<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`audio`](../audio.md) · [index](../index.md)

<a id="record-AudioEvent"></a>

### `og.AudioEvent` (component)

An audio event: one of a set of sounds played on each trigger, with pitch and volume jitter, a cooldown and a voice limit (footsteps, impacts, gunshots). Set `trigger` to play it.

The og.audioEvents system (before og.audio) picks the sound and the jitter from the engine's own random stream (og.Rng's seed forked with the label og.audio, kept in the world), so the same seed and triggers play the same sounds on every host and replay. Each play spawns a voice entity, an og.AudioSource parented to this one, despawned when it ends; only `played`, `last`, `index`, `bag` and `voices` feed back.

Token `og.AudioEvent`, registered under the schema name `og.AudioEvent`; its value type is `AudioEvent`.

#### Sounds

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `sounds` | `readonly Sound[]` | `[]` | — | — | a list of at most 8 `Sound` (`List.Sound.8`): reads a frozen copy, writes a whole array | The variations (og.load.sound or og.audio.createSound); 0s are skipped. |
| `weights` | `readonly number[]` | `[]` | — | — | a list of at most 8 `f32` (`List.f32.8`): reads a frozen copy, writes a whole array | Weights of a random pick, by position in `sounds`; past the list's length 1. |
| `order` | `AudioEventOrder` | `"random"` | — | — | — | How the next sound is chosen. |

#### Level and pitch

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `volume` | `number` | `1` | 0 … 4 | — | tunable | Linear gain. |
| `volumeJitter` | `number` | `0` | 0 … 24 | `db` | tunable | Each play's volume varies uniformly by up to this many dB either way. |
| `playbackRate` | `number` | `1` | 0.0625 … 16 | — | tunable | Playback rate. |
| `pitchJitter` | `number` | `0` | 0 … 24 | — | tunable | Each play's pitch varies uniformly by up to this many semitones either way. |

#### Limits

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `cooldown` | `number` | `0` | 0 … 60 | `s` | tunable | A trigger sooner than this after the last play is ignored (and still reset). |
| `maxVoices` | `number` | `0` | 0 … 64 | — | — | The most voices of this event at once; 0 is no limit. |
| `steal` | `boolean` | `true` | — | — | — | At maxVoices, the oldest voice is stopped (SOUND_STOPPED) for the new one; false ignores the trigger instead. |

#### Voices

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `bus` | `AudioBus` | `"sfx"` | — | — | — | The bus its voices play on. |
| `userBus` | `number` | `0` | 0 … 15 | — | — | A user bus its voices play into instead (AudioSource.userBus). |
| `spatial` | `boolean` | `false` | — | — | — | Its voices are spatial, heard at this entity's world transform. |
| `refDistance` | `number` | `1` | ≥ 0 | `m` | tunable | AudioSource.refDistance of its voices. |
| `maxDistance` | `number` | `100` | ≥ 0 | `m` | tunable | AudioSource.maxDistance of its voices. |
| `priority` | `number` | `128` | 0 … 255 | — | — | AudioSource.priority of its voices. |

#### Trigger

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `trigger` | `boolean` | `false` | — | — | — | Set true to play it this tick; the engine sets it back to false. |

#### State

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `played` | `number` | `0` | — | — | read only | Plays so far (written by og.audioEvents). |
| `last` | `number` | `0` | — | `s` | read only | The world time of the last play (written by og.audioEvents). |
| `index` | `number` | `0` | — | — | read only | The position in `sounds` played last (written by og.audioEvents). |
| `bag` | `number` | `0` | — | — | read only | A shuffle's sounds already played this round, one bit each (written by og.audioEvents). |
| `voices` | `number` | `0` | — | — | read only | Its voices playing now (written by og.audioEvents). |

```rust
/// An audio event: one of a set of sounds played on each trigger, with pitch and volume jitter, a cooldown and a voice limit (footsteps, impacts, gunshots). Set `trigger` to play it.
/// The og.audioEvents system (before og.audio) picks the sound and the jitter from the engine's own random stream (og.Rng's seed forked with the label og.audio, kept in the world), so the same seed and triggers play the same sounds on every host and replay. Each play spawns a voice entity, an og.AudioSource parented to this one, despawned when it ends; only `played`, `last`, `index`, `bag` and `voices` feed back.
#[og::component]
pub struct AudioEvent {
    #[og::group("Sounds")]
    /// The variations (og.load.sound or og.audio.createSound); 0s are skipped.
    pub sounds: List<Sound, 8>,
    /// Weights of a random pick, by position in `sounds`; past the list's length 1.
    pub weights: List<f32, 8>,
    /// How the next sound is chosen.
    #[og::default(random)]
    pub order: AudioEventOrder,
    #[og::group("Level and pitch")]
    /// Linear gain.
    #[og::default(1)]
    #[og::min(0)]
    #[og::max(4)]
    #[og::tunable]
    pub volume: f32,
    /// Each play's volume varies uniformly by up to this many dB either way.
    #[og::min(0)]
    #[og::max(24)]
    #[og::unit(db)]
    #[og::tunable]
    pub volumeJitter: f32,
    /// Playback rate.
    #[og::default(1)]
    #[og::min(0.0625)]
    #[og::max(16)]
    #[og::tunable]
    pub playbackRate: f32,
    /// Each play's pitch varies uniformly by up to this many semitones either way.
    #[og::min(0)]
    #[og::max(24)]
    #[og::tunable]
    pub pitchJitter: f32,
    #[og::group("Limits")]
    /// A trigger sooner than this after the last play is ignored (and still reset).
    #[og::min(0)]
    #[og::max(60)]
    #[og::unit(s)]
    #[og::tunable]
    pub cooldown: f32,
    /// The most voices of this event at once; 0 is no limit.
    #[og::min(0)]
    #[og::max(64)]
    pub maxVoices: u32,
    /// At maxVoices, the oldest voice is stopped (SOUND_STOPPED) for the new one; false ignores the trigger instead.
    #[og::default(true)]
    pub steal: bool,
    #[og::group("Voices")]
    /// The bus its voices play on.
    #[og::default(sfx)]
    pub bus: AudioBus,
    /// A user bus its voices play into instead (AudioSource.userBus).
    #[og::min(0)]
    #[og::max(15)]
    pub userBus: u32,
    /// Its voices are spatial, heard at this entity's world transform.
    pub spatial: bool,
    /// AudioSource.refDistance of its voices.
    #[og::default(1)]
    #[og::min(0)]
    #[og::unit(m)]
    #[og::tunable]
    pub refDistance: f32,
    /// AudioSource.maxDistance of its voices.
    #[og::default(100)]
    #[og::min(0)]
    #[og::unit(m)]
    #[og::tunable]
    pub maxDistance: f32,
    /// AudioSource.priority of its voices.
    #[og::default(128)]
    #[og::min(0)]
    #[og::max(255)]
    pub priority: u32,
    #[og::group("Trigger")]
    /// Set true to play it this tick; the engine sets it back to false.
    pub trigger: bool,
    #[og::group("State")]
    /// Plays so far (written by og.audioEvents).
    #[og::readonly]
    pub played: u32,
    /// The world time of the last play (written by og.audioEvents).
    #[og::unit(s)]
    #[og::readonly]
    pub last: f64,
    /// The position in `sounds` played last (written by og.audioEvents).
    #[og::readonly]
    pub index: u32,
    /// A shuffle's sounds already played this round, one bit each (written by og.audioEvents).
    #[og::readonly]
    pub bag: u32,
    /// Its voices playing now (written by og.audioEvents).
    #[og::readonly]
    pub voices: u32,
}
```

<sub>Module `audio` line 532</sub>
