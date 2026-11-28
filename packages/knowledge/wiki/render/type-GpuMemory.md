<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`render`](../render.md) · [index](../index.md)

<a id="type-GpuMemory"></a>

### `GpuMemory` (struct)

The GPU memory the renderer holds, counted where it creates each texture and buffer (sizes as allocated, without the driver's alignment and padding).

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `textures` | `number` | `0` | — | `bytes` | — | The scene's textures (every mip level as uploaded), texture arrays, environment maps, palettes, colour LUTs and the image-based light. |
| `meshes` | `number` | `0` | — | `bytes` | — | The meshes' vertex and index buffers and their skins. |
| `renderTargets` | `number` | `0` | — | `bytes` | — | Textures drawn into: og.render.renderTarget's, the frame's targets at the scene's size (the render scale included), the output, TAA's history, the shadow maps, the UI's glass, the reflection probes' faces and the volumetric fog. |
| `buffers` | `number` | `0` | — | `bytes` | — | The renderer's own buffers: instances, uniforms, light tables. |
| `total` | `number` | `0` | — | `bytes` | — | All four. |

```rust
/// The GPU memory the renderer holds, counted where it creates each texture and buffer (sizes as allocated, without the driver's alignment and padding).
pub struct GpuMemory {
    /// The scene's textures (every mip level as uploaded), texture arrays, environment maps, palettes, colour LUTs and the image-based light.
    #[og::unit(bytes)]
    pub textures: f64,
    /// The meshes' vertex and index buffers and their skins.
    #[og::unit(bytes)]
    pub meshes: f64,
    /// Textures drawn into: og.render.renderTarget's, the frame's targets at the scene's size (the render scale included), the output, TAA's history, the shadow maps, the UI's glass, the reflection probes' faces and the volumetric fog.
    #[og::unit(bytes)]
    pub renderTargets: f64,
    /// The renderer's own buffers: instances, uniforms, light tables.
    #[og::unit(bytes)]
    pub buffers: f64,
    /// All four.
    #[og::unit(bytes)]
    pub total: f64,
}
```

<sub>Module `render` line 3600</sub>
