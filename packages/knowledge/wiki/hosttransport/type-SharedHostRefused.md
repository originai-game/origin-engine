<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`hosttransport`](../hosttransport.md) · [index](../index.md)

<a id="type-SharedHostRefused"></a>

### `SharedHostRefused` (struct)

A session provider refused a connection.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `code` | `string` | `""` | — | — | — | Machine-readable refusal. |
| `message` | `string` | `""` | — | — | — | Human-readable reason. |

```rust
/// A session provider refused a connection.
pub struct SharedHostRefused {
    /// Machine-readable refusal.
    pub code: String,
    /// Human-readable reason.
    pub message: String,
}
```

<sub>Module `hosttransport` line 199</sub>
