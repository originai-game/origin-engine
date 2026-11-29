<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`hosttransport`](../hosttransport.md) · [index](../index.md)

<a id="type-RoomHostSend"></a>

### `RoomHostSend` (struct)

A message sent through a room provider.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `to` | `number` | `0` | — | — | optional | Destination peer; absent broadcasts. |
| `channel` | `string` | `""` | — | — | optional | Engine channel; absent for game messages. |
| `data` | `WireValue` | `null` | — | — | — | Structured message when bytes is absent. |
| `bytes` | `Uint8Array` | — | — | — | optional | Binary message; absent for structured data. |
| `unreliable` | `boolean` | `false` | — | — | — | The provider may drop or reorder this message. |

```rust
/// A message sent through a room provider.
pub struct RoomHostSend {
    /// Destination peer; absent broadcasts.
    #[og::optional]
    pub to: u32,
    /// Engine channel; absent for game messages.
    #[og::optional]
    pub channel: String,
    /// Structured message when bytes is absent.
    pub data: WireValue,
    /// Binary message; absent for structured data.
    #[og::optional]
    pub bytes: Uint8Array,
    /// The provider may drop or reorder this message.
    pub unreliable: bool,
}
```

<sub>Module `hosttransport` line 40</sub>
