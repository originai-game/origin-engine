<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`hosttransport`](../hosttransport.md) · [index](../index.md)

<a id="type-RoomHostError"></a>

### `RoomHostError` (struct)

A room operation was refused.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `op` | `string` | `""` | — | — | — | Operation being answered. |
| `code` | `string` | `""` | — | — | — | Machine-readable refusal. |
| `message` | `string` | `""` | — | — | — | Human-readable reason. |

```rust
/// A room operation was refused.
pub struct RoomHostError {
    /// Operation being answered.
    pub op: String,
    /// Machine-readable refusal.
    pub code: String,
    /// Human-readable reason.
    pub message: String,
}
```

<sub>Module `hosttransport` line 127</sub>
