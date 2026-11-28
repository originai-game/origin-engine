<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`net`](../net.md) · [index](../index.md)

<a id="type-LockstepStatus"></a>

### `LockstepStatus` (struct)

Lockstep on this peer, as the probe and a HUD read it.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `running` | `boolean` | `false` | — | — | — | Whether lockstep runs. |
| `peer` | `number \| null` | `null` | — | — | — | This peer's number; null in no room. |
| `peers` | `readonly number[]` | `[]` | — | — | — | The peers present, by number. |
| `startTick` | `number \| null` | `null` | — | `ticks` | — | The tick lockstep started (or this peer joined it) at. |
| `players` | `number \| null` | `null` | — | — | — | The seats, while running. |
| `seats` | `readonly LockstepSeat[]` | `[]` | — | — | — | Every seat's holds, in order. |
| `spectators` | `readonly number[]` | `[]` | — | — | — | The running peers without a seat. |
| `waitingFor` | `readonly number[]` | `[]` | — | — | — | The seats whose input for the next tick has not arrived. |
| `waits` | `number` | `0` | — | — | — | Tick boundaries this peer waited at for an input. |
| `desync` | `number \| null` | `null` | — | — | — | The first divergent tick, once og.Desync was sent. |
| `rollback` | `boolean` | `false` | — | — | — | Whether the room runs in rollback (og.Lockstep.mode, the authority's). |
| `maxPredictionTicks` | `number \| null` | `null` | — | `ticks` | — | The room's maxPredictionTicks while running in rollback; 0 in lockstep. |
| `confirmedTick` | `number \| null` | `null` | — | `ticks` | — | The last tick whose every seat's input has arrived. |
| `finalTick` | `number \| null` | `null` | — | `ticks` | — | The last tick whose world is final: run on real inputs only, the world og.net.finalHash and the hashes the peers compare cover. |
| `acknowledged` | `number \| null` | `null` | — | `ticks` | — | The last tick through which every other running peer has all of this peer's inputs (each input message acknowledges); null alone or before the start. |
| `predictedTicks` | `number` | `0` | — | `ticks` | — | Ticks the world now runs past its last confirmed tick (0 in lockstep). |
| `rollbacks` | `number` | `0` | — | — | — | Rewinds this peer made since lockstep started. |
| `resimulatedTicks` | `number` | `0` | — | `ticks` | — | Ticks this peer ran again after a rewind. |
| `stalled` | `readonly number[]` | `[]` | — | — | — | The running peers silent for a second or more (og.PeerStalled). |
| `drops` | `number` | `0` | — | — | — | Seats (and spectators) this peer has seen dropped since it joined the room. |
| `snapshotBytes` | `number` | `0` | — | `bytes` | — | The bytes of the snapshots kept for a rewind: one per tick not yet final. |

```rust
/// Lockstep on this peer, as the probe and a HUD read it.
pub struct LockstepStatus {
    /// Whether lockstep runs.
    pub running: bool,
    /// This peer's number; null in no room.
    pub peer: Option<u32>,
    /// The peers present, by number.
    pub peers: List<u32>,
    /// The tick lockstep started (or this peer joined it) at.
    #[og::unit(ticks)]
    pub startTick: Option<f64>,
    /// The seats, while running.
    pub players: Option<u32>,
    /// Every seat's holds, in order.
    pub seats: List<LockstepSeat>,
    /// The running peers without a seat.
    pub spectators: List<u32>,
    /// The seats whose input for the next tick has not arrived.
    pub waitingFor: List<u32>,
    /// Tick boundaries this peer waited at for an input.
    pub waits: f64,
    /// The first divergent tick, once og.Desync was sent.
    pub desync: Option<u32>,
    /// Whether the room runs in rollback (og.Lockstep.mode, the authority's).
    pub rollback: bool,
    /// The room's maxPredictionTicks while running in rollback; 0 in lockstep.
    #[og::unit(ticks)]
    pub maxPredictionTicks: Option<u32>,
    /// The last tick whose every seat's input has arrived.
    #[og::unit(ticks)]
    pub confirmedTick: Option<f64>,
    /// The last tick whose world is final: run on real inputs only, the world og.net.finalHash and the hashes the peers compare cover.
    #[og::unit(ticks)]
    pub finalTick: Option<f64>,
    /// The last tick through which every other running peer has all of this peer's inputs (each input message acknowledges); null alone or before the start.
    #[og::unit(ticks)]
    pub acknowledged: Option<f64>,
    /// Ticks the world now runs past its last confirmed tick (0 in lockstep).
    #[og::unit(ticks)]
    pub predictedTicks: u32,
    /// Rewinds this peer made since lockstep started.
    pub rollbacks: f64,
    /// Ticks this peer ran again after a rewind.
    #[og::unit(ticks)]
    pub resimulatedTicks: f64,
    /// The running peers silent for a second or more (og.PeerStalled).
    pub stalled: List<u32>,
    /// Seats (and spectators) this peer has seen dropped since it joined the room.
    pub drops: f64,
    /// The bytes of the snapshots kept for a rewind: one per tick not yet final.
    #[og::unit(bytes)]
    pub snapshotBytes: f64,
}
```

<sub>Module `net` line 188</sub>
