<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`stream`](../stream.md) · [index](../index.md)

<a id="record-StreamEvent"></a>

### `og.StreamEvent` (event)

A group changed state: sent by og.stream at the start of the tick after the change. When a pack lands is host input (StreamState resident): natively the same on every run, on the web not.

Token `og.StreamEvent`, registered under the schema name `og.StreamEvent`; its value type is `StreamEvent`.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `group` | `string` | `""` | — | — | — | The group's name (at most 63 bytes). |
| `state` | `number` | `0` | — | — | — | Its new state: STREAM_UNLOADED, STREAM_QUEUED, STREAM_LOADING, STREAM_RESIDENT or STREAM_FAILED (StreamState's order). |

```rust
/// A group changed state: sent by og.stream at the start of the tick after the change. When a pack lands is host input (StreamState resident): natively the same on every run, on the web not.
#[og::event]
pub struct StreamEvent {
    /// The group's name (at most 63 bytes).
    pub group: String,
    /// Its new state: STREAM_UNLOADED, STREAM_QUEUED, STREAM_LOADING, STREAM_RESIDENT or STREAM_FAILED (StreamState's order).
    pub state: u32,
}
```

<sub>Module `stream` line 93</sub>
