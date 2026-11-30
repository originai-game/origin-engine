<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`load`](../load.md) · [index](../index.md)

<a id="type-FontInfo"></a>

### `FontInfo` (struct)

A loaded font's metrics, in em units unless stated.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `family` | `string` | `""` | — | — | — | The family its file names, as a font-family list calls it; empty for an icon set. |
| `weight` | `number` | `0` | — | — | — | Its default weight (OS/2's weight class, 400 regular). |
| `axes` | `readonly string[]` | `[]` | — | — | — | Its variation axes' tags (wght, wdth, opsz …); empty for a static face. |
| `ascender` | `number` | `0` | — | — | — | Ascender above the baseline. |
| `descender` | `number` | `0` | — | — | — | Descender below the baseline (negative). |
| `lineHeight` | `number` | `0` | — | — | — | Ascender minus descender plus the line gap. |
| `icons` | `number` | `0` | — | — | — | The icons of an icon set (a `file.icons` declaration of SVGs cooked like a font for UiDesc.icons.font); 0 for a text font. |

```rust
/// A loaded font's metrics, in em units unless stated.
pub struct FontInfo {
    /// The family its file names, as a font-family list calls it; empty for an icon set.
    pub family: String,
    /// Its default weight (OS/2's weight class, 400 regular).
    pub weight: f32,
    /// Its variation axes' tags (wght, wdth, opsz …); empty for a static face.
    pub axes: List<String>,
    /// Ascender above the baseline.
    pub ascender: f32,
    /// Descender below the baseline (negative).
    pub descender: f32,
    /// Ascender minus descender plus the line gap.
    pub lineHeight: f32,
    /// The icons of an icon set (a `file.icons` declaration of SVGs cooked like a font for UiDesc.icons.font); 0 for a text font.
    pub icons: u32,
}
```

<sub>Module `load` line 159</sub>
