<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`net`](../net.md) · [index](../index.md)

<a id="record-SeatRejoined"></a>

### `og.SeatRejoined` (event)

A seat held before is taken again, by its returning player (og.Lockstep.rejoin) or a newcomer: sent at the start of the first tick of its new holder's input, the same tick on every peer (hashed).

Token `og.SeatRejoined`, registered under the schema name `og.SeatRejoined`; its value type is `SeatRejoined`.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `seat` | `number` | `0` | — | — | — | The seat. |
| `peer` | `number` | `0` | — | — | — | The peer that holds it now. |
| `tick` | `number` | `0` | — | — | — | The first tick of its input (og.Time.tick now). |

```rust
/// A seat held before is taken again, by its returning player (og.Lockstep.rejoin) or a newcomer: sent at the start of the first tick of its new holder's input, the same tick on every peer (hashed).
#[og::event]
pub struct SeatRejoined {
    /// The seat.
    pub seat: u32,
    /// The peer that holds it now.
    pub peer: u32,
    /// The first tick of its input (og.Time.tick now).
    pub tick: u32,
}
```

<sub>Module `net` line 120</sub>
