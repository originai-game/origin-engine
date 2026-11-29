<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`hosttransport`](../hosttransport.md) · [index](../index.md)

<a id="type-RoomHostMessage"></a>

### `RoomHostMessage` (struct)

A message received from a room provider.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `from` | `number` | `0` | — | — | — | Sender's peer number. |
| `channel` | `string` | `""` | — | — | optional | Engine channel; absent for game messages. |
| `data` | `WireValue` | `null` | — | — | — | Structured message when bytes is absent. |
| `bytes` | `Uint8Array` | — | — | — | optional | Binary message; absent for structured data. |

```rust
/// A message received from a room provider.
pub struct RoomHostMessage {
    /// Sender's peer number.
    pub from: u32,
    /// Engine channel; absent for game messages.
    #[og::optional]
    pub channel: String,
    /// Structured message when bytes is absent.
    pub data: WireValue,
    /// Binary message; absent for structured data.
    #[og::optional]
    pub bytes: Uint8Array,
}
```

<sub>Module `hosttransport` line 107</sub>
