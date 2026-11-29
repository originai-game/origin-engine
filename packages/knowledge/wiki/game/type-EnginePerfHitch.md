<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`game`](../game.md) · [index](../index.md)

<a id="type-EnginePerfHitch"></a>

### `EnginePerfHitch` (struct)

A recorded frame hitch.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `tick` | `number` | `0` | — | — | — | World tick. |
| `interval` | `number` | `0` | — | — | — | Interval in milliseconds. |
| `ticks` | `number` | `0` | — | — | — | Ticks taken by the frame. |
| `cause` | `string` | `""` | — | — | — | Largest contributing cost or first-use work. |

```rust
/// A recorded frame hitch.
pub struct EnginePerfHitch {
    /// World tick.
    pub tick: f64,
    /// Interval in milliseconds.
    pub interval: f64,
    /// Ticks taken by the frame.
    pub ticks: u32,
    /// Largest contributing cost or first-use work.
    pub cause: String,
}
```

<sub>Module `game` line 355</sub>
