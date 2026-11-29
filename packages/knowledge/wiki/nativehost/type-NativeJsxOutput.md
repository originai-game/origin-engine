<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`nativehost`](../nativehost.md) · [index](../index.md)

<a id="type-NativeJsxOutput"></a>

### `NativeJsxOutput` (struct)

Compiled JavaScript and its external source-map document (JSON text).

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `code` | `string` | `""` | — | — | — | Compiled JavaScript module text. |
| `map` | `string` | `""` | — | — | — | Source-map JSON document text. |
| `warnings` | `readonly string[]` | `[]` | — | — | — | Compiler diagnostics that did not refuse the module. |

```rust
/// Compiled JavaScript and its external source-map document (JSON text).
pub struct NativeJsxOutput {
    /// Compiled JavaScript module text.
    pub code: String,
    /// Source-map JSON document text.
    pub map: String,
    /// Compiler diagnostics that did not refuse the module.
    pub warnings: List<String>,
}
```

<sub>Module `nativehost` line 80</sub>
