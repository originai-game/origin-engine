<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`render`](../render.md) · [index](../index.md)

<a id="type-RenderCapabilities"></a>

### `RenderCapabilities` (struct)

What the renderer can do on this device. Backend limits are reported here, never by missing members.

#### Device

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `backend` | `RenderBackend` | `"webgpu"` | — | — | — | The backend (none without a renderer). |
| `tier` | `RenderTier` | `"full"` | — | — | — | The feature set the renderer was made for (full without a renderer). |
| `caps` | `RenderCaps` | `{ compute: false, mrt: false, asyncPipelines: false, timestamps: false, indirect: false, indirectFirstInstance: false, fragmentStorage: false, vertexStorage: false, independentBlend: false, rg32Storage: false, rg32Renderable: false, highBindingSlots: false, rg11b10Renderable: false, depthClipControl: false, shaderF16: false, subgroup: false, multiDrawIndirectCount: false, bindlessTextures: false }` | — | — | — | What the device can do under tier. |
| `compute` | `boolean` | `false` | — | — | — | Whether compute passes run (GPU culling, GPU particles). |
| `antialias` | `Antialias` | `"tier"` | — | — | — | The antialiasing the device resolved RenderOptions.antialias to. |
| `hdrSupported` | `boolean` | `false` | — | — | — | Whether this surface can be configured for extended-range (HDR) output. This is surface-path support, not a measurement of the monitor or current OS HDR headroom. False without a surface. |
| `hdr` | `boolean` | `false` | — | — | — | Whether the surface presents extended range (RenderOptions.output): the tone curve ends at the headroom instead of SDR white and `(dynamic-range: high)` matches. False without a surface. Paint, ink and quantization stay SDR; captures are clipped SDR previews. |
| `wideGamut` | `boolean` | `false` | — | — | — | Whether the surface presents the Display P3 gamut, at standard or extended range (RenderOptions.output): CSS colours outside sRGB (`color(display-p3 …)`, a wide `oklch()`) keep their gamut and the UI's `(color-gamut: p3)` matches. False without a surface. |

#### Lights and shadows

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `maxLights` | `number` | `0` | — | — | — | How many point and spot lights one frame draws (MAX_LIGHTS on every tier). |
| `maxShadowedLights` | `number` | `0` | — | — | — | How many point and spot lights cast shadows in one frame (8); past it, the shadowed lights brightest at the camera keep theirs. |

#### Antialiasing

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `maxMsaaSamples` | `number` | `0` | — | — | — | The samples per pixel the scene is multisampled at, which caps RenderSettings.msaaSamples: 4 where antialias resolved to msaa4 when the renderer was made, 1 where it resolved to taa, fxaa or off, 0 without a renderer. It stays 4 while RenderSettings.msaaSamples 1 draws FXAA. |
| `pointShadows` | `PointShadows` | `"auto"` | — | — | — | How point lights' shadows are stored on this device: cube or paraboloid (what RenderOptions.pointShadows resolved to). |

#### Target

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `width` | `number` | `0` | — | — | — | The render target width in device pixels. |
| `height` | `number` | `0` | — | — | — | The render target height in device pixels. |

#### Stylisation

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `stylise` | `readonly string[]` | `[]` | — | — | — | The Stylise and MaterialStyle primitive groups this renderer draws, by name (pixel, posterize, dither, paint, watercolor, surfaceSpace, toon, outline, wireframe, ...). A look that uses one this list lacks still applies; that primitive is not drawn. |

#### Reflections and targets

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `ssr` | `boolean` | `false` | — | — | — | Whether PostEffects.ssr draws: true with a renderer, false without one. |
| `reflectionProbes` | `number` | `0` | — | — | — | How many og.ReflectionProbe components one frame samples (MAX_REFLECTION_PROBES on every tier). |
| `renderTargetDepth` | `boolean` | `false` | — | — | — | Whether a render target made with `depth` gets its view's depth drawn: true with a renderer, false without one. The depth comes from the view's own depth prepass of its opaque meshes into a linear-depth colour target, never from its depth buffer. |
| `maxRenderTargetSize` | `number` | `0` | — | — | — | The largest side of a render target (the device's largest 2D texture). |

#### Post and fog

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `maxCustomPosts` | `number` | `0` | — | — | — | The most custom post passes a frame runs: 8 on every tier, PostEffects.custom's capacity. |
| `volumetricFog` | `VolumetricFog` | `"froxel"` | — | — | — | How Fog.volumetric is drawn on this device: a froxel grid or a raymarch along each pixel's view ray, each lit by the sun through its shadows and by the point, spot and rect lights around each sample (up to volumetricLights of them) through their shadows and cookies. |
| `volumetricLights` | `number` | `0` | — | — | — | The most point, spot and rect lights that light one sample of Fog.volumetric: those of its screen cluster, MAX_CLUSTER_LIGHTS (64) in the froxel grid, 8 in the raymarch, the brightest at the camera first. |

#### Cookies

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `maxLightCookies` | `number` | `0` | — | — | — | The most light cookie layers one frame draws (24 on every tier): a SpotLight.cookie takes one, a PointLight.cookie six, and a texture lights of one kind share takes its layers once. Cookies past it, in the order of their lights' entities, are not drawn, and the log warns. |

#### Timing

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `gpuTimestamps` | `boolean` | `false` | — | — | — | Whether the device times each render pass on the GPU (timestamp queries: Vulkan, Metal and D3D12 adapters that have them, WebGPU with `timestamp-query`; never in a publish build, which leaves the queries out): ProbeTimings.gpuPasses and the trace's gpu thread are filled only where it is true. |

#### Filtering

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `spriteAnisotropy` | `number` | `0` | — | — | — | The anisotropic filtering of sprites and og.ui's images (never text): 16 where the device filters anisotropically (WebGPU, Vulkan, Metal, DX12), 1 where it has none and on a software rasterizer, 0 without a renderer. Above 1 an image squeezed along one axis keeps the other's detail; at 1 it blurs. |

#### Water

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `planarReflections` | `number` | `0` | — | — | — | How many water surfaces draw a planar reflection in one frame: RenderOptions.planarReflections (1 by default, at most 2), 0 without a renderer. A surface past it that asks reflects by the screen-space and sky reflections instead. |

#### Optional features

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `without` | `readonly LitFeature[]` | `[]` | — | — | — | The optional lit features the renderer was made without (RenderOptions.without), in LitFeature's order: none of its lit shaders carries them and a scene that uses one draws without it. Empty by default and without a renderer. |
| `upscalers` | `readonly string[]` | `[]` | — | — | — | The Upscaler variants this device draws under TAA: taau with any renderer, fsr3 where it has compute (every tier but gl: it needs no shader-f16 or subgroups and fits WebGPU's default limits); empty without a renderer. auto draws one of these. |

#### Transparency

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `transparency` | `Transparency` | `"weighted"` | — | — | — | What RenderOptions.transparency resolved to on this device: linkedList only where it was asked for and the device writes storage from fragment shaders with room for one more storage buffer in its lit pipelines; weighted otherwise and without a renderer. |

#### Crowds

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `gpuCrowds` | `boolean` | `false` | — | — | — | Whether og.CrowdAnimation crowds are culled (frustum and occlusion), given their level of detail and drawn on the GPU, tens of thousands at a time. Where false, and without a renderer, the CPU culls them: the same members, levels and frame at a higher CPU cost. |

#### Decoding

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `exrDecode` | `boolean` | `false` | — | — | — | Whether og.load.environmentData reads OpenEXR (.exr): true on the native host, false on the web, whose module carries no EXR decoder (a Radiance .hdr loads on every host, and a cooked environment's .exr is converted by the cook, so a shipped game never needs this). Known without a renderer. |

#### Visibility buffer

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `visibilityBuffer` | `boolean` | `false` | — | — | — | Whether the visibility buffer draws the camera's small clusters of clustered meshes (rasterised in compute). False without a renderer and once the device refused the resolve (visibilityBufferRefused): those clusters then draw on the hardware path. True until the first frame with a clustered mesh. |
| `visibilityBufferRefused` | `string \| null` | `null` | — | — | — | What the device said when it refused the visibility buffer's resolve pipelines (Chrome on the Pixel 10's PowerVR D-Series answers VK_ERROR_UNKNOWN), or null. |

#### Visual simulation

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `visualSimulation` | `boolean` | `false` | — | — | — | Whether visual bodies (og.Cloth, og.SoftBody and og.Garment with simulation visual) simulate here: the device runs compute. Where false they draw their rest shape, as their points read in the tick; false without a renderer. |

#### 3D world

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `world3d` | `boolean` | `false` | — | — | — | Whether the renderer draws the 3D world: terrain, planar water (og.Water), 3D fluids, scattered copies and volumetric fog. Always true: every build has it, 2D games included, and a published game loads it on first use. |

```rust
/// What the renderer can do on this device. Backend limits are reported here, never by missing members.
pub struct RenderCapabilities {
    #[og::group("Device")]
    /// The backend (none without a renderer).
    pub backend: RenderBackend,
    /// The feature set the renderer was made for (full without a renderer).
    pub tier: RenderTier,
    /// What the device can do under tier.
    pub caps: RenderCaps,
    /// Whether compute passes run (GPU culling, GPU particles).
    pub compute: bool,
    /// The antialiasing the device resolved RenderOptions.antialias to.
    pub antialias: Antialias,
    /// Whether this surface can be configured for extended-range (HDR) output. This is surface-path support, not a measurement of the monitor or current OS HDR headroom. False without a surface.
    pub hdrSupported: bool,
    /// Whether the surface presents extended range (RenderOptions.output): the tone curve ends at the headroom instead of SDR white and `(dynamic-range: high)` matches. False without a surface. Paint, ink and quantization stay SDR; captures are clipped SDR previews.
    pub hdr: bool,
    /// Whether the surface presents the Display P3 gamut, at standard or extended range (RenderOptions.output): CSS colours outside sRGB (`color(display-p3 …)`, a wide `oklch()`) keep their gamut and the UI's `(color-gamut: p3)` matches. False without a surface.
    pub wideGamut: bool,
    #[og::group("Lights and shadows")]
    /// How many point and spot lights one frame draws (MAX_LIGHTS on every tier).
    pub maxLights: u32,
    /// How many point and spot lights cast shadows in one frame (8); past it, the shadowed lights brightest at the camera keep theirs.
    pub maxShadowedLights: u32,
    #[og::group("Antialiasing")]
    /// The samples per pixel the scene is multisampled at, which caps RenderSettings.msaaSamples: 4 where antialias resolved to msaa4 when the renderer was made, 1 where it resolved to taa, fxaa or off, 0 without a renderer. It stays 4 while RenderSettings.msaaSamples 1 draws FXAA.
    pub maxMsaaSamples: u32,
    /// How point lights' shadows are stored on this device: cube or paraboloid (what RenderOptions.pointShadows resolved to).
    pub pointShadows: PointShadows,
    #[og::group("Target")]
    /// The render target width in device pixels.
    pub width: u32,
    /// The render target height in device pixels.
    pub height: u32,
    #[og::group("Stylisation")]
    /// The Stylise and MaterialStyle primitive groups this renderer draws, by name (pixel, posterize, dither, paint, watercolor, surfaceSpace, toon, outline, wireframe, ...). A look that uses one this list lacks still applies; that primitive is not drawn.
    pub stylise: List<String>,
    #[og::group("Reflections and targets")]
    /// Whether PostEffects.ssr draws: true with a renderer, false without one.
    pub ssr: bool,
    /// How many og.ReflectionProbe components one frame samples (MAX_REFLECTION_PROBES on every tier).
    pub reflectionProbes: u32,
    /// Whether a render target made with `depth` gets its view's depth drawn: true with a renderer, false without one. The depth comes from the view's own depth prepass of its opaque meshes into a linear-depth colour target, never from its depth buffer.
    pub renderTargetDepth: bool,
    /// The largest side of a render target (the device's largest 2D texture).
    pub maxRenderTargetSize: u32,
    #[og::group("Post and fog")]
    /// The most custom post passes a frame runs: 8 on every tier, PostEffects.custom's capacity.
    pub maxCustomPosts: u32,
    /// How Fog.volumetric is drawn on this device: a froxel grid or a raymarch along each pixel's view ray, each lit by the sun through its shadows and by the point, spot and rect lights around each sample (up to volumetricLights of them) through their shadows and cookies.
    pub volumetricFog: VolumetricFog,
    /// The most point, spot and rect lights that light one sample of Fog.volumetric: those of its screen cluster, MAX_CLUSTER_LIGHTS (64) in the froxel grid, 8 in the raymarch, the brightest at the camera first.
    pub volumetricLights: u32,
    #[og::group("Cookies")]
    /// The most light cookie layers one frame draws (24 on every tier): a SpotLight.cookie takes one, a PointLight.cookie six, and a texture lights of one kind share takes its layers once. Cookies past it, in the order of their lights' entities, are not drawn, and the log warns.
    pub maxLightCookies: u32,
    #[og::group("Timing")]
    /// Whether the device times each render pass on the GPU (timestamp queries: Vulkan, Metal and D3D12 adapters that have them, WebGPU with `timestamp-query`; never in a publish build, which leaves the queries out): ProbeTimings.gpuPasses and the trace's gpu thread are filled only where it is true.
    pub gpuTimestamps: bool,
    #[og::group("Filtering")]
    /// The anisotropic filtering of sprites and og.ui's images (never text): 16 where the device filters anisotropically (WebGPU, Vulkan, Metal, DX12), 1 where it has none and on a software rasterizer, 0 without a renderer. Above 1 an image squeezed along one axis keeps the other's detail; at 1 it blurs.
    pub spriteAnisotropy: u32,
    #[og::group("Water")]
    /// How many water surfaces draw a planar reflection in one frame: RenderOptions.planarReflections (1 by default, at most 2), 0 without a renderer. A surface past it that asks reflects by the screen-space and sky reflections instead.
    pub planarReflections: u32,
    #[og::group("Optional features")]
    /// The optional lit features the renderer was made without (RenderOptions.without), in LitFeature's order: none of its lit shaders carries them and a scene that uses one draws without it. Empty by default and without a renderer.
    pub without: List<LitFeature>,
    /// The Upscaler variants this device draws under TAA: taau with any renderer, fsr3 where it has compute (every tier but gl: it needs no shader-f16 or subgroups and fits WebGPU's default limits); empty without a renderer. auto draws one of these.
    pub upscalers: List<String>,
    #[og::group("Transparency")]
    /// What RenderOptions.transparency resolved to on this device: linkedList only where it was asked for and the device writes storage from fragment shaders with room for one more storage buffer in its lit pipelines; weighted otherwise and without a renderer.
    pub transparency: Transparency,
    #[og::group("Crowds")]
    /// Whether og.CrowdAnimation crowds are culled (frustum and occlusion), given their level of detail and drawn on the GPU, tens of thousands at a time. Where false, and without a renderer, the CPU culls them: the same members, levels and frame at a higher CPU cost.
    pub gpuCrowds: bool,
    #[og::group("Decoding")]
    /// Whether og.load.environmentData reads OpenEXR (.exr): true on the native host, false on the web, whose module carries no EXR decoder (a Radiance .hdr loads on every host, and a cooked environment's .exr is converted by the cook, so a shipped game never needs this). Known without a renderer.
    pub exrDecode: bool,
    #[og::group("Visibility buffer")]
    /// Whether the visibility buffer draws the camera's small clusters of clustered meshes (rasterised in compute). False without a renderer and once the device refused the resolve (visibilityBufferRefused): those clusters then draw on the hardware path. True until the first frame with a clustered mesh.
    pub visibilityBuffer: bool,
    /// What the device said when it refused the visibility buffer's resolve pipelines (Chrome on the Pixel 10's PowerVR D-Series answers VK_ERROR_UNKNOWN), or null.
    pub visibilityBufferRefused: Option<String>,
    #[og::group("Visual simulation")]
    /// Whether visual bodies (og.Cloth, og.SoftBody and og.Garment with simulation visual) simulate here: the device runs compute. Where false they draw their rest shape, as their points read in the tick; false without a renderer.
    pub visualSimulation: bool,
    #[og::group("3D world")]
    /// Whether the renderer draws the 3D world: terrain, planar water (og.Water), 3D fluids, scattered copies and volumetric fog. Always true: every build has it, 2D games included, and a published game loads it on first use.
    pub world3d: bool,
}
```

<sub>Module `render` line 3305</sub>
