<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`probe`](../probe.md) · [index](../index.md)

<a id="type-RunTimeline"></a>

### `RunTimeline` (struct)

What happened since the last timeline call, in order.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `tick` | `number` | `0` | — | — | — | The tick now. |
| `screens` | `readonly string[]` | `[]` | — | — | — | The UI's screen stack now, bottom first; empty without screens. |
| `events` | `readonly RunEvent[]` | `[]` | — | — | — | The events, in the order they happened (at most 4,096 between calls). |
| `dropped` | `number` | `0` | — | — | — | Events beyond 4,096 between calls, not kept. |

```rust
/// What happened since the last timeline call, in order.
pub struct RunTimeline {
    /// The tick now.
    pub tick: u32,
    /// The UI's screen stack now, bottom first; empty without screens.
    pub screens: List<String>,
    /// The events, in the order they happened (at most 4,096 between calls).
    pub events: List<RunEvent>,
    /// Events beyond 4,096 between calls, not kept.
    pub dropped: u32,
}
```

<sub>Module `probe` line 554</sub>
