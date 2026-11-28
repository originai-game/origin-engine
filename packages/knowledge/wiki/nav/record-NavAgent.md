<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`nav`](../nav.md) · [index](../index.md)

<a id="record-NavAgent"></a>

### `og.NavAgent` (component)

An entity that moves itself towards `target` while `seeking`, by a path over `nav` (a grid, navmesh or flow field; 0 goes straight). og.nav re-plans when the target moved more than repathDistance, every repathTicks, or when the grid or navmesh changed, at most 32 plans a tick across agents.

Also known as: NavMeshAgent, NavigationAgent, pathfinding agent, move to target, AI movement, obstacle avoidance

Token `og.NavAgent`, registered under the schema name `og.NavAgent`; its value type is `NavAgent`.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `nav` | `Navigation` | `0` | — | — | — | The grid, navmesh or flow field it plans on (og.nav.grid, og.nav.load, og.nav.flowField); 0 moves straight at the target. |
| `target` | `Vector3` | `{ x: 0, y: 0, z: 0 }` | — | — | worldspace `world` | Where it goes while seeking. |
| `seeking` | `boolean` | `false` | — | — | — | Moves towards the target while true. |
| `speed` | `number` | `3.5` | 0 … 100 | `mps` | tunable | Top speed. |
| `acceleration` | `number` | `20` | 0 … 1000 | `mps2` | tunable | How fast it changes velocity. |
| `radius` | `number` | `0.4` | 0 … 10 | `m` | tunable | Its radius: grid paths keep this clear of walls; separation uses it. |
| `stopDistance` | `number` | `0.1` | 0 … 10 | `m` | tunable | It has arrived within this distance of the target. |
| `slowRadius` | `number` | `1` | 0 … 20 | `m` | tunable | It slows down inside this distance of the target. |
| `repathTicks` | `number` | `30` | 0 … 3600 | `ticks` | — | Re-plans this often while seeking (0: only when the target moves). |
| `repathDistance` | `number` | `0.5` | 0 … 100 | `m` | — | Re-plans when the target moved farther than this from the last plan. |
| `smooth` | `boolean` | `true` | — | — | — | Pulls grid paths straight where nothing is in the way. |
| `faceMovement` | `boolean` | `false` | — | — | — | Turns the entity to face where it moves (3D: about +Y, its +Z forward; 2D: about +Z, its +X forward). |
| `turnSpeed` | `number` | `10` | 0 … 100 | `radps` | — | How fast it turns when facing its movement. |
| `drive` | `boolean` | `true` | — | — | — | Moves the entity (its og.Velocity, or its og.Transform) while true; false keeps planning but leaves the motion to the game (a knock-back, a stun). |
| `status` | `number` | `0` | — | — | read only | NAV_IDLE, NAV_MOVING, NAV_ARRIVED, NAV_UNREACHABLE or NAV_PARTIAL (written by og.nav). |
| `velocity` | `Vector3` | `{ x: 0, y: 0, z: 0 }` | — | `mps` | read only | Its velocity (written by og.nav). |
| `waypoint` | `Vector3` | `{ x: 0, y: 0, z: 0 }` | — | `m` | read only, worldspace `world` | The path corner it heads for (written by og.nav). |
| `remaining` | `number` | `0` | — | `m` | read only | The path length left (written by og.nav). |
| `plans` | `number` | `0` | — | — | read only | Paths planned so far (written by og.nav). |

```rust
/// An entity that moves itself towards `target` while `seeking`, by a path over `nav` (a grid, navmesh or flow field; 0 goes straight). og.nav re-plans when the target moved more than repathDistance, every repathTicks, or when the grid or navmesh changed, at most 32 plans a tick across agents.
#[og::aliases(
    "NavMeshAgent, NavigationAgent, pathfinding agent, move to target, AI movement, obstacle avoidance"
)]
#[og::component]
pub struct NavAgent {
    /// The grid, navmesh or flow field it plans on (og.nav.grid, og.nav.load, og.nav.flowField); 0 moves straight at the target.
    pub nav: Navigation,
    /// Where it goes while seeking.
    #[og::worldspace(world)]
    pub target: Vector3,
    /// Moves towards the target while true.
    pub seeking: bool,
    /// Top speed.
    #[og::default(3.5)]
    #[og::min(0)]
    #[og::max(100)]
    #[og::unit(mps)]
    #[og::tunable]
    pub speed: f32,
    /// How fast it changes velocity.
    #[og::default(20)]
    #[og::min(0)]
    #[og::max(1000)]
    #[og::unit(mps2)]
    #[og::tunable]
    pub acceleration: f32,
    /// Its radius: grid paths keep this clear of walls; separation uses it.
    #[og::default(0.4)]
    #[og::min(0)]
    #[og::max(10)]
    #[og::unit(m)]
    #[og::tunable]
    pub radius: f32,
    /// It has arrived within this distance of the target.
    #[og::default(0.1)]
    #[og::min(0)]
    #[og::max(10)]
    #[og::unit(m)]
    #[og::tunable]
    pub stopDistance: f32,
    /// It slows down inside this distance of the target.
    #[og::default(1)]
    #[og::min(0)]
    #[og::max(20)]
    #[og::unit(m)]
    #[og::tunable]
    pub slowRadius: f32,
    /// Re-plans this often while seeking (0: only when the target moves).
    #[og::default(30)]
    #[og::min(0)]
    #[og::max(3600)]
    #[og::unit(ticks)]
    pub repathTicks: u32,
    /// Re-plans when the target moved farther than this from the last plan.
    #[og::default(0.5)]
    #[og::min(0)]
    #[og::max(100)]
    #[og::unit(m)]
    pub repathDistance: f32,
    /// Pulls grid paths straight where nothing is in the way.
    #[og::default(true)]
    pub smooth: bool,
    /// Turns the entity to face where it moves (3D: about +Y, its +Z forward; 2D: about +Z, its +X forward).
    pub faceMovement: bool,
    /// How fast it turns when facing its movement.
    #[og::default(10)]
    #[og::min(0)]
    #[og::max(100)]
    #[og::unit(radps)]
    pub turnSpeed: f32,
    /// Moves the entity (its og.Velocity, or its og.Transform) while true; false keeps planning but leaves the motion to the game (a knock-back, a stun).
    #[og::default(true)]
    pub drive: bool,
    /// NAV_IDLE, NAV_MOVING, NAV_ARRIVED, NAV_UNREACHABLE or NAV_PARTIAL (written by og.nav).
    #[og::readonly]
    pub status: u32,
    /// Its velocity (written by og.nav).
    #[og::unit(mps)]
    #[og::readonly]
    pub velocity: Vector3,
    /// The path corner it heads for (written by og.nav).
    #[og::unit(m)]
    #[og::worldspace(world)]
    #[og::readonly]
    pub waypoint: Vector3,
    /// The path length left (written by og.nav).
    #[og::unit(m)]
    #[og::readonly]
    pub remaining: f32,
    /// Paths planned so far (written by og.nav).
    #[og::readonly]
    pub plans: u32,
}
```

<sub>Module `nav` line 39</sub>
