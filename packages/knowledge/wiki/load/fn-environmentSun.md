<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`load`](../load.md) · [index](../index.md)

<a id="fn-environmentSun"></a>

### `og.load.environmentSun`

The sun a cooked environment map holds apart from its image (sun: 'extract' in file.environment): the direction, colour and intensity to give a DirectionalLight, so the sun is counted once, casts shadows and leaves no speckle in rough reflections. An image's sun left in the map lights without shadows, and a DirectionalLight beside it adds the sun a second time.

```ts
og.load.environmentSun(world: World, map: EnvironmentMap, rotation?: number, intensity?: number): Result<EnvironmentSun>
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `world` | `World` | no | The world whose renderer owns the map. |
| `map` | `EnvironmentMap` | no | A map og.load.environment answered. |
| `rotation` | `number` | yes | The Environment.rotation in radians about +Y; applied here, not by the game. Default `0`. |
| `intensity` | `number` | yes | The Environment.intensity multiplier, applied here to the cooked sun, in the same scale as the map lighting. Default `1`. |

**Returns** `Result<EnvironmentSun>`: Refused for a handle that is not an environment map, or one whose streaming group is not resident yet.

Binding symbol `og_load_environment_sun` · publish builds: kept

```rust
/// The sun a cooked environment map holds apart from its image (sun: 'extract' in file.environment): the direction, colour and intensity to give a DirectionalLight, so the sun is counted once, casts shadows and leaves no speckle in rough reflections. An image's sun left in the map lights without shadows, and a DirectionalLight beside it adds the sun a second time.
#[og::returns(
    "Refused for a handle that is not an environment map, or one whose streaming group is not resident yet."
)]
pub fn environmentSun(
    /// The world whose renderer owns the map.
    world: World,
    /// A map og.load.environment answered.
    map: EnvironmentMap,
    /// The Environment.rotation in radians about +Y; applied here, not by the game.
    #[og::default(0)]
    rotation: f32,
    /// The Environment.intensity multiplier, applied here to the cooked sun, in the same scale as the map lighting.
    #[og::default(1)]
    intensity: f32,
) -> Result<EnvironmentSun> {
}
```

<sub>Module `load` line 424</sub>
