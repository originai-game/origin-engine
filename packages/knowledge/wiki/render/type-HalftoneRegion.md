<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`render`](../render.md) · [index](../index.md)

<a id="type-HalftoneRegion"></a>

### `HalftoneRegion` (enum)

Which tones Stylise.halftone prints on.

A string: one of the variants below. The zero value is `"all"`.

| Variant | Doc |
|---|---|
| `"all"` | Every tone. |
| `"shade"` | The shade only: Ben-Day dots in the shadows while lit tones keep their colour (Hi-Fi Rush, Spider-Verse). |
| `"highlight"` | The highlights only. |

```rust
/// Which tones Stylise.halftone prints on.
pub enum HalftoneRegion {
    /// Every tone.
    all,
    /// The shade only: Ben-Day dots in the shadows while lit tones keep their colour (Hi-Fi Rush, Spider-Verse).
    shade,
    /// The highlights only.
    highlight,
}
```

<sub>Module `render` line 1940</sub>
