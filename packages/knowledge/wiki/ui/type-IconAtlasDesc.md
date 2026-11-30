<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`ui`](../ui.md) · [index](../index.md)

<a id="type-IconAtlasDesc"></a>

### `IconAtlasDesc` (desc struct)

The icon atlas: a texture of equal cells in a grid, named in reading order, or an icon set cooked like a font (font).

A desc: every field may be omitted and takes its default; `{}` is valid.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `font` | `Font \| null` | `null` | — | — | — | An icon set from og.load.font (a `file.icons` naming SVGs, such as the UI kit's iconoir set): its icons are distance-field glyphs, crisp at any size and tinted by their ink, named by the set; texture, columns, rows and names are then not used. |
| `texture` | `Texture \| null` | `null` | — | — | — | The atlas texture, from og.load.texture. |
| `columns` | `number` | `1` | ≥ 1 | — | — | Cells across. |
| `rows` | `number` | `1` | ≥ 1 | — | — | Cells down. |
| `names` | `readonly string[]` | `[]` | — | — | — | Each cell's name, in reading order: a document's `<og-icon>` draws a cell by its name. |
| `pictures` | `boolean` | `false` | — | — | — | The cells are full-colour pictures, such as item art: drawn in their own colours, as an `<img>` is, whatever the icon's `color`. false: they are masks drawn in the icon's `color`, as a CSS `mask-image` over `currentColor` is. An icon set (font) is always masks. |

```rust
/// The icon atlas: a texture of equal cells in a grid, named in reading order, or an icon set cooked like a font (font).
#[og::desc]
pub struct IconAtlasDesc {
    /// An icon set from og.load.font (a `file.icons` naming SVGs, such as the UI kit's iconoir set): its icons are distance-field glyphs, crisp at any size and tinted by their ink, named by the set; texture, columns, rows and names are then not used.
    pub font: Option<Font>,
    /// The atlas texture, from og.load.texture.
    pub texture: Option<Texture>,
    /// Cells across.
    #[og::default(1)]
    #[og::min(1)]
    pub columns: u32,
    /// Cells down.
    #[og::default(1)]
    #[og::min(1)]
    pub rows: u32,
    /// Each cell's name, in reading order: a document's `<og-icon>` draws a cell by its name.
    pub names: List<String>,
    /// The cells are full-colour pictures, such as item art: drawn in their own colours, as an `<img>` is, whatever the icon's `color`. false: they are masks drawn in the icon's `color`, as a CSS `mask-image` over `currentColor` is. An icon set (font) is always masks.
    pub pictures: bool,
}
```

<sub>Module `ui` line 504</sub>
