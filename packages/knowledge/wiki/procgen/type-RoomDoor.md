<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`procgen`](../procgen.md) · [index](../index.md)

<a id="type-RoomDoor"></a>

### `RoomDoor` (struct)

A locked edge's door: the middle cell of its corridor.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `edge` | `number` | `0` | — | — | — | The edge's index. |
| `x` | `number` | `0` | — | — | — | The column. |
| `y` | `number` | `0` | — | — | — | The row. |
| `lock` | `number` | `0` | — | — | — | The key that opens it. |

```rust
/// A locked edge's door: the middle cell of its corridor.
pub struct RoomDoor {
    /// The edge's index.
    pub edge: u32,
    /// The column.
    pub x: u32,
    /// The row.
    pub y: u32,
    /// The key that opens it.
    pub lock: u32,
}
```

<sub>Module `procgen` line 769</sub>
