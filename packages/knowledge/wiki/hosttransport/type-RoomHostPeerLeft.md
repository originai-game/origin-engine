<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`hosttransport`](../hosttransport.md) · [index](../index.md)

<a id="type-RoomHostPeerLeft"></a>

### `RoomHostPeerLeft` (struct)

A peer left the room.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `peer` | `number` | `0` | — | — | — | Departed peer number. |

```rust
/// A peer left the room.
pub struct RoomHostPeerLeft {
    /// Departed peer number.
    pub peer: u32,
}
```

<sub>Module `hosttransport` line 101</sub>
