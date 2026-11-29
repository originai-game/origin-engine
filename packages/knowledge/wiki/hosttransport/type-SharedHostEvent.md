<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`hosttransport`](../hosttransport.md) · [index](../index.md)

<a id="type-SharedHostEvent"></a>

### `SharedHostEvent` (union)

Shared-world host input, applied next tick and journaled without credentials.

Tagged by `type`.

| Case | Payload | Doc |
|---|---|---|
| `type: "host"` | [`SharedHostInfo`](../hosttransport/type-SharedHostInfo.md#type-SharedHostInfo) | Name the session provider. |
| `type: "open"` | [`SharedHostOpen`](../hosttransport/type-SharedHostOpen.md#type-SharedHostOpen) | A connection opened. |
| `type: "message"` | [`SharedHostMessage`](../hosttransport/type-SharedHostMessage.md#type-SharedHostMessage) | A protocol message arrived. |
| `type: "closed"` | [`SharedHostClosed`](../hosttransport/type-SharedHostClosed.md#type-SharedHostClosed) | A connection was lost. |
| `type: "refused"` | [`SharedHostRefused`](../hosttransport/type-SharedHostRefused.md#type-SharedHostRefused) | The session provider refused a connection. |

```rust
/// Shared-world host input, applied next tick and journaled without credentials.
#[og::union(tag = "type")]
pub enum SharedHostEvent {
    /// Name the session provider.
    host(SharedHostInfo),
    /// A connection opened.
    open(SharedHostOpen),
    /// A protocol message arrived.
    message(SharedHostMessage),
    /// A connection was lost.
    closed(SharedHostClosed),
    /// The session provider refused a connection.
    refused(SharedHostRefused),
}
```

<sub>Module `hosttransport` line 207</sub>
