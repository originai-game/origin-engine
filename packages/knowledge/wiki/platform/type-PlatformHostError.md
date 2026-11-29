<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`platform`](../platform.md) · [index](../index.md)

<a id="type-PlatformHostError"></a>

### `PlatformHostError` (struct)

A provider's refusal; omitted retryability follows the error code.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `code` | `string` | `"failed"` | — | — | — | The provider's error code. |
| `message` | `string` | `""` | — | — | — | What happened, in words. |
| `retryable` | `boolean` | `false` | — | — | optional | Whether the same call may succeed later; absent follows the code. |
| `revision` | `number` | `0` | — | — | optional | The current revision for a conditional-write conflict. |

```rust
/// A provider's refusal; omitted retryability follows the error code.
pub struct PlatformHostError {
    /// The provider's error code.
    #[og::default("failed")]
    pub code: String,
    /// What happened, in words.
    pub message: String,
    /// Whether the same call may succeed later; absent follows the code.
    #[og::optional]
    pub retryable: bool,
    /// The current revision for a conditional-write conflict.
    #[og::optional]
    pub revision: u32,
}
```

<sub>Module `platform` line 160</sub>
