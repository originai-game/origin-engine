<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`server`](../server.md) · [index](../index.md)

<a id="type-ServerHostError"></a>

### `ServerHostError` (struct)

A server host's refusal; omitted retryability follows the error code.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `code` | `string` | `"failed"` | — | — | — | Stable error code. |
| `message` | `string` | `""` | — | — | — | Human-readable error message. |
| `retryable` | `boolean` | `false` | — | — | optional | Whether retrying may succeed; omitted follows the error code. |

```rust
/// A server host's refusal; omitted retryability follows the error code.
pub struct ServerHostError {
    /// Stable error code.
    #[og::default("failed")]
    pub code: String,
    /// Human-readable error message.
    pub message: String,
    /// Whether retrying may succeed; omitted follows the error code.
    #[og::optional]
    pub retryable: bool,
}
```

<sub>Module `server` line 56</sub>
