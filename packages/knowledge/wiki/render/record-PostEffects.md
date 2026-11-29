<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`render`](../render.md) · [index](../index.md)

<a id="record-PostEffects"></a>

### `og.PostEffects` (resource)

The post stack beyond RenderSettings, and camera shake. Half-resolution GTAO is on initially in 3D, off in 2D; low quality disables it. Other effects default off and record no pass. Read after each tick; never feeds back into simulation.

AO, outlines, depth of field, motion blur and god rays turn on the depth-normal prepass. Grading, the colour adjustments, vignette, aberration, grain and the flash apply to the display colour after tone mapping, lens distortion bends the result, and the overlay comes after all of it.

Token `og.PostEffects`, registered under the schema name `og.PostEffects`; its value type is `PostEffects`.

#### Ambient occlusion

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `ao` | `boolean` | `true` | — | — | — | Screen-space ambient occlusion: darkens the ambient light in creases and contact areas. Initially false in a 2D project. |
| `aoRadius` | `number` | `0.6` | ≥ 0 | `m` | tunable | The world-space radius searched for occluders. |
| `aoIntensity` | `number` | `1` | ≥ 0 | — | tunable | 0 none, 1 full; above 1 exaggerates. |
| `aoMethod` | `AoMethod` | `"auto"` | — | — | — | The algorithm. |
| `aoResolution` | `AoResolution` | `"half"` | — | — | — | Half (the default) searches and blurs at half resolution with a normal- and depth-aware upsample; full searches every pixel. QualityPreset.high sets RenderSettings.aoResolution to full. |
| `aoDirect` | `number` | `0` | 0 … 1 | — | tunable | How much the occlusion also darkens direct and local light (0 only the ambient light, 1 a fully occluded pixel keeps 35 % of it). Above 0 the AO sees and darkens water surfaces too; at 0 water is outside it. |
| `aoRadiusScale` | `number` | `0` | ≥ 0 | — | tunable | Above 0 the radius grows with the distance, min(aoRadius, aoRadiusScale × distance), a fixed share of the screen up close as three.js SSAO passes size theirs; 0 keeps aoRadius everywhere. |

#### Outlines

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `outline` | `boolean` | `false` | — | — | — | Outlines every opaque surface from depth and normal edges, creases between the faces of one object included (materials with outlineWidth get their own hull outline instead). |
| `outlineColor` | `Color` | `{ r: 0.02, g: 0.02, b: 0.03 }` | — | — | — | The line colour, linear. |
| `outlineWidth` | `number` | `2` | 0 … 31 | — | tunable | Line width in pixels, drawn inside the silhouette. |
| `outlineDepthThreshold` | `number` | `0.04` | ≥ 0 | — | — | The relative depth step that counts as a silhouette (0.04 is 4 %). |
| `outlineNormalThreshold` | `number` | `0.4` | ≥ 0 | — | — | The normal change that counts as a crease (1 - cos of the angle; 0.4 is about 53 degrees). |

#### Depth of field

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `depthOfField` | `boolean` | `false` | — | — | — | Bokeh depth of field: pixels away from the focus distance blur into discs. |
| `dofFocusDistance` | `number` | `10` | ≥ 0 | `m` | tunable | The distance from the camera that is sharp. |
| `dofFocusRange` | `number` | `2` | ≥ 0 | `m` | tunable | The half-width of the sharp band around it. |
| `dofMaxBlur` | `number` | `0.012` | 0 … 0.1 | — | — | The largest blur radius, as a fraction of the image height (0.012 is about 9 px at 720p). |
| `dofFalloff` | `number` | `4` | ≥ 0 | — | — | How quickly blur grows outside the band: full blur focusRange times (1 + falloff) away. |
| `dofTiltShift` | `number` | `0` | 0 … 0.5 | — | tunable | Tilt-shift: above 0 the sharp band is a strip across the image's middle, this fraction of its height either side of the centre line, at any camera distance; blur grows above it as far and below it as near, full at dofTiltShift times (1 + dofFalloff) past it. 0 focuses by depth. |
| `dofQuality` | `DofQuality` | `"low"` | — | — | — | Taps per pixel. |

#### Motion blur

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `motionBlur` | `boolean` | `false` | — | — | — | Per-object and camera motion blur along the screen-space velocity. |
| `motionBlurShutter` | `number` | `0.5` | 0 … 2 | — | tunable | The shutter as a fraction of the frame (0.5 is a 180 degree shutter). |
| `motionBlurSamples` | `number` | `12` | 4 … 32 | — | — | Taps along the velocity. |
| `motionBlurMaxPixels` | `number` | `40` | ≥ 1 | — | — | The longest blur in pixels. |

#### Screen blur

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `screenBlur` | `ScreenBlur` | `"none"` | — | — | — | A zoom, spin or directional blur of the whole frame (RedGPU's zoom, radial and directional blurs), weighted to the middle of its reach: one pass after motion blur and before bloom and the tone curve, so highlights streak and glow; the UI is not blurred. Off at none or at screenBlurStrength 0. |
| `screenBlurStrength` | `number` | `0` | ≥ 0 | — | tunable | How far it reaches each way: for zoom the fraction of the way to the centre, for spin radians, for directional pixels at 720 lines; 0 is off. |
| `screenBlurCenter` | `Vector2` | `{ x: 0.5, y: 0.5 }` | — | — | tunable, worldspace `none` | Zoom's and spin's centre, in fractions of the frame from the top left. |
| `screenBlurAngle` | `number` | `0` | — | `deg` | tunable | Directional's direction, counter-clockwise from the right (90 is vertical). |
| `screenBlurSamples` | `number` | `16` | 4 … 64 | — | — | Taps per pixel for spin and directional. Zoom exceeds this quality floor with three eight-tap stages (512 effective positions), or direct adaptive sampling when strength >= 1 crosses the centre. Both use stable per-pixel jitter. |

#### God rays

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `godRays` | `boolean` | `false` | — | — | — | Screen-space light shafts from the DirectionalLight (the sun must be in front of the camera). The sun casts them with its own light, as a source of a fixed angular size whatever size its disc is drawn, dimmed by the clouds over it; the bright sky around it adds its own. |
| `godRaysIntensity` | `number` | `0.5` | ≥ 0 | — | tunable | How bright the shafts are. |
| `godRaysDecay` | `number` | `0.965` | 0.5 … 1 | — | — | How fast the rays fade along their length. |
| `godRaysDensity` | `number` | `1` | ≥ 0 | — | — | How far towards the sun each ray samples (a fraction of the distance). |
| `godRaysTint` | `Color` | `{ r: 1, g: 1, b: 1 }` | — | — | — | A linear tint on the light the rays carry. |
| `godRaysSamples` | `number` | `48` | 8 … 128 | — | — | Taps per ray. |
| `godRaysThreshold` | `number` | `2` | ≥ 0 | — | — | Brightness (linear, before exposure) below which the sky and the sun carry no rays: only what is brighter casts shafts. |

#### 2D glow

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `glow` | `boolean` | `false` | — | — | — | Order-independent 2D glow: sprites with SpriteDesc.glow (and 2D particles with a glow) are blurred and added back, with or without bloom. |
| `glowIntensity` | `number` | `1` | ≥ 0 | — | tunable | How much of the blurred glow is added back. |

#### Grading

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `lut` | `Lut` | `0` | — | — | — | Colour grading by a lookup table from og.load.lut; 0 is none (and so is a LUT whose streaming group is not resident). |
| `lutIntensity` | `number` | `1` | 0 … 1 | — | tunable | 0 leaves the image as tone mapped, 1 applies the table fully. |

#### Colour adjustments

Applied in field order to the display colour after the tone curve and the LUT, each clamping it to 0..1 (white balance in linear light, the rest on the sRGB-encoded colour), baked with the LUT into one 32³ table.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `temperature` | `number` | `0` | -1 … 1 | — | tunable | White balance: towards warm orange (positive) or cool blue (negative), Unity's Temperature divided by 100 (a von Kries scaling in LMS from a white point moved along the daylight locus); 0 is off. |
| `tint` | `number` | `0` | -1 … 1 | — | tunable | White balance: towards magenta (positive) or green (negative), as Lightroom's and Unity's Tint divided by 100; 0 is off. |
| `brightness` | `number` | `0` | -1 … 1 | — | tunable | Added to every channel of the display colour; 0 is off. |
| `contrast` | `number` | `0` | -1 … 1 | — | tunable | Contrast around mid grey: positive spreads the tones by 1 / (1 - contrast), negative pulls them in by 1 + contrast (-1 is flat grey); 0 is off. |
| `balanceShadows` | `Vector3` | `{ x: 0, y: 0, z: 0 }` | — | — | tunable | The colour balance of the shadows (luminance below 0.5, fading out towards it): x shifts from cyan to red, y from magenta to green, z from yellow to blue, each -1 to 1 added to its channel; zero is off. |
| `balanceMidtones` | `Vector3` | `{ x: 0, y: 0, z: 0 }` | — | — | tunable | The colour balance of the mid-tones (what the shadows and highlights leave), as balanceShadows. |
| `balanceHighlights` | `Vector3` | `{ x: 0, y: 0, z: 0 }` | — | — | tunable | The colour balance of the highlights (luminance above 0.5, fading in from it), as balanceShadows. |
| `preserveLuminosity` | `boolean` | `true` | — | — | — | The colour balance keeps each pixel's luminance, so it moves only the hue (Photoshop's Preserve Luminosity). |
| `hue` | `number` | `0` | -180 … 180 | `deg` | tunable | Turns every hue about the grey axis (red towards green at 120); 0 is off. |
| `saturation` | `number` | `0` | -1 … 2 | — | tunable | -1 grey, 0 unchanged, 1 twice the colour (the chroma around the luminance scaled by 1 + saturation). |
| `vibrance` | `number` | `0` | -1 … 1 | — | tunable | Saturation that spares colours already saturated and skin tones: positive livens dull colours, negative mutes them; 0 is off. |
| `grayscale` | `number` | `0` | 0 … 1 | — | tunable | How far each colour goes towards its luminance (grey); 0 is off. |
| `invert` | `number` | `0` | 0 … 1 | — | tunable | How far each colour goes towards its complement; 0 is off. |
| `threshold` | `number` | `0` | 0 … 1 | — | tunable | Above 0, each pixel white where its luminance reaches this level and black below it (the table's 32 steps soften the edge over about 1/31 of the range); 0 is off. |

#### Vignette

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `vignette` | `boolean` | `false` | — | — | — | Darkened (or tinted) edges of the frame. |
| `vignetteIntensity` | `number` | `0.35` | 0 … 1 | — | tunable | 0 none, 1 black corners. |
| `vignetteRadius` | `number` | `0.55` | 0 … 1 | — | — | Where darkening starts, as a fraction of the half-diagonal. |
| `vignetteSmoothness` | `number` | `0.45` | 0 … 1 | — | — | The width of the fade. |
| `vignetteColor` | `Color` | `{ r: 0, g: 0, b: 0 }` | — | — | — | The linear colour the edges move towards. |

#### Lens

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `chromaticAberration` | `number` | `0` | 0 … 20 | — | tunable | Red and blue split towards the edges, in pixels at the corners at 720p; 0 is off. |
| `lensDistortion` | `number` | `0` | -1 … 1 | — | tunable | Barrel (positive: lines bow out) or pincushion (negative: in) distortion; 0 is off. Radius in pixels at any aspect; a barrel keeps its farthest corner on the image. After the depth-reading Stylise passes, before palette quantisation; the UI is not bent, pointer raycasts see the undistorted frame. |
| `lensDistortionCenter` | `Vector2` | `{ x: 0.5, y: 0.5 }` | — | — | tunable, worldspace `none` | The lens's centre, in fractions of the frame from the top left. |

#### Grain and sharpening

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `filmGrain` | `number` | `0` | 0 … 1 | — | tunable | Luminance-weighted noise amplitude in display units, a new pattern every tick (0.04 is subtle); 0 is off. |
| `filmGrainSize` | `number` | `1.5` | ≥ 0.5 | — | — | The grain size in pixels. |
| `sharpen` | `number` | `-1` | -1 … 1 | — | tunable | Contrast-adaptive sharpening (CAS) of the final image, as a three.js CAS pass after the output pass: each pixel pushed away from its four neighbours by a weight that falls where the neighbourhood is already near black or white. 0 is the mildest, 1 the strongest; below 0 is off. |

#### Flash

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `flash` | `number` | `0` | 0 … 1 | — | tunable | A full-screen flash: the display colour mixed towards flashColor by this much (animate it per tick); 0 is off. |
| `flashColor` | `Color` | `{ r: 1, g: 1, b: 1 }` | — | — | — | The flash's linear display colour. |

#### Camera shake

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `shakeTrauma` | `number` | `0` | 0 … 1 | — | tunable | Camera shake held at a fixed level (decay it yourself): 0 none, 1 the most (the amplitude is trauma squared). Prefer og.camera.shake, which decays by itself; the frame shakes by the larger of the two. Smooth value noise by the tick, so a replay shakes the same. Visual only. |
| `shakeMaxOffset` | `number` | `0.05` | ≥ 0 | — | — | The largest offset at trauma 1, as a fraction of the view height. |
| `shakeMaxRoll` | `number` | `3` | ≥ 0 | `deg` | — | The largest roll at trauma 1. |
| `shakeFrequency` | `number` | `12` | ≥ 0 | `hz` | — | How fast the shake moves. |
| `shakeSeed` | `number` | `0` | — | — | — | The shake's noise seed. |

#### Screen-space reflections

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `ssr` | `boolean` | `false` | — | — | — | Denoised stochastic SSR (FidelityFX SSSR/Frostbite): GGX rays up to ssrMaxRoughness reflect the previous lit frame; misses keep probes and environment. Opaque perspective 3D; needs the prepass. On by default in 3D; an authored false turns it off, and a look keeps it unless the look names it. |
| `ssrMaxDistance` | `number` | `100` | ≥ 0 | `m` | tunable | How far a reflected ray marches, in world units; the last fifth fades into the probes'. The march's cost is set by ssrSteps, not by the distance. |
| `ssrThickness` | `number` | `0.3` | ≥ 0 | `m` | tunable | How far behind the depth buffer a surface is taken to extend: a ray passing behind a surface by less than this hits it. |
| `ssrSteps` | `number` | `64` | 4 … 128 | — | — | The hierarchical march's iterations along each ray, each crossing a cell of the min-max depth pyramid's current level; a ray out of steps keeps the probes' reflection. Only the rays that need the steps pay for them. |
| `ssrFade` | `number` | `0.15` | 0 … 1 | `ratio` | — | The fraction of the screen's edge over which a reflection fades into the probes' (the last fifth of ssrMaxDistance fades too). |
| `ssrIntensity` | `number` | `1` | 0 … 1 | — | tunable | How much of the reflection replaces the probes' and the environment's where it resolved; 1 is physical (weighted by the surface's Fresnel and lobe as the probes' are). |
| `ssrMaxRoughness` | `number` | `0.6` | 0 … 1 | `ratio` | tunable | The roughest surface traced: rougher ones keep the probes' reflection, and the last quarter below it fades into them. |
| `ssrResolution` | `AoResolution` | `"half"` | — | — | — | Half (the default): one ray per 2x2 block, a different pixel of the block each frame, denoised on the blocks and upsampled to the pixels by their depth, normal and roughness. Full: one ray per pixel, denoised at full resolution. |

#### Custom passes

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `custom` | `readonly Post[]` | `[]` | — | — | a list of at most 8 `Post` (`List.Post.8`): reads a frozen copy, writes a whole array | Custom post passes in order (og.load.post), at most RenderCapabilities.maxCustomPosts (8), each over the one before, after depth of field and motion blur, before exposure and bloom, reading depth and normals (the prepass). A 0 is skipped, as is one failing to compile (og.render.postErrors). |

```rust
/// The post stack beyond RenderSettings, and camera shake. Half-resolution GTAO is on initially in 3D, off in 2D; low quality disables it. Other effects default off and record no pass. Read after each tick; never feeds back into simulation.
/// AO, outlines, depth of field, motion blur and god rays turn on the depth-normal prepass. Grading, the colour adjustments, vignette, aberration, grain and the flash apply to the display colour after tone mapping, lens distortion bends the result, and the overlay comes after all of it.
#[og::resource]
pub struct PostEffects {
    #[og::group("Ambient occlusion")]
    /// Screen-space ambient occlusion: darkens the ambient light in creases and contact areas. Initially false in a 2D project.
    #[og::default(true)]
    pub ao: bool,
    /// The world-space radius searched for occluders.
    #[og::default(0.6)]
    #[og::min(0)]
    #[og::unit(m)]
    #[og::tunable]
    pub aoRadius: f32,
    /// 0 none, 1 full; above 1 exaggerates.
    #[og::default(1)]
    #[og::min(0)]
    #[og::tunable]
    pub aoIntensity: f32,
    /// The algorithm.
    pub aoMethod: AoMethod,
    /// Half (the default) searches and blurs at half resolution with a normal- and depth-aware upsample; full searches every pixel. QualityPreset.high sets RenderSettings.aoResolution to full.
    #[og::default(half)]
    pub aoResolution: AoResolution,
    /// How much the occlusion also darkens direct and local light (0 only the ambient light, 1 a fully occluded pixel keeps 35 % of it). Above 0 the AO sees and darkens water surfaces too; at 0 water is outside it.
    #[og::default(0)]
    #[og::min(0)]
    #[og::max(1)]
    #[og::tunable]
    pub aoDirect: f32,
    /// Above 0 the radius grows with the distance, min(aoRadius, aoRadiusScale × distance), a fixed share of the screen up close as three.js SSAO passes size theirs; 0 keeps aoRadius everywhere.
    #[og::min(0)]
    #[og::tunable]
    pub aoRadiusScale: f32,
    #[og::group("Outlines")]
    /// Outlines every opaque surface from depth and normal edges, creases between the faces of one object included (materials with outlineWidth get their own hull outline instead).
    pub outline: bool,
    /// The line colour, linear.
    #[og::default(0.02, 0.02, 0.03)]
    pub outlineColor: Color,
    /// Line width in pixels, drawn inside the silhouette.
    #[og::default(2)]
    #[og::min(0)]
    #[og::max(31)]
    #[og::tunable]
    pub outlineWidth: f32,
    /// The relative depth step that counts as a silhouette (0.04 is 4 %).
    #[og::default(0.04)]
    #[og::min(0)]
    pub outlineDepthThreshold: f32,
    /// The normal change that counts as a crease (1 - cos of the angle; 0.4 is about 53 degrees).
    #[og::default(0.4)]
    #[og::min(0)]
    pub outlineNormalThreshold: f32,
    #[og::group("Depth of field")]
    /// Bokeh depth of field: pixels away from the focus distance blur into discs.
    pub depthOfField: bool,
    /// The distance from the camera that is sharp.
    #[og::default(10)]
    #[og::min(0)]
    #[og::unit(m)]
    #[og::tunable]
    pub dofFocusDistance: f32,
    /// The half-width of the sharp band around it.
    #[og::default(2)]
    #[og::min(0)]
    #[og::unit(m)]
    #[og::tunable]
    pub dofFocusRange: f32,
    /// The largest blur radius, as a fraction of the image height (0.012 is about 9 px at 720p).
    #[og::default(0.012)]
    #[og::min(0)]
    #[og::max(0.1)]
    pub dofMaxBlur: f32,
    /// How quickly blur grows outside the band: full blur focusRange times (1 + falloff) away.
    #[og::default(4)]
    #[og::min(0)]
    pub dofFalloff: f32,
    /// Tilt-shift: above 0 the sharp band is a strip across the image's middle, this fraction of its height either side of the centre line, at any camera distance; blur grows above it as far and below it as near, full at dofTiltShift times (1 + dofFalloff) past it. 0 focuses by depth.
    #[og::min(0)]
    #[og::max(0.5)]
    #[og::tunable]
    pub dofTiltShift: f32,
    /// Taps per pixel.
    pub dofQuality: DofQuality,
    #[og::group("Motion blur")]
    /// Per-object and camera motion blur along the screen-space velocity.
    pub motionBlur: bool,
    /// The shutter as a fraction of the frame (0.5 is a 180 degree shutter).
    #[og::default(0.5)]
    #[og::min(0)]
    #[og::max(2)]
    #[og::tunable]
    pub motionBlurShutter: f32,
    /// Taps along the velocity.
    #[og::default(12)]
    #[og::min(4)]
    #[og::max(32)]
    pub motionBlurSamples: u32,
    /// The longest blur in pixels.
    #[og::default(40)]
    #[og::min(1)]
    pub motionBlurMaxPixels: f32,
    #[og::group("Screen blur")]
    /// A zoom, spin or directional blur of the whole frame (RedGPU's zoom, radial and directional blurs), weighted to the middle of its reach: one pass after motion blur and before bloom and the tone curve, so highlights streak and glow; the UI is not blurred. Off at none or at screenBlurStrength 0.
    pub screenBlur: ScreenBlur,
    /// How far it reaches each way: for zoom the fraction of the way to the centre, for spin radians, for directional pixels at 720 lines; 0 is off.
    #[og::min(0)]
    #[og::tunable]
    pub screenBlurStrength: f32,
    /// Zoom's and spin's centre, in fractions of the frame from the top left.
    #[og::default(0.5, 0.5)]
    #[og::worldspace(none)]
    #[og::tunable]
    pub screenBlurCenter: Vector2,
    /// Directional's direction, counter-clockwise from the right (90 is vertical).
    #[og::unit(deg)]
    #[og::tunable]
    pub screenBlurAngle: f32,
    /// Taps per pixel for spin and directional. Zoom exceeds this quality floor with three eight-tap stages (512 effective positions), or direct adaptive sampling when strength >= 1 crosses the centre. Both use stable per-pixel jitter.
    #[og::default(16)]
    #[og::min(4)]
    #[og::max(64)]
    pub screenBlurSamples: u32,
    #[og::group("God rays")]
    /// Screen-space light shafts from the DirectionalLight (the sun must be in front of the camera). The sun casts them with its own light, as a source of a fixed angular size whatever size its disc is drawn, dimmed by the clouds over it; the bright sky around it adds its own.
    pub godRays: bool,
    /// How bright the shafts are.
    #[og::default(0.5)]
    #[og::min(0)]
    #[og::tunable]
    pub godRaysIntensity: f32,
    /// How fast the rays fade along their length.
    #[og::default(0.965)]
    #[og::min(0.5)]
    #[og::max(1)]
    pub godRaysDecay: f32,
    /// How far towards the sun each ray samples (a fraction of the distance).
    #[og::default(1)]
    #[og::min(0)]
    pub godRaysDensity: f32,
    /// A linear tint on the light the rays carry.
    #[og::default(1, 1, 1)]
    pub godRaysTint: Color,
    /// Taps per ray.
    #[og::default(48)]
    #[og::min(8)]
    #[og::max(128)]
    pub godRaysSamples: u32,
    /// Brightness (linear, before exposure) below which the sky and the sun carry no rays: only what is brighter casts shafts.
    #[og::default(2)]
    #[og::min(0)]
    pub godRaysThreshold: f32,
    #[og::group("2D glow")]
    /// Order-independent 2D glow: sprites with SpriteDesc.glow (and 2D particles with a glow) are blurred and added back, with or without bloom.
    pub glow: bool,
    /// How much of the blurred glow is added back.
    #[og::default(1)]
    #[og::min(0)]
    #[og::tunable]
    pub glowIntensity: f32,
    #[og::group("Grading")]
    /// Colour grading by a lookup table from og.load.lut; 0 is none (and so is a LUT whose streaming group is not resident).
    pub lut: Lut,
    /// 0 leaves the image as tone mapped, 1 applies the table fully.
    #[og::default(1)]
    #[og::min(0)]
    #[og::max(1)]
    #[og::tunable]
    pub lutIntensity: f32,
    #[og::group(
        "Colour adjustments",
        "Applied in field order to the display colour after the tone curve and the LUT, each clamping it to 0..1 (white balance in linear light, the rest on the sRGB-encoded colour), baked with the LUT into one 32³ table."
    )]
    /// White balance: towards warm orange (positive) or cool blue (negative), Unity's Temperature divided by 100 (a von Kries scaling in LMS from a white point moved along the daylight locus); 0 is off.
    #[og::min(-1)]
    #[og::max(1)]
    #[og::tunable]
    pub temperature: f32,
    /// White balance: towards magenta (positive) or green (negative), as Lightroom's and Unity's Tint divided by 100; 0 is off.
    #[og::min(-1)]
    #[og::max(1)]
    #[og::tunable]
    pub tint: f32,
    /// Added to every channel of the display colour; 0 is off.
    #[og::min(-1)]
    #[og::max(1)]
    #[og::tunable]
    pub brightness: f32,
    /// Contrast around mid grey: positive spreads the tones by 1 / (1 - contrast), negative pulls them in by 1 + contrast (-1 is flat grey); 0 is off.
    #[og::min(-1)]
    #[og::max(1)]
    #[og::tunable]
    pub contrast: f32,
    /// The colour balance of the shadows (luminance below 0.5, fading out towards it): x shifts from cyan to red, y from magenta to green, z from yellow to blue, each -1 to 1 added to its channel; zero is off.
    #[og::tunable]
    pub balanceShadows: Vector3,
    /// The colour balance of the mid-tones (what the shadows and highlights leave), as balanceShadows.
    #[og::tunable]
    pub balanceMidtones: Vector3,
    /// The colour balance of the highlights (luminance above 0.5, fading in from it), as balanceShadows.
    #[og::tunable]
    pub balanceHighlights: Vector3,
    /// The colour balance keeps each pixel's luminance, so it moves only the hue (Photoshop's Preserve Luminosity).
    #[og::default(true)]
    pub preserveLuminosity: bool,
    /// Turns every hue about the grey axis (red towards green at 120); 0 is off.
    #[og::min(-180)]
    #[og::max(180)]
    #[og::unit(deg)]
    #[og::tunable]
    pub hue: f32,
    /// -1 grey, 0 unchanged, 1 twice the colour (the chroma around the luminance scaled by 1 + saturation).
    #[og::min(-1)]
    #[og::max(2)]
    #[og::tunable]
    pub saturation: f32,
    /// Saturation that spares colours already saturated and skin tones: positive livens dull colours, negative mutes them; 0 is off.
    #[og::min(-1)]
    #[og::max(1)]
    #[og::tunable]
    pub vibrance: f32,
    /// How far each colour goes towards its luminance (grey); 0 is off.
    #[og::min(0)]
    #[og::max(1)]
    #[og::tunable]
    pub grayscale: f32,
    /// How far each colour goes towards its complement; 0 is off.
    #[og::min(0)]
    #[og::max(1)]
    #[og::tunable]
    pub invert: f32,
    /// Above 0, each pixel white where its luminance reaches this level and black below it (the table's 32 steps soften the edge over about 1/31 of the range); 0 is off.
    #[og::min(0)]
    #[og::max(1)]
    #[og::tunable]
    pub threshold: f32,
    #[og::group("Vignette")]
    /// Darkened (or tinted) edges of the frame.
    pub vignette: bool,
    /// 0 none, 1 black corners.
    #[og::default(0.35)]
    #[og::min(0)]
    #[og::max(1)]
    #[og::tunable]
    pub vignetteIntensity: f32,
    /// Where darkening starts, as a fraction of the half-diagonal.
    #[og::default(0.55)]
    #[og::min(0)]
    #[og::max(1)]
    pub vignetteRadius: f32,
    /// The width of the fade.
    #[og::default(0.45)]
    #[og::min(0)]
    #[og::max(1)]
    pub vignetteSmoothness: f32,
    /// The linear colour the edges move towards.
    pub vignetteColor: Color,
    #[og::group("Lens")]
    /// Red and blue split towards the edges, in pixels at the corners at 720p; 0 is off.
    #[og::min(0)]
    #[og::max(20)]
    #[og::tunable]
    pub chromaticAberration: f32,
    /// Barrel (positive: lines bow out) or pincushion (negative: in) distortion; 0 is off. Radius in pixels at any aspect; a barrel keeps its farthest corner on the image. After the depth-reading Stylise passes, before palette quantisation; the UI is not bent, pointer raycasts see the undistorted frame.
    #[og::min(-1)]
    #[og::max(1)]
    #[og::tunable]
    pub lensDistortion: f32,
    /// The lens's centre, in fractions of the frame from the top left.
    #[og::default(0.5, 0.5)]
    #[og::worldspace(none)]
    #[og::tunable]
    pub lensDistortionCenter: Vector2,
    #[og::group("Grain and sharpening")]
    /// Luminance-weighted noise amplitude in display units, a new pattern every tick (0.04 is subtle); 0 is off.
    #[og::min(0)]
    #[og::max(1)]
    #[og::tunable]
    pub filmGrain: f32,
    /// The grain size in pixels.
    #[og::default(1.5)]
    #[og::min(0.5)]
    pub filmGrainSize: f32,
    /// Contrast-adaptive sharpening (CAS) of the final image, as a three.js CAS pass after the output pass: each pixel pushed away from its four neighbours by a weight that falls where the neighbourhood is already near black or white. 0 is the mildest, 1 the strongest; below 0 is off.
    #[og::default(-1)]
    #[og::min(-1)]
    #[og::max(1)]
    #[og::tunable]
    pub sharpen: f32,
    #[og::group("Flash")]
    /// A full-screen flash: the display colour mixed towards flashColor by this much (animate it per tick); 0 is off.
    #[og::min(0)]
    #[og::max(1)]
    #[og::tunable]
    pub flash: f32,
    /// The flash's linear display colour.
    #[og::default(1, 1, 1)]
    pub flashColor: Color,
    #[og::group("Camera shake")]
    /// Camera shake held at a fixed level (decay it yourself): 0 none, 1 the most (the amplitude is trauma squared). Prefer og.camera.shake, which decays by itself; the frame shakes by the larger of the two. Smooth value noise by the tick, so a replay shakes the same. Visual only.
    #[og::min(0)]
    #[og::max(1)]
    #[og::tunable]
    pub shakeTrauma: f32,
    /// The largest offset at trauma 1, as a fraction of the view height.
    #[og::default(0.05)]
    #[og::min(0)]
    pub shakeMaxOffset: f32,
    /// The largest roll at trauma 1.
    #[og::default(3)]
    #[og::min(0)]
    #[og::unit(deg)]
    pub shakeMaxRoll: f32,
    /// How fast the shake moves.
    #[og::default(12)]
    #[og::min(0)]
    #[og::unit(hz)]
    pub shakeFrequency: f32,
    /// The shake's noise seed.
    pub shakeSeed: u32,
    #[og::group("Screen-space reflections")]
    /// Denoised stochastic SSR (FidelityFX SSSR/Frostbite): GGX rays up to ssrMaxRoughness reflect the previous lit frame; misses keep probes and environment. Opaque perspective 3D; needs the prepass. On by default in 3D; an authored false turns it off, and a look keeps it unless the look names it.
    pub ssr: bool,
    /// How far a reflected ray marches, in world units; the last fifth fades into the probes'. The march's cost is set by ssrSteps, not by the distance.
    #[og::default(100)]
    #[og::min(0)]
    #[og::unit(m)]
    #[og::tunable]
    pub ssrMaxDistance: f32,
    /// How far behind the depth buffer a surface is taken to extend: a ray passing behind a surface by less than this hits it.
    #[og::default(0.3)]
    #[og::min(0)]
    #[og::unit(m)]
    #[og::tunable]
    pub ssrThickness: f32,
    /// The hierarchical march's iterations along each ray, each crossing a cell of the min-max depth pyramid's current level; a ray out of steps keeps the probes' reflection. Only the rays that need the steps pay for them.
    #[og::default(64)]
    #[og::min(4)]
    #[og::max(128)]
    pub ssrSteps: u32,
    /// The fraction of the screen's edge over which a reflection fades into the probes' (the last fifth of ssrMaxDistance fades too).
    #[og::default(0.15)]
    #[og::min(0)]
    #[og::max(1)]
    #[og::unit(ratio)]
    pub ssrFade: f32,
    /// How much of the reflection replaces the probes' and the environment's where it resolved; 1 is physical (weighted by the surface's Fresnel and lobe as the probes' are).
    #[og::default(1)]
    #[og::min(0)]
    #[og::max(1)]
    #[og::tunable]
    pub ssrIntensity: f32,
    /// The roughest surface traced: rougher ones keep the probes' reflection, and the last quarter below it fades into them.
    #[og::default(0.6)]
    #[og::min(0)]
    #[og::max(1)]
    #[og::unit(ratio)]
    #[og::tunable]
    pub ssrMaxRoughness: f32,
    /// Half (the default): one ray per 2x2 block, a different pixel of the block each frame, denoised on the blocks and upsampled to the pixels by their depth, normal and roughness. Full: one ray per pixel, denoised at full resolution.
    #[og::default(half)]
    pub ssrResolution: AoResolution,
    #[og::group("Custom passes")]
    /// Custom post passes in order (og.load.post), at most RenderCapabilities.maxCustomPosts (8), each over the one before, after depth of field and motion blur, before exposure and bloom, reading depth and normals (the prepass). A 0 is skipped, as is one failing to compile (og.render.postErrors).
    pub custom: List<Post, 8>,
}
```

<sub>Module `render` line 1325</sub>
