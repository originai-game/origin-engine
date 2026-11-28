<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`atmosphere`](../atmosphere.md) · [index](../index.md)

<a id="record-Weather"></a>

### `og.Weather` (resource)

A weather preset around the camera: particles (rain, snow, dust), its fog (unless og.Fog is enabled, which takes precedence), the cloud cover rain and snow fall from (og.Clouds closed to it, or a deck of the weather's own under a procedural sky) and the light under it, dimmed once. Particles are simulated by the renderer from the tick, so they look the same on every run; they never touch the simulation.

Token `og.Weather`, registered under the schema name `og.Weather`; its value type is `Weather`.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `kind` | `number` | `0` | 0 … 4 | — | label “Kind” | WEATHER_NONE 0, WEATHER_RAIN 1, WEATHER_SNOW 2, WEATHER_DUST 3, WEATHER_MIST 4. |
| `intensity` | `number` | `1` | 0 … 2 | — | tunable | How heavy: the share of the particles born, the fog, the cover and the dimming. The weather drawn follows it over `change`, keeping the particles in the air. |
| `change` | `number` | `20` | 0 … 600 | `s` | tunable | How long the weather takes to follow a change of kind or intensity: the drawn intensity moves by 1 in this many seconds, a new kind building as the one before thins out. The first tick takes the weather as it is; 0 switches at once. |
| `drawnKind` | `number` | `0` | — | — | read only | The kind drawn now, which follows `kind` (written by the tick). |
| `drawnIntensity` | `number` | `-1` | — | — | read only | The intensity drawn now, which follows `intensity` over `change`; -1 before the first tick (written by the tick). |
| `fadingKind` | `number` | `0` | — | — | read only | The kind thinning out after a switch, 0 when none is (written by the tick). |
| `fadingIntensity` | `number` | `0` | — | — | read only | How much of fadingKind is still drawn (written by the tick). |
| `settling` | `number` | `0` | — | `s` | read only | Seconds the faded kind's last particles still fall once fadingIntensity reaches 0 (written by the tick). |
| `wind` | `Vector3` | `{ x: 0, y: 0, z: 0 }` | — | `mps` | tunable | A wind of the weather's own on the particles, added to og.Wind's. |
| `radius` | `number` | `18` | 1 … 200 | `m` | tunable | The size of the region around the camera the particles fill. Rain's streaks fill at most its nearest 10 m: farther drops are thinner than a pixel, and its fog draws them. |
| `tint` | `Color` | `{ r: 1, g: 1, b: 1 }` | — | — | — | Multiplies the particles' colour. |
| `dim` | `number` | `1` | 0 … 1 | `ratio` | tunable | How much of the preset's cloud cover and dimming of the sunlight applies. |
| `layer` | `number` | `50` | — | — | — | With an orthographic camera (2D), the sprite layer the particles draw in. |

```rust
/// A weather preset around the camera: particles (rain, snow, dust), its fog (unless og.Fog is enabled, which takes precedence), the cloud cover rain and snow fall from (og.Clouds closed to it, or a deck of the weather's own under a procedural sky) and the light under it, dimmed once. Particles are simulated by the renderer from the tick, so they look the same on every run; they never touch the simulation.
#[og::resource]
pub struct Weather {
    /// WEATHER_NONE 0, WEATHER_RAIN 1, WEATHER_SNOW 2, WEATHER_DUST 3, WEATHER_MIST 4.
    #[og::min(0)]
    #[og::max(4)]
    #[og::label("Kind")]
    pub kind: u32,
    /// How heavy: the share of the particles born, the fog, the cover and the dimming. The weather drawn follows it over `change`, keeping the particles in the air.
    #[og::default(1)]
    #[og::min(0)]
    #[og::max(2)]
    #[og::tunable]
    pub intensity: f32,
    /// How long the weather takes to follow a change of kind or intensity: the drawn intensity moves by 1 in this many seconds, a new kind building as the one before thins out. The first tick takes the weather as it is; 0 switches at once.
    #[og::default(20)]
    #[og::min(0)]
    #[og::max(600)]
    #[og::unit(s)]
    #[og::tunable]
    pub change: f32,
    /// The kind drawn now, which follows `kind` (written by the tick).
    #[og::readonly]
    pub drawnKind: u32,
    /// The intensity drawn now, which follows `intensity` over `change`; -1 before the first tick (written by the tick).
    #[og::default(-1)]
    #[og::readonly]
    pub drawnIntensity: f32,
    /// The kind thinning out after a switch, 0 when none is (written by the tick).
    #[og::readonly]
    pub fadingKind: u32,
    /// How much of fadingKind is still drawn (written by the tick).
    #[og::readonly]
    pub fadingIntensity: f32,
    /// Seconds the faded kind's last particles still fall once fadingIntensity reaches 0 (written by the tick).
    #[og::unit(s)]
    #[og::readonly]
    pub settling: f32,
    /// A wind of the weather's own on the particles, added to og.Wind's.
    #[og::unit(mps)]
    #[og::tunable]
    pub wind: Vector3,
    /// The size of the region around the camera the particles fill. Rain's streaks fill at most its nearest 10 m: farther drops are thinner than a pixel, and its fog draws them.
    #[og::default(18)]
    #[og::min(1)]
    #[og::max(200)]
    #[og::unit(m)]
    #[og::tunable]
    pub radius: f32,
    /// Multiplies the particles' colour.
    #[og::default(1, 1, 1)]
    pub tint: Color,
    /// How much of the preset's cloud cover and dimming of the sunlight applies.
    #[og::default(1)]
    #[og::min(0)]
    #[og::max(1)]
    #[og::unit(ratio)]
    #[og::tunable]
    pub dim: f32,
    /// With an orthographic camera (2D), the sprite layer the particles draw in.
    #[og::default(50)]
    pub layer: i32,
}
```

<sub>Module `atmosphere` line 672</sub>
