<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`nativehost`](../nativehost.md) · [index](../index.md)

<a id="type-NativeRestartEntities"></a>

### `NativeRestartEntities` (struct)

Entities that could not be paired across a restart.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `missing` | `readonly string[]` | `[]` | — | — | — | Fresh-start entity paths absent after restart. |
| `extra` | `readonly string[]` | `[]` | — | — | — | Restarted entity paths absent from a fresh start. |

```rust
/// Entities that could not be paired across a restart.
pub struct NativeRestartEntities {
    /// Fresh-start entity paths absent after restart.
    pub missing: List<String>,
    /// Restarted entity paths absent from a fresh start.
    pub extra: List<String>,
}
```

<sub>Module `nativehost` line 42</sub>
