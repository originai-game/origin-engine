<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`anim`](../anim.md) · [index](../index.md)

<a id="type-FlipbookInfo"></a>

### `FlipbookInfo` (struct)

What og.load.flipbook registered.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `sheet` | `FlipbookSheet` | `0` | — | — | — | What Flipbook.sheet takes. |
| `texture` | `Texture` | `0` | — | — | — | The sheet's texture (loaded with it; sampled nearest unless the sheet says `filter linear`); 0 for an `array true` sheet. |
| `array` | `TextureArray` | `0` | — | — | — | An `array true` sheet's texture array (its frames as layers, loaded with it); 0 otherwise. |
| `clips` | `readonly FlipbookClipInfo[]` | `[]` | — | — | — | Its clips, in sheet order. |
| `frames` | `number` | `0` | — | — | — | Frames in the sheet. |
| `frameWidth` | `number` | `0` | — | — | — | The first frame's width in pixels. |
| `frameHeight` | `number` | `0` | — | — | — | The first frame's height in pixels. |

```rust
/// What og.load.flipbook registered.
pub struct FlipbookInfo {
    /// What Flipbook.sheet takes.
    pub sheet: FlipbookSheet,
    /// The sheet's texture (loaded with it; sampled nearest unless the sheet says `filter linear`); 0 for an `array true` sheet.
    pub texture: Texture,
    /// An `array true` sheet's texture array (its frames as layers, loaded with it); 0 otherwise.
    pub array: TextureArray,
    /// Its clips, in sheet order.
    pub clips: List<FlipbookClipInfo>,
    /// Frames in the sheet.
    pub frames: u32,
    /// The first frame's width in pixels.
    pub frameWidth: u32,
    /// The first frame's height in pixels.
    pub frameHeight: u32,
}
```

<sub>Module `anim` line 1116</sub>
