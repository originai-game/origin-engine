<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`physics`](../physics.md) · [index](../index.md)

<a id="record-Cloth"></a>

### `og.Cloth` (component)

A small-step XPBD cloth: a columns by rows grid, pinned to its entity, with stretch, dihedral bending, long-range attachments, relative-air drag and lift, and self-collision. Velocities and area-lumped inverse masses are explicit world state; there is no self-collision speed cap.

Also known as: flag, banner, curtain, sail, Unity Cloth, Unreal Chaos Cloth

Token `og.Cloth`, registered under the schema name `og.Cloth`; its value type is `Cloth`.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `columns` | `number` | `12` | 2 … 64 | — | — | Points across. |
| `rows` | `number` | `12` | 2 … 64 | — | — | Points down. |
| `spacing` | `number` | `0.15` | ≥ 0.001 | `m` | tunable | The rest distance between neighbouring points. |
| `pins` | `number` | `1` | — | — | — | Which points are pinned, a sum of PIN_* bits (1 top row, 2 top corners, 4 left column, 8 top rings). |
| `stiffness` | `number` | `100000` | ≥ 0 | — | tunable | Physical XPBD stretch stiffness in N/m (0: off). |
| `bending` | `number` | `0` | ≥ 0 | — | tunable | Physical XPBD dihedral stiffness (0: off). |
| `tether` | `number` | `0` | ≥ 0 | — | tunable | Long-range attachment stiffness in N/m (0: off). |
| `density` | `number` | `1` | ≥ 0 | — | — | Surface mass density in kg/m² (0: fixed). |
| `drag` | `number` | `0` | ≥ 0 | — | tunable | Quadratic relative-air drag coefficient (0: off). |
| `lift` | `number` | `0` | ≥ 0 | — | tunable | Relative-air lift coefficient (0: off). |
| `iterations` | `number` | `8` | 1 … 64 | — | tunable | XPBD constraint passes per substep. |
| `damping` | `number` | `0.9` | 0 … 100 | `perSecond` | tunable | Velocity decay rate (0: none): each substep h keeps 1 / (1 + damping * h) of a point's velocity. |
| `gravityScale` | `number` | `1` | -10 … 10 | — | tunable | Multiplies og.Physics.gravity. |
| `wind` | `Vector3` | `{ x: 0, y: 0, z: 0 }` | — | `mps` | tunable | Air velocity added to the per-point wind field. Drag and lift use air minus point velocity; both coefficients zero disable aerodynamic forces. |
| `gust` | `number` | `0.6` | 0 … 2 | — | tunable | How much the wind varies over the cloth and the tick (0: steady). |
| `radius` | `number` | `0.04` | ≥ 0 | `m` | tunable | The thickness it collides at (0: no collision). |
| `thickness` | `number` | `0` | ≥ 0 | `m` | tunable | Self-collision: how far apart its points keep from the points of the cloth that are not their near neighbours (0: none). About `spacing` keeps a cloth that folds or piles up from passing through itself. |
| `substeps` | `number` | `1` | 0 … 16 | — | — | Small steps per tick, each integrating explicit velocity and solving iterations XPBD passes (0: off). |
| `friction` | `number` | `0` | 0 … 1 | — | tunable | How much of its sliding a point touching a solid loses each step (0: it slides freely; near 1 it sticks where it lands, so a cloth lowered onto the floor folds instead of spreading). |
| `material` | `Material` | `0` | — | — | — | The material it is drawn with (og.render.standardMaterial); 0 is a plain cloth. |
| `visible` | `boolean` | `true` | — | — | — | Whether the renderer draws it. |
| `simulation` | `Simulation` | `"gameplay"` | — | — | — | gameplay (in the tick, world state) or visual (on the GPU, for looks only). |

```rust
/// A small-step XPBD cloth: a columns by rows grid, pinned to its entity, with stretch, dihedral bending, long-range attachments, relative-air drag and lift, and self-collision. Velocities and area-lumped inverse masses are explicit world state; there is no self-collision speed cap.
#[og::aliases("flag, banner, curtain, sail, Unity Cloth, Unreal Chaos Cloth")]
#[og::component]
pub struct Cloth {
    /// Points across.
    #[og::default(12)]
    #[og::min(2)]
    #[og::max(64)]
    pub columns: u32,
    /// Points down.
    #[og::default(12)]
    #[og::min(2)]
    #[og::max(64)]
    pub rows: u32,
    /// The rest distance between neighbouring points.
    #[og::default(0.15)]
    #[og::min(0.001)]
    #[og::unit(m)]
    #[og::tunable]
    pub spacing: f32,
    /// Which points are pinned, a sum of PIN_* bits (1 top row, 2 top corners, 4 left column, 8 top rings).
    #[og::default(1)]
    pub pins: u32,
    /// Physical XPBD stretch stiffness in N/m (0: off).
    #[og::default(100000)]
    #[og::min(0)]
    #[og::tunable]
    pub stiffness: f32,
    /// Physical XPBD dihedral stiffness (0: off).
    #[og::min(0)]
    #[og::tunable]
    pub bending: f32,
    /// Long-range attachment stiffness in N/m (0: off).
    #[og::min(0)]
    #[og::tunable]
    pub tether: f32,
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
    /// XPBD constraint passes per substep.
    #[og::default(8)]
    #[og::min(1)]
    #[og::max(64)]
    #[og::tunable]
    pub iterations: u32,
    /// Velocity decay rate (0: none): each substep h keeps 1 / (1 + damping * h) of a point's velocity.
    #[og::default(0.9)]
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
    /// Air velocity added to the per-point wind field. Drag and lift use air minus point velocity; both coefficients zero disable aerodynamic forces.
    #[og::unit(mps)]
    #[og::tunable]
    pub wind: Vector3,
    /// How much the wind varies over the cloth and the tick (0: steady).
    #[og::default(0.6)]
    #[og::min(0)]
    #[og::max(2)]
    #[og::tunable]
    pub gust: f32,
    /// The thickness it collides at (0: no collision).
    #[og::default(0.04)]
    #[og::min(0)]
    #[og::unit(m)]
    #[og::tunable]
    pub radius: f32,
    /// Self-collision: how far apart its points keep from the points of the cloth that are not their near neighbours (0: none). About `spacing` keeps a cloth that folds or piles up from passing through itself.
    #[og::min(0)]
    #[og::unit(m)]
    #[og::tunable]
    pub thickness: f32,
    /// Small steps per tick, each integrating explicit velocity and solving iterations XPBD passes (0: off).
    #[og::default(1)]
    #[og::min(0)]
    #[og::max(16)]
    pub substeps: u32,
    /// How much of its sliding a point touching a solid loses each step (0: it slides freely; near 1 it sticks where it lands, so a cloth lowered onto the floor folds instead of spreading).
    #[og::min(0)]
    #[og::max(1)]
    #[og::tunable]
    pub friction: f32,
    /// The material it is drawn with (og.render.standardMaterial); 0 is a plain cloth.
    pub material: Material,
    /// Whether the renderer draws it.
    #[og::default(true)]
    pub visible: bool,
    /// gameplay (in the tick, world state) or visual (on the GPU, for looks only).
    pub simulation: Simulation,
}
```

<sub>Module `physics` line 1519</sub>
