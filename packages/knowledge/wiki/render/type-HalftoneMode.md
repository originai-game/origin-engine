<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`render`](../render.md) · [index](../index.md)

<a id="type-HalftoneMode"></a>

### `HalftoneMode` (enum)

How Stylise.halftone inks the frame.

A string: one of the variants below. The zero value is `"ink"`.

| Variant | Doc |
|---|---|
| `"ink"` | One ink (halftoneColor) on paper: dots larger where the image is darker. |
| `"cmyk"` | Four-colour process print, as comics were printed: the colour split into cyan, magenta, yellow and black (grey component replacement), each a dot screen at its classic angle from halftoneAngle, the inks multiplied on white paper. |

```rust
/// How Stylise.halftone inks the frame.
pub enum HalftoneMode {
    /// One ink (halftoneColor) on paper: dots larger where the image is darker.
    ink,
    /// Four-colour process print, as comics were printed: the colour split into cyan, magenta, yellow and black (grey component replacement), each a dot screen at its classic angle from halftoneAngle, the inks multiplied on white paper.
    cmyk,
}
```

<sub>Module `render` line 1928</sub>
