<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`input`](../input.md) · [index](../index.md)

<a id="record-KeyDown"></a>

### `og.KeyDown` (event)

A key went down (a down for a held key is a repeat and sets no edge). Input events are sent between ticks and read by the next tick's systems.

Token `og.KeyDown`, registered under the schema name `og.KeyDown`; its value type is `KeyDown`.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `key` | `string` | `""` | — | — | — | The physical key code. |
| `repeat` | `boolean` | `false` | — | — | — | Whether this is an auto-repeat. |
| `at` | `number` | `0` | -1 … 1 | — | — | When it happened, in ticks from the start of the tick that reads it, -1 to 1 (0 when the host gave no time): its world time is `time.elapsed + at * time.dt`. Part of the event, so a replay carries it. |

```rust
/// A key went down (a down for a held key is a repeat and sets no edge). Input events are sent between ticks and read by the next tick's systems.
#[og::event]
pub struct KeyDown {
    /// The physical key code.
    pub key: String,
    /// Whether this is an auto-repeat.
    pub repeat: bool,
    /// When it happened, in ticks from the start of the tick that reads it, -1 to 1 (0 when the host gave no time): its world time is `time.elapsed + at * time.dt`. Part of the event, so a replay carries it.
    #[og::min(-1)]
    #[og::max(1)]
    pub at: f32,
}
```

<sub>Module `input` line 1510</sub>
