<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`physics`](../physics.md) · [index](../index.md)

<a id="record-Fluid3D"></a>

### `og.Fluid3D` (component)

Deterministic 3D Position Based Fluids with predicted-position neighbour hashing, symmetric mass-weighted density projection, artificial pressure, stable XSPH viscosity and optional vorticity confinement. Groups interpolate material properties by mix. Contacts exchange impulses with dynamic bodies. The emitter and sink use entity-local axes. Count, seed or size changes rebuild the lattice; lowering maxCount truncates in particle order even with emission off. World state; rendered as a refracting and reflecting surface.

Token `og.Fluid3D`, registered under the schema name `og.Fluid3D`; its value type is `Fluid3D`.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `count` | `number` | `2000` | ≤ 262144 | — | — | How many particles to spawn in the box (when the component appears or count or seed changes; 0: none, the emitter fills it). The tick simulates at most 32768; a visual fluid (simulation visual) up to 262144. |
| `size` | `Vector3` | `{ x: 2, y: 1, z: 2 }` | — | `m` | — | The spawn box, centred on the entity. |
| `bounds` | `Vector3` | `{ x: 0, y: 0, z: 0 }` | — | `m` | worldspace `none` | The container around the entity (0 on an axis: open on that axis; colliders and the terrain still hold it). |
| `radius` | `number` | `0.2` | ≥ 0.02 | `m` | tunable | The interaction radius: particles closer than this push and drag each other. |
| `restDensity` | `number` | `2` | ≥ 0 | — | tunable | Target poly6 count including self, multiplied by material density (0: pressure off). |
| `stiffness` | `number` | `1` | 0 … 1 | — | tunable | PBF density relaxation fraction per iteration (0: off). |
| `nearStiffness` | `number` | `0.001` | ≥ 0 | — | tunable | Dimensionless PBF artificial pressure s_corr coefficient (0: off). |
| `viscosity` | `number` | `0.4` | 0 … 4 | — | tunable | Stable, mass-conserving XSPH velocity smoothing rate. |
| `group` | `number` | `0` | — | — | — | Fluids sharing a group above 0 push, drag and (by `mixing`) mix with each other as one fluid, at most four to a group (in entity order; a fifth is simulated alone); 0 keeps the fluid to itself. |
| `density` | `number` | `1` | 0.05 … 20 | — | tunable | How heavy its particles are against the group's other fluids: a heavier fluid sinks under a lighter one. |
| `mixing` | `number` | `0` | 0 … 1 | — | tunable | How readily it mixes with the group's other fluids: 0 keeps them apart in layers (the boundary held), 1 blends them where they touch (their mix, colour and weight even out). |
| `gravityScale` | `number` | `1` | -10 … 10 | — | tunable | Multiplies og.Physics.gravity. |
| `substeps` | `number` | `2` | 1 … 8 | — | — | Simulation steps per tick (each costs a full pass over the particles). |
| `solverIterations` | `number` | `3` | 0 … 64 | — | — | PBF density projection passes per substep (0: pressure off). |
| `vorticity` | `number` | `0` | ≥ 0 | — | tunable | Vorticity confinement acceleration coefficient (0: off). |
| `seed` | `number` | `0` | — | — | — | The seed of the spawn and emitter jitter. |
| `maxCount` | `number` | `8192` | 0 … 262144 | — | — | The most particles alive at once (the emitter stops there). |
| `emitRate` | `number` | `0` | 0 … 20000 | — | tunable | Particles the emitter adds per second (0: no emitter). |
| `emitOffset` | `Vector3` | `{ x: 0, y: 0, z: 0 }` | — | `m` | — | The emitter's offset in entity-local axes. |
| `emitVelocity` | `Vector3` | `{ x: 0, y: 0, z: 0 }` | — | `mps` | tunable | Emitted velocity in entity-local axes, rotated into the world. |
| `emitRadius` | `number` | `0.1` | ≥ 0 | `m` | tunable | The half-size of the cube new particles appear in around the emitter. |
| `sinkOffset` | `Vector3` | `{ x: 0, y: 0, z: 0 }` | — | `m` | — | The sink's centre in entity-local axes; the box rotates with it. |
| `sinkSize` | `Vector3` | `{ x: 0, y: 0, z: 0 }` | — | `m` | — | The sink box: particles that enter it are removed (0 0 0: no sink). |
| `color` | `Color` | `{ r: 0.2, g: 0.55, b: 0.9 }` | — | — | — | The fluid's colour (what light passing through it keeps). |
| `opacity` | `number` | `0.6` | 0 … 1 | — | — | How opaque a metre of it is (0: clear as glass, 1: opaque). |
| `reflectivity` | `number` | `1` | 0 … 2 | — | — | How much it reflects (scales the Fresnel term). |
| `refraction` | `number` | `1` | 0 … 4 | — | — | How far refraction bends what is seen through it. |
| `drawScale` | `number` | `0.6` | 0.1 … 2 | — | — | The drawn size of each particle (times radius). |
| `smoothing` | `number` | `1` | 0 … 2 | — | — | How much the surface is smoothed (0: beads, 1: one surface). |
| `visible` | `boolean` | `true` | — | — | — | Whether the renderer draws it. |
| `simulation` | `Simulation` | `"gameplay"` | — | — | — | gameplay (in the tick, world state) or visual (MLS-MPM on the GPU, for looks only): the tick holds none of its particles, so og.physics.fluid3dParticles answers none and buoyancy and groups ignore it. Without RenderCapabilities.visualSimulation it draws the spawn box still. |

```rust
/// Deterministic 3D Position Based Fluids with predicted-position neighbour hashing, symmetric mass-weighted density projection, artificial pressure, stable XSPH viscosity and optional vorticity confinement. Groups interpolate material properties by mix. Contacts exchange impulses with dynamic bodies. The emitter and sink use entity-local axes. Count, seed or size changes rebuild the lattice; lowering maxCount truncates in particle order even with emission off. World state; rendered as a refracting and reflecting surface.
#[og::component]
#[og::split(physics, world3d)]
pub struct Fluid3D {
    /// How many particles to spawn in the box (when the component appears or count or seed changes; 0: none, the emitter fills it). The tick simulates at most 32768; a visual fluid (simulation visual) up to 262144.
    #[og::default(2000)]
    #[og::max(262144)]
    pub count: u32,
    /// The spawn box, centred on the entity.
    #[og::default(2, 1, 2)]
    #[og::unit(m)]
    pub size: Vector3,
    /// The container around the entity (0 on an axis: open on that axis; colliders and the terrain still hold it).
    #[og::unit(m)]
    #[og::worldspace(none)]
    pub bounds: Vector3,
    /// The interaction radius: particles closer than this push and drag each other.
    #[og::default(0.2)]
    #[og::min(0.02)]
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
    #[og::default(0.4)]
    #[og::min(0)]
    #[og::max(4)]
    #[og::tunable]
    pub viscosity: f32,
    /// Fluids sharing a group above 0 push, drag and (by `mixing`) mix with each other as one fluid, at most four to a group (in entity order; a fifth is simulated alone); 0 keeps the fluid to itself.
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
    /// Simulation steps per tick (each costs a full pass over the particles).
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
    /// The seed of the spawn and emitter jitter.
    pub seed: u32,
    /// The most particles alive at once (the emitter stops there).
    #[og::default(8192)]
    #[og::min(0)]
    #[og::max(262144)]
    pub maxCount: u32,
    /// Particles the emitter adds per second (0: no emitter).
    #[og::min(0)]
    #[og::max(20000)]
    #[og::tunable]
    pub emitRate: f32,
    /// The emitter's offset in entity-local axes.
    #[og::unit(m)]
    pub emitOffset: Vector3,
    /// Emitted velocity in entity-local axes, rotated into the world.
    #[og::unit(mps)]
    #[og::tunable]
    pub emitVelocity: Vector3,
    /// The half-size of the cube new particles appear in around the emitter.
    #[og::default(0.1)]
    #[og::min(0)]
    #[og::unit(m)]
    #[og::tunable]
    pub emitRadius: f32,
    /// The sink's centre in entity-local axes; the box rotates with it.
    #[og::unit(m)]
    pub sinkOffset: Vector3,
    /// The sink box: particles that enter it are removed (0 0 0: no sink).
    #[og::unit(m)]
    pub sinkSize: Vector3,
    /// The fluid's colour (what light passing through it keeps).
    #[og::default(0.2, 0.55, 0.9)]
    pub color: Color,
    /// How opaque a metre of it is (0: clear as glass, 1: opaque).
    #[og::default(0.6)]
    #[og::min(0)]
    #[og::max(1)]
    pub opacity: f32,
    /// How much it reflects (scales the Fresnel term).
    #[og::default(1)]
    #[og::min(0)]
    #[og::max(2)]
    pub reflectivity: f32,
    /// How far refraction bends what is seen through it.
    #[og::default(1)]
    #[og::min(0)]
    #[og::max(4)]
    pub refraction: f32,
    /// The drawn size of each particle (times radius).
    #[og::default(0.6)]
    #[og::min(0.1)]
    #[og::max(2)]
    pub drawScale: f32,
    /// How much the surface is smoothed (0: beads, 1: one surface).
    #[og::default(1)]
    #[og::min(0)]
    #[og::max(2)]
    pub smoothing: f32,
    /// Whether the renderer draws it.
    #[og::default(true)]
    pub visible: bool,
    /// gameplay (in the tick, world state) or visual (MLS-MPM on the GPU, for looks only): the tick holds none of its particles, so og.physics.fluid3dParticles answers none and buoyancy and groups ignore it. Without RenderCapabilities.visualSimulation it draws the spawn box still.
    pub simulation: Simulation,
}
```

<sub>Module `physics` line 1946</sub>
