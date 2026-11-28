<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`physics`](../physics.md) · [index](../index.md)

<a id="record-Splash"></a>

### `og.Splash` (event)

Something crossed a water surface (an og.Water, og.WaterSurface or og.WaterLine): for splash particles and sounds. Read the next tick.

Token `og.Splash`, registered under the schema name `og.Splash`; its value type is `Splash`.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `water` | `Entity` | `0` | — | — | — | The water's entity. |
| `entity` | `Entity` | `0` | — | — | — | What crossed it. |
| `point` | `Vector3` | `{ x: 0, y: 0, z: 0 }` | — | `m` | worldspace `world` | Where it crossed the surface. |
| `speed` | `number` | `0` | — | `mps` | — | Its vertical speed (negative going in). |

```rust
/// Something crossed a water surface (an og.Water, og.WaterSurface or og.WaterLine): for splash particles and sounds. Read the next tick.
#[og::event]
pub struct Splash {
    /// The water's entity.
    pub water: Entity,
    /// What crossed it.
    pub entity: Entity,
    /// Where it crossed the surface.
    #[og::unit(m)]
    #[og::worldspace(world)]
    pub point: Vector3,
    /// Its vertical speed (negative going in).
    #[og::unit(mps)]
    pub speed: f32,
}
```

<sub>Module `physics` line 2291</sub>
