<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`atmosphere`](../atmosphere.md) · [index](../index.md)

<a id="record-PhysicalSky"></a>

### `og.PhysicalSky` (resource)

A physical sky: sunlight, and by night moonlight by its phase, scattered by the air (Rayleigh) and haze (Mie), with ozone, in a spherical atmosphere of Earth's proportions with multiple scattering (Hillaire 2020). It replaces og.Sky's and og.DayNight's gradient, and the image-based light follows it. With og.DayNight it also gives the cycle its sun colour, ambient light and fog colour; with og.Sky, og.Sky's sun, disc, stars, moon and brightness are drawn through the air; alone it draws towards the DirectionalLight drawn. Visual only: drawn from the tick.

Token `og.PhysicalSky`, registered under the schema name `og.PhysicalSky`; its value type is `PhysicalSky`.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `enabled` | `boolean` | `false` | — | — | — | Draw the sky by scattering. |
| `haze` | `number` | `1` | 0 … 40 | — | tunable | How much haze the air holds, a multiplier on Earth's aerosols (1: a clear day; 0: pure air; 5 to 10: a hazy or smoggy day, a whiter sky and a wider glow round the sun). |
| `airDensity` | `number` | `1` | 0 … 10 | — | tunable | A multiplier on the air's scattering (1: Earth; above 1 a deeper blue and redder sunsets, below 1 a thinner, darker sky). |
| `ozone` | `number` | `1` | 0 … 10 | — | tunable | A multiplier on ozone's absorption, which keeps the sky blue overhead at twilight (0: none, the twilight sky turns grey and yellow). |
| `groundAlbedo` | `Color` | `{ r: 0.3, g: 0.3, b: 0.3 }` | — | — | — | The ground's colour as the air sees it from below: it lights the haze and the sky below the horizon. |
| `altitude` | `number` | `0` | 0 … 100000 | `m` | tunable | The height above sea level of the world's y 0 (the camera's height is added): from high up the sky darkens overhead and the sun stays up longer. |
| `night` | `Color` | `{ r: 0.0022, g: 0.0032, b: 0.0075 }` | — | — | — | The sky's light with the sun far below the horizon (airglow and starlight), so a night is dark blue rather than black and the land under it keeps a deep blue-grey ambient. |

```rust
/// A physical sky: sunlight, and by night moonlight by its phase, scattered by the air (Rayleigh) and haze (Mie), with ozone, in a spherical atmosphere of Earth's proportions with multiple scattering (Hillaire 2020). It replaces og.Sky's and og.DayNight's gradient, and the image-based light follows it. With og.DayNight it also gives the cycle its sun colour, ambient light and fog colour; with og.Sky, og.Sky's sun, disc, stars, moon and brightness are drawn through the air; alone it draws towards the DirectionalLight drawn. Visual only: drawn from the tick.
#[og::resource]
pub struct PhysicalSky {
    /// Draw the sky by scattering.
    pub enabled: bool,
    /// How much haze the air holds, a multiplier on Earth's aerosols (1: a clear day; 0: pure air; 5 to 10: a hazy or smoggy day, a whiter sky and a wider glow round the sun).
    #[og::default(1)]
    #[og::min(0)]
    #[og::max(40)]
    #[og::tunable]
    pub haze: f32,
    /// A multiplier on the air's scattering (1: Earth; above 1 a deeper blue and redder sunsets, below 1 a thinner, darker sky).
    #[og::default(1)]
    #[og::min(0)]
    #[og::max(10)]
    #[og::tunable]
    pub airDensity: f32,
    /// A multiplier on ozone's absorption, which keeps the sky blue overhead at twilight (0: none, the twilight sky turns grey and yellow).
    #[og::default(1)]
    #[og::min(0)]
    #[og::max(10)]
    #[og::tunable]
    pub ozone: f32,
    /// The ground's colour as the air sees it from below: it lights the haze and the sky below the horizon.
    #[og::default(0.3, 0.3, 0.3)]
    pub groundAlbedo: Color,
    /// The height above sea level of the world's y 0 (the camera's height is added): from high up the sky darkens overhead and the sun stays up longer.
    #[og::min(0)]
    #[og::max(100000)]
    #[og::unit(m)]
    #[og::tunable]
    pub altitude: f32,
    /// The sky's light with the sun far below the horizon (airglow and starlight), so a night is dark blue rather than black and the land under it keeps a deep blue-grey ambient.
    #[og::default(0.0022, 0.0032, 0.0075)]
    pub night: Color,
}
```

<sub>Module `atmosphere` line 332</sub>
