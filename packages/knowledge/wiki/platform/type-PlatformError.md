<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`platform`](../platform.md) · [index](../index.md)

<a id="type-PlatformError"></a>

### `PlatformError` (struct)

Why a call failed.

Errors carry the Player's stable codes: offline, timeout, invalid, unauthorized, not_found, conflict, too_large, rate_limited, unavailable, failed, cancelled (the player backed out of a purchase, an ad or a share sheet) and no_fill (no ad to show now); retryable is true for offline, timeout, unavailable, rate_limited and no_fill.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `code` | `string` | `""` | — | — | — | offline, timeout, invalid, unauthorized, not_found, conflict, too_large, rate_limited, unavailable, failed, cancelled or no_fill. |
| `message` | `string` | `""` | — | — | — | What happened, in words. |
| `retryable` | `boolean` | `false` | — | — | — | Whether the same call may succeed later. |
| `revision` | `number` | `0` | — | — | — | For a conflict of a conditional write: the revision the key is at now (read it again, merge, write at it); 0 otherwise. |

```rust
/// Why a call failed.
/// Errors carry the Player's stable codes: offline, timeout, invalid, unauthorized, not_found, conflict, too_large, rate_limited, unavailable, failed, cancelled (the player backed out of a purchase, an ad or a share sheet) and no_fill (no ad to show now); retryable is true for offline, timeout, unavailable, rate_limited and no_fill.
pub struct PlatformError {
    /// offline, timeout, invalid, unauthorized, not_found, conflict, too_large, rate_limited, unavailable, failed, cancelled or no_fill.
    pub code: String,
    /// What happened, in words.
    pub message: String,
    /// Whether the same call may succeed later.
    pub retryable: bool,
    /// For a conflict of a conditional write: the revision the key is at now (read it again, merge, write at it); 0 otherwise.
    pub revision: u32,
}
```

<sub>Module `platform` line 120</sub>
