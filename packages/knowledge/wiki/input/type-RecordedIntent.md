<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`input`](../input.md) · [index](../index.md)

<a id="type-RecordedIntent"></a>

### `RecordedIntent` (struct)

One deterministic input, independent of presentation checkpoints. Replay it between ticks, when world.time.tick equals tick.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `tick` | `number` | `0` | — | — | — | The simulation boundary at which the input was sent. |
| `name` | `string` | `""` | — | — | — | The reflected event name. |
| `layoutHash` | `string` | `""` | — | — | — | The schema layout hash as an exact decimal u64. |
| `payload` | `readonly number[]` | `[]` | — | — | — | The reflected packed field bytes, each 0 to 255. |

```rust
/// One deterministic input, independent of presentation checkpoints. Replay it between ticks, when world.time.tick equals tick.
pub struct RecordedIntent {
    /// The simulation boundary at which the input was sent.
    pub tick: f64,
    /// The reflected event name.
    pub name: String,
    /// The schema layout hash as an exact decimal u64.
    pub layoutHash: String,
    /// The reflected packed field bytes, each 0 to 255.
    pub payload: List<u32>,
}
```

<sub>Module `input` line 23</sub>
