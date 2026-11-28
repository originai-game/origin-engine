<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`tilemap`](../tilemap.md) · [index](../index.md)

<a id="type-TileCell"></a>

### `TileCell` (struct)

A cell of a map.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `x` | `number` | `0` | — | — | — | The column. |
| `y` | `number` | `0` | — | — | — | The row. |
| `inside` | `boolean` | `false` | — | — | — | Whether the point was on the map. |

```rust
/// A cell of a map.
pub struct TileCell {
    /// The column.
    pub x: u32,
    /// The row.
    pub y: u32,
    /// Whether the point was on the map.
    pub inside: bool,
}
```

<sub>Module `tilemap` line 224</sub>
