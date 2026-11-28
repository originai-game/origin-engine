<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`render`](../render.md) · [index](../index.md)

<a id="record-SpotLight"></a>

### `og.SpotLight` (component)

A cone of light along the entity's local -Z, as three.js SpotLight.

Token `og.SpotLight`, registered under the schema name `og.SpotLight`; its value type is `SpotLight`.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `color` | `Color` | `{ r: 1, g: 1, b: 1 }` | — | — | — | The light's linear colour. |
| `intensity` | `number` | `10` | ≥ 0 | — | tunable | Luminous intensity on the axis: the radiance at one metre for a zero-radius source, before the distance fade. |
| `distance` | `number` | `10` | ≥ 0.01 | `m` | tunable | Where the light reaches zero. |
| `radius` | `number` | `0` | ≥ 0 | `m` | tunable | The spherical source radius: softens near-source falloff and widens specular highlights. Zero keeps a point source; independent of distance and shadow softness. |
| `angle` | `number` | `0.5236` | 0 … 1.5708 | `rad` | tunable | The half-angle of the outer cone, as three.js SpotLight.angle. |
| `penumbra` | `number` | `0` | 0 … 1 | `ratio` | — | The fraction of the cone over which the light fades out, as three.js SpotLight.penumbra. |
| `castShadow` | `boolean` | `false` | — | — | — | Cast a shadow map. |
| `cookie` | `Texture` | `0` | — | — | — | A light cookie, as three.js SpotLight.map: the texture projected along the cone (its centre on the axis, its edges at the outer angle, its top towards world up), multiplying the light's colour. 0 is none. A shadowed spot keeps its shadow over the pattern. |
| `mobility` | `LightMobility` | `"stationary"` | — | — | — | How the light may change while the game runs: what og bake lightmaps bakes of it and what is drawn every frame (stationary, the default; movable; static). |

```rust
/// A cone of light along the entity's local -Z, as three.js SpotLight.
#[og::component]
pub struct SpotLight {
    /// The light's linear colour.
    #[og::default(1, 1, 1)]
    pub color: Color,
    /// Luminous intensity on the axis: the radiance at one metre for a zero-radius source, before the distance fade.
    #[og::default(10)]
    #[og::min(0)]
    #[og::tunable]
    pub intensity: f32,
    /// Where the light reaches zero.
    #[og::default(10)]
    #[og::min(0.01)]
    #[og::unit(m)]
    #[og::tunable]
    pub distance: f32,
    /// The spherical source radius: softens near-source falloff and widens specular highlights. Zero keeps a point source; independent of distance and shadow softness.
    #[og::default(0)]
    #[og::min(0)]
    #[og::unit(m)]
    #[og::tunable]
    pub radius: f32,
    /// The half-angle of the outer cone, as three.js SpotLight.angle.
    #[og::default(0.5236)]
    #[og::min(0)]
    #[og::max(1.5708)]
    #[og::unit(rad)]
    #[og::tunable]
    pub angle: f32,
    /// The fraction of the cone over which the light fades out, as three.js SpotLight.penumbra.
    #[og::min(0)]
    #[og::max(1)]
    #[og::unit(ratio)]
    pub penumbra: f32,
    /// Cast a shadow map.
    pub castShadow: bool,
    /// A light cookie, as three.js SpotLight.map: the texture projected along the cone (its centre on the axis, its edges at the outer angle, its top towards world up), multiplying the light's colour. 0 is none. A shadowed spot keeps its shadow over the pattern.
    pub cookie: Texture,
    /// How the light may change while the game runs: what og bake lightmaps bakes of it and what is drawn every frame (stationary, the default; movable; static).
    #[og::default(stationary)]
    pub mobility: LightMobility,
}
```

<sub>Module `render` line 804</sub>
