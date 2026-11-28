<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`net`](../net.md) · [index](../index.md)

<a id="type-LockstepSeat"></a>

### `LockstepSeat` (struct)

One peer's hold on a seat.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `seat` | `number` | `0` | — | — | — | The seat. |
| `peer` | `number` | `0` | — | — | — | The peer that holds (or held) it. |
| `since` | `number` | `0` | — | `ticks` | — | The first tick of its input. |
| `until` | `number \| null` | `null` | — | `ticks` | — | The last tick of its input, once it was dropped. |
| `left` | `boolean` | `false` | — | — | — | Whether it was dropped because it left the room (else it stalled). |

```rust
/// One peer's hold on a seat.
pub struct LockstepSeat {
    /// The seat.
    pub seat: u32,
    /// The peer that holds (or held) it.
    pub peer: u32,
    /// The first tick of its input.
    #[og::unit(ticks)]
    pub since: f64,
    /// The last tick of its input, once it was dropped.
    #[og::unit(ticks)]
    pub until: Option<f64>,
    /// Whether it was dropped because it left the room (else it stalled).
    pub left: bool,
}
```

<sub>Module `net` line 172</sub>
