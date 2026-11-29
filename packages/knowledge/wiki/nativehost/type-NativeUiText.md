<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`nativehost`](../nativehost.md) · [index](../index.md)

<a id="type-NativeUiText"></a>

### `NativeUiText` (struct)

A drawn text line, in CSS pixels and linear RGBA.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `text` | `string` | `""` | — | — | — | Text as drawn. |
| `size` | `number` | `0` | — | — | — | Font size in CSS pixels. |
| `bounds` | `readonly number[]` | `[]` | — | — | — | Line x, y, width and height in CSS pixels. |
| `clip` | `readonly number[]` | `[]` | — | — | — | Clip x, y, width and height in CSS pixels. |
| `color` | `readonly number[]` | `[]` | — | — | — | Linear red, green, blue and alpha. |
| `source` | `NativeUiTextSource \| null` | `null` | — | — | — | Emitting element metadata, or null when unavailable. |

```rust
/// A drawn text line, in CSS pixels and linear RGBA.
pub struct NativeUiText {
    /// Text as drawn.
    pub text: String,
    /// Font size in CSS pixels.
    pub size: f32,
    /// Line x, y, width and height in CSS pixels.
    pub bounds: List<f32>,
    /// Clip x, y, width and height in CSS pixels.
    pub clip: List<f32>,
    /// Linear red, green, blue and alpha.
    pub color: List<f32>,
    /// Emitting element metadata, or null when unavailable.
    pub source: Option<NativeUiTextSource>,
}
```

<sub>Module `nativehost` line 204</sub>
