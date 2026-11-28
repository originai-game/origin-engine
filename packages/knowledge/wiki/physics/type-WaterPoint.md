<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`physics`](../physics.md) · [index](../index.md)

<a id="type-WaterPoint"></a>

### `WaterPoint` (struct)

The water at a point (og.physics.water): whose it is, where its surface stands over the point and how it moves there.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `water` | `Entity` | `0` | — | — | — | The water's entity (its og.Water, og.WaterSurface or og.WaterLine). |
| `height` | `number` | `0` | — | `m` | — | The surface over the point (world y), as it is drawn: og.physics.waterHeight's. |
| `depth` | `number` | `0` | — | `m` | — | How far the enclosed point is below the surface. |
| `velocity` | `Vector3` | `{ x: 0, y: 0, z: 0 }` | — | `mps` | — | How the water moves at the surface there: a sea's waves carrying it round, a river's current, a splash's rise; zero on still water. |
| `acceleration` | `Vector3` | `{ x: 0, y: 0, z: 0 }` | — | `mps2` | — | How the water's velocity changes there (a sea's waves; zero elsewhere): what a floating thing feels beside gravity. |
| `normal` | `Vector3` | `{ x: 0, y: 0, z: 0 }` | — | — | — | The surface's unit normal there: up on still water, leaning with a wave's slope (z is 0 on an og.WaterLine). |

```rust
/// The water at a point (og.physics.water): whose it is, where its surface stands over the point and how it moves there.
pub struct WaterPoint {
    /// The water's entity (its og.Water, og.WaterSurface or og.WaterLine).
    pub water: Entity,
    /// The surface over the point (world y), as it is drawn: og.physics.waterHeight's.
    #[og::unit(m)]
    pub height: f32,
    /// How far the enclosed point is below the surface.
    #[og::unit(m)]
    pub depth: f32,
    /// How the water moves at the surface there: a sea's waves carrying it round, a river's current, a splash's rise; zero on still water.
    #[og::unit(mps)]
    pub velocity: Vector3,
    /// How the water's velocity changes there (a sea's waves; zero elsewhere): what a floating thing feels beside gravity.
    #[og::unit(mps2)]
    pub acceleration: Vector3,
    /// The surface's unit normal there: up on still water, leaning with a wave's slope (z is 0 on an og.WaterLine).
    pub normal: Vector3,
}
```

<sub>Module `physics` line 2307</sub>
