<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`atmosphere`](../atmosphere.md) · [index](../index.md)

<a id="record-Sky"></a>

### `og.Sky` (resource)

A procedural sky of chosen colours, drawn behind the scene per pixel and lighting it: the image-based light and the reflections' sky (where a surface reflects no probe and SSR misses) follow it as drawn, clouds and all, captured from the camera a slice a frame, eight frames to a whole capture. Without it, RenderSettings.sky draws the built-in sky. A DayNight that is enabled sets the sky itself.

Token `og.Sky`, registered under the schema name `og.Sky`; its value type is `Sky`.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `enabled` | `boolean` | `false` | — | — | — | Draw and light by this sky. |
| `zenith` | `Color` | `{ r: 0.18, g: 0.36, b: 0.78 }` | — | — | — | Overhead. |
| `horizon` | `Color` | `{ r: 0.78, g: 0.84, b: 0.92 }` | — | — | — | At the horizon. |
| `ground` | `Color` | `{ r: 0.16, g: 0.14, b: 0.12 }` | — | — | — | Below the horizon. |
| `sunDirection` | `Vector3` | `{ x: 0, y: 0, z: 0 }` | — | — | — | Towards the sun: the opposite of the way its light shines. Zero (the default) follows the frame's light: towards the DirectionalLight drawn (its entity's +Z; it shines down -Z; the brightest of several), or the built-in sun's (0.45, 0.8, 0.35) with none. A non-zero direction is used as given. |
| `sunColor` | `Color` | `{ r: 1, g: 0.95, b: 0.88 }` | — | — | — | The sun's colour. |
| `sunSize` | `number` | `1.8` | 0 … 20 | `deg` | tunable | The sun disc's angular radius (0: no disc). |
| `sunIntensity` | `number` | `40` | ≥ 0 | — | tunable | The disc's brightness. |
| `glow` | `number` | `0.6` | ≥ 0 | — | tunable | The glow around the sun. |
| `glowPower` | `number` | `24` | ≥ 1 | — | tunable | How tight the glow is. |
| `stars` | `number` | `0` | 0 … 1 | `ratio` | tunable | Stars where the sky is dark: 0 none, 1 a full night sky. |
| `brightness` | `number` | `1.1` | ≥ 0 | — | tunable | A multiplier on the whole sky. |
| `moonSize` | `number` | `0` | 0 … 20 | `deg` | tunable | The moon disc's angular radius (0: no moon). It sets below the horizon and hides the stars behind it. |
| `moonPhase` | `number` | `0.5` | 0 … 1 | `ratio` | tunable | How much of the moon is lit: 0 new, 0.25 the first quarter (its right half), 0.5 full, 0.75 the last quarter (its left half). |
| `moonIntensity` | `number` | `1.4` | ≥ 0 | — | tunable | The lit moon's brightness. |
| `moonColor` | `Color` | `{ r: 0.9, g: 0.92, b: 1 }` | — | — | — | The moon's colour. |
| `moonDirection` | `Vector3` | `{ x: 0, y: 0, z: 0 }` | — | — | — | Towards the moon; zero puts it opposite sunDirection. |

```rust
/// A procedural sky of chosen colours, drawn behind the scene per pixel and lighting it: the image-based light and the reflections' sky (where a surface reflects no probe and SSR misses) follow it as drawn, clouds and all, captured from the camera a slice a frame, eight frames to a whole capture. Without it, RenderSettings.sky draws the built-in sky. A DayNight that is enabled sets the sky itself.
#[og::resource]
pub struct Sky {
    /// Draw and light by this sky.
    pub enabled: bool,
    /// Overhead.
    #[og::default(0.18, 0.36, 0.78)]
    pub zenith: Color,
    /// At the horizon.
    #[og::default(0.78, 0.84, 0.92)]
    pub horizon: Color,
    /// Below the horizon.
    #[og::default(0.16, 0.14, 0.12)]
    pub ground: Color,
    /// Towards the sun: the opposite of the way its light shines. Zero (the default) follows the frame's light: towards the DirectionalLight drawn (its entity's +Z; it shines down -Z; the brightest of several), or the built-in sun's (0.45, 0.8, 0.35) with none. A non-zero direction is used as given.
    pub sunDirection: Vector3,
    /// The sun's colour.
    #[og::default(1, 0.95, 0.88)]
    pub sunColor: Color,
    /// The sun disc's angular radius (0: no disc).
    #[og::default(1.8)]
    #[og::min(0)]
    #[og::max(20)]
    #[og::unit(deg)]
    #[og::tunable]
    pub sunSize: f32,
    /// The disc's brightness.
    #[og::default(40)]
    #[og::min(0)]
    #[og::tunable]
    pub sunIntensity: f32,
    /// The glow around the sun.
    #[og::default(0.6)]
    #[og::min(0)]
    #[og::tunable]
    pub glow: f32,
    /// How tight the glow is.
    #[og::default(24)]
    #[og::min(1)]
    #[og::tunable]
    pub glowPower: f32,
    /// Stars where the sky is dark: 0 none, 1 a full night sky.
    #[og::min(0)]
    #[og::max(1)]
    #[og::unit(ratio)]
    #[og::tunable]
    pub stars: f32,
    /// A multiplier on the whole sky.
    #[og::default(1.1)]
    #[og::min(0)]
    #[og::tunable]
    pub brightness: f32,
    /// The moon disc's angular radius (0: no moon). It sets below the horizon and hides the stars behind it.
    #[og::min(0)]
    #[og::max(20)]
    #[og::unit(deg)]
    #[og::tunable]
    pub moonSize: f32,
    /// How much of the moon is lit: 0 new, 0.25 the first quarter (its right half), 0.5 full, 0.75 the last quarter (its left half).
    #[og::default(0.5)]
    #[og::min(0)]
    #[og::max(1)]
    #[og::unit(ratio)]
    #[og::tunable]
    pub moonPhase: f32,
    /// The lit moon's brightness.
    #[og::default(1.4)]
    #[og::min(0)]
    #[og::tunable]
    pub moonIntensity: f32,
    /// The moon's colour.
    #[og::default(0.9, 0.92, 1)]
    pub moonColor: Color,
    /// Towards the moon; zero puts it opposite sunDirection.
    pub moonDirection: Vector3,
}
```

<sub>Module `atmosphere` line 142</sub>
