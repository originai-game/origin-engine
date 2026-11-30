<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`procgen`](../procgen.md) · [index](../index.md)

<a id="type-PlacedRoom"></a>

### `PlacedRoom` (struct)

A placed room.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `prefab` | `number` | `0` | — | — | — | Its prefab's index. |
| `x` | `number` | `0` | — | — | — | Its rectangle's left column. |
| `y` | `number` | `0` | — | — | — | Its top row. |
| `width` | `number` | `0` | — | — | — | Columns. |
| `height` | `number` | `0` | — | — | — | Rows. |

```rust
/// A placed room.
pub struct PlacedRoom {
    /// Its prefab's index.
    pub prefab: u32,
    /// Its rectangle's left column.
    pub x: u32,
    /// Its top row.
    pub y: u32,
    /// Columns.
    pub width: u32,
    /// Rows.
    pub height: u32,
}
```

<sub>Module `procgen` line 770</sub>
