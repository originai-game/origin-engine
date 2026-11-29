<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`game`](../game.md) · [index](../index.md)

<a id="type-EngineCursorImage"></a>

### `EngineCursorImage` (struct)

A loaded CSS cursor image and its hotspot.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `width` | `number` | `0` | — | — | — | Image width in pixels. |
| `height` | `number` | `0` | — | — | — | Image height in pixels. |
| `rgba` | `string` | `""` | — | — | — | Row-major, straight-alpha sRGB RGBA8 pixels in base64. |
| `hotspot` | `[number, number]` | `[0, 0]` | — | — | — | Pointer x and y in image pixels. |

```rust
/// A loaded CSS cursor image and its hotspot.
pub struct EngineCursorImage {
    /// Image width in pixels.
    pub width: u32,
    /// Image height in pixels.
    pub height: u32,
    /// Row-major, straight-alpha sRGB RGBA8 pixels in base64.
    pub rgba: String,
    /// Pointer x and y in image pixels.
    pub hotspot: Array<u32, 2>,
}
```

<sub>Module `game` line 155</sub>
