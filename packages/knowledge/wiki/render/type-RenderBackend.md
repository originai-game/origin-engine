<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`render`](../render.md) · [index](../index.md)

<a id="type-RenderBackend"></a>

### `RenderBackend` (enum)

The backend the renderer runs on: RenderCapabilities.backend, and the probe's hello reports it as its tier. Reference frames are filed under it.

A string: one of the variants below. The zero value is `"webgpu"`.

| Variant | Doc |
|---|---|
| `"webgpu"` | WebGPU in a browser. |
| `"vulkan"` | Native Vulkan on a GPU. |
| `"vulkan-cpu"` | Native Vulkan on a CPU rasterizer (Mesa lavapipe or llvmpipe, SwiftShader): the executors' sandboxes. Frame times there say nothing about a player's GPU. |
| `"metal"` | Native Metal. |
| `"dx12"` | Native Direct3D 12. |
| `"none"` | No renderer (a sandbox without a GPU; natively also OG_RENDERER=none): the simulation, the dumps and the world hash are the same as with one, a screenshot step writes no PNG and reports its frame unchecked, and capture answers null. |

```rust
/// The backend the renderer runs on: RenderCapabilities.backend, and the probe's hello reports it as its tier. Reference frames are filed under it.
pub enum RenderBackend {
    /// WebGPU in a browser.
    webgpu,
    /// Native Vulkan on a GPU.
    vulkan,
    /// Native Vulkan on a CPU rasterizer (Mesa lavapipe or llvmpipe, SwiftShader): the executors' sandboxes. Frame times there say nothing about a player's GPU.
    #[og::name("vulkan-cpu")]
    VulkanCpu,
    /// Native Metal.
    metal,
    /// Native Direct3D 12.
    dx12,
    /// No renderer (a sandbox without a GPU; natively also OG_RENDERER=none): the simulation, the dumps and the world hash are the same as with one, a screenshot step writes no PNG and reports its frame unchecked, and capture answers null.
    none,
}
```

<sub>Module `render` line 61</sub>
