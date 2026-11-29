<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`hosttransport`](../hosttransport.md) · [index](../index.md)

<a id="type-RoomHostPeer"></a>

### `RoomHostPeer` (struct)

A peer named by a room provider.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `peer` | `number` | `0` | — | — | — | Provider-assigned peer number. |
| `name` | `string` | `""` | — | — | — | Player name. |

```rust
/// A peer named by a room provider.
pub struct RoomHostPeer {
    /// Provider-assigned peer number.
    pub peer: u32,
    /// Player name.
    pub name: String,
}
```

<sub>Module `hosttransport` line 72</sub>
