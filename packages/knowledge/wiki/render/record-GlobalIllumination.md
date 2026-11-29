<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`render`](../render.md) · [index](../index.md)

<a id="record-GlobalIllumination"></a>

### `og.GlobalIllumination` (resource)

Bounced diffuse light from screen-space rays, probes, or both. Hits occlude ambient light (PostEffects.ao supplies that term when on). Read after each tick; never affects simulation.

3D without this resource draws physical-intensity screen and probe GI without adding world or save state. A look that names it keeps that default for each field it does not name; a game that adds the resource itself starts it disabled. Low suppresses GI; medium keeps authored resolution (half by default), high uses full.

Token `og.GlobalIllumination`, registered under the schema name `og.GlobalIllumination`; its value type is `GlobalIllumination`.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `enabled` | `boolean` | `false` | — | — | — | Bounce the light. |
| `method` | `GiMethod` | `"screen"` | — | — | — | In screen space, with probes, or both. |
| `intensity` | `number` | `1` | ≥ 0 | — | tunable | Scales the bounced light; 1 is physical. With probes the sky's light and emission are not scaled, only what surfaces bounce. |
| `maxDistance` | `number` | `16` | ≥ 0 | `m` | tunable | How far each ray travels at most: the reach of a bounce. A ray also stops where it leaves the screen, its steps spread over what it crosses on screen. With probes (`both`) the rays reach one probe spacing at most: farther, the probes give the light. |
| `thickness` | `number` | `0.5` | ≥ 0 | `m` | tunable | How far behind the depth buffer a surface is taken to extend: a ray passing behind a surface by less than this hits it. |
| `steps` | `number` | `16` | 4 … 64 | — | — | Steps along each ray: more finds thinner things and gives a smoother still frame. |
| `rays` | `number` | `2` | 1 … 16 | — | — | Rays per pixel each frame, two to a line across the pixel (an odd count is the next even one); each gathers every surface along it, so two give the whole bounce. More is smoother and costlier (TAA adds the frames' rays together). |
| `occlusion` | `number` | `1` | 0 … 1 | — | tunable | How much of the ambient light the rays that hit something take away (1 physical, 0 the bounce is only added); not read while PostEffects.ao is on, whose term occludes. |
| `resolution` | `AoResolution` | `"half"` | — | — | — | Half (the default) traces a quarter of the rays with a normal- and depth-aware upsample; full traces every pixel. With PostEffects.ao on, the AO is drawn at this resolution too. RenderSettings.aoResolution replaces it as it replaces the AO's; QualityPreset.high sets that to full. |
| `probeSpacing` | `number` | `1` | ≥ 0.05 | `m` | — | With probes: the distance between neighbouring probes of the finest cascade (16 × 8 × 16 probes around the camera); each next cascade's probes are twice as far apart, reaching twice as far. About a third of a room's size indoors, a few metres outdoors. |
| `probeCascades` | `number` | `3` | 1 … 4 | — | — | With probes: how many cascades, each doubling the reach of the one before (the first is updated every frame, the next every second frame, then every fourth). |
| `probeRays` | `number` | `64` | 32 … 256 | — | — | With probes: rays each probe casts when it is updated; more is smoother and costlier. |
| `allowed` | `boolean` | `true` | — | — | — | The graphics quality's switch: false draws none and enabled keeps the game's choice. og.render.applyQuality writes it (false in the low preset, true in medium and high) on a world that has this resource; a game that names the resource after applying a preset applies the preset again. |

```rust
/// Bounced diffuse light from screen-space rays, probes, or both. Hits occlude ambient light (PostEffects.ao supplies that term when on). Read after each tick; never affects simulation.
/// 3D without this resource draws physical-intensity screen and probe GI without adding world or save state. A look that names it keeps that default for each field it does not name; a game that adds the resource itself starts it disabled. Low suppresses GI; medium keeps authored resolution (half by default), high uses full.
#[og::resource]
#[og::split(render3d)]
pub struct GlobalIllumination {
    /// Bounce the light.
    pub enabled: bool,
    /// In screen space, with probes, or both.
    pub method: GiMethod,
    /// Scales the bounced light; 1 is physical. With probes the sky's light and emission are not scaled, only what surfaces bounce.
    #[og::default(1)]
    #[og::min(0)]
    #[og::tunable]
    pub intensity: f32,
    /// How far each ray travels at most: the reach of a bounce. A ray also stops where it leaves the screen, its steps spread over what it crosses on screen. With probes (`both`) the rays reach one probe spacing at most: farther, the probes give the light.
    #[og::default(16)]
    #[og::min(0)]
    #[og::unit(m)]
    #[og::tunable]
    pub maxDistance: f32,
    /// How far behind the depth buffer a surface is taken to extend: a ray passing behind a surface by less than this hits it.
    #[og::default(0.5)]
    #[og::min(0)]
    #[og::unit(m)]
    #[og::tunable]
    pub thickness: f32,
    /// Steps along each ray: more finds thinner things and gives a smoother still frame.
    #[og::default(16)]
    #[og::min(4)]
    #[og::max(64)]
    pub steps: u32,
    /// Rays per pixel each frame, two to a line across the pixel (an odd count is the next even one); each gathers every surface along it, so two give the whole bounce. More is smoother and costlier (TAA adds the frames' rays together).
    #[og::default(2)]
    #[og::min(1)]
    #[og::max(16)]
    pub rays: u32,
    /// How much of the ambient light the rays that hit something take away (1 physical, 0 the bounce is only added); not read while PostEffects.ao is on, whose term occludes.
    #[og::default(1)]
    #[og::min(0)]
    #[og::max(1)]
    #[og::tunable]
    pub occlusion: f32,
    /// Half (the default) traces a quarter of the rays with a normal- and depth-aware upsample; full traces every pixel. With PostEffects.ao on, the AO is drawn at this resolution too. RenderSettings.aoResolution replaces it as it replaces the AO's; QualityPreset.high sets that to full.
    #[og::default(half)]
    pub resolution: AoResolution,
    /// With probes: the distance between neighbouring probes of the finest cascade (16 × 8 × 16 probes around the camera); each next cascade's probes are twice as far apart, reaching twice as far. About a third of a room's size indoors, a few metres outdoors.
    #[og::default(1)]
    #[og::min(0.05)]
    #[og::unit(m)]
    pub probeSpacing: f32,
    /// With probes: how many cascades, each doubling the reach of the one before (the first is updated every frame, the next every second frame, then every fourth).
    #[og::default(3)]
    #[og::min(1)]
    #[og::max(4)]
    pub probeCascades: u32,
    /// With probes: rays each probe casts when it is updated; more is smoother and costlier.
    #[og::default(64)]
    #[og::min(32)]
    #[og::max(256)]
    pub probeRays: u32,
    /// The graphics quality's switch: false draws none and enabled keeps the game's choice. og.render.applyQuality writes it (false in the low preset, true in medium and high) on a world that has this resource; a game that names the resource after applying a preset applies the preset again.
    #[og::default(true)]
    pub allowed: bool,
}
```

<sub>Module `render` line 1770</sub>
