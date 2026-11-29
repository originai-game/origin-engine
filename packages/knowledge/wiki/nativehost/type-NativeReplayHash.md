<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`nativehost`](../nativehost.md) · [index](../index.md)

<a id="type-NativeReplayHash"></a>

### `NativeReplayHash` (struct)

Portable world hash and the table used when the caller requested discovery.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `hash` | `string` | `""` | — | — | — | Sixteen hexadecimal digits. |
| `table` | `Readonly<Record<string, readonly string[]>> \| null` | `null` | — | — | — | Type names mapped to their fields; null when the caller supplied a table. |

```rust
/// Portable world hash and the table used when the caller requested discovery.
pub struct NativeReplayHash {
    /// Sixteen hexadecimal digits.
    pub hash: String,
    /// Type names mapped to their fields; null when the caller supplied a table.
    pub table: Option<Map<List<String>>>,
}
```

<sub>Module `nativehost` line 5</sub>
