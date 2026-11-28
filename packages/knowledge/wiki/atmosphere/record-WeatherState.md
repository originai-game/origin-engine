<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`atmosphere`](../atmosphere.md) · [index](../index.md)

<a id="record-WeatherState"></a>

### `og.WeatherState` (resource)

The weather's effect on the world, simulated in the tick from og.Weather so gameplay can read it: how wet the ground is, how much standing water, snow and dust lie on it, and the lightning strikes, drawn from a stream forked from og.Rng (`fork("og.weather")`) and kept here, so replays, restores and every host strike alike. Registered the first time a game names it: a world that never does keeps its type table and hash. The renderer draws the same values on every lit surface (StandardMaterialDesc.weathering opts a material out); rendering never writes it.

Token `og.WeatherState`, registered under the schema name `og.WeatherState`; its value type is `WeatherState`.

#### Wetness

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `soakTime` | `number` | `60` | ≥ 0.1 | `s` | tunable | Seconds of rain at intensity 1 to soak dry ground (wetness 0 to 1). |
| `dryTime` | `number` | `300` | ≥ 0.1 | `s` | tunable | Seconds for soaked ground to dry once the rain stops. |
| `puddleTime` | `number` | `120` | ≥ 0.1 | `s` | tunable | Seconds of rain at intensity 1 on soaked ground to fill the puddles (puddles 0 to 1). |
| `drainTime` | `number` | `600` | ≥ 0.1 | `s` | tunable | Seconds for full puddles to drain once the rain stops. |
| `puddleLimit` | `number` | `1` | 0 … 1 | `ratio` | tunable | The most the puddles fill: steady rain fills them to here and no further, the ground draining what more falls (a street holds water in its joints and hollows, never one sheet). Set below the fill, they drain down to it at drainTime's rate. 1: until full. |

#### Snow

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `snowfall` | `number` | `0.01` | ≥ 0 | `m` | tunable | How much snow settles per minute of snowfall at intensity 1. |
| `melt` | `number` | `0.004` | ≥ 0 | `m` | tunable | How much snow melts per minute when none falls (three times as fast in rain). |
| `snowCover` | `number` | `0.08` | ≥ 0.001 | `m` | tunable | The snow depth at which it covers everything that can hold it (the renderer's full cover). |

#### Dust

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `dustTime` | `number` | `600` | ≥ 0.1 | `s` | tunable | Seconds of a dust storm at intensity 1 to cover what faces up with dust and sand (dust 0 to 1). It stays when the storm ends; rain washes it off. |
| `washTime` | `number` | `90` | ≥ 0.1 | `s` | tunable | Seconds of rain at intensity 1 to wash full dust off. |
| `dustColor` | `Color` | `{ r: 0.62, g: 0.5, b: 0.36 }` | — | — | — | The colour of the settled dust and sand (linear): pale ochre by default; a red desert's or a grey quarry's. |

#### Lightning

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `lightning` | `number` | `0` | 0 … 600 | — | tunable | Lightning strikes per minute on average, at random ticks (0: none), whatever the kind of weather. |
| `lightningCenter` | `Vector3` | `{ x: 0, y: 0, z: 0 }` | — | `m` | worldspace `world` | The centre of the area strikes land in (its y is the ground's height there). |
| `lightningRadius` | `number` | `300` | ≥ 0 | `m` | tunable | The radius of that area: strikes land evenly over the disc. |

#### Shelter

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `shelterSize` | `number` | `64` | 0 … 1024 | `m` | tunable | The side of the square around the camera in which roofs, overhangs and canopies keep what is under them dry and free of snow, with a soft edge at the drip line; past it every surface is open to the sky. 0: nothing shelters. Drawn only: the tick's wetness, puddles and snowDepth are the open ground's. |

#### State

Written by og.weather; read them, never write them.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `wetness` | `number` | `0` | — | `ratio` | read only | How wet the ground is, 0 dry to 1 soaked (written by og.weather). |
| `puddles` | `number` | `0` | — | `ratio` | read only | How far standing water has spread, 0 none to 1 (written by og.weather). |
| `dust` | `number` | `0` | — | `ratio` | read only | How much dust and sand has settled, 0 none to 1 covering what faces up (written by og.weather). |
| `snowDepth` | `number` | `0` | — | `m` | read only | The depth of lying snow (written by og.weather). The drawn terrain rises by it on level ground, up to 10 cm, once the cover has built up; only drawn: collision, og.terrain.sample, picking and what stands on the ground keep the terrain's own height. |
| `strikes` | `number` | `0` | — | — | read only | Lightning strikes so far (written by og.weather). |
| `lastStrike` | `number` | `0` | — | — | read only | The tick of the latest strike (0 before the first; written by og.weather). |
| `strikePosition` | `Vector3` | `{ x: 0, y: 0, z: 0 }` | — | `m` | read only, worldspace `world` | Where the latest strike landed (written by og.weather). |
| `stream` | `number` | `0` | — | — | read only | The lightning's random state, forked from og.Rng the first tick (written by og.weather). |

```rust
/// The weather's effect on the world, simulated in the tick from og.Weather so gameplay can read it: how wet the ground is, how much standing water, snow and dust lie on it, and the lightning strikes, drawn from a stream forked from og.Rng (`fork("og.weather")`) and kept here, so replays, restores and every host strike alike. Registered the first time a game names it: a world that never does keeps its type table and hash. The renderer draws the same values on every lit surface (StandardMaterialDesc.weathering opts a material out); rendering never writes it.
#[og::resource]
pub struct WeatherState {
    #[og::group("Wetness")]
    /// Seconds of rain at intensity 1 to soak dry ground (wetness 0 to 1).
    #[og::default(60)]
    #[og::min(0.1)]
    #[og::unit(s)]
    #[og::tunable]
    pub soakTime: f32,
    /// Seconds for soaked ground to dry once the rain stops.
    #[og::default(300)]
    #[og::min(0.1)]
    #[og::unit(s)]
    #[og::tunable]
    pub dryTime: f32,
    /// Seconds of rain at intensity 1 on soaked ground to fill the puddles (puddles 0 to 1).
    #[og::default(120)]
    #[og::min(0.1)]
    #[og::unit(s)]
    #[og::tunable]
    pub puddleTime: f32,
    /// Seconds for full puddles to drain once the rain stops.
    #[og::default(600)]
    #[og::min(0.1)]
    #[og::unit(s)]
    #[og::tunable]
    pub drainTime: f32,
    /// The most the puddles fill: steady rain fills them to here and no further, the ground draining what more falls (a street holds water in its joints and hollows, never one sheet). Set below the fill, they drain down to it at drainTime's rate. 1: until full.
    #[og::default(1)]
    #[og::min(0)]
    #[og::max(1)]
    #[og::unit(ratio)]
    #[og::tunable]
    pub puddleLimit: f32,
    #[og::group("Snow")]
    /// How much snow settles per minute of snowfall at intensity 1.
    #[og::default(0.01)]
    #[og::min(0)]
    #[og::unit(m)]
    #[og::tunable]
    pub snowfall: f32,
    /// How much snow melts per minute when none falls (three times as fast in rain).
    #[og::default(0.004)]
    #[og::min(0)]
    #[og::unit(m)]
    #[og::tunable]
    pub melt: f32,
    /// The snow depth at which it covers everything that can hold it (the renderer's full cover).
    #[og::default(0.08)]
    #[og::min(0.001)]
    #[og::unit(m)]
    #[og::tunable]
    pub snowCover: f32,
    #[og::group("Dust")]
    /// Seconds of a dust storm at intensity 1 to cover what faces up with dust and sand (dust 0 to 1). It stays when the storm ends; rain washes it off.
    #[og::default(600)]
    #[og::min(0.1)]
    #[og::unit(s)]
    #[og::tunable]
    pub dustTime: f32,
    /// Seconds of rain at intensity 1 to wash full dust off.
    #[og::default(90)]
    #[og::min(0.1)]
    #[og::unit(s)]
    #[og::tunable]
    pub washTime: f32,
    /// The colour of the settled dust and sand (linear): pale ochre by default; a red desert's or a grey quarry's.
    #[og::default(0.62, 0.5, 0.36)]
    pub dustColor: Color,
    #[og::group("Lightning")]
    /// Lightning strikes per minute on average, at random ticks (0: none), whatever the kind of weather.
    #[og::min(0)]
    #[og::max(600)]
    #[og::tunable]
    pub lightning: f32,
    /// The centre of the area strikes land in (its y is the ground's height there).
    #[og::unit(m)]
    #[og::worldspace(world)]
    pub lightningCenter: Vector3,
    /// The radius of that area: strikes land evenly over the disc.
    #[og::default(300)]
    #[og::min(0)]
    #[og::unit(m)]
    #[og::tunable]
    pub lightningRadius: f32,
    #[og::group("Shelter")]
    /// The side of the square around the camera in which roofs, overhangs and canopies keep what is under them dry and free of snow, with a soft edge at the drip line; past it every surface is open to the sky. 0: nothing shelters. Drawn only: the tick's wetness, puddles and snowDepth are the open ground's.
    #[og::default(64)]
    #[og::min(0)]
    #[og::max(1024)]
    #[og::unit(m)]
    #[og::tunable]
    pub shelterSize: f32,
    #[og::group("State", "Written by og.weather; read them, never write them.")]
    /// How wet the ground is, 0 dry to 1 soaked (written by og.weather).
    #[og::unit(ratio)]
    #[og::readonly]
    pub wetness: f32,
    /// How far standing water has spread, 0 none to 1 (written by og.weather).
    #[og::unit(ratio)]
    #[og::readonly]
    pub puddles: f32,
    /// How much dust and sand has settled, 0 none to 1 covering what faces up (written by og.weather).
    #[og::unit(ratio)]
    #[og::readonly]
    pub dust: f32,
    /// The depth of lying snow (written by og.weather). The drawn terrain rises by it on level ground, up to 10 cm, once the cover has built up; only drawn: collision, og.terrain.sample, picking and what stands on the ground keep the terrain's own height.
    #[og::unit(m)]
    #[og::readonly]
    pub snowDepth: f32,
    /// Lightning strikes so far (written by og.weather).
    #[og::readonly]
    pub strikes: u32,
    /// The tick of the latest strike (0 before the first; written by og.weather).
    #[og::readonly]
    pub lastStrike: u32,
    /// Where the latest strike landed (written by og.weather).
    #[og::unit(m)]
    #[og::worldspace(world)]
    #[og::readonly]
    pub strikePosition: Vector3,
    /// The lightning's random state, forked from og.Rng the first tick (written by og.weather).
    #[og::readonly]
    pub stream: u32,
}
```

<sub>Module `atmosphere` line 534</sub>
