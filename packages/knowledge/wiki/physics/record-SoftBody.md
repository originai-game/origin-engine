<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`physics`](../physics.md) · [index](../index.md)

<a id="record-SoftBody"></a>

### `og.SoftBody` (component)

An XPBD soft volume with explicit velocities, area-lumped masses, edge constraints and centroid-relative signed volume (2D: area). tetraStiffness enables local hydrostatic volume constraints on a centroid fan. Solid contacts exchange momentum with dynamic bodies. Built at the entity's world pose when its shape or mesh revision changes. Points are world state; og.physics.softBodyPoints reads them and material draws the surface.

Token `og.SoftBody`, registered under the schema name `og.SoftBody`; its value type is `SoftBody`.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `shape` | `SoftBodyShape` | `"sphere"` | — | — | — | sphere, box or mesh. |
| `radius` | `number` | `0.5` | ≥ 0.01 | `m` | tunable | A sphere's radius. |
| `size` | `Vector3` | `{ x: 1, y: 1, z: 1 }` | ≥ 0 | `m` | — | A box's full extents. |
| `detail` | `number` | `2` | 0 … 7 | — | — | How finely its surface is divided: a sphere 0 to 3 (12, 42, 162 or 642 points; 2D 12 to 96), a box 0 to 7 (cells along a face's edge, minus one). |
| `mesh` | `Geometry` | `0` | — | — | — | The mesh shape's geometry: a loaded glTF's (registered automatically) or one given to og.physics.setMesh; closed, its vertices welded where they meet. |
| `stiffness` | `number` | `100000` | ≥ 0 | — | tunable | Physical XPBD edge stiffness in N/m; compliance is 1/stiffness (0: off). |
| `pressure` | `number` | `1` | 0 … 4 | — | tunable | The volume it keeps, as a share of its rest volume: 1 holds it, above inflates it, 0 holds none (it slumps like cloth). |
| `volumeStiffness` | `number` | `100000` | ≥ 0 | — | tunable | Physical XPBD volume stiffness (0: off). Volume and gradients use centroid-relative coordinates. |
| `tetraStiffness` | `number` | `0` | ≥ 0 | — | tunable | Per-tetrahedron hydrostatic volume stiffness about the centroid (0: off). |
| `density` | `number` | `1` | ≥ 0 | — | — | Surface mass density in kg/m² (0: fixed). |
| `iterations` | `number` | `8` | 1 … 64 | — | tunable | Constraint passes per substep. |
| `substeps` | `number` | `2` | 1 … 16 | — | — | Simulation steps per tick. |
| `damping` | `number` | `0.3` | 0 … 100 | `perSecond` | tunable | Velocity decay rate (0: none): each substep h keeps 1 / (1 + damping * h) of a point's velocity. |
| `gravityScale` | `number` | `1` | -10 … 10 | — | tunable | Multiplies og.Physics.gravity. |
| `thickness` | `number` | `0.03` | ≥ 0 | `m` | tunable | The distance its points keep from solids (0: no collision). |
| `friction` | `number` | `0.3` | 0 … 1 | — | tunable | How much of its sliding a point touching a solid loses each step. |
| `pinTop` | `number` | `0` | ≥ 0 | `m` | — | Points within this height of its top at rest are pinned to the entity and follow it (0: none): a water balloon on a string. |
| `material` | `Material` | `0` | — | — | — | The material it is drawn with (og.render.standardMaterial); 0 is a plain one. |
| `visible` | `boolean` | `true` | — | — | — | Whether the renderer draws it. |
| `simulation` | `Simulation` | `"gameplay"` | — | — | — | gameplay (in the tick, world state) or visual (on the GPU, for looks only). |
| `volume` | `number` | `1` | — | — | read only | Written: its volume (2D: area) now over its rest volume; below 1 squashed, above inflated; 1 when simulation is visual. |
| `center` | `Vector3` | `{ x: 0, y: 0, z: 0 }` | — | `m` | read only, worldspace `world` | Written: the mean of its points, in world space. |

```rust
/// An XPBD soft volume with explicit velocities, area-lumped masses, edge constraints and centroid-relative signed volume (2D: area). tetraStiffness enables local hydrostatic volume constraints on a centroid fan. Solid contacts exchange momentum with dynamic bodies. Built at the entity's world pose when its shape or mesh revision changes. Points are world state; og.physics.softBodyPoints reads them and material draws the surface.
#[og::component]
pub struct SoftBody {
    /// sphere, box or mesh.
    pub shape: SoftBodyShape,
    /// A sphere's radius.
    #[og::default(0.5)]
    #[og::min(0.01)]
    #[og::unit(m)]
    #[og::tunable]
    pub radius: f32,
    /// A box's full extents.
    #[og::default(1, 1, 1)]
    #[og::min(0)]
    #[og::unit(m)]
    pub size: Vector3,
    /// How finely its surface is divided: a sphere 0 to 3 (12, 42, 162 or 642 points; 2D 12 to 96), a box 0 to 7 (cells along a face's edge, minus one).
    #[og::default(2)]
    #[og::min(0)]
    #[og::max(7)]
    pub detail: u32,
    /// The mesh shape's geometry: a loaded glTF's (registered automatically) or one given to og.physics.setMesh; closed, its vertices welded where they meet.
    pub mesh: Geometry,
    /// Physical XPBD edge stiffness in N/m; compliance is 1/stiffness (0: off).
    #[og::default(100000)]
    #[og::min(0)]
    #[og::tunable]
    pub stiffness: f32,
    /// The volume it keeps, as a share of its rest volume: 1 holds it, above inflates it, 0 holds none (it slumps like cloth).
    #[og::default(1)]
    #[og::min(0)]
    #[og::max(4)]
    #[og::tunable]
    pub pressure: f32,
    /// Physical XPBD volume stiffness (0: off). Volume and gradients use centroid-relative coordinates.
    #[og::default(100000)]
    #[og::min(0)]
    #[og::tunable]
    pub volumeStiffness: f32,
    /// Per-tetrahedron hydrostatic volume stiffness about the centroid (0: off).
    #[og::min(0)]
    #[og::tunable]
    pub tetraStiffness: f32,
    /// Surface mass density in kg/m² (0: fixed).
    #[og::default(1)]
    #[og::min(0)]
    pub density: f32,
    /// Constraint passes per substep.
    #[og::default(8)]
    #[og::min(1)]
    #[og::max(64)]
    #[og::tunable]
    pub iterations: u32,
    /// Simulation steps per tick.
    #[og::default(2)]
    #[og::min(1)]
    #[og::max(16)]
    pub substeps: u32,
    /// Velocity decay rate (0: none): each substep h keeps 1 / (1 + damping * h) of a point's velocity.
    #[og::default(0.3)]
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
    /// The distance its points keep from solids (0: no collision).
    #[og::default(0.03)]
    #[og::min(0)]
    #[og::unit(m)]
    #[og::tunable]
    pub thickness: f32,
    /// How much of its sliding a point touching a solid loses each step.
    #[og::default(0.3)]
    #[og::min(0)]
    #[og::max(1)]
    #[og::tunable]
    pub friction: f32,
    /// Points within this height of its top at rest are pinned to the entity and follow it (0: none): a water balloon on a string.
    #[og::min(0)]
    #[og::unit(m)]
    pub pinTop: f32,
    /// The material it is drawn with (og.render.standardMaterial); 0 is a plain one.
    pub material: Material,
    /// Whether the renderer draws it.
    #[og::default(true)]
    pub visible: bool,
    /// gameplay (in the tick, world state) or visual (on the GPU, for looks only).
    pub simulation: Simulation,
    /// Written: its volume (2D: area) now over its rest volume; below 1 squashed, above inflated; 1 when simulation is visual.
    #[og::default(1)]
    #[og::readonly]
    pub volume: f32,
    /// Written: the mean of its points, in world space.
    #[og::unit(m)]
    #[og::worldspace(world)]
    #[og::readonly]
    pub center: Vector3,
}
```

<sub>Module `physics` line 1737</sub>
