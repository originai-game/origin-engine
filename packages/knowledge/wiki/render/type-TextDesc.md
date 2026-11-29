<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`render`](../render.md) · [index](../index.md)

<a id="type-TextDesc"></a>

### `TextDesc` (desc struct)

A line or block of text, drawn from the frame's glyph atlas, in the world's xy plane facing +z, drawn this frame only (immediate mode: submit it every tick it should show).

A desc: every field may be omitted and takes its default; `{}` is valid.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `font` | `Font \| null` | `null` | — | — | — | The font from og.load.font; null draws nothing. |
| `text` | `string` | `""` | — | — | — | The text; `\n` starts a new line. |
| `position` | `Vector3` | `{ x: 0, y: 0, z: 0 }` | — | `m` | — | The baseline origin of the first line. |
| `size` | `number` | `1` | ≥ 0 | — | — | The em size in world units. |
| `rotation` | `number` | `0` | — | `rad` | — | Rotation about +z. |
| `color` | `Color` | `{ r: 1, g: 1, b: 1 }` | — | — | — | The linear colour. |
| `opacity` | `number` | `1` | 0 … 1 | — | — | The alpha. |
| `layer` | `number` | `0` | — | — | — | Draw order among sprites and text; higher draws on top. |
| `align` | `TextAlign` | `"start"` | — | — | — | How each line sits on `position`: start puts its left end there, center its middle, end its right end. |
| `outline` | `number` | `0` | 0 … 1 | — | — | World text: an outline around the glyphs, as a fraction (0 to 1) of the widest the font's distance range allows (a font cooked with a larger px_range takes thicker outlines). |
| `outlineColor` | `Color` | `{ r: 0, g: 0, b: 0 }` | — | — | — | The outline's linear colour. |
| `facing` | `SpriteFacing` | `"none"` | — | — | — | World text as a billboard (SpriteFacing): none keeps it in the world's xy plane; camera turns it into each camera's view plane; cameraY stands it upright. It turns as one panel about `position`, sorts among the transparent meshes by that point's view depth and is not culled. Screen text ignores it. |
| `screen` | `boolean` | `false` | — | — | — | Draw in screen space over the finished frame: position is the first baseline's origin in CSS pixels from the top left, y down, size in CSS pixels, rotation clockwise. With og.ui: under every UI element at a layer up to UI_LAYER (1000), over every one above it. |
| `clip` | `[number, number, number, number] \| null` | `null` | — | — | — | Screen text: cut to [x, y, width, height] in CSS pixels, per pixel; null draws it whole. |

```rust
/// A line or block of text, drawn from the frame's glyph atlas, in the world's xy plane facing +z, drawn this frame only (immediate mode: submit it every tick it should show).
#[og::desc]
pub struct TextDesc {
    /// The font from og.load.font; null draws nothing.
    pub font: Option<Font>,
    /// The text; `\n` starts a new line.
    pub text: String,
    /// The baseline origin of the first line.
    #[og::unit(m)]
    pub position: Vector3,
    /// The em size in world units.
    #[og::default(1)]
    #[og::min(0)]
    pub size: f32,
    /// Rotation about +z.
    #[og::unit(rad)]
    pub rotation: f32,
    /// The linear colour.
    #[og::default(1, 1, 1)]
    pub color: Color,
    /// The alpha.
    #[og::default(1)]
    #[og::min(0)]
    #[og::max(1)]
    pub opacity: f32,
    /// Draw order among sprites and text; higher draws on top.
    pub layer: i32,
    /// How each line sits on `position`: start puts its left end there, center its middle, end its right end.
    pub align: TextAlign,
    /// World text: an outline around the glyphs, as a fraction (0 to 1) of the widest the font's distance range allows (a font cooked with a larger px_range takes thicker outlines).
    #[og::min(0)]
    #[og::max(1)]
    pub outline: f32,
    /// The outline's linear colour.
    pub outlineColor: Color,
    /// World text as a billboard (SpriteFacing): none keeps it in the world's xy plane; camera turns it into each camera's view plane; cameraY stands it upright. It turns as one panel about `position`, sorts among the transparent meshes by that point's view depth and is not culled. Screen text ignores it.
    pub facing: SpriteFacing,
    /// Draw in screen space over the finished frame: position is the first baseline's origin in CSS pixels from the top left, y down, size in CSS pixels, rotation clockwise. With og.ui: under every UI element at a layer up to UI_LAYER (1000), over every one above it.
    pub screen: bool,
    /// Screen text: cut to [x, y, width, height] in CSS pixels, per pixel; null draws it whole.
    pub clip: Option<Array<f32, 4>>,
}
```

<sub>Module `render` line 2794</sub>
