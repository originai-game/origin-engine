<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`audio`](../audio.md) · [index](../index.md)

<a id="record-SoundEnded"></a>

### `og.SoundEnded` (event)

A sound ended, sent in the tick it happens (systems read it the tick after).

Token `og.SoundEnded`, registered under the schema name `og.SoundEnded`; its value type is `SoundEnded`.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `entity` | `Entity` | `0` | — | — | — | The entity whose AudioSource ended. |
| `sound` | `Sound` | `0` | — | — | — | The sound. |
| `voice` | `number` | `0` | — | — | — | The voice id in the command stream. |
| `reason` | `number` | `0` | — | — | — | Why: SOUND_FINISHED (0), SOUND_STOPPED (1), SOUND_REMOVED (2), SOUND_REPLACED (3), SOUND_CULLED (4) or SOUND_RETRIGGERED (5). |

```rust
/// A sound ended, sent in the tick it happens (systems read it the tick after).
#[og::event]
pub struct SoundEnded {
    /// The entity whose AudioSource ended.
    pub entity: Entity,
    /// The sound.
    pub sound: Sound,
    /// The voice id in the command stream.
    pub voice: u32,
    /// Why: SOUND_FINISHED (0), SOUND_STOPPED (1), SOUND_REMOVED (2), SOUND_REPLACED (3), SOUND_CULLED (4) or SOUND_RETRIGGERED (5).
    pub reason: u32,
}
```

<sub>Module `audio` line 739</sub>
