<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`procgen`](../procgen.md) · [index](../index.md)

<a id="type-CellRect"></a>

### `CellRect` (struct)

A rectangle of grid cells: column x, row y (from the top), width and height in cells.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `x` | `number` | `0` | — | — | — | The left column. |
| `y` | `number` | `0` | — | — | — | The top row. |
| `width` | `number` | `0` | — | — | — | Columns. |
| `height` | `number` | `0` | — | — | — | Rows. |

```rust
/// A rectangle of grid cells: column x, row y (from the top), width and height in cells.
pub struct CellRect {
    /// The left column.
    pub x: u32,
    /// The top row.
    pub y: u32,
    /// Columns.
    pub width: u32,
    /// Rows.
    pub height: u32,
}
```

<sub>Module `procgen` line 229</sub>
