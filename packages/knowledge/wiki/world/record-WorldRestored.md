<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`world`](../world.md) · [index](../index.md)

<a id="record-WorldRestored"></a>

### `og.WorldRestored` (event)

A world.restore applied: sent as the tick after it starts (after a mid-tick save, the first whole tick), not when the restore applies, so the world between the two hashes as the save did; read through world.events. The world came back as saved, request numbers and resources the session filled included; the session did not, so a system that reads this resets what belongs to the session.

Token `og.WorldRestored`, registered under the schema name `og.WorldRestored`; its value type is `WorldRestored`.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `from` | `number` | `0` | — | `ticks` | — | The tick the world was at when the restore applied. |
| `tick` | `number` | `0` | — | `ticks` | — | The saved tick: og.Time's tick right after the restore. |

```rust
/// A world.restore applied: sent as the tick after it starts (after a mid-tick save, the first whole tick), not when the restore applies, so the world between the two hashes as the save did; read through world.events. The world came back as saved, request numbers and resources the session filled included; the session did not, so a system that reads this resets what belongs to the session.
#[og::event]
pub struct WorldRestored {
    /// The tick the world was at when the restore applied.
    #[og::unit(ticks)]
    pub from: u32,
    /// The saved tick: og.Time's tick right after the restore.
    #[og::unit(ticks)]
    pub tick: u32,
}
```

<sub>Module `world` line 216</sub>
