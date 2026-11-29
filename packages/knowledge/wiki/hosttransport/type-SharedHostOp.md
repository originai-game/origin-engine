<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`hosttransport`](../hosttransport.md) · [index](../index.md)

<a id="type-SharedHostOp"></a>

### `SharedHostOp` (union)

An ordered shared-world operation for its host.

Tagged by `op`.

| Case | Payload | Doc |
|---|---|---|
| `op: "connect"` | [`SharedHostConnect`](../hosttransport/type-SharedHostConnect.md#type-SharedHostConnect) | Open a new connection through the session provider. |
| `op: "send"` | [`SharedHostMessage`](../hosttransport/type-SharedHostMessage.md#type-SharedHostMessage) | Send a protocol message on the open connection. |
| `op: "close"` | — | Close the connection without reporting a loss. |

```rust
/// An ordered shared-world operation for its host.
#[og::union(tag = "op")]
pub enum SharedHostOp {
    /// Open a new connection through the session provider.
    connect(SharedHostConnect),
    /// Send a protocol message on the open connection.
    send(SharedHostMessage),
    /// Close the connection without reporting a loss.
    close,
}
```

<sub>Module `hosttransport` line 168</sub>
