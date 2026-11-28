<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`atmosphere`](../atmosphere.md) · [index](../index.md)

<a id="record-FogVolume"></a>

### `og.FogVolume` (component)

Fog inside the og.Volume on its entity (none: everywhere), lit by the sun through its shadows, by the point, spot and rect lights and by the sky's light: mist in a hollow, smoke in a room, the haze a light shaft shows in. It needs no og.Fog and adds to one. Drawn for a perspective camera where the device draws volumetric fog; the 16 nearest the camera.

Also known as: local fog, fog in an area, ground mist in a hollow, smoke filling a room, fog bank, haze in a cave, steam, volumetric fog zone

Token `og.FogVolume`, registered under the schema name `og.FogVolume`; its value type is `FogVolume`.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `color` | `Color` | `{ r: 1, g: 1, b: 1 }` | — | — | — | The fog's colour: what it tints the light it scatters. |
| `density` | `number` | `0.1` | 0 … 4 | — | tunable | How much light a metre of it takes (its extinction), inside the volume, fading with the volume's `fade` past it. 0.05 is a haze, 0.3 thick smoke. |
| `scattering` | `number` | `0.8` | 0 … 4 | — | tunable | How much of the light it takes it sends on: 0 is black smoke that only dims, 1 a white mist, above 1 brightens its shafts for effect. |

```rust
/// Fog inside the og.Volume on its entity (none: everywhere), lit by the sun through its shadows, by the point, spot and rect lights and by the sky's light: mist in a hollow, smoke in a room, the haze a light shaft shows in. It needs no og.Fog and adds to one. Drawn for a perspective camera where the device draws volumetric fog; the 16 nearest the camera.
#[og::aliases(
    "local fog, fog in an area, ground mist in a hollow, smoke filling a room, fog bank, haze in a cave, steam, volumetric fog zone"
)]
#[og::component]
#[og::split(world3d)]
pub struct FogVolume {
    /// The fog's colour: what it tints the light it scatters.
    #[og::default(1, 1, 1)]
    pub color: Color,
    /// How much light a metre of it takes (its extinction), inside the volume, fading with the volume's `fade` past it. 0.05 is a haze, 0.3 thick smoke.
    #[og::default(0.1)]
    #[og::min(0)]
    #[og::max(4)]
    #[og::tunable]
    pub density: f32,
    /// How much of the light it takes it sends on: 0 is black smoke that only dims, 1 a white mist, above 1 brightens its shafts for effect.
    #[og::default(0.8)]
    #[og::min(0)]
    #[og::max(4)]
    #[og::tunable]
    pub scattering: f32,
}
```

<sub>Module `atmosphere` line 118</sub>
