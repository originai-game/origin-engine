<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`physics`](../physics.md) · [index](../index.md)

<a id="fn-waterHeight"></a>

### `og.physics.waterHeight`

The water's surface at a point (world y), as it is drawn: an og.Water's level, with its sea's waves (og.Water.wind) or its river's course at this tick, plus the waves bodies raised on an og.WaterSurface or og.WaterLine (at `x`; `z` ignored) as the last step left them. For boats that bob and spray that starts on the surface.

```ts
og.physics.waterHeight(world: World, entity: Entity, x: number, z: number): Result<number>
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `world` | `World` | no | The world. |
| `entity` | `Entity` | no | The water's entity. |
| `x` | `number` | no | World x, in metres. |
| `z` | `number` | no | World z, in metres (3D). |

**Returns** `Result<number>`: Refused for an entity without water; outside the water, its rest level.

Binding symbol `og_physics_water_height` · publish builds: kept

```rust
/// The water's surface at a point (world y), as it is drawn: an og.Water's level, with its sea's waves (og.Water.wind) or its river's course at this tick, plus the waves bodies raised on an og.WaterSurface or og.WaterLine (at `x`; `z` ignored) as the last step left them. For boats that bob and spray that starts on the surface.
#[og::returns("Refused for an entity without water; outside the water, its rest level.")]
pub fn waterHeight(
    /// The world.
    world: World,
    /// The water's entity.
    entity: Entity,
    /// World x, in metres.
    x: f32,
    /// World z, in metres (3D).
    z: f32,
) -> Result<f32> {
}
```

<sub>Module `physics` line 2342</sub>
