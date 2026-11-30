<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`procgen`](../procgen.md) · [index](../index.md)

<a id="type-BuildingFurnishAt"></a>

### `BuildingFurnishAt` (enum)

Where a furnishing group's main piece stands in a room.

A string: one of the variants below. The zero value is `"wall"`.

| Variant | Doc |
|---|---|
| `"wall"` | Back to a wall, facing into the room. |
| `"corner"` | Back to a wall and one side to the next, in a corner whose two walls are both free. |
| `"middle"` | In the open, square to the room's longest wall and `clear` from every wall, nearest the room's middle first. |

```rust
/// Where a furnishing group's main piece stands in a room.
pub enum BuildingFurnishAt {
    /// Back to a wall, facing into the room.
    wall,
    /// Back to a wall and one side to the next, in a corner whose two walls are both free.
    corner,
    /// In the open, square to the room's longest wall and `clear` from every wall, nearest the room's middle first.
    middle,
}
```

<sub>Module `procgen` line 2963</sub>
