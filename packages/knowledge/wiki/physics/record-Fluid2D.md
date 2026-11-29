<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`physics`](../physics.md) · [index](../index.md)

<a id="record-Fluid2D"></a>

### `og.Fluid2D` (component)

Deterministic 2D Position Based Fluids in the xy plane: predicted-position neighbour hashing, symmetric mass-weighted density projection, artificial pressure, stable XSPH viscosity and optional vorticity confinement. Groups interpolate material properties by mix; solid contacts exchange impulses with dynamic bodies. Count, seed or size changes rebuild the spawn lattice. Particles and mix are world state; drawn as metaballs on layer.

Token `og.Fluid2D`, registered under the schema name `og.Fluid2D`; its value type is `Fluid2D`.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `count` | `number` | `1000` | 0 … 8192 | — | — | How many particles (spawned when the component appears or count changes). |
| `size` | `Vector2` | `{ x: 4, y: 3 }` | — | `m` | — | The spawn box, centred on the entity. |
| `bounds` | `Vector2` | `{ x: 0, y: 0 }` | — | `m` | worldspace `none` | The container around the entity (0 0: none; colliders still hold it). |
| `radius` | `number` | `0.18` | ≥ 0.01 | `m` | tunable | The interaction radius: particles closer than this push and drag each other. |
| `restDensity` | `number` | `2` | ≥ 0 | — | tunable | Target poly6 count including self, multiplied by material density (0: pressure off). |
| `stiffness` | `number` | `1` | 0 … 1 | — | tunable | PBF density relaxation fraction per iteration (0: off). |
| `nearStiffness` | `number` | `0.001` | ≥ 0 | — | tunable | Dimensionless PBF artificial pressure s_corr coefficient (0: off). |
| `viscosity` | `number` | `0.15` | 0 … 4 | — | tunable | Stable, mass-conserving XSPH velocity smoothing rate. |
| `group` | `number` | `0` | — | — | — | Fluids sharing a group above 0 push, drag and (by `mixing`) mix with each other as one fluid, at most four to a group (in entity order; a fifth is simulated alone), and are drawn as one surface whose colour follows the mix; 0 keeps the fluid to itself. |
| `density` | `number` | `1` | 0.05 … 20 | — | tunable | How heavy its particles are against the group's other fluids: a heavier fluid sinks under a lighter one. |
| `mixing` | `number` | `0` | 0 … 1 | — | tunable | How readily it mixes with the group's other fluids: 0 keeps them apart in layers (the boundary held), 1 blends them where they touch (their mix, colour and weight even out). |
| `gravityScale` | `number` | `1` | -10 … 10 | — | tunable | Multiplies og.Physics.gravity. |
| `substeps` | `number` | `2` | 1 … 8 | — | — | Simulation steps per tick. |
| `solverIterations` | `number` | `3` | 0 … 64 | — | — | PBF density projection passes per substep (0: pressure off). |
| `vorticity` | `number` | `0` | ≥ 0 | — | tunable | Vorticity confinement acceleration coefficient (0: off). |
| `seed` | `number` | `0` | — | — | — | The seed of the spawn jitter. |
| `color` | `Color` | `{ r: 0.15, g: 0.45, b: 0.95 }` | — | — | — | The surface's colour. |
| `opacity` | `number` | `0.9` | 0 … 1 | — | — | The surface's opacity. |
| `blobScale` | `number` | `1.6` | 0.1 … 4 | — | — | The drawn size of each particle's blob (times radius). |
| `threshold` | `number` | `0.45` | 0.01 … 4 | — | — | The field value where the surface starts (higher: thinner, separate drops). |
| `layer` | `number` | `0` | — | — | — | The sprite layer it is drawn on. |
| `visible` | `boolean` | `true` | — | — | — | Whether the renderer draws it. |

```rust
/// Deterministic 2D Position Based Fluids in the xy plane: predicted-position neighbour hashing, symmetric mass-weighted density projection, artificial pressure, stable XSPH viscosity and optional vorticity confinement. Groups interpolate material properties by mix; solid contacts exchange impulses with dynamic bodies. Count, seed or size changes rebuild the spawn lattice. Particles and mix are world state; drawn as metaballs on layer.
#[og::component]
pub struct Fluid2D {
    /// How many particles (spawned when the component appears or count changes).
    #[og::default(1000)]
    #[og::min(0)]
    #[og::max(8192)]
    pub count: u32,
    /// The spawn box, centred on the entity.
    #[og::default(4, 3)]
    #[og::unit(m)]
    pub size: Vector2,
    /// The container around the entity (0 0: none; colliders still hold it).
    #[og::unit(m)]
    #[og::worldspace(none)]
    pub bounds: Vector2,
    /// The interaction radius: particles closer than this push and drag each other.
    #[og::default(0.18)]
    #[og::min(0.01)]
    #[og::unit(m)]
    #[og::tunable]
    pub radius: f32,
    /// Target poly6 count including self, multiplied by material density (0: pressure off).
    #[og::default(2)]
    #[og::min(0)]
    #[og::tunable]
    pub restDensity: f32,
    /// PBF density relaxation fraction per iteration (0: off).
    #[og::default(1)]
    #[og::min(0)]
    #[og::max(1)]
    #[og::tunable]
    pub stiffness: f32,
    /// Dimensionless PBF artificial pressure s_corr coefficient (0: off).
    #[og::default(0.001)]
    #[og::min(0)]
    #[og::tunable]
    pub nearStiffness: f32,
    /// Stable, mass-conserving XSPH velocity smoothing rate.
    #[og::default(0.15)]
    #[og::min(0)]
    #[og::max(4)]
    #[og::tunable]
    pub viscosity: f32,
    /// Fluids sharing a group above 0 push, drag and (by `mixing`) mix with each other as one fluid, at most four to a group (in entity order; a fifth is simulated alone), and are drawn as one surface whose colour follows the mix; 0 keeps the fluid to itself.
    pub group: u32,
    /// How heavy its particles are against the group's other fluids: a heavier fluid sinks under a lighter one.
    #[og::default(1)]
    #[og::min(0.05)]
    #[og::max(20)]
    #[og::tunable]
    pub density: f32,
    /// How readily it mixes with the group's other fluids: 0 keeps them apart in layers (the boundary held), 1 blends them where they touch (their mix, colour and weight even out).
    #[og::min(0)]
    #[og::max(1)]
    #[og::tunable]
    pub mixing: f32,
    /// Multiplies og.Physics.gravity.
    #[og::default(1)]
    #[og::min(-10)]
    #[og::max(10)]
    #[og::tunable]
    pub gravityScale: f32,
    /// Simulation steps per tick.
    #[og::default(2)]
    #[og::min(1)]
    #[og::max(8)]
    pub substeps: u32,
    /// PBF density projection passes per substep (0: pressure off).
    #[og::default(3)]
    #[og::min(0)]
    #[og::max(64)]
    pub solverIterations: u32,
    /// Vorticity confinement acceleration coefficient (0: off).
    #[og::min(0)]
    #[og::tunable]
    pub vorticity: f32,
    /// The seed of the spawn jitter.
    pub seed: u32,
    /// The surface's colour.
    #[og::default(0.15, 0.45, 0.95)]
    pub color: Color,
    /// The surface's opacity.
    #[og::default(0.9)]
    #[og::min(0)]
    #[og::max(1)]
    pub opacity: f32,
    /// The drawn size of each particle's blob (times radius).
    #[og::default(1.6)]
    #[og::min(0.1)]
    #[og::max(4)]
    pub blobScale: f32,
    /// The field value where the surface starts (higher: thinner, separate drops).
    #[og::default(0.45)]
    #[og::min(0.01)]
    #[og::max(4)]
    pub threshold: f32,
    /// The sprite layer it is drawn on.
    pub layer: i32,
    /// Whether the renderer draws it.
    #[og::default(true)]
    pub visible: bool,
}
```

<sub>Module `physics` line 1842</sub>
