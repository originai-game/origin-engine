<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`nativehost`](../nativehost.md) · [index](../index.md)

<a id="type-NativeUiElement"></a>

### `NativeUiElement` (struct)

A laid-out UI element. Detail is the UI module's open inspection properties.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `id` | `string` | `""` | — | — | — | Stable element id. |
| `parent` | `string` | `""` | — | — | — | Parent id; empty for a root. |
| `path` | `string` | `""` | — | — | — | Full path through the UI tree. |
| `kind` | `string` | `""` | — | — | — | Element kind, such as button or label. |
| `disabled` | `boolean` | `false` | — | — | — | The control refuses interaction. |
| `clipped` | `boolean` | `false` | — | — | — | A container or the surface clips part of the element. |
| `text` | `string` | `""` | — | — | — | Displayed text; empty for none. |
| `role` | `string` | `""` | — | — | — | Accessibility role; empty for a presentational element. |
| `name` | `string` | `""` | — | — | — | Accessible name. |
| `value` | `string` | `""` | — | — | — | Current control value as text. |
| `states` | `readonly string[]` | `[]` | — | — | — | Active accessibility states. |
| `opaque` | `boolean` | `false` | — | — | — | The element draws an opaque background over its bounds. |
| `x` | `number` | `0` | — | — | — | Left edge in CSS pixels. |
| `y` | `number` | `0` | — | — | — | Top edge in CSS pixels. |
| `width` | `number` | `0` | — | — | — | Visible width in CSS pixels. |
| `height` | `number` | `0` | — | — | — | Visible height in CSS pixels. |
| `detail` | `Readonly<Record<string, WireValue>>` | `{}` | — | — | — | Module-owned inspection properties, including source and bindings. |

```rust
/// A laid-out UI element. Detail is the UI module's open inspection properties.
pub struct NativeUiElement {
    /// Stable element id.
    pub id: String,
    /// Parent id; empty for a root.
    pub parent: String,
    /// Full path through the UI tree.
    pub path: String,
    /// Element kind, such as button or label.
    pub kind: String,
    /// The control refuses interaction.
    pub disabled: bool,
    /// A container or the surface clips part of the element.
    pub clipped: bool,
    /// Displayed text; empty for none.
    pub text: String,
    /// Accessibility role; empty for a presentational element.
    pub role: String,
    /// Accessible name.
    pub name: String,
    /// Current control value as text.
    pub value: String,
    /// Active accessibility states.
    pub states: List<String>,
    /// The element draws an opaque background over its bounds.
    pub opaque: bool,
    /// Left edge in CSS pixels.
    pub x: f32,
    /// Top edge in CSS pixels.
    pub y: f32,
    /// Visible width in CSS pixels.
    pub width: f32,
    /// Visible height in CSS pixels.
    pub height: f32,
    /// Module-owned inspection properties, including source and bindings.
    pub detail: Map<WireValue>,
}
```

<sub>Module `nativehost` line 112</sub>
