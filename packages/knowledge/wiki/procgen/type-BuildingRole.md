<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`procgen`](../procgen.md) · [index](../index.md)

<a id="type-BuildingRole"></a>

### `BuildingRole` (enum)

What a room is for, read from its storey's plan: the room the ground floor's first outer door opens into is the `hall` (even when the stair well is in it); the room holding a storey's stair well is `stair`. Of the rest, the smallest room on an upper storey of three rooms or more and any room under 4 m² is a `store`; on the ground floor the largest left is `living`, the next largest sharing 0.5 m of wall with it or the hall `kitchen`, others `bedroom`; above, every other room is a `bedroom`. Ties go to the earlier room.

A string: one of the variants below. The zero value is `"hall"`.

| Variant | Doc |
|---|---|
| `"hall"` | The room the entrance opens into. |
| `"living"` | The ground floor's largest room. |
| `"kitchen"` | The ground floor's next largest, beside the living room or the hall. |
| `"bedroom"` | A room to sleep in. |
| `"store"` | A small room. |
| `"stair"` | The room holding the stair well. |

```rust
/// What a room is for, read from its storey's plan: the room the ground floor's first outer door opens into is the `hall` (even when the stair well is in it); the room holding a storey's stair well is `stair`. Of the rest, the smallest room on an upper storey of three rooms or more and any room under 4 m² is a `store`; on the ground floor the largest left is `living`, the next largest sharing 0.5 m of wall with it or the hall `kitchen`, others `bedroom`; above, every other room is a `bedroom`. Ties go to the earlier room.
pub enum BuildingRole {
    /// The room the entrance opens into.
    hall,
    /// The ground floor's largest room.
    living,
    /// The ground floor's next largest, beside the living room or the hall.
    kitchen,
    /// A room to sleep in.
    bedroom,
    /// A small room.
    store,
    /// The room holding the stair well.
    stair,
}
```

<sub>Module `procgen` line 2866</sub>
