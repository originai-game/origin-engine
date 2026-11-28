<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`render`](../render.md) · [index](../index.md)

<a id="type-RenderOptions"></a>

### `RenderOptions` (desc struct)

How the renderer is created for a game (GameDesc.render). The host reads it once, when it attaches the renderer.

A desc: every field may be omitted and takes its default; `{}` is valid.

#### Antialiasing

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `antialias` | `Antialias` | `"tier"` | — | — | — | The antialiasing method; left out, tier (4x MSAA in a 2D project, TAA in a 3D one). |
| `taaHistory` | `TaaHistory` | `"bilinear"` | — | — | — | With TAA: how the history is resampled. |
| `taaSharpen` | `number` | `0` | 0 … 1 | `ratio` | — | With TAA: contrast-adaptive sharpening in the tonemap, after depth of field and motion blur, 0 (none) to 1; the stronger of it and the post effects' sharpen applies. It never pushes a pixel past its neighbours' range. |

#### Display

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `output` | `DisplayOutput` | `"best"` | — | — | — | What the surface presents: left out (best), extended range and Display P3 where the surface and display offer them, else sRGB. capabilities.hdr and capabilities.wideGamut report the result; the tone curve and the UI's colours follow it. |
| `paperWhiteNits` | `number` | `0` | — | — | — | HDR reference white; 0 means 203 nits. Clamped to 80..1000. On Apple EDR and web, absolute display nits are unavailable: white follows OS SDR white and peakNits/paperWhiteNits sets relative headroom. On DXGI/Vulkan scRGB this sets absolute paper white. Read once at renderer creation. |
| `peakNits` | `number` | `0` | — | — | — | HDR target peak; 0 means 1000 nits. Clamped to 80..10000 and at least paperWhiteNits; the tone curves end at peakNits / paperWhiteNits over SDR white, no further than the headroom the display reports (Apple EDR, Windows). Read once at renderer creation. |

#### Shadows and reflections

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `shadowMapSize` | `number` | `2048` | 256 … 4096 | — | — | The side of each of the directional light's cascade maps (RenderSettings.shadowCascades of them), in texels. |
| `pointShadows` | `PointShadows` | `"auto"` | — | — | — | How point lights' shadows are stored: cube faces, or two paraboloid hemispheres (fewer passes, coarser). |
| `planarReflections` | `number` | `1` | 1 … 2 | — | — | How many planar reflections (og.Water.planarReflection) draw at once. 1: the first asking (a grid before a mesh); others reflect as if they did not ask, logged once. 2: a second in view mirrors too; shaders read the first's (`planar_reflection`). RenderCapabilities.planarReflections reports it. |

#### Transparency

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `transparency` | `Transparency` | `"weighted"` | — | — | — | How blended surfaces are composited: weighted (the default) or the exact per-pixel lists where the device allows them. |
| `transparencyLayers` | `number` | `0` | 0 … 32 | — | — | With transparency linkedList: the fragments a pixel keeps and sorts exactly (0: 4), as far as the device's largest storage buffer holds them for every pixel at the render size; RenderCapabilities.transparency says whether the lists run at all. |

#### Shaders and debugging

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `without` | `readonly LitFeature[]` | `[]` | — | — | — | Optional lit features left out of every lit pipeline, on any host; empty (the default) builds them all. A scene using one left out draws as if it did not, logged once. Each name once, in any order. Read once, when the renderer is created; RenderCapabilities.without reports it. |
| `debugView` | `DebugView` | `"none"` | — | — | — | A debug overlay from the first frame (og.debug.setView, the command channel's `debug:<view>`): none in a game, a view while building one. Not in publish builds. |

```rust
/// How the renderer is created for a game (GameDesc.render). The host reads it once, when it attaches the renderer.
#[og::desc]
pub struct RenderOptions {
    #[og::group("Antialiasing")]
    /// The antialiasing method; left out, tier (4x MSAA in a 2D project, TAA in a 3D one).
    pub antialias: Antialias,
    /// With TAA: how the history is resampled.
    pub taaHistory: TaaHistory,
    /// With TAA: contrast-adaptive sharpening in the tonemap, after depth of field and motion blur, 0 (none) to 1; the stronger of it and the post effects' sharpen applies. It never pushes a pixel past its neighbours' range.
    #[og::min(0)]
    #[og::max(1)]
    #[og::unit(ratio)]
    pub taaSharpen: f32,
    #[og::group("Display")]
    /// What the surface presents: left out (best), extended range and Display P3 where the surface and display offer them, else sRGB. capabilities.hdr and capabilities.wideGamut report the result; the tone curve and the UI's colours follow it.
    pub output: DisplayOutput,
    /// HDR reference white; 0 means 203 nits. Clamped to 80..1000. On Apple EDR and web, absolute display nits are unavailable: white follows OS SDR white and peakNits/paperWhiteNits sets relative headroom. On DXGI/Vulkan scRGB this sets absolute paper white. Read once at renderer creation.
    pub paperWhiteNits: f32,
    /// HDR target peak; 0 means 1000 nits. Clamped to 80..10000 and at least paperWhiteNits; the tone curves end at peakNits / paperWhiteNits over SDR white, no further than the headroom the display reports (Apple EDR, Windows). Read once at renderer creation.
    pub peakNits: f32,
    #[og::group("Shadows and reflections")]
    /// The side of each of the directional light's cascade maps (RenderSettings.shadowCascades of them), in texels.
    #[og::default(2048)]
    #[og::min(256)]
    #[og::max(4096)]
    pub shadowMapSize: u32,
    /// How point lights' shadows are stored: cube faces, or two paraboloid hemispheres (fewer passes, coarser).
    pub pointShadows: PointShadows,
    /// How many planar reflections (og.Water.planarReflection) draw at once. 1: the first asking (a grid before a mesh); others reflect as if they did not ask, logged once. 2: a second in view mirrors too; shaders read the first's (`planar_reflection`). RenderCapabilities.planarReflections reports it.
    #[og::default(1)]
    #[og::min(1)]
    #[og::max(2)]
    pub planarReflections: u32,
    #[og::group("Transparency")]
    /// How blended surfaces are composited: weighted (the default) or the exact per-pixel lists where the device allows them.
    pub transparency: Transparency,
    /// With transparency linkedList: the fragments a pixel keeps and sorts exactly (0: 4), as far as the device's largest storage buffer holds them for every pixel at the render size; RenderCapabilities.transparency says whether the lists run at all.
    #[og::default(0)]
    #[og::min(0)]
    #[og::max(32)]
    pub transparencyLayers: u32,
    #[og::group("Shaders and debugging")]
    /// Optional lit features left out of every lit pipeline, on any host; empty (the default) builds them all. A scene using one left out draws as if it did not, logged once. Each name once, in any order. Read once, when the renderer is created; RenderCapabilities.without reports it.
    pub without: List<LitFeature>,
    /// A debug overlay from the first frame (og.debug.setView, the command channel's `debug:<view>`): none in a game, a view while building one. Not in publish builds.
    pub debugView: DebugView,
}
```

<sub>Module `render` line 252</sub>
