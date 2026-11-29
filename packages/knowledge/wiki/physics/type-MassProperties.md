<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`physics`](../physics.md) · [index](../index.md)

<a id="type-MassProperties"></a>

### `MassProperties` (struct)

A body's mass properties as computed by the solver.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `mass` | `number` | `0` | — | `kg` | — | Total mass in kilograms (0 for static and kinematic bodies). |
| `centerOfMass` | `Vector3` | `{ x: 0, y: 0, z: 0 }` | — | `m` | — | World-space centre of mass. |
| `inertia` | `Vector3` | `{ x: 0, y: 0, z: 0 }` | — | — | — | Local principal angular inertia (in 2D only z is non-zero). |

```rust
/// A body's mass properties as computed by the solver.
pub struct MassProperties {
    /// Total mass in kilograms (0 for static and kinematic bodies).
    #[og::unit(kg)]
    pub mass: f32,
    /// World-space centre of mass.
    #[og::unit(m)]
    pub centerOfMass: Vector3,
    /// Local principal angular inertia (in 2D only z is non-zero).
    pub inertia: Vector3,
}
```

<sub>Module `physics` line 2584</sub>
