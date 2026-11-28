<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`stream`](../stream.md) · [index](../index.md)

<a id="record-CellEvent"></a>

### `og.CellEvent` (event)

A cell loaded or unloaded: sent in the tick it happened, before any system runs, so the tick's systems read it with the cell's entities already spawned (or despawned).

Token `og.CellEvent`, registered under the schema name `og.CellEvent`; its value type is `CellEvent`.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `cell` | `Entity` | `0` | — | — | — | The cell's entity. |
| `loaded` | `boolean` | `false` | — | — | — | True: its sub-scene's entities spawned; false: its members and their descendants were despawned. |
| `entities` | `number` | `0` | — | — | — | How many entities spawned or were despawned. |

```rust
/// A cell loaded or unloaded: sent in the tick it happened, before any system runs, so the tick's systems read it with the cell's entities already spawned (or despawned).
#[og::event]
pub struct CellEvent {
    /// The cell's entity.
    pub cell: Entity,
    /// True: its sub-scene's entities spawned; false: its members and their descendants were despawned.
    pub loaded: bool,
    /// How many entities spawned or were despawned.
    pub entities: u32,
}
```

<sub>Module `stream` line 53</sub>
