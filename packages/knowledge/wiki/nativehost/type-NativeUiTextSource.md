<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`nativehost`](../nativehost.md) · [index](../index.md)

<a id="type-NativeUiTextSource"></a>

### `NativeUiTextSource` (struct)

The element that emitted a drawn text line.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `path` | `string \| null` | `null` | — | — | — | Emitting element path, or null after it departed. |
| `clipped` | `boolean` | `false` | — | — | — | The emitting element is clipped. |

```rust
/// The element that emitted a drawn text line.
pub struct NativeUiTextSource {
    /// Emitting element path, or null after it departed.
    pub path: Option<String>,
    /// The emitting element is clipped.
    pub clipped: bool,
}
```

<sub>Module `nativehost` line 196</sub>
