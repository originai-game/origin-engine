<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`audio`](../audio.md) · [index](../index.md)

<a id="record-SoundStarted"></a>

### `og.SoundStarted` (event)

A source started (systems read it the tick after). All starts in a tick use ascending entity slot-index order, ignoring generation, including AudioEvent voices, retriggers and replacements; not author call or archetype order. startAt still controls sample timing.

Token `og.SoundStarted`, registered under the schema name `og.SoundStarted`; its value type is `SoundStarted`.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `entity` | `Entity` | `0` | — | — | — | The entity whose AudioSource started. |
| `sound` | `Sound` | `0` | — | — | — | The sound. |
| `voice` | `number` | `0` | — | — | — | The voice id in the command stream. |

```rust
/// A source started (systems read it the tick after). All starts in a tick use ascending entity slot-index order, ignoring generation, including AudioEvent voices, retriggers and replacements; not author call or archetype order. startAt still controls sample timing.
#[og::event]
pub struct SoundStarted {
    /// The entity whose AudioSource started.
    pub entity: Entity,
    /// The sound.
    pub sound: Sound,
    /// The voice id in the command stream.
    pub voice: u32,
}
```

<sub>Module `audio` line 728</sub>
