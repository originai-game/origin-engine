<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

# The `atmosphere` module

Fog, a procedural sky, the day-night cycle, weather, the wind that sways vegetation and water, declared as resources and components (the E5 round). Everything is off by default: a world that sets none of them draws exactly as before.

The day-night clock is a function of the tick (DayNight.start plus the simulated time times speed), so it is the same on every run and after a restore; rendering reads the world and never writes it.

- **TypeScript**: functions are the namespace `og.atmosphere`; components, resources and events are tokens on `og`.
- **Publish builds**: kept (members may override).
- **Index**: [every module](index.md).

```rust
//! Fog, a procedural sky, the day-night cycle, weather, the wind that sways vegetation and water, declared as resources and components (the E5 round). Everything is off by default: a world that sets none of them draws exactly as before.
//! The day-night clock is a function of the tick (DayNight.start plus the simulated time times speed), so it is the same on every run and after a restore; rendering reads the world and never writes it.
#![og::module(atmosphere)]
  // declarations follow, each on its own page
```

<sub>Module `atmosphere` line 1</sub>

## Contents

| Name | Kind | Signature | Summary |
|---|---|---|---|
| [`WEATHER_NONE`](#const-WEATHER_NONE) | constant |  | Weather.kind: clear. |
| [`WEATHER_RAIN`](#const-WEATHER_RAIN) | constant |  | Weather.kind: rain streaks falling with the wind, the light dimmed and a grey distance fog. |
| [`WEATHER_SNOW`](#const-WEATHER_SNOW) | constant |  | Weather.kind: flakes drifting down on gusts, a pale fog. |
| [`WEATHER_DUST`](#const-WEATHER_DUST) | constant |  | Weather.kind: dust blowing along the wind near the ground, a warm thick fog. |
| [`WEATHER_MIST`](#const-WEATHER_MIST) | constant |  | Weather.kind: no particles, a dense low height fog. |
| [`SEASON_SPRING`](#const-SEASON_SPRING) | constant |  | og.Season.start: the northern spring equinox, about 20 March (the autumn equinox south of the equator). |
| [`SEASON_SUMMER`](#const-SEASON_SUMMER) | constant |  | og.Season.start: the northern summer solstice, about 21 June (the winter solstice south of the equator). |
| [`SEASON_AUTUMN`](#const-SEASON_AUTUMN) | constant |  | og.Season.start: the northern autumn equinox, about 23 September (the spring equinox south of the equator). |
| [`SEASON_WINTER`](#const-SEASON_WINTER) | constant |  | og.Season.start: the northern winter solstice, about 21 December (the summer solstice south of the equator). |
| [`og.Fog`](atmosphere/record-Fog.md) | resource |  | Distance and height fog over the 3D scene and world sprites: distance fog, measured from the camera, thickens exponentially by density per metre past start and, when end > start, also by a linear ram… |
| [`og.FogVolume`](atmosphere/record-FogVolume.md) | component |  | Fog inside the og.Volume on its entity (none: everywhere), lit by the sun through its shadows, by the point, spot and rect lights and by the sky's light: mist in a hollow, smoke in a room, the haze a… |
| [`og.Sky`](atmosphere/record-Sky.md) | resource |  | A procedural sky of chosen colours, drawn behind the scene per pixel and lighting it: the image-based light and the reflections' sky (where a surface reflects no probe and SSR misses) follow it as dr… |
| [`og.DayNight`](atmosphere/record-DayNight.md) | resource |  | A day-night cycle: the time of day drives the sun's direction, the sky's colours, stars and moon, the DirectionalLight drawn (the sun by day, a dim moon opposite it by night), the ambient light and t… |
| [`og.Season`](atmosphere/record-Season.md) | resource |  | The time of year: a calendar date, a latitude and a climate. |
| [`og.PhysicalSky`](atmosphere/record-PhysicalSky.md) | resource |  | A physical sky: sunlight, and by night moonlight by its phase, scattered by the air (Rayleigh) and haze (Mie), with ozone, in a spherical atmosphere of Earth's proportions with multiple scattering (H… |
| [`CloudKind`](atmosphere/type-CloudKind.md) | enum |  | What kind of cloud og.Clouds' volumetric layer holds: the shape its clouds take, whatever their cover. |
| [`CloudKind()`](#column-CloudKind) | column kind |  | A CloudKind field: the variant's index. |
| [`og.Clouds`](atmosphere/record-Clouds.md) | resource |  | Volumetric clouds of one kind (`kind`: cumulus by default) over any background, including an authored LDR or HDR Environment, plus thin high cirrus. |
| [`og.Aurora`](atmosphere/record-Aurora.md) | resource |  | The aurora: curtains of light in the upper atmosphere raymarched in the procedural sky (after Lawlor and Genetti 2011), each a sheet of falling electrons along the auroral oval, folded by travelling … |
| [`og.WeatherState`](atmosphere/record-WeatherState.md) | resource |  | The weather's effect on the world, simulated in the tick from og.Weather so gameplay can read it: how wet the ground is, how much standing water, snow and dust lie on it, and the lightning strikes, d… |
| [`og.LightningStrike`](atmosphere/record-LightningStrike.md) | event |  | Lightning struck, in the tick og.weather drew it (og.WeatherState.lightning): read in the systems after og.weather that tick, or the next tick's first. |
| [`og.Weather`](atmosphere/record-Weather.md) | resource |  | A weather preset around the camera: particles (rain, snow, dust), its fog (unless og.Fog is enabled, which takes precedence), the cloud cover rain and snow fall from (og.Clouds closed to it, or a dec… |
| [`og.Wind`](atmosphere/record-Wind.md) | resource |  | The world's wind: where the air moves and how fast. |
| [`WindMotorKind`](atmosphere/type-WindMotorKind.md) | enum |  | How an og.WindMotor pushes the wind. |
| [`WindMotorKind()`](#column-WindMotorKind) | column kind |  | A WindMotorKind field: the variant's index. |
| [`og.WindMotor`](atmosphere/record-WindMotor.md) | component |  | A local push on the air at the entity's position, away from it (omni), along it (directional) or around it (vortex), fading to nothing at `radius`. |
| [`og.atmosphere.timeOfDay`](atmosphere/fn-timeOfDay.md) | function | `(world: World): number` | The DayNight clock at the current tick, in hours from 0 to 24 (its start when the cycle is off): start plus og.Time.elapsed times speed, in f64, so it compares exactly with an hour a game keeps in a … |
| [`SeasonInfo`](atmosphere/type-SeasonInfo.md) | struct |  | The time of year now (og.atmosphere.season): the date, the sun's day and the climate's facts for it, each a function of og.Season's fields and the tick. |
| [`og.atmosphere.season`](atmosphere/fn-season.md) | function | `(world: World): SeasonInfo` | The time of year at the current tick, from og.Season: its defaults in a world that has none, the date at its start while it is disabled. |
| [`og.Water`](atmosphere/record-Water.md) | component |  | A planar water surface on the entity's xz plane (centred on it, turned with it): colour by the water's depth over what is below, foam where it meets geometry, animated waves, refraction and reflectio… |
| [`og.Water2D`](atmosphere/record-Water2D.md) | component |  | Draws the og.WaterLine on the same entity in the sprite order: the body from its surface down, a gradient from the top colour to the bottom one, and a bright lip along the surface. |

## Column kinds

Each is a factory, `CloudKind(value?, options?)`, that makes one field of a component or resource layout.

| Column | Value | Typed array | Stride | Doc |
|---|---|---|---|---|
| <a id="column-CloudKind"></a>`CloudKind` | `CloudKind` | `Uint32Array` | 1 | A CloudKind field: the variant's index. |
| <a id="column-WindMotorKind"></a>`WindMotorKind` | `WindMotorKind` | `Uint32Array` | 1 | A WindMotorKind field: the variant's index. |

```rust
/// A CloudKind field: the variant's index.
#[og::column(array = Uint32Array, stride = 1, value = CloudKind)]
pub struct CloudKind;
```

<sub>Module `atmosphere` line 381</sub>

```rust
/// A WindMotorKind field: the variant's index.
#[og::column(array = Uint32Array, stride = 1, value = WindMotorKind)]
pub struct WindMotorKind;
```

<sub>Module `atmosphere` line 783</sub>

## Constants

| Constant | Type | Value | Doc |
|---|---|---|---|
| <a id="const-WEATHER_NONE"></a>`WEATHER_NONE` | `number` | `0` | Weather.kind: clear. |
| <a id="const-WEATHER_RAIN"></a>`WEATHER_RAIN` | `number` | `1` | Weather.kind: rain streaks falling with the wind, the light dimmed and a grey distance fog. |
| <a id="const-WEATHER_SNOW"></a>`WEATHER_SNOW` | `number` | `2` | Weather.kind: flakes drifting down on gusts, a pale fog. |
| <a id="const-WEATHER_DUST"></a>`WEATHER_DUST` | `number` | `3` | Weather.kind: dust blowing along the wind near the ground, a warm thick fog. |
| <a id="const-WEATHER_MIST"></a>`WEATHER_MIST` | `number` | `4` | Weather.kind: no particles, a dense low height fog. |
| <a id="const-SEASON_SPRING"></a>`SEASON_SPRING` | `number` | `79` | og.Season.start: the northern spring equinox, about 20 March (the autumn equinox south of the equator). |
| <a id="const-SEASON_SUMMER"></a>`SEASON_SUMMER` | `number` | `172` | og.Season.start: the northern summer solstice, about 21 June (the winter solstice south of the equator). |
| <a id="const-SEASON_AUTUMN"></a>`SEASON_AUTUMN` | `number` | `265` | og.Season.start: the northern autumn equinox, about 23 September (the spring equinox south of the equator). |
| <a id="const-SEASON_WINTER"></a>`SEASON_WINTER` | `number` | `355` | og.Season.start: the northern winter solstice, about 21 December (the summer solstice south of the equator). |

```rust
/// Weather.kind: clear.
pub const WEATHER_NONE: u32 = 0;
```

<sub>Module `atmosphere` line 5</sub>

```rust
/// Weather.kind: rain streaks falling with the wind, the light dimmed and a grey distance fog.
pub const WEATHER_RAIN: u32 = 1;
```

<sub>Module `atmosphere` line 8</sub>

```rust
/// Weather.kind: flakes drifting down on gusts, a pale fog.
pub const WEATHER_SNOW: u32 = 2;
```

<sub>Module `atmosphere` line 11</sub>

```rust
/// Weather.kind: dust blowing along the wind near the ground, a warm thick fog.
pub const WEATHER_DUST: u32 = 3;
```

<sub>Module `atmosphere` line 14</sub>

```rust
/// Weather.kind: no particles, a dense low height fog.
pub const WEATHER_MIST: u32 = 4;
```

<sub>Module `atmosphere` line 17</sub>

```rust
/// og.Season.start: the northern spring equinox, about 20 March (the autumn equinox south of the equator).
pub const SEASON_SPRING: u32 = 79;
```

<sub>Module `atmosphere` line 20</sub>

```rust
/// og.Season.start: the northern summer solstice, about 21 June (the winter solstice south of the equator).
pub const SEASON_SUMMER: u32 = 172;
```

<sub>Module `atmosphere` line 23</sub>

```rust
/// og.Season.start: the northern autumn equinox, about 23 September (the spring equinox south of the equator).
pub const SEASON_AUTUMN: u32 = 265;
```

<sub>Module `atmosphere` line 26</sub>

```rust
/// og.Season.start: the northern winter solstice, about 21 December (the summer solstice south of the equator).
pub const SEASON_WINTER: u32 = 355;
```

<sub>Module `atmosphere` line 29</sub>
