<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`procgen`](../procgen.md) · [index](../index.md)

<a id="type-WfcCell"></a>

### `WfcCell` (struct)

A cell fixed before generation starts (an entrance, a river's source).

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `x` | `number` | `0` | — | — | — | The column. |
| `y` | `number` | `0` | — | — | — | The row. |
| `tile` | `number` | `0` | — | — | — | The tile's index in WfcDesc.tiles. |
| `quarterTurns` | `number` | `0` | — | — | — | Quarter turns clockwise, 0 to 3. |

```rust
/// A cell fixed before generation starts (an entrance, a river's source).
pub struct WfcCell {
    /// The column.
    pub x: u32,
    /// The row.
    pub y: u32,
    /// The tile's index in WfcDesc.tiles.
    pub tile: u32,
    /// Quarter turns clockwise, 0 to 3.
    pub quarterTurns: u32,
}
```

<sub>Module `procgen` line 565</sub>
