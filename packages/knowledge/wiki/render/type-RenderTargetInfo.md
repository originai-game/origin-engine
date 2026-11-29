<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`render`](../render.md) · [index](../index.md)

<a id="type-RenderTargetInfo"></a>

### `RenderTargetInfo` (struct)

What og.render.renderTarget made.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `target` | `RenderTarget` | `0` | — | — | — | The target, for CameraView.target and Mirror.target. |
| `texture` | `Texture` | `0` | — | — | — | Its colour: any material map, og.Sprite, og.render.sprite or og.ui image shows it, as drawn by the last camera that drew into it (transparent black before). |
| `depthTexture` | `Texture` | `0` | — | — | — | Its depth (RenderTargetDesc.depth); 0 without. |
| `width` | `number` | `0` | — | — | — | Its width in texels. |
| `height` | `number` | `0` | — | — | — | Its height in texels. |

```rust
/// What og.render.renderTarget made.
pub struct RenderTargetInfo {
    /// The target, for CameraView.target and Mirror.target.
    pub target: RenderTarget,
    /// Its colour: any material map, og.Sprite, og.render.sprite or og.ui image shows it, as drawn by the last camera that drew into it (transparent black before).
    pub texture: Texture,
    /// Its depth (RenderTargetDesc.depth); 0 without.
    pub depthTexture: Texture,
    /// Its width in texels.
    pub width: u32,
    /// Its height in texels.
    pub height: u32,
}
```

<sub>Module `render` line 4737</sub>
