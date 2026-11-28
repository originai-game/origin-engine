<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`probe`](../probe.md) · [index](../index.md)

<a id="type-MarkedCapture"></a>

### `MarkedCapture` (struct)

A capture with numbered boxes drawn over its UI elements and entities, and what each number is.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `tick` | `number` | `0` | — | — | — | The tick the frame shows. |
| `width` | `number` | `0` | — | — | — | Width in pixels. |
| `height` | `number` | `0` | — | — | — | Height in pixels. |
| `scale` | `number` | `0` | — | — | — | The PNG's pixels per CSS pixel of the play surface. |
| `png` | `string` | `""` | — | — | — | The PNG with the marks drawn, base64. |
| `marks` | `readonly Mark[]` | `[]` | — | — | — | Each number on the image: the UI elements first in reading order (top to bottom, then left to right), then the entities nearest first. |
| `omitted` | `number` | `0` | — | — | — | Marks left out beyond max. |

```rust
/// A capture with numbered boxes drawn over its UI elements and entities, and what each number is.
pub struct MarkedCapture {
    /// The tick the frame shows.
    pub tick: u32,
    /// Width in pixels.
    pub width: u32,
    /// Height in pixels.
    pub height: u32,
    /// The PNG's pixels per CSS pixel of the play surface.
    pub scale: f32,
    /// The PNG with the marks drawn, base64.
    pub png: String,
    /// Each number on the image: the UI elements first in reading order (top to bottom, then left to right), then the entities nearest first.
    pub marks: List<Mark>,
    /// Marks left out beyond max.
    pub omitted: u32,
}
```

<sub>Module `probe` line 380</sub>
