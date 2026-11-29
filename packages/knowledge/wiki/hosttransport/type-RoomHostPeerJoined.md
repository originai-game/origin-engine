<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`hosttransport`](../hosttransport.md) · [index](../index.md)

<a id="type-RoomHostPeerJoined"></a>

### `RoomHostPeerJoined` (struct)

Another peer joined, possibly returning after a lost connection.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `peer` | `number` | `0` | — | — | — | New peer number. |
| `name` | `string` | `""` | — | — | — | Player name. |
| `was` | `number` | `0` | — | — | optional | Previous peer number, when the provider verified a returning peer. |

```rust
/// Another peer joined, possibly returning after a lost connection.
pub struct RoomHostPeerJoined {
    /// New peer number.
    pub peer: u32,
    /// Player name.
    pub name: String,
    /// Previous peer number, when the provider verified a returning peer.
    #[og::optional]
    pub was: u32,
}
```

<sub>Module `hosttransport` line 90</sub>
