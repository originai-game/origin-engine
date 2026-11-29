<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`physics`](../physics.md) · [index](../index.md)

<a id="record-Rope"></a>

### `og.Rope` (component)

A small-step XPBD rope with explicit velocities and point masses. Its start and end follow any Transform entity. Changing length reels it without rebuilding its points; coupling applies endpoint and solid contact impulses to dynamic bodies. Points, velocities and broken links are world state.

Also known as: chain, cable, swinging lantern, hanging rope, XPBD rope

Token `og.Rope`, registered under the schema name `og.Rope`; its value type is `Rope`.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `segments` | `number` | `16` | 1 … 256 | — | — | The number of links (points minus one). |
| `length` | `number` | `4` | ≥ 0 | `m` | tunable | The rope's length at rest. |
| `offset` | `Vector3` | `{ x: 0, y: 0, z: 0 }` | — | `m` | — | The start's offset from the entity's position (world axes). |
| `end` | `Entity` | `0` | — | — | — | The entity the far end is tied to; 0 leaves it free. |
| `endOffset` | `Vector3` | `{ x: 0, y: 0, z: 0 }` | — | `m` | worldspace `none` | The far end's offset from `end`'s position. |
| `stiffness` | `number` | `100000` | ≥ 0 | — | tunable | Physical XPBD axial stiffness in N/m; compliance is 1/stiffness (0: constraints off). |
| `mass` | `number` | `0.1` | ≥ 0 | `kg` | — | Mass of each free point in kg (0: fixed). |
| `substeps` | `number` | `4` | 0 … 16 | — | — | Small steps per tick (0: simulation off). |
| `coupling` | `boolean` | `false` | — | — | — | Apply endpoint and solid contact reactions to dynamic bodies. |
| `breakForce` | `number` | `0` | ≥ 0 | — | — | Break links above this force in N (0: unbreakable). Broken links stay broken until rebuilt. |
| `iterations` | `number` | `12` | 1 … 64 | — | tunable | XPBD constraint passes per substep; stiffness sets physical compliance. |
| `damping` | `number` | `0.6` | 0 … 100 | `perSecond` | tunable | Velocity decay rate (0: none): each substep h keeps 1 / (1 + damping * h) of a point's velocity. |
| `gravityScale` | `number` | `1` | -10 … 10 | — | tunable | Multiplies og.Physics.gravity. |
| `wind` | `Vector3` | `{ x: 0, y: 0, z: 0 }` | — | `mps2` | tunable | A steady acceleration of its own, added to og.Wind's push (its velocity as an acceleration, per second). |
| `radius` | `number` | `0.05` | ≥ 0 | `m` | tunable | The thickness it collides at (0: no collision). |
| `width` | `number` | `0.08` | ≥ 0 | `m` | — | The drawn width. |
| `color` | `Color` | `{ r: 0.55, g: 0.42, b: 0.28 }` | — | — | — | The drawn colour. |
| `visible` | `boolean` | `true` | — | — | — | Whether the renderer draws it. |

```rust
/// A small-step XPBD rope with explicit velocities and point masses. Its start and end follow any Transform entity. Changing length reels it without rebuilding its points; coupling applies endpoint and solid contact impulses to dynamic bodies. Points, velocities and broken links are world state.
#[og::aliases("chain, cable, swinging lantern, hanging rope, XPBD rope")]
#[og::component]
pub struct Rope {
    /// The number of links (points minus one).
    #[og::default(16)]
    #[og::min(1)]
    #[og::max(256)]
    pub segments: u32,
    /// The rope's length at rest.
    #[og::default(4)]
    #[og::min(0)]
    #[og::unit(m)]
    #[og::tunable]
    pub length: f32,
    /// The start's offset from the entity's position (world axes).
    #[og::unit(m)]
    pub offset: Vector3,
    /// The entity the far end is tied to; 0 leaves it free.
    pub end: Entity,
    /// The far end's offset from `end`'s position.
    #[og::unit(m)]
    #[og::worldspace(none)]
    pub endOffset: Vector3,
    /// Physical XPBD axial stiffness in N/m; compliance is 1/stiffness (0: constraints off).
    #[og::default(100000)]
    #[og::min(0)]
    #[og::tunable]
    pub stiffness: f32,
    /// Mass of each free point in kg (0: fixed).
    #[og::default(0.1)]
    #[og::min(0)]
    #[og::unit(kg)]
    pub mass: f32,
    /// Small steps per tick (0: simulation off).
    #[og::default(4)]
    #[og::min(0)]
    #[og::max(16)]
    pub substeps: u32,
    /// Apply endpoint and solid contact reactions to dynamic bodies.
    pub coupling: bool,
    /// Break links above this force in N (0: unbreakable). Broken links stay broken until rebuilt.
    #[og::min(0)]
    pub breakForce: f32,
    /// XPBD constraint passes per substep; stiffness sets physical compliance.
    #[og::default(12)]
    #[og::min(1)]
    #[og::max(64)]
    #[og::tunable]
    pub iterations: u32,
    /// Velocity decay rate (0: none): each substep h keeps 1 / (1 + damping * h) of a point's velocity.
    #[og::default(0.6)]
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
    /// A steady acceleration of its own, added to og.Wind's push (its velocity as an acceleration, per second).
    #[og::unit(mps2)]
    #[og::tunable]
    pub wind: Vector3,
    /// The thickness it collides at (0: no collision).
    #[og::default(0.05)]
    #[og::min(0)]
    #[og::unit(m)]
    #[og::tunable]
    pub radius: f32,
    /// The drawn width.
    #[og::default(0.08)]
    #[og::min(0)]
    #[og::unit(m)]
    pub width: f32,
    /// The drawn colour.
    #[og::default(0.55, 0.42, 0.28)]
    pub color: Color,
    /// Whether the renderer draws it.
    #[og::default(true)]
    pub visible: bool,
}
```

<sub>Module `physics` line 1409</sub>
