<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`render`](../render.md) · [index](../index.md)

<a id="record-RenderSettings"></a>

### `og.RenderSettings` (resource)

The frame's look after lighting: environment light, sky, bloom, exposure metering and tone mapping, and what the frame may cost: the quality fields (rectShadows to upscaler) that og.render.applyQuality sets from a graphics preset. Read after each tick; it never feeds back into the simulation. Camera.exposure is the manual exposure.

Token `og.RenderSettings`, registered under the schema name `og.RenderSettings`; its value type is `RenderSettings`.

#### Sky light

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `environmentIntensity` | `number` | `0.55` | ≥ 0 | — | tunable | The strength of the image-based ambient light from the sky on surfaces; og.Environment.intensity takes its place while an environment map is set. The sky and its clouds are drawn as they are whatever it is. |
| `sky` | `boolean` | `true` | — | — | — | Draw the procedural sky behind the scene instead of Camera.background (with an og.Environment map set, the map). Initially false in a 2D project. |

#### Bloom

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `bloom` | `boolean` | `true` | — | — | — | Light above the threshold bleeds into its surroundings. Initially false in a 2D project. |
| `bloomThreshold` | `number` | `1` | ≥ 0 | — | tunable | Brightness after exposure where bloom starts; 1 is display white. |
| `bloomKnee` | `number` | `0.5` | ≥ 0 | — | — | Softens the threshold over threshold plus or minus knee; 0 is a hard cut. |
| `bloomIntensity` | `number` | `0.3` | ≥ 0 | — | tunable | How much blurred light is added back. Origin's bloom normalizes the pyramid by its level count: 0.3 adds 30% of a broad constant filtered highlight at every target size. UnrealBloomPass (bloomRadius 0 or more) keeps its own weights. |
| `bloomRadius` | `number` | `-1` | -1 … 1 | — | — | Below 0 (the default) keeps Origin's bloom. 0 to 1 is three.js UnrealBloomPass at this radius: a half-resolution high pass from bloomThreshold to bloomThreshold + bloomKnee, five Gaussian mips mixed by mix(f, 1.2 - f, radius), added at bloomIntensity as EffectComposer's additive copy. |
| `bloomContrast` | `number` | `1` | 0.5 … 2 | — | — | With bloomRadius 0 or more: the high pass (and the blur) sees each channel as 0.18 x (colour / 0.18) to this power before exposure, as a contrast grade run ahead of UnrealBloomPass (the way a three.js grade pass before the bloom does) would leave it. 1, the default, leaves the colour as lit. |

#### Exposure and tone mapping

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `autoExposure` | `boolean` | `true` | — | — | — | Meter every frame to a key that follows its brightness (middle grey for a daylit view), then apply Camera.exposure as compensation. With both adapt speeds 0 the exposure is the frame's own; otherwise it adapts from the exposure metered on the first frame after the first tick, so hosts draw alike. |
| `autoExposureMin` | `number` | `-10` | -20 … 20 | — | tunable | The least exposure auto exposure applies, in stops (EV: the image times 2^EV, Camera.exposure's compensation included): a very bright view is darkened no further. |
| `autoExposureMax` | `number` | `10` | -20 … 20 | — | tunable | The most exposure auto exposure applies, in stops (EV, compensation included): a dark view is brightened no further, so a night stays as dark as its light makes it. Below autoExposureMin it is taken as autoExposureMin. |
| `adaptSpeedUp` | `number` | `1` | 0 … 100 | `evPerSecond` | tunable | How fast auto exposure rises when the view gets darker, in EV per second of game time: each drawn frame moves it by at most the speed times the ticks since the last drawn frame, never by the wall clock; 0 is instant. Snapshots and probe sweeps carry the adapted exposure. |
| `adaptSpeedDown` | `number` | `3` | 0 … 100 | `evPerSecond` | tunable | How fast auto exposure falls when the view gets brighter, in EV per second of game time; 0 is instant. |
| `toneMapped` | `boolean` | `true` | — | — | — | Tone mapping by toneMapping; false clamps, so 2D colours come out exactly as authored at exposure 1. |
| `toneMapping` | `ToneMapping` | `"agx"` | — | — | — | Which curve tone maps the frame while toneMapped is true: agx (the default), aces, neutral or none. A 2D project initially uses none; an orthographic camera in a 3D project still uses agx. |
| `exposure` | `number` | `1` | 0 … 16 | — | tunable | A multiplier on every camera's Camera.exposure, as three.js renderer.toneMappingExposure is one for the whole frame: a look's brightness without touching the cameras; 1 leaves them as they are. |

#### Scene

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `lodBias` | `number` | `1` | 0 … 16 | — | tunable | A multiplier on every model's projected level-of-detail error (og.Model.lodBias multiplies it again): a level is drawn while its error, measured by the cook against the full mesh, covers under a pixel. 1 is the engine's choice, 2 keeps full meshes twice as far; 0 draws every model in full. |
| `bakedLighting` | `boolean` | `true` | — | — | — | Draw the baked lighting of the scenes that have it (og bake lightmaps): static models with their lightmaps, everything else inside a LightVolume with its probes. False draws every scene as if unbaked, its ambient light from the sky or the environment map. |
| `staticLightReach` | `number` | `0` | ≥ 0 | `m` | tunable | How far from itself a stationary or static light (LightMobility) has its diffuse light shaded per pixel; past it, that light comes from a grid of probes round the camera and such a rect light skips rough surfaces. Glossy surfaces keep the highlights. 0 shades every light whole. |

#### Quality

The fields og.render.applyQuality writes from a graphics preset.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `quality` | `QualityPreset` | `"none"` | — | — | — | The graphics preset og.render.applyQuality last wrote into the quality fields below (rectShadows to upscaler), or none. A record for the settings screen and the probe: the renderer reads the fields, never this, so a field the game sets after the preset is drawn as set. |
| `rectShadows` | `boolean` | `true` | — | — | — | Rect lights whose castShadow is on cast their soft shadows; false draws every rect light unshadowed, each keeping its castShadow for when this is on again. The low preset turns it off. |
| `bloomEnabled` | `boolean` | `true` | — | — | — | Allow RenderSettings.bloom to draw. Low disables the HDR bloom chain; medium and high allow it. The scene's bloom switch and settings are kept, and authored 2D glow is independent. |
| `shadowedLights` | `number` | `8` | 0 … 16 | — | — | At most this many point, spot and rect lights cast shadows in a frame, the brightest at the camera kept (RenderCapabilities.maxShadowedLights caps it); 0 casts none. The high preset keeps 16, medium 8, low 2. The directional light's cascades are not counted. |
| `shadowCascades` | `number` | `3` | 1 … 4 | — | — | The directional light's shadow cascades, 1 to 4: more cover the same shadowDistance with finer shadows near the camera, at one more shadow pass and one more map each. The high preset draws 4, medium 3, low 2. Changing it makes the cascade maps again at the next frame. |
| `shadowMapScale` | `number` | `1` | 0.125 … 4 | — | — | The shadow maps at this fraction of their full side: the cascades (2048 texels by default) and local lights' layers (512), each within 64 texels and the device's limit (4096 for cascades). Changing it remakes the maps next frame. |
| `volumetricFog` | `boolean` | `true` | — | — | — | A volumetric og.Fog (Fog.volumetric) is drawn lit, with its light shafts, and so is the sun's light under an og.Water (its shafts, where it has caustics); false draws the fog as plain distance and height fog and the water's light even. |
| `skyCaptureSliced` | `boolean` | `false` | — | — | — | Spread live sky capture and filtering over 13 rendered frames instead of completing each frame. Low sets true; medium, high and the default keep false so terrain ambient and reflections follow the current sky. Slicing lowers peak GPU cost but retains older lighting during fast sky changes. |
| `softParticles` | `boolean` | `true` | — | — | — | Particles with a softDistance fade against the scene behind them; false draws them hard-edged and asks no depth prepass for them. |
| `particleEmission` | `number` | `1` | 0 … 1 | — | — | Every particle system's emission times this (0 to 1); an emitter left with fewer than 8 particles alive at once keeps more, so a flash or a ring stays whole. The low preset draws 0.5. Drawing only: particle events and collisions are the full emitter's. |
| `maxVfx` | `number` | `64` | — | — | — | At most this many composed effects (og.Vfx) drawn at once: past it the oldest one-shot effects are left out, then the oldest looping ones, and the probe's dump_render counts them (vfx.dropped). 64; the low preset 32, high 128. Drawing only: their events, shakes and sounds still come. |
| `maxVfxParticles` | `number` | `65536` | — | — | — | At most this many particle slots (the emitters' maxParticles, summed) among the og.Vfx drawn: past it the oldest one-shot effects are left out, then the oldest looping ones, as with maxVfx. 65536; the low preset 32768, high 131072. |
| `screenSpaceReflections` | `boolean` | `true` | — | — | — | PostEffects.ssr draws; false leaves smooth surfaces the reflection probes' and the environment's reflection. PostEffects keeps its settings either way. |
| `contactShadows` | `boolean` | `true` | — | — | — | Screen-space contact shadows for the sun and the three nearest shadowed point and spot lights, including while screen-space GI runs: where a caster meets its receiver closer than a shadow map resolves. High and medium enable them; low disables them. Lights with castShadow false get none. |
| `ssrResolution` | `AoResolutionSetting` | `"postEffects"` | — | — | — | Reflection ray resolution: postEffects keeps PostEffects.ssrResolution (medium), full traces every pixel (high), half a quarter of them. Low disables SSR but keeps half for an explicit re-enable. The game's SSR switch and roughness limit are unchanged. |
| `ambientOcclusion` | `boolean` | `true` | — | — | — | PostEffects.ao darkens creases; false draws none. PostEffects keeps its settings either way. |
| `aoResolution` | `AoResolutionSetting` | `"postEffects"` | — | — | — | The resolution ambient occlusion is searched at: postEffects (the default) draws PostEffects.aoResolution; full or half is drawn in its place, and PostEffects keeps its own for when this is postEffects again. |
| `ssrStepScale` | `number` | `1` | 0 … 32 | — | — | PostEffects.ssrSteps times this (within the 4 to 128 steps the pass takes): 2 is 128 steps for the default 64, finer contact with thin and distant reflected surfaces at a higher GPU time. PostEffects keeps its steps. |
| `volumetricStepScale` | `number` | `1` | 0 … 4 | — | — | Fog.volumetric's samples along each view ray times this: the froxel grid's 64 slices deep (8 to 256), or the raymarch's 24 steps per pixel (4 to 96) where the renderer draws one (RenderCapabilities.volumetricFog). Changing it makes the grid again at the next frame. |
| `msaaSamples` | `number` | `4` | 1 … 4 | — | — | Samples per pixel where the antialiasing multisamples (msaa4): 4, or 1, which draws FXAA instead. RenderCapabilities.maxMsaaSamples caps it: 1 where the device resolved no MSAA, which draws one sample whatever this says. Changing it remakes the multisampled targets and pipelines next frame. |
| `upscaler` | `Upscaler` | `"auto"` | — | — | — | Under TAA, the temporal resolve from the render scale (DisplaySettings.renderScale) to the output: auto (the default and medium: fsr3 below scale 1, taau at it), taau (low) or fsr3 (high). A device lacking fsr3 (RenderCapabilities.upscalers) draws taau. Switching restarts the history. |

#### Interpolation

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `interpolate` | `boolean` | `true` | — | — | — | Draw what moves between the last two ticks: a frame between ticks blends entities, og.Camera and skinned joints from the tick before the last to the last, showing the world up to one tick late. Frames on a tick boundary, screenshots and captures draw the last tick. Presentation only. |
| `snapDistance` | `number` | `10` | ≥ 0 | `m` | tunable | An entity or og.Camera that moved further than this between the last two ticks is drawn at the last tick, not blended: a teleport or a respawn this far needs no og.render.snap. 0 never snaps by distance. |

```rust
/// The frame's look after lighting: environment light, sky, bloom, exposure metering and tone mapping, and what the frame may cost: the quality fields (rectShadows to upscaler) that og.render.applyQuality sets from a graphics preset. Read after each tick; it never feeds back into the simulation. Camera.exposure is the manual exposure.
#[og::resource]
pub struct RenderSettings {
    #[og::group("Sky light")]
    /// The strength of the image-based ambient light from the sky on surfaces; og.Environment.intensity takes its place while an environment map is set. The sky and its clouds are drawn as they are whatever it is.
    #[og::default(0.55)]
    #[og::min(0)]
    #[og::tunable]
    pub environmentIntensity: f32,
    /// Draw the procedural sky behind the scene instead of Camera.background (with an og.Environment map set, the map). Initially false in a 2D project.
    #[og::default(true)]
    pub sky: bool,
    #[og::group("Bloom")]
    /// Light above the threshold bleeds into its surroundings. Initially false in a 2D project.
    #[og::default(true)]
    pub bloom: bool,
    /// Brightness after exposure where bloom starts; 1 is display white.
    #[og::default(1)]
    #[og::min(0)]
    #[og::tunable]
    pub bloomThreshold: f32,
    /// Softens the threshold over threshold plus or minus knee; 0 is a hard cut.
    #[og::default(0.5)]
    #[og::min(0)]
    pub bloomKnee: f32,
    /// How much blurred light is added back. Origin's bloom normalizes the pyramid by its level count: 0.3 adds 30% of a broad constant filtered highlight at every target size. UnrealBloomPass (bloomRadius 0 or more) keeps its own weights.
    #[og::default(0.3)]
    #[og::min(0)]
    #[og::tunable]
    pub bloomIntensity: f32,
    /// Below 0 (the default) keeps Origin's bloom. 0 to 1 is three.js UnrealBloomPass at this radius: a half-resolution high pass from bloomThreshold to bloomThreshold + bloomKnee, five Gaussian mips mixed by mix(f, 1.2 - f, radius), added at bloomIntensity as EffectComposer's additive copy.
    #[og::default(-1)]
    #[og::min(-1)]
    #[og::max(1)]
    pub bloomRadius: f32,
    /// With bloomRadius 0 or more: the high pass (and the blur) sees each channel as 0.18 x (colour / 0.18) to this power before exposure, as a contrast grade run ahead of UnrealBloomPass (the way a three.js grade pass before the bloom does) would leave it. 1, the default, leaves the colour as lit.
    #[og::default(1)]
    #[og::min(0.5)]
    #[og::max(2)]
    pub bloomContrast: f32,
    #[og::group("Exposure and tone mapping")]
    /// Meter every frame to a key that follows its brightness (middle grey for a daylit view), then apply Camera.exposure as compensation. With both adapt speeds 0 the exposure is the frame's own; otherwise it adapts from the exposure metered on the first frame after the first tick, so hosts draw alike.
    #[og::default(true)]
    pub autoExposure: bool,
    /// The least exposure auto exposure applies, in stops (EV: the image times 2^EV, Camera.exposure's compensation included): a very bright view is darkened no further.
    #[og::default(-10)]
    #[og::min(-20)]
    #[og::max(20)]
    #[og::tunable]
    pub autoExposureMin: f32,
    /// The most exposure auto exposure applies, in stops (EV, compensation included): a dark view is brightened no further, so a night stays as dark as its light makes it. Below autoExposureMin it is taken as autoExposureMin.
    #[og::default(10)]
    #[og::min(-20)]
    #[og::max(20)]
    #[og::tunable]
    pub autoExposureMax: f32,
    /// How fast auto exposure rises when the view gets darker, in EV per second of game time: each drawn frame moves it by at most the speed times the ticks since the last drawn frame, never by the wall clock; 0 is instant. Snapshots and probe sweeps carry the adapted exposure.
    #[og::default(1)]
    #[og::min(0)]
    #[og::max(100)]
    #[og::unit(evPerSecond)]
    #[og::tunable]
    pub adaptSpeedUp: f32,
    /// How fast auto exposure falls when the view gets brighter, in EV per second of game time; 0 is instant.
    #[og::default(3)]
    #[og::min(0)]
    #[og::max(100)]
    #[og::unit(evPerSecond)]
    #[og::tunable]
    pub adaptSpeedDown: f32,
    /// Tone mapping by toneMapping; false clamps, so 2D colours come out exactly as authored at exposure 1.
    #[og::default(true)]
    pub toneMapped: bool,
    /// Which curve tone maps the frame while toneMapped is true: agx (the default), aces, neutral or none. A 2D project initially uses none; an orthographic camera in a 3D project still uses agx.
    #[og::default(agx)]
    pub toneMapping: ToneMapping,
    /// A multiplier on every camera's Camera.exposure, as three.js renderer.toneMappingExposure is one for the whole frame: a look's brightness without touching the cameras; 1 leaves them as they are.
    #[og::default(1)]
    #[og::min(0)]
    #[og::max(16)]
    #[og::tunable]
    pub exposure: f32,
    #[og::group("Scene")]
    /// A multiplier on every model's projected level-of-detail error (og.Model.lodBias multiplies it again): a level is drawn while its error, measured by the cook against the full mesh, covers under a pixel. 1 is the engine's choice, 2 keeps full meshes twice as far; 0 draws every model in full.
    #[og::default(1)]
    #[og::min(0)]
    #[og::max(16)]
    #[og::tunable]
    pub lodBias: f32,
    /// Draw the baked lighting of the scenes that have it (og bake lightmaps): static models with their lightmaps, everything else inside a LightVolume with its probes. False draws every scene as if unbaked, its ambient light from the sky or the environment map.
    #[og::default(true)]
    pub bakedLighting: bool,
    /// How far from itself a stationary or static light (LightMobility) has its diffuse light shaded per pixel; past it, that light comes from a grid of probes round the camera and such a rect light skips rough surfaces. Glossy surfaces keep the highlights. 0 shades every light whole.
    #[og::default(0)]
    #[og::min(0)]
    #[og::unit(m)]
    #[og::tunable]
    pub staticLightReach: f32,
    #[og::group(
        "Quality",
        "The fields og.render.applyQuality writes from a graphics preset."
    )]
    /// The graphics preset og.render.applyQuality last wrote into the quality fields below (rectShadows to upscaler), or none. A record for the settings screen and the probe: the renderer reads the fields, never this, so a field the game sets after the preset is drawn as set.
    pub quality: QualityPreset,
    /// Rect lights whose castShadow is on cast their soft shadows; false draws every rect light unshadowed, each keeping its castShadow for when this is on again. The low preset turns it off.
    #[og::default(true)]
    pub rectShadows: bool,
    /// Allow RenderSettings.bloom to draw. Low disables the HDR bloom chain; medium and high allow it. The scene's bloom switch and settings are kept, and authored 2D glow is independent.
    #[og::default(true)]
    pub bloomEnabled: bool,
    /// At most this many point, spot and rect lights cast shadows in a frame, the brightest at the camera kept (RenderCapabilities.maxShadowedLights caps it); 0 casts none. The high preset keeps 16, medium 8, low 2. The directional light's cascades are not counted.
    #[og::default(8)]
    #[og::min(0)]
    #[og::max(16)]
    pub shadowedLights: u32,
    /// The directional light's shadow cascades, 1 to 4: more cover the same shadowDistance with finer shadows near the camera, at one more shadow pass and one more map each. The high preset draws 4, medium 3, low 2. Changing it makes the cascade maps again at the next frame.
    #[og::default(3)]
    #[og::min(1)]
    #[og::max(4)]
    pub shadowCascades: u32,
    /// The shadow maps at this fraction of their full side: the cascades (2048 texels by default) and local lights' layers (512), each within 64 texels and the device's limit (4096 for cascades). Changing it remakes the maps next frame.
    #[og::default(1)]
    #[og::min(0.125)]
    #[og::max(4)]
    pub shadowMapScale: f32,
    /// A volumetric og.Fog (Fog.volumetric) is drawn lit, with its light shafts, and so is the sun's light under an og.Water (its shafts, where it has caustics); false draws the fog as plain distance and height fog and the water's light even.
    #[og::default(true)]
    pub volumetricFog: bool,
    /// Spread live sky capture and filtering over 13 rendered frames instead of completing each frame. Low sets true; medium, high and the default keep false so terrain ambient and reflections follow the current sky. Slicing lowers peak GPU cost but retains older lighting during fast sky changes.
    pub skyCaptureSliced: bool,
    /// Particles with a softDistance fade against the scene behind them; false draws them hard-edged and asks no depth prepass for them.
    #[og::default(true)]
    pub softParticles: bool,
    /// Every particle system's emission times this (0 to 1); an emitter left with fewer than 8 particles alive at once keeps more, so a flash or a ring stays whole. The low preset draws 0.5. Drawing only: particle events and collisions are the full emitter's.
    #[og::default(1)]
    #[og::min(0)]
    #[og::max(1)]
    pub particleEmission: f32,
    /// At most this many composed effects (og.Vfx) drawn at once: past it the oldest one-shot effects are left out, then the oldest looping ones, and the probe's dump_render counts them (vfx.dropped). 64; the low preset 32, high 128. Drawing only: their events, shakes and sounds still come.
    #[og::default(64)]
    pub maxVfx: u32,
    /// At most this many particle slots (the emitters' maxParticles, summed) among the og.Vfx drawn: past it the oldest one-shot effects are left out, then the oldest looping ones, as with maxVfx. 65536; the low preset 32768, high 131072.
    #[og::default(65536)]
    pub maxVfxParticles: u32,
    /// PostEffects.ssr draws; false leaves smooth surfaces the reflection probes' and the environment's reflection. PostEffects keeps its settings either way.
    #[og::default(true)]
    pub screenSpaceReflections: bool,
    /// Screen-space contact shadows for the sun and the three nearest shadowed point and spot lights, including while screen-space GI runs: where a caster meets its receiver closer than a shadow map resolves. High and medium enable them; low disables them. Lights with castShadow false get none.
    #[og::default(true)]
    pub contactShadows: bool,
    /// Reflection ray resolution: postEffects keeps PostEffects.ssrResolution (medium), full traces every pixel (high), half a quarter of them. Low disables SSR but keeps half for an explicit re-enable. The game's SSR switch and roughness limit are unchanged.
    pub ssrResolution: AoResolutionSetting,
    /// PostEffects.ao darkens creases; false draws none. PostEffects keeps its settings either way.
    #[og::default(true)]
    pub ambientOcclusion: bool,
    /// The resolution ambient occlusion is searched at: postEffects (the default) draws PostEffects.aoResolution; full or half is drawn in its place, and PostEffects keeps its own for when this is postEffects again.
    pub aoResolution: AoResolutionSetting,
    /// PostEffects.ssrSteps times this (within the 4 to 128 steps the pass takes): 2 is 128 steps for the default 64, finer contact with thin and distant reflected surfaces at a higher GPU time. PostEffects keeps its steps.
    #[og::default(1)]
    #[og::min(0)]
    #[og::max(32)]
    pub ssrStepScale: f32,
    /// Fog.volumetric's samples along each view ray times this: the froxel grid's 64 slices deep (8 to 256), or the raymarch's 24 steps per pixel (4 to 96) where the renderer draws one (RenderCapabilities.volumetricFog). Changing it makes the grid again at the next frame.
    #[og::default(1)]
    #[og::min(0)]
    #[og::max(4)]
    pub volumetricStepScale: f32,
    /// Samples per pixel where the antialiasing multisamples (msaa4): 4, or 1, which draws FXAA instead. RenderCapabilities.maxMsaaSamples caps it: 1 where the device resolved no MSAA, which draws one sample whatever this says. Changing it remakes the multisampled targets and pipelines next frame.
    #[og::default(4)]
    #[og::min(1)]
    #[og::max(4)]
    pub msaaSamples: u32,
    /// Under TAA, the temporal resolve from the render scale (DisplaySettings.renderScale) to the output: auto (the default and medium: fsr3 below scale 1, taau at it), taau (low) or fsr3 (high). A device lacking fsr3 (RenderCapabilities.upscalers) draws taau. Switching restarts the history.
    #[og::default(auto)]
    pub upscaler: Upscaler,
    #[og::group("Interpolation")]
    /// Draw what moves between the last two ticks: a frame between ticks blends entities, og.Camera and skinned joints from the tick before the last to the last, showing the world up to one tick late. Frames on a tick boundary, screenshots and captures draw the last tick. Presentation only.
    #[og::default(true)]
    pub interpolate: bool,
    /// An entity or og.Camera that moved further than this between the last two ticks is drawn at the last tick, not blended: a teleport or a respawn this far needs no og.render.snap. 0 never snaps by distance.
    #[og::default(10)]
    #[og::min(0)]
    #[og::unit(m)]
    #[og::tunable]
    pub snapDistance: f32,
}
```

<sub>Module `render` line 904</sub>
