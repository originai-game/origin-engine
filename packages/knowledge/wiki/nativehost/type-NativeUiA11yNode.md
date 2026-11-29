<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`nativehost`](../nativehost.md) · [index](../index.md)

<a id="type-NativeUiA11yNode"></a>

### `NativeUiA11yNode` (struct)

One accessible element and its rectangle.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `path` | `string` | `""` | — | — | — | Full element path. |
| `role` | `string` | `""` | — | — | — | Accessibility role. |
| `states` | `readonly string[]` | `[]` | — | — | — | Active accessibility states. |
| `rect` | `readonly number[]` | `[]` | — | — | — | Visible x, y, width and height in CSS pixels. |

```rust
/// One accessible element and its rectangle.
pub struct NativeUiA11yNode {
    /// Full element path.
    pub path: String,
    /// Accessibility role.
    pub role: String,
    /// Active accessibility states.
    pub states: List<String>,
    /// Visible x, y, width and height in CSS pixels.
    pub rect: List<f32>,
}
```

<sub>Module `nativehost` line 150</sub>
