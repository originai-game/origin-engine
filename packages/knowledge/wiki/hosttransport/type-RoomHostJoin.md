<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`hosttransport`](../hosttransport.md) · [index](../index.md)

<a id="type-RoomHostJoin"></a>

### `RoomHostJoin` (struct)

A room's join request.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `room` | `string` | `""` | — | — | — | Room id. |
| `name` | `string` | `""` | — | — | — | Player name; empty for none. |

```rust
/// A room's join request.
pub struct RoomHostJoin {
    /// Room id.
    pub room: String,
    /// Player name; empty for none.
    pub name: String,
}
```

<sub>Module `hosttransport` line 20</sub>
