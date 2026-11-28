<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`nav`](../nav.md) · [index](../index.md)

<a id="record-Crowd"></a>

### `og.Crowd` (component)

Reciprocal crowd avoidance (ORCA) for an agent: beside an og.NavAgent, each tick its velocity is the one nearest what its path and steering want that keeps it clear of its nearest agents for `horizon` seconds and of the navmesh's walls for `obstacleHorizon`, each pair sharing the avoidance. Every agent solves from the same start-of-tick state in a fixed order, so crowds replay identically on every host; perfectly symmetric meetings are kept from locking by the engine. Without one an agent has only og.Steering's separation.

Token `og.Crowd`, registered under the schema name `og.Crowd`; its value type is `Crowd`.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `neighbours` | `number` | `8` | 0 … 32 | — | tunable | How many nearest agents it avoids (at most 32). |
| `horizon` | `number` | `2` | 0 … 10 | `s` | tunable | Seconds ahead it keeps clear of other agents: longer turns aside earlier and more gently. |
| `obstacleHorizon` | `number` | `0.5` | 0 … 10 | `s` | tunable | Seconds ahead it keeps clear of walls (a navmesh's edges). |
| `weight` | `number` | `0.5` | 0 … 1 | — | tunable | Its share of each avoidance with another crowd agent (0.5: half each); an agent without og.Crowd is avoided wholly by it. |

```rust
/// Reciprocal crowd avoidance (ORCA) for an agent: beside an og.NavAgent, each tick its velocity is the one nearest what its path and steering want that keeps it clear of its nearest agents for `horizon` seconds and of the navmesh's walls for `obstacleHorizon`, each pair sharing the avoidance. Every agent solves from the same start-of-tick state in a fixed order, so crowds replay identically on every host; perfectly symmetric meetings are kept from locking by the engine. Without one an agent has only og.Steering's separation.
#[og::component]
pub struct Crowd {
    /// How many nearest agents it avoids (at most 32).
    #[og::default(8)]
    #[og::min(0)]
    #[og::max(32)]
    #[og::tunable]
    pub neighbours: u32,
    /// Seconds ahead it keeps clear of other agents: longer turns aside earlier and more gently.
    #[og::default(2)]
    #[og::min(0)]
    #[og::max(10)]
    #[og::unit(s)]
    #[og::tunable]
    pub horizon: f32,
    /// Seconds ahead it keeps clear of walls (a navmesh's edges).
    #[og::default(0.5)]
    #[og::min(0)]
    #[og::max(10)]
    #[og::unit(s)]
    #[og::tunable]
    pub obstacleHorizon: f32,
    /// Its share of each avoidance with another crowd agent (0.5: half each); an agent without og.Crowd is avoided wholly by it.
    #[og::default(0.5)]
    #[og::min(0)]
    #[og::max(1)]
    #[og::tunable]
    pub weight: f32,
}
```

<sub>Module `nav` line 245</sub>
