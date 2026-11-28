<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`nav`](../nav.md) · [index](../index.md)

<a id="record-Steering"></a>

### `og.Steering` (component)

Steering behaviours an og.NavAgent adds to its path following, each by weight (0 is off): flee, wander, pursue, evade, separation from other agents and avoidance of colliders ahead (three physics rays).

Token `og.Steering`, registered under the schema name `og.Steering`; its value type is `Steering`.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `seek` | `number` | `1` | 0 … 10 | — | tunable | Weight of following the path to the target (seek, then arrive at the end). |
| `flee` | `number` | `0` | 0 … 10 | — | tunable | Weight of fleeing fleeFrom. |
| `fleeFrom` | `Vector3` | `{ x: 0, y: 0, z: 0 }` | — | `m` | worldspace `world` | What it flees. |
| `fleeRadius` | `number` | `6` | 0 … 100 | `m` | tunable | It flees (and evades) only inside this distance (0: always). |
| `wander` | `number` | `0` | 0 … 10 | — | tunable | Weight of wandering. |
| `wanderRadius` | `number` | `1` | 0 … 20 | `m` | tunable | The wander circle's radius. |
| `wanderDistance` | `number` | `2` | 0 … 20 | `m` | tunable | How far ahead the wander circle is. |
| `wanderJitter` | `number` | `3` | 0 … 50 | `radps` | tunable | How fast the wander point moves round the circle. |
| `pursue` | `Entity` | `0` | — | — | — | An entity to pursue (seek where it will be, from its NavAgent or og.Velocity); 0: none. |
| `pursueWeight` | `number` | `1` | 0 … 10 | — | tunable | Weight of pursuing. |
| `evade` | `Entity` | `0` | — | — | — | An entity to evade (flee where it will be); 0: none. |
| `evadeWeight` | `number` | `1` | 0 … 10 | — | tunable | Weight of evading. |
| `separation` | `number` | `0` | 0 … 10 | — | tunable | Weight of keeping apart from other agents. |
| `separationRadius` | `number` | `1` | 0 … 20 | `m` | tunable | Other agents closer than this push it away. |
| `avoidance` | `number` | `0` | 0 … 10 | — | tunable | Weight of avoiding colliders ahead. |
| `avoidDistance` | `number` | `2` | 0 … 50 | `m` | tunable | How far ahead the avoidance rays reach. |
| `avoidMask` | `number` | `0` | — | — | — | Collision layers the avoidance rays hit (0: every layer). |
| `wanderAngle` | `number` | `0` | — | `rad` | read only | The wander angle (written by og.nav). |

```rust
/// Steering behaviours an og.NavAgent adds to its path following, each by weight (0 is off): flee, wander, pursue, evade, separation from other agents and avoidance of colliders ahead (three physics rays).
#[og::component]
pub struct Steering {
    /// Weight of following the path to the target (seek, then arrive at the end).
    #[og::default(1)]
    #[og::min(0)]
    #[og::max(10)]
    #[og::tunable]
    pub seek: f32,
    /// Weight of fleeing fleeFrom.
    #[og::min(0)]
    #[og::max(10)]
    #[og::tunable]
    pub flee: f32,
    /// What it flees.
    #[og::unit(m)]
    #[og::worldspace(world)]
    pub fleeFrom: Vector3,
    /// It flees (and evades) only inside this distance (0: always).
    #[og::default(6)]
    #[og::min(0)]
    #[og::max(100)]
    #[og::unit(m)]
    #[og::tunable]
    pub fleeRadius: f32,
    /// Weight of wandering.
    #[og::min(0)]
    #[og::max(10)]
    #[og::tunable]
    pub wander: f32,
    /// The wander circle's radius.
    #[og::default(1)]
    #[og::min(0)]
    #[og::max(20)]
    #[og::unit(m)]
    #[og::tunable]
    pub wanderRadius: f32,
    /// How far ahead the wander circle is.
    #[og::default(2)]
    #[og::min(0)]
    #[og::max(20)]
    #[og::unit(m)]
    #[og::tunable]
    pub wanderDistance: f32,
    /// How fast the wander point moves round the circle.
    #[og::default(3)]
    #[og::min(0)]
    #[og::max(50)]
    #[og::unit(radps)]
    #[og::tunable]
    pub wanderJitter: f32,
    /// An entity to pursue (seek where it will be, from its NavAgent or og.Velocity); 0: none.
    pub pursue: Entity,
    /// Weight of pursuing.
    #[og::default(1)]
    #[og::min(0)]
    #[og::max(10)]
    #[og::tunable]
    pub pursueWeight: f32,
    /// An entity to evade (flee where it will be); 0: none.
    pub evade: Entity,
    /// Weight of evading.
    #[og::default(1)]
    #[og::min(0)]
    #[og::max(10)]
    #[og::tunable]
    pub evadeWeight: f32,
    /// Weight of keeping apart from other agents.
    #[og::min(0)]
    #[og::max(10)]
    #[og::tunable]
    pub separation: f32,
    /// Other agents closer than this push it away.
    #[og::default(1)]
    #[og::min(0)]
    #[og::max(20)]
    #[og::unit(m)]
    #[og::tunable]
    pub separationRadius: f32,
    /// Weight of avoiding colliders ahead.
    #[og::min(0)]
    #[og::max(10)]
    #[og::tunable]
    pub avoidance: f32,
    /// How far ahead the avoidance rays reach.
    #[og::default(2)]
    #[og::min(0)]
    #[og::max(50)]
    #[og::unit(m)]
    #[og::tunable]
    pub avoidDistance: f32,
    /// Collision layers the avoidance rays hit (0: every layer).
    pub avoidMask: u32,
    /// The wander angle (written by og.nav).
    #[og::unit(rad)]
    #[og::readonly]
    pub wanderAngle: f32,
}
```

<sub>Module `nav` line 134</sub>
