<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`timeline`](../timeline.md) · [index](../index.md)

<a id="record-TimelineMarker"></a>

### `og.TimelineMarker` (event)

Playback passed a marker key (a seek over one does not send it).

Also known as: cutscene event, cue, Unity Timeline signal, Unreal Sequencer event track, AnimationPlayer method track

Token `og.TimelineMarker`, registered under the schema name `og.TimelineMarker`; its value type is `TimelineMarker`.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `entity` | `Entity` | `0` | — | — | — | The og.Timeline's entity. |
| `asset` | `TimelineAsset` | `0` | — | — | — | The timeline. |
| `name` | `string` | `""` | — | — | — | The marker's name (at most 63 bytes). |
| `time` | `number` | `0` | — | `s` | — | The marker's time. |

```rust
/// Playback passed a marker key (a seek over one does not send it).
#[og::aliases(
    "cutscene event, cue, Unity Timeline signal, Unreal Sequencer event track, AnimationPlayer method track"
)]
#[og::event]
pub struct TimelineMarker {
    /// The og.Timeline's entity.
    pub entity: Entity,
    /// The timeline.
    pub asset: TimelineAsset,
    /// The marker's name (at most 63 bytes).
    pub name: String,
    /// The marker's time.
    #[og::unit(s)]
    pub time: f32,
}
```

<sub>Module `timeline` line 53</sub>
