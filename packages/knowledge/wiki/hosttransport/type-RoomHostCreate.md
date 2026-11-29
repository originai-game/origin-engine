<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`hosttransport`](../hosttransport.md) · [index](../index.md)

<a id="type-RoomHostCreate"></a>

### `RoomHostCreate` (struct)

A room's creation request.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `name` | `string` | `""` | — | — | — | Requested room name; empty lets the provider choose. |
| `capacity` | `number` | `0` | — | — | — | Maximum peers. |

```rust
/// A room's creation request.
pub struct RoomHostCreate {
    /// Requested room name; empty lets the provider choose.
    pub name: String,
    /// Maximum peers.
    pub capacity: u32,
}
```

<sub>Module `hosttransport` line 12</sub>
