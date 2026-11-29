<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`physics`](../physics.md) · [index](../index.md)

<a id="record-Garment"></a>

### `og.Garment` (component)

A skinned small-step XPBD garment with explicit velocities, area-lumped masses, dihedral bending and relative-air drag and lift. Scaled maxDistance bounds each point about its skinned target; backstopRadius enables a spherical backstop behind it. bodyRadius enables skeleton capsules. pinTop and vertex red times alpha control freedom. teleportDistance resets large pose jumps. Solid contacts exchange momentum with dynamic bodies. World state, 3D only; blendshapes are not applied.

Token `og.Garment`, registered under the schema name `og.Garment`; its value type is `Garment`.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `mesh` | `number` | `0` | — | — | — | The glTF mesh of the entity's model that is the garment (its primitives together), as og.Blendshapes.mesh. |
| `maxDistance` | `number` | `0.2` | ≥ 0 | `m` | tunable | How far a point may stray from where the skinned pose puts it. |
| `pinTop` | `number` | `0.04` | ≥ 0 | `m` | tunable | Points within this height of the garment's top at rest (the bind pose, the model's +y) stay on the skinned pose: a skirt's waistband, a cape's collar. |
| `backstop` | `number` | `0` | ≥ 0 | `m` | tunable | Offset of the spherical backstop behind the skin, scaled by the pose; used with backstopRadius. |
| `backstopRadius` | `number` | `0` | ≥ 0 | `m` | — | Spherical backstop radius, scaled by the pose (0: off). |
| `bodyRadius` | `number` | `0` | ≥ 0 | `m` | — | Radius of skeleton bone capsules in model metres, scaled by the character (0: off). Hosts may supply tapered capsules through GarmentPose. |
| `teleportDistance` | `number` | `0` | ≥ 0 | `m` | — | Reset on target translations larger than this, scaled by the pose (0: off). |
| `density` | `number` | `1` | ≥ 0 | — | — | Surface mass density in kg/m² (0: fixed). |
| `drag` | `number` | `0` | ≥ 0 | — | tunable | Quadratic relative-air drag coefficient (0: off). |
| `lift` | `number` | `0` | ≥ 0 | — | tunable | Relative-air lift coefficient (0: off). |
| `stiffness` | `number` | `100000` | ≥ 0 | — | tunable | Physical XPBD edge stiffness in N/m (0: off). |
| `bending` | `number` | `0.1` | ≥ 0 | — | tunable | Physical XPBD dihedral stiffness (0: off). |
| `iterations` | `number` | `6` | 1 … 64 | — | tunable | Constraint passes per substep. |
| `substeps` | `number` | `1` | 1 … 16 | — | — | Simulation steps per tick. |
| `damping` | `number` | `1.85` | 0 … 100 | `perSecond` | tunable | Velocity decay rate (0: none): each substep h keeps 1 / (1 + damping * h) of a point's velocity. |
| `gravityScale` | `number` | `1` | -10 … 10 | — | tunable | Multiplies og.Physics.gravity. |
| `wind` | `Vector3` | `{ x: 0, y: 0, z: 0 }` | — | `mps` | tunable | Air velocity added to the per-point wind field. Drag and lift act on relative air velocity (zero coefficients: off). |
| `gust` | `number` | `0.6` | 0 … 2 | — | tunable | How much the wind varies over the garment and the tick (0: steady). |
| `radius` | `number` | `0` | ≥ 0 | `m` | tunable | The thickness it collides with solid colliders at (0: no collision; the skinned pose, through `maxDistance` and `backstop`, holds it on the body). A character's own collider counts: keep it inside the body, or leave this 0. |
| `friction` | `number` | `0` | 0 … 1 | — | tunable | How much of its sliding a point touching a solid loses each step. |
| `simulation` | `Simulation` | `"gameplay"` | — | — | — | gameplay (in the tick, world state) or visual (on the GPU, for looks only). |

```rust
/// A skinned small-step XPBD garment with explicit velocities, area-lumped masses, dihedral bending and relative-air drag and lift. Scaled maxDistance bounds each point about its skinned target; backstopRadius enables a spherical backstop behind it. bodyRadius enables skeleton capsules. pinTop and vertex red times alpha control freedom. teleportDistance resets large pose jumps. Solid contacts exchange momentum with dynamic bodies. World state, 3D only; blendshapes are not applied.
#[og::component]
pub struct Garment {
    /// The glTF mesh of the entity's model that is the garment (its primitives together), as og.Blendshapes.mesh.
    pub mesh: u32,
    /// How far a point may stray from where the skinned pose puts it.
    #[og::default(0.2)]
    #[og::min(0)]
    #[og::unit(m)]
    #[og::tunable]
    pub maxDistance: f32,
    /// Points within this height of the garment's top at rest (the bind pose, the model's +y) stay on the skinned pose: a skirt's waistband, a cape's collar.
    #[og::default(0.04)]
    #[og::min(0)]
    #[og::unit(m)]
    #[og::tunable]
    pub pinTop: f32,
    /// Offset of the spherical backstop behind the skin, scaled by the pose; used with backstopRadius.
    #[og::min(0)]
    #[og::unit(m)]
    #[og::tunable]
    pub backstop: f32,
    /// Spherical backstop radius, scaled by the pose (0: off).
    #[og::min(0)]
    #[og::unit(m)]
    pub backstopRadius: f32,
    /// Radius of skeleton bone capsules in model metres, scaled by the character (0: off). Hosts may supply tapered capsules through GarmentPose.
    #[og::min(0)]
    #[og::unit(m)]
    pub bodyRadius: f32,
    /// Reset on target translations larger than this, scaled by the pose (0: off).
    #[og::min(0)]
    #[og::unit(m)]
    pub teleportDistance: f32,
    /// Surface mass density in kg/m² (0: fixed).
    #[og::default(1)]
    #[og::min(0)]
    pub density: f32,
    /// Quadratic relative-air drag coefficient (0: off).
    #[og::min(0)]
    #[og::tunable]
    pub drag: f32,
    /// Relative-air lift coefficient (0: off).
    #[og::min(0)]
    #[og::tunable]
    pub lift: f32,
    /// Physical XPBD edge stiffness in N/m (0: off).
    #[og::default(100000)]
    #[og::min(0)]
    #[og::tunable]
    pub stiffness: f32,
    /// Physical XPBD dihedral stiffness (0: off).
    #[og::default(0.1)]
    #[og::min(0)]
    #[og::tunable]
    pub bending: f32,
    /// Constraint passes per substep.
    #[og::default(6)]
    #[og::min(1)]
    #[og::max(64)]
    #[og::tunable]
    pub iterations: u32,
    /// Simulation steps per tick.
    #[og::default(1)]
    #[og::min(1)]
    #[og::max(16)]
    pub substeps: u32,
    /// Velocity decay rate (0: none): each substep h keeps 1 / (1 + damping * h) of a point's velocity.
    #[og::default(1.85)]
    #[og::min(0)]
    #[og::max(100)]
    #[og::unit(perSecond)]
    #[og::tunable]
    pub damping: f32,
    /// Multiplies og.Physics.gravity.
    #[og::default(1)]
    #[og::min(-10)]
    #[og::max(10)]
    #[og::tunable]
    pub gravityScale: f32,
    /// Air velocity added to the per-point wind field. Drag and lift act on relative air velocity (zero coefficients: off).
    #[og::unit(mps)]
    #[og::tunable]
    pub wind: Vector3,
    /// How much the wind varies over the garment and the tick (0: steady).
    #[og::default(0.6)]
    #[og::min(0)]
    #[og::max(2)]
    #[og::tunable]
    pub gust: f32,
    /// The thickness it collides with solid colliders at (0: no collision; the skinned pose, through `maxDistance` and `backstop`, holds it on the body). A character's own collider counts: keep it inside the body, or leave this 0.
    #[og::min(0)]
    #[og::unit(m)]
    #[og::tunable]
    pub radius: f32,
    /// How much of its sliding a point touching a solid loses each step.
    #[og::min(0)]
    #[og::max(1)]
    #[og::tunable]
    pub friction: f32,
    /// gameplay (in the tick, world state) or visual (on the GPU, for looks only).
    pub simulation: Simulation,
}
```

<sub>Module `physics` line 1619</sub>
