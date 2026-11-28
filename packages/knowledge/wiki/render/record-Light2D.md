<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`render`](../render.md) · [index](../index.md)

<a id="record-Light2D"></a>

### `og.Light2D` (component)

A light in the 2D plane at the entity's position (z ignored): color times intensity at its centre, falling to zero at distance with (1 - d/distance)^falloff (faded over its last tenth, so even a falloff below 1 ends without a rim), shadowed by occluders when castShadows. Lighting2D.enabled turns 2D lighting on; at most 64 are drawn.

Token `og.Light2D`, registered under the schema name `og.Light2D`; its value type is `Light2D`.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `color` | `Color` | `{ r: 1, g: 1, b: 1 }` | — | — | — | The light's linear colour. |
| `intensity` | `number` | `1` | ≥ 0 | — | tunable | The brightness at the centre. |
| `distance` | `number` | `5` | ≥ 0 | `m` | tunable | Where the light reaches zero, in world units. |
| `falloff` | `number` | `2` | ≥ 0.1 | — | — | The exponent of the fade. |
| `sourceRadius` | `number` | `0.25` | ≥ 0 | `m` | — | The light's own size: larger gives softer shadows. |
| `castShadows` | `boolean` | `true` | — | — | — | Occluders between the light and a pixel shade it (point and spot lights). |
| `kind` | `Light2DKind` | `"point"` | — | — | — | Point, spot or global. |
| `innerAngle` | `number` | `0.35` | 0 … 3.14159 | `rad` | — | A spot's half-angle at full intensity. |
| `outerAngle` | `number` | `0.6` | 0 … 3.14159 | `rad` | — | A spot's half-angle where it reaches zero (at least innerAngle). |
| `height` | `number` | `1` | ≥ 0 | `m` | — | How far above the 2D plane the light is, in world units: the slant normal-mapped sprites see it at (0 grazes the surface). |
| `layers` | `number` | `4294967295` | — | — | — | The light layers it lights: a bit per layer, matched against each sprite's, rig's or tilemap's og.LightMask2D (layer 0, bit 1, without one). |

```rust
/// A light in the 2D plane at the entity's position (z ignored): color times intensity at its centre, falling to zero at distance with (1 - d/distance)^falloff (faded over its last tenth, so even a falloff below 1 ends without a rim), shadowed by occluders when castShadows. Lighting2D.enabled turns 2D lighting on; at most 64 are drawn.
#[og::component]
pub struct Light2D {
    /// The light's linear colour.
    #[og::default(1, 1, 1)]
    pub color: Color,
    /// The brightness at the centre.
    #[og::default(1)]
    #[og::min(0)]
    #[og::tunable]
    pub intensity: f32,
    /// Where the light reaches zero, in world units.
    #[og::default(5)]
    #[og::min(0)]
    #[og::unit(m)]
    #[og::tunable]
    pub distance: f32,
    /// The exponent of the fade.
    #[og::default(2)]
    #[og::min(0.1)]
    pub falloff: f32,
    /// The light's own size: larger gives softer shadows.
    #[og::default(0.25)]
    #[og::min(0)]
    #[og::unit(m)]
    pub sourceRadius: f32,
    /// Occluders between the light and a pixel shade it (point and spot lights).
    #[og::default(true)]
    pub castShadows: bool,
    /// Point, spot or global.
    pub kind: Light2DKind,
    /// A spot's half-angle at full intensity.
    #[og::default(0.35)]
    #[og::min(0)]
    #[og::max(3.14159)]
    #[og::unit(rad)]
    pub innerAngle: f32,
    /// A spot's half-angle where it reaches zero (at least innerAngle).
    #[og::default(0.6)]
    #[og::min(0)]
    #[og::max(3.14159)]
    #[og::unit(rad)]
    pub outerAngle: f32,
    /// How far above the 2D plane the light is, in world units: the slant normal-mapped sprites see it at (0 grazes the surface).
    #[og::default(1)]
    #[og::min(0)]
    #[og::unit(m)]
    pub height: f32,
    /// The light layers it lights: a bit per layer, matched against each sprite's, rig's or tilemap's og.LightMask2D (layer 0, bit 1, without one).
    #[og::default(4294967295)]
    pub layers: u32,
}
```

<sub>Module `render` line 2411</sub>
