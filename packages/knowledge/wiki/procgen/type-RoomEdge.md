<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`procgen`](../procgen.md) · [index](../index.md)

<a id="type-RoomEdge"></a>

### `RoomEdge` (struct)

A connection between two rooms, a corridor in the level.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `a` | `number` | `0` | — | — | — | One room's index. |
| `b` | `number` | `0` | — | — | — | The other's. |
| `lock` | `number` | `0` | — | — | — | 0 open; otherwise the number of the key that opens its door. |

```rust
/// A connection between two rooms, a corridor in the level.
pub struct RoomEdge {
    /// One room's index.
    pub a: u32,
    /// The other's.
    pub b: u32,
    /// 0 open; otherwise the number of the key that opens its door.
    pub lock: u32,
}
```

<sub>Module `procgen` line 694</sub>
