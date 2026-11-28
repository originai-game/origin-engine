<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`timeline`](../timeline.md) · [index](../index.md)

<a id="record-TimelineEnded"></a>

### `og.TimelineEnded` (event)

A timeline without loop reached its duration and stopped playing.

Token `og.TimelineEnded`, registered under the schema name `og.TimelineEnded`; its value type is `TimelineEnded`.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `entity` | `Entity` | `0` | — | — | — | The og.Timeline's entity. |
| `asset` | `TimelineAsset` | `0` | — | — | — | The timeline. |

```rust
/// A timeline without loop reached its duration and stopped playing.
#[og::event]
pub struct TimelineEnded {
    /// The og.Timeline's entity.
    pub entity: Entity,
    /// The timeline.
    pub asset: TimelineAsset,
}
```

<sub>Module `timeline` line 70</sub>
