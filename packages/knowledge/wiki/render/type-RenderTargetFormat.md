<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`render`](../render.md) · [index](../index.md)

<a id="type-RenderTargetFormat"></a>

### `RenderTargetFormat` (enum)

How a render target's colour is stored.

A string: one of the variants below. The zero value is `"ldr"`.

| Variant | Doc |
|---|---|
| `"ldr"` | 8-bit sRGB: the view's finished image (exposed with its camera's exposure and tone mapped with RenderSettings' curve), as a loaded colour texture: a monitor, a minimap, a portrait (show it with an unlit material's map or a sprite). |
| `"hdr"` | 16-bit float, linear: the view's radiance before exposure and tone mapping, exposed once with the frame that shows it: a mirror or a portal (show it as a material's emissiveMap with color black). |

```rust
/// How a render target's colour is stored.
pub enum RenderTargetFormat {
    /// 8-bit sRGB: the view's finished image (exposed with its camera's exposure and tone mapped with RenderSettings' curve), as a loaded colour texture: a monitor, a minimap, a portrait (show it with an unlit material's map or a sprite).
    ldr,
    /// 16-bit float, linear: the view's radiance before exposure and tone mapping, exposed once with the frame that shows it: a mirror or a portal (show it as a material's emissiveMap with color black).
    hdr,
}
```

<sub>Module `render` line 4700</sub>
