<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`render`](../render.md) · [index](../index.md)

<a id="type-TextMetrics"></a>

### `TextMetrics` (struct)

The extent of a laid-out text, in world units.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `width` | `number` | `0` | — | — | — | The widest line's advance. |
| `height` | `number` | `0` | — | — | — | Lines times the font's line height. |
| `lines` | `number` | `0` | — | — | — | How many lines. |

```rust
/// The extent of a laid-out text, in world units.
pub struct TextMetrics {
    /// The widest line's advance.
    pub width: f32,
    /// Lines times the font's line height.
    pub height: f32,
    /// How many lines.
    pub lines: u32,
}
```

<sub>Module `render` line 2850</sub>
