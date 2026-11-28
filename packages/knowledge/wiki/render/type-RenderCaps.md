<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`render`](../render.md) · [index](../index.md)

<a id="type-RenderCaps"></a>

### `RenderCaps` (struct)

What the device can do under RenderCapabilities.tier, as og-render's Caps: every decision the renderer makes about the device reads this set. All false without a renderer.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `compute` | `boolean` | `false` | — | — | — | Compute passes. |
| `mrt` | `boolean` | `false` | — | — | — | More than one colour attachment in a render pass. |
| `asyncPipelines` | `boolean` | `false` | — | — | — | Pipelines compiled off the frame: on worker threads natively, asked for asynchronously on the web. |
| `timestamps` | `boolean` | `false` | — | — | — | Timestamp queries granted by the device (gpuTimestamps also needs a build that keeps them). |
| `indirect` | `boolean` | `false` | — | — | — | Indirect draws and dispatches. |
| `indirectFirstInstance` | `boolean` | `false` | — | — | — | Indirect draws with a first instance. |
| `fragmentStorage` | `boolean` | `false` | — | — | — | Storage written from fragment shaders. |
| `vertexStorage` | `boolean` | `false` | — | — | — | Storage read in the vertex stage. |
| `independentBlend` | `boolean` | `false` | — | — | — | Colour targets of one pipeline blended each their own way: order-independent transparency's targets and the 2D lights' directions need it. |
| `rg32Storage` | `boolean` | `false` | — | — | — | Storage bindings of two-channel 32-bit textures: scattered impostor cards take the depth prepass's surface with it, and search their frames again without it. |
| `rg32Renderable` | `boolean` | `false` | — | — | — | Render-attachment support for rg32float textures (2D shadow maps and dual-channel float targets); falls back to rgba16float without it. |
| `highBindingSlots` | `boolean` | `false` | — | — | — | Extended per-stage binding budgets (at least 24 sampled textures and 8 storage buffers per stage) beyond WebGPU compatibility limits. |
| `rg11b10Renderable` | `boolean` | `false` | — | — | — | Render-attachment support for packed 32-bit HDR RGB (rg11b10ufloat) post-processing targets. |
| `depthClipControl` | `boolean` | `false` | — | — | — | Unclipped depth (depth-clip-control), preventing near-plane shadow pancaking clips on directional shadow cascades. |
| `shaderF16` | `boolean` | `false` | — | — | — | Native 16-bit floating-point WGSL arithmetic (shader-f16) for half-precision post-processing passes. |
| `subgroup` | `boolean` | `false` | — | — | — | Subgroup / warp wave intrinsics (subgroups) for 256-lane prefix scans and reductions. |
| `multiDrawIndirectCount` | `boolean` | `false` | — | — | — | Hardware multi-draw indirect coalescing across contiguous compatible draw batches. |
| `bindlessTextures` | `boolean` | `false` | — | — | — | Native bindless sampled texture arrays with non-uniform indexing (1024-slot shared material table). |

```rust
/// What the device can do under RenderCapabilities.tier, as og-render's Caps: every decision the renderer makes about the device reads this set. All false without a renderer.
pub struct RenderCaps {
    /// Compute passes.
    pub compute: bool,
    /// More than one colour attachment in a render pass.
    pub mrt: bool,
    /// Pipelines compiled off the frame: on worker threads natively, asked for asynchronously on the web.
    pub asyncPipelines: bool,
    /// Timestamp queries granted by the device (gpuTimestamps also needs a build that keeps them).
    pub timestamps: bool,
    /// Indirect draws and dispatches.
    pub indirect: bool,
    /// Indirect draws with a first instance.
    pub indirectFirstInstance: bool,
    /// Storage written from fragment shaders.
    pub fragmentStorage: bool,
    /// Storage read in the vertex stage.
    pub vertexStorage: bool,
    /// Colour targets of one pipeline blended each their own way: order-independent transparency's targets and the 2D lights' directions need it.
    pub independentBlend: bool,
    /// Storage bindings of two-channel 32-bit textures: scattered impostor cards take the depth prepass's surface with it, and search their frames again without it.
    pub rg32Storage: bool,
    /// Render-attachment support for rg32float textures (2D shadow maps and dual-channel float targets); falls back to rgba16float without it.
    pub rg32Renderable: bool,
    /// Extended per-stage binding budgets (at least 24 sampled textures and 8 storage buffers per stage) beyond WebGPU compatibility limits.
    pub highBindingSlots: bool,
    /// Render-attachment support for packed 32-bit HDR RGB (rg11b10ufloat) post-processing targets.
    pub rg11b10Renderable: bool,
    /// Unclipped depth (depth-clip-control), preventing near-plane shadow pancaking clips on directional shadow cascades.
    pub depthClipControl: bool,
    /// Native 16-bit floating-point WGSL arithmetic (shader-f16) for half-precision post-processing passes.
    pub shaderF16: bool,
    /// Subgroup / warp wave intrinsics (subgroups) for 256-lane prefix scans and reductions.
    pub subgroup: bool,
    /// Hardware multi-draw indirect coalescing across contiguous compatible draw batches.
    pub multiDrawIndirectCount: bool,
    /// Native bindless sampled texture arrays with non-uniform indexing (1024-slot shared material table).
    pub bindlessTextures: bool,
}
```

<sub>Module `render` line 90</sub>
