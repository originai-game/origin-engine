<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`atmosphere`](../atmosphere.md) · [index](../index.md)

<a id="record-Fog"></a>

### `og.Fog` (resource)

Distance and height fog over the 3D scene and world sprites: distance fog, measured from the camera, thickens exponentially by density per metre past start and, when end > start, also by a linear ramp from start to full fog at end; the two apply together, and density defaults to 0.02, so setting only end still adds exponential fog (set density 0 for the ramp alone). Height fog is densest below height and thins by falloff per metre above it. Plain fog turns towards sunColor looking into the sun; volumetric fog scatters the actual lights with anisotropy's phase. The overlay is never fogged.

Token `og.Fog`, registered under the schema name `og.Fog`; its value type is `Fog`.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `enabled` | `boolean` | `false` | — | — | — | Draw the fog. |
| `color` | `Color` | `{ r: 0.62, g: 0.68, b: 0.76 }` | — | — | — | Plain fog's target colour; lit fog's scattering albedo, illuminated by the environment, sun and local lights (linear, before exposure). |
| `density` | `number` | `0.02` | 0 … 2 | — | tunable | Exponential distance fog per metre past start, with or without end's ramp (0: none). |
| `start` | `number` | `0` | ≥ 0 | `m` | tunable | The distance from the camera where distance fog starts, also with volumetric on. Height fog and FogVolume are independent of start. |
| `end` | `number` | `0` | ≥ 0 | `m` | tunable | The distance from the camera where fog is full: with end > start, a linear ramp from start to end applied together with density's exponential fog (0: no ramp). |
| `heightDensity` | `number` | `0` | 0 … 10 | — | tunable | Height fog at and below height (0: none). |
| `height` | `number` | `0` | — | `m` | tunable, worldspace `world y` | The world height below which height fog is densest. |
| `falloff` | `number` | `0.5` | 0.0001 … 20 | — | tunable | How fast height fog thins above height, per metre. |
| `sunColor` | `Color` | `{ r: 1, g: 0.86, b: 0.62 }` | — | — | — | Plain fog's colour looking into the sun. Ignored by volumetric fog, which scatters the actual lights' colours; anisotropy controls its angular spread. |
| `sunPower` | `number` | `8` | 0 … 256 | — | tunable | How tight plain fog's sun-colour glow is (higher: smaller). Ignored by volumetric fog: use anisotropy for its Henyey-Greenstein angular spread. |
| `maxOpacity` | `number` | `1` | 0 … 1 | `ratio` | tunable | The most the global distance and height fog together hide, also with volumetric on. Does not limit independent FogVolume media. |
| `sky` | `number` | `1` | 0 … 1 | `ratio` | tunable | How much fog covers the sky and clouds (0: clear). Below a cumulus base, or without cumulus, the lower sky stands for distant land and takes land fog. Above a cumulus base it is cloud sea and keeps this share. |
| `volumetric` | `boolean` | `true` | — | — | — | Light the fog as a medium: color is scattering albedo for environment/probe light, the sun through its cascades and point, spot and rect lights (up to RenderCapabilities.volumetricLights a sample). Unlit fog does not emit light. Blended surfaces and sprites take the plain fog. |
| `scattering` | `number` | `0.8` | 0 … 4 | — | tunable | How much environment, sun and lamp light the lit fog scatters (albedo tinted by color): 0 only absorbs, 1 scatters all incoming light, above 1 brightens for effect. Plain fog ignores this. |
| `anisotropy` | `number` | `0.6` | -0.95 … 0.95 | — | tunable | Which way the fog scatters (Henyey–Greenstein g): 0 evenly, towards 1 forward (bright looking into the light: shafts against the sun), below 0 back towards the light. |
| `volumetricDistance` | `number` | `48` | 4 … 400 | `m` | — | How far from the camera the fog shows shafts and the local lights; past it the fog goes on in its colour, with the sun's light in it unshadowed. |

```rust
/// Distance and height fog over the 3D scene and world sprites: distance fog, measured from the camera, thickens exponentially by density per metre past start and, when end > start, also by a linear ramp from start to full fog at end; the two apply together, and density defaults to 0.02, so setting only end still adds exponential fog (set density 0 for the ramp alone). Height fog is densest below height and thins by falloff per metre above it. Plain fog turns towards sunColor looking into the sun; volumetric fog scatters the actual lights with anisotropy's phase. The overlay is never fogged.
#[og::resource]
pub struct Fog {
    /// Draw the fog.
    pub enabled: bool,
    /// Plain fog's target colour; lit fog's scattering albedo, illuminated by the environment, sun and local lights (linear, before exposure).
    #[og::default(0.62, 0.68, 0.76)]
    pub color: Color,
    /// Exponential distance fog per metre past start, with or without end's ramp (0: none).
    #[og::default(0.02)]
    #[og::min(0)]
    #[og::max(2)]
    #[og::tunable]
    pub density: f32,
    /// The distance from the camera where distance fog starts, also with volumetric on. Height fog and FogVolume are independent of start.
    #[og::min(0)]
    #[og::unit(m)]
    #[og::tunable]
    pub start: f32,
    /// The distance from the camera where fog is full: with end > start, a linear ramp from start to end applied together with density's exponential fog (0: no ramp).
    #[og::min(0)]
    #[og::unit(m)]
    #[og::tunable]
    pub end: f32,
    /// Height fog at and below height (0: none).
    #[og::min(0)]
    #[og::max(10)]
    #[og::tunable]
    pub heightDensity: f32,
    /// The world height below which height fog is densest.
    #[og::unit(m)]
    #[og::worldspace(world, y)]
    #[og::tunable]
    pub height: f32,
    /// How fast height fog thins above height, per metre.
    #[og::default(0.5)]
    #[og::min(0.0001)]
    #[og::max(20)]
    #[og::tunable]
    pub falloff: f32,
    /// Plain fog's colour looking into the sun. Ignored by volumetric fog, which scatters the actual lights' colours; anisotropy controls its angular spread.
    #[og::default(1, 0.86, 0.62)]
    pub sunColor: Color,
    /// How tight plain fog's sun-colour glow is (higher: smaller). Ignored by volumetric fog: use anisotropy for its Henyey-Greenstein angular spread.
    #[og::default(8)]
    #[og::min(0)]
    #[og::max(256)]
    #[og::tunable]
    pub sunPower: f32,
    /// The most the global distance and height fog together hide, also with volumetric on. Does not limit independent FogVolume media.
    #[og::default(1)]
    #[og::min(0)]
    #[og::max(1)]
    #[og::unit(ratio)]
    #[og::tunable]
    pub maxOpacity: f32,
    /// How much fog covers the sky and clouds (0: clear). Below a cumulus base, or without cumulus, the lower sky stands for distant land and takes land fog. Above a cumulus base it is cloud sea and keeps this share.
    #[og::default(1)]
    #[og::min(0)]
    #[og::max(1)]
    #[og::unit(ratio)]
    #[og::tunable]
    pub sky: f32,
    /// Light the fog as a medium: color is scattering albedo for environment/probe light, the sun through its cascades and point, spot and rect lights (up to RenderCapabilities.volumetricLights a sample). Unlit fog does not emit light. Blended surfaces and sprites take the plain fog.
    #[og::default(true)]
    pub volumetric: bool,
    /// How much environment, sun and lamp light the lit fog scatters (albedo tinted by color): 0 only absorbs, 1 scatters all incoming light, above 1 brightens for effect. Plain fog ignores this.
    #[og::default(0.8)]
    #[og::min(0)]
    #[og::max(4)]
    #[og::tunable]
    pub scattering: f32,
    /// Which way the fog scatters (Henyey–Greenstein g): 0 evenly, towards 1 forward (bright looking into the light: shafts against the sun), below 0 back towards the light.
    #[og::default(0.6)]
    #[og::min(-0.95)]
    #[og::max(0.95)]
    #[og::tunable]
    pub anisotropy: f32,
    /// How far from the camera the fog shows shafts and the local lights; past it the fog goes on in its colour, with the sun's light in it unshadowed.
    #[og::default(48)]
    #[og::min(4)]
    #[og::max(400)]
    #[og::unit(m)]
    pub volumetricDistance: f32,
}
```

<sub>Module `atmosphere` line 32</sub>
