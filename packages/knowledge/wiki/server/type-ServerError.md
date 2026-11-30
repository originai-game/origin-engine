<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`server`](../server.md) · [index](../index.md)

<a id="type-ServerError"></a>

### `ServerError` (struct)

Why a server call failed.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `code` | `string` | `""` | — | — | — | Stable error code: offline, timeout, invalid, unauthorized, not_found, conflict, too_large, rate_limited, unavailable or failed. |
| `message` | `string` | `""` | — | — | — | Human-readable error message. |
| `retryable` | `boolean` | `false` | — | — | — | Whether the same call may succeed if retried later. |

```rust
/// Why a server call failed.
pub struct ServerError {
    /// Stable error code: offline, timeout, invalid, unauthorized, not_found, conflict, too_large, rate_limited, unavailable or failed.
    pub code: String,
    /// Human-readable error message.
    pub message: String,
    /// Whether the same call may succeed if retried later.
    pub retryable: bool,
}
```

<sub>Module `server` line 17</sub>
