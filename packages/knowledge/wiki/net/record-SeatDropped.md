<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`net`](../net.md) · [index](../index.md)

<a id="record-SeatDropped"></a>

### `og.SeatDropped` (event)

A seat's player was dropped: it left the room, or stalled past og.Lockstep.stallTimeoutMs. Sent at the start of the first tick the seat is empty, the same tick on every peer (a hashed event: the confirmed world holds it); from then on its og.PlayerInput is the zero value until og.SeatRejoined.

Token `og.SeatDropped`, registered under the schema name `og.SeatDropped`; its value type is `SeatDropped`.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `seat` | `number` | `0` | — | — | — | The seat, og.PlayerInput.player. |
| `peer` | `number` | `0` | — | — | — | The peer that held it. |
| `tick` | `number` | `0` | — | — | — | The first tick the seat is empty (og.Time.tick now). |
| `left` | `boolean` | `false` | — | — | — | Whether the peer left the room (else it stalled and may come back). |

```rust
/// A seat's player was dropped: it left the room, or stalled past og.Lockstep.stallTimeoutMs. Sent at the start of the first tick the seat is empty, the same tick on every peer (a hashed event: the confirmed world holds it); from then on its og.PlayerInput is the zero value until og.SeatRejoined.
#[og::event]
pub struct SeatDropped {
    /// The seat, og.PlayerInput.player.
    pub seat: u32,
    /// The peer that held it.
    pub peer: u32,
    /// The first tick the seat is empty (og.Time.tick now).
    pub tick: u32,
    /// Whether the peer left the room (else it stalled and may come back).
    pub left: bool,
}
```

<sub>Module `net` line 107</sub>
