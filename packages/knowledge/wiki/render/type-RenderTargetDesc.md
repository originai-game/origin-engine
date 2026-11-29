<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`render`](../render.md) · [index](../index.md)

<a id="type-RenderTargetDesc"></a>

### `RenderTargetDesc` (desc struct)

A render target's size and storage, as three.js WebGLRenderTarget's width, height, type and depthTexture.

A desc: every field may be omitted and takes its default; `{}` is valid.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `width` | `number` | `512` | ≥ 1 | — | — | Its width in texels. |
| `height` | `number` | `512` | ≥ 1 | — | — | Its height in texels. |
| `format` | `RenderTargetFormat` | `"ldr"` | — | — | — | How its colour is stored. |
| `depth` | `boolean` | `false` | — | — | — | Keep the view's depth too, as a second texture (RenderTargetInfo.depthTexture): linear view depth from near (0) to far (1) in rgb, of the opaque meshes and models, alpha cuts applied (transparent meshes, sprites and particles write none), on every tier (RenderCapabilities.renderTargetDepth). |

```rust
/// A render target's size and storage, as three.js WebGLRenderTarget's width, height, type and depthTexture.
#[og::desc]
pub struct RenderTargetDesc {
    /// Its width in texels.
    #[og::default(512)]
    #[og::min(1)]
    pub width: u32,
    /// Its height in texels.
    #[og::default(512)]
    #[og::min(1)]
    pub height: u32,
    /// How its colour is stored.
    pub format: RenderTargetFormat,
    /// Keep the view's depth too, as a second texture (RenderTargetInfo.depthTexture): linear view depth from near (0) to far (1) in rgb, of the opaque meshes and models, alpha cuts applied (transparent meshes, sprites and particles write none), on every tier (RenderCapabilities.renderTargetDepth).
    pub depth: bool,
}
```

<sub>Module `render` line 4718</sub>
