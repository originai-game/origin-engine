<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`render`](../render.md) · [index](../index.md)

<a id="record-Environment"></a>

### `og.Environment` (resource)

Image-based light from a cooked HDR or sRGB LDR environment map, as three.js scene.environment, and optionally its background. Load with og.load.environment: GGX reflection levels and diffuse harmonics are cooked ahead of time. og.Clouds composite over the map, lit by the DirectionalLight (aim from og.load.environmentSun) and the map's SH ambient. Without a map, og.Sky, DayNight or the built-in sky lights the scene. Read after ticks; never affects simulation.

Token `og.Environment`, registered under the schema name `og.Environment`; its value type is `Environment`.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `map` | `EnvironmentMap` | `0` | — | — | — | The map from og.load.environment; 0 lights by the sky. |
| `intensity` | `number` | `1` | ≥ 0 | — | tunable | The strength of the map's light on every surface, as three.js scene.environmentIntensity; while a map is set it replaces RenderSettings.environmentIntensity. |
| `rotation` | `number` | `0` | — | `rad` | tunable | Turns the map about +Y, as three.js scene.environmentRotation.y: positive turns what was at +X towards -Z. The light and the background turn together. |
| `background` | `boolean` | `false` | — | — | — | Draw the map behind the scene, as three.js scene.background = the environment (Camera.background, og.Sky and RenderSettings.sky give way); false leaves the background as they set it. |
| `backgroundIntensity` | `number` | `1` | ≥ 0 | — | tunable | Multiplies the map where it is drawn behind the scene, as three.js scene.backgroundIntensity; the light is not changed. |
| `backgroundBlurriness` | `number` | `0` | 0 … 1 | — | tunable | Blurs only the background, as three.js scene.backgroundBlurriness: 0 sharp to 1 the coarsest mip. HDR and physical skies use GGX levels; authored LDR skies use their own source-resolution box mips. The light is not changed. |
| `groundHeight` | `number` | `0` | ≥ 0 | `m` | tunable | Draws the sky on a dome with a flat ground under it, as three.js GroundedSkybox: how far above the ground the map was photographed (metres). Objects stand on the map's ground, and the environment's reflections show it too. 0 (the default) draws the sky at infinity. |
| `groundRadius` | `number` | `100` | ≥ 0 | `m` | tunable | The grounded dome's radius (metres, larger than groundHeight), as GroundedSkybox's radius: the ground looks flat out to about this distance. |
| `groundCenter` | `Vector3` | `{ x: 0, y: 0, z: 0 }` | — | `m` | worldspace `world` | The ground point under where the map was photographed: the dome's centre is groundHeight above it. |
| `groundShadows` | `number` | `1` | 0 … 1 | — | — | How dark the grounded ground (groundHeight above 0) takes the shadows of what stands on it, the sun's (a DirectionalLight with castShadow) and the map's light they hide, so props sit on it: 1 as dark as a real floor, 0 none (the ground as photographed). |
| `blendTo` | `EnvironmentMap` | `0` | — | — | — | A second map from og.load.environment that the light and the background blend towards (indoor to outdoor); 0 is none. Both maps turn by rotation and the background is scaled by backgroundIntensity. |
| `blendWeight` | `number` | `0` | 0 … 1 | — | tunable | How far the blend has gone: 0 the map, 1 blendTo, in between a mix of both maps' light (every GGX level and the harmonics) and background. Drive it from the tick (a tween or a system), never from a clock, so a replay blends alike; it is drawn in 128 steps, each regenerating the light once. |
| `hemiSky` | `Color` | `{ r: 1, g: 1, b: 1 }` | — | — | — | A hemisphere light's sky colour (linear), as three.js HemisphereLight.color: diffuse-only ambient light mix(hemiGround, hemiSky, 0.5 n.y + 0.5) * hemiIntensity, darkened by ambient occlusion like the map's light. Unlike light baked into the map it adds no reflection. |
| `hemiGround` | `Color` | `{ r: 0, g: 0, b: 0 }` | — | — | — | The hemisphere light's ground colour (linear), as three.js HemisphereLight.groundColor. |
| `hemiIntensity` | `number` | `0` | ≥ 0 | — | tunable | The hemisphere light's intensity, as three.js HemisphereLight.intensity; 0 (the default) is off. |

```rust
/// Image-based light from a cooked HDR or sRGB LDR environment map, as three.js scene.environment, and optionally its background. Load with og.load.environment: GGX reflection levels and diffuse harmonics are cooked ahead of time. og.Clouds composite over the map, lit by the DirectionalLight (aim from og.load.environmentSun) and the map's SH ambient. Without a map, og.Sky, DayNight or the built-in sky lights the scene. Read after ticks; never affects simulation.
#[og::resource]
pub struct Environment {
    /// The map from og.load.environment; 0 lights by the sky.
    pub map: EnvironmentMap,
    /// The strength of the map's light on every surface, as three.js scene.environmentIntensity; while a map is set it replaces RenderSettings.environmentIntensity.
    #[og::default(1)]
    #[og::min(0)]
    #[og::tunable]
    pub intensity: f32,
    /// Turns the map about +Y, as three.js scene.environmentRotation.y: positive turns what was at +X towards -Z. The light and the background turn together.
    #[og::unit(rad)]
    #[og::tunable]
    pub rotation: f32,
    /// Draw the map behind the scene, as three.js scene.background = the environment (Camera.background, og.Sky and RenderSettings.sky give way); false leaves the background as they set it.
    pub background: bool,
    /// Multiplies the map where it is drawn behind the scene, as three.js scene.backgroundIntensity; the light is not changed.
    #[og::default(1)]
    #[og::min(0)]
    #[og::tunable]
    pub backgroundIntensity: f32,
    /// Blurs only the background, as three.js scene.backgroundBlurriness: 0 sharp to 1 the coarsest mip. HDR and physical skies use GGX levels; authored LDR skies use their own source-resolution box mips. The light is not changed.
    #[og::default(0)]
    #[og::min(0)]
    #[og::max(1)]
    #[og::tunable]
    pub backgroundBlurriness: f32,
    /// Draws the sky on a dome with a flat ground under it, as three.js GroundedSkybox: how far above the ground the map was photographed (metres). Objects stand on the map's ground, and the environment's reflections show it too. 0 (the default) draws the sky at infinity.
    #[og::default(0)]
    #[og::min(0)]
    #[og::unit(m)]
    #[og::tunable]
    pub groundHeight: f32,
    /// The grounded dome's radius (metres, larger than groundHeight), as GroundedSkybox's radius: the ground looks flat out to about this distance.
    #[og::default(100)]
    #[og::min(0)]
    #[og::unit(m)]
    #[og::tunable]
    pub groundRadius: f32,
    /// The ground point under where the map was photographed: the dome's centre is groundHeight above it.
    #[og::unit(m)]
    #[og::worldspace(world)]
    pub groundCenter: Vector3,
    /// How dark the grounded ground (groundHeight above 0) takes the shadows of what stands on it, the sun's (a DirectionalLight with castShadow) and the map's light they hide, so props sit on it: 1 as dark as a real floor, 0 none (the ground as photographed).
    #[og::default(1)]
    #[og::min(0)]
    #[og::max(1)]
    pub groundShadows: f32,
    /// A second map from og.load.environment that the light and the background blend towards (indoor to outdoor); 0 is none. Both maps turn by rotation and the background is scaled by backgroundIntensity.
    pub blendTo: EnvironmentMap,
    /// How far the blend has gone: 0 the map, 1 blendTo, in between a mix of both maps' light (every GGX level and the harmonics) and background. Drive it from the tick (a tween or a system), never from a clock, so a replay blends alike; it is drawn in 128 steps, each regenerating the light once.
    #[og::default(0)]
    #[og::min(0)]
    #[og::max(1)]
    #[og::tunable]
    pub blendWeight: f32,
    /// A hemisphere light's sky colour (linear), as three.js HemisphereLight.color: diffuse-only ambient light mix(hemiGround, hemiSky, 0.5 n.y + 0.5) * hemiIntensity, darkened by ambient occlusion like the map's light. Unlike light baked into the map it adds no reflection.
    #[og::default(1, 1, 1)]
    pub hemiSky: Color,
    /// The hemisphere light's ground colour (linear), as three.js HemisphereLight.groundColor.
    #[og::default(0, 0, 0)]
    pub hemiGround: Color,
    /// The hemisphere light's intensity, as three.js HemisphereLight.intensity; 0 (the default) is off.
    #[og::default(0)]
    #[og::min(0)]
    #[og::tunable]
    pub hemiIntensity: f32,
}
```

<sub>Module `render` line 1166</sub>
