<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`timeline`](../timeline.md) · [index](../index.md)

<a id="record-TimelineStarted"></a>

### `og.TimelineStarted` (event)

A timeline started playing from stopped or ended (not on a resume from pause, nor on a loop).

Token `og.TimelineStarted`, registered under the schema name `og.TimelineStarted`; its value type is `TimelineStarted`.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `entity` | `Entity` | `0` | — | — | — | The og.Timeline's entity. |
| `asset` | `TimelineAsset` | `0` | — | — | — | The timeline. |

```rust
/// A timeline started playing from stopped or ended (not on a resume from pause, nor on a loop).
#[og::event]
pub struct TimelineStarted {
    /// The og.Timeline's entity.
    pub entity: Entity,
    /// The timeline.
    pub asset: TimelineAsset,
}
```

<sub>Module `timeline` line 44</sub>
