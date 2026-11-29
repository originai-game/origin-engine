<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`physics`](../physics.md) · [index](../index.md)

<a id="record-Physics"></a>

### `og.Physics` (resource)

The physics settings of the world. The profile is the project's; the same components serve both profiles.

Token `og.Physics`, registered under the schema name `og.Physics`; its value type is `Physics`.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `profile` | `number` | `3` | 2 … 3 | — | label “Profile” | PROFILE_2D (2: rapier2d, the xy plane, rotation about z) or PROFILE_3D (3: rapier3d), from project.ts. Setting the other one at run time makes the next step build that profile's simulation from the components; contacts, joints' warm starts, ropes, cloth, fluids and ragdoll bodies start again. |
| `gravity` | `Vector3` | `{ x: 0, y: -9.81, z: 0 }` | — | `mps2` | tunable | The acceleration of every dynamic body, times its gravityScale; 2D uses x and y. |
| `substeps` | `number` | `1` | 1 … 16 | — | tunable | Physics steps per tick, each of dt / substeps: more is stiffer stacks and less tunnelling, at more cost. |
| `solverIterations` | `number` | `4` | 1 … 32 | — | tunable | Solver iterations per step. |
| `restSpeed` | `number` | `0.02` | 0 … 1 | `mps` | tunable | A dynamic body touching something, supported with at most 2 mm of overlap and slower than this before and after a step, loses its residual velocity (the same number in m/s and rad/s); 0 disables it. |
| `sleepTicks` | `number` | `0` | 0 … 3600 | — | tunable | Ticks in a row a dynamic body must stay slower than sleepSpeed before it sleeps, together with every dynamic body it touches (contacts and joints, transitively), and stays asleep until woken. BodySlept and BodyWoke report it. Counted in ticks and saved with the world; 0, the default, never sleeps. |
| `sleepSpeed` | `number` | `0.1` | 0 … 10 | `mps` | tunable | The speed under which a body counts towards sleepTicks, before and after each step (the same number in m/s and rad/s). |

```rust
/// The physics settings of the world. The profile is the project's; the same components serve both profiles.
#[og::resource]
pub struct Physics {
    /// PROFILE_2D (2: rapier2d, the xy plane, rotation about z) or PROFILE_3D (3: rapier3d), from project.ts. Setting the other one at run time makes the next step build that profile's simulation from the components; contacts, joints' warm starts, ropes, cloth, fluids and ragdoll bodies start again.
    #[og::default(3)]
    #[og::min(2)]
    #[og::max(3)]
    #[og::label("Profile")]
    pub profile: u32,
    /// The acceleration of every dynamic body, times its gravityScale; 2D uses x and y.
    #[og::default(0, -9.81, 0)]
    #[og::unit(mps2)]
    #[og::tunable]
    pub gravity: Vector3,
    /// Physics steps per tick, each of dt / substeps: more is stiffer stacks and less tunnelling, at more cost.
    #[og::default(1)]
    #[og::min(1)]
    #[og::max(16)]
    #[og::tunable]
    pub substeps: u32,
    /// Solver iterations per step.
    #[og::default(4)]
    #[og::min(1)]
    #[og::max(32)]
    #[og::tunable]
    pub solverIterations: u32,
    /// A dynamic body touching something, supported with at most 2 mm of overlap and slower than this before and after a step, loses its residual velocity (the same number in m/s and rad/s); 0 disables it.
    #[og::default(0.02)]
    #[og::min(0)]
    #[og::max(1)]
    #[og::unit(mps)]
    #[og::tunable]
    pub restSpeed: f32,
    /// Ticks in a row a dynamic body must stay slower than sleepSpeed before it sleeps, together with every dynamic body it touches (contacts and joints, transitively), and stays asleep until woken. BodySlept and BodyWoke report it. Counted in ticks and saved with the world; 0, the default, never sleeps.
    #[og::min(0)]
    #[og::max(3600)]
    #[og::tunable]
    pub sleepTicks: u32,
    /// The speed under which a body counts towards sleepTicks, before and after each step (the same number in m/s and rad/s).
    #[og::default(0.1)]
    #[og::min(0)]
    #[og::max(10)]
    #[og::unit(mps)]
    #[og::tunable]
    pub sleepSpeed: f32,
}
```

<sub>Module `physics` line 304</sub>
